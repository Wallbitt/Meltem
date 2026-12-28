//! Finds what is using disk space, works out what it is, clears the parts that come back
//! by themselves, makes games smaller and moves them to other drives.
//!
//! Only `clear` deletes anything, and `moving` a copy it compared with another. Only `shrink`
//! changes how files are stored. Everything else just reads.

pub mod apps;
pub mod clear;
pub mod games;
pub mod icons;
pub mod known;
pub mod launchers;
pub mod map;
#[cfg(any(windows, test))]
mod msi;
pub mod moving;
pub mod names;
pub mod pc;
pub mod places;
pub mod rules;
pub mod running;
pub mod scan;
pub mod shrink;
pub mod twins;
mod within;

use apps::Installed;
use clear::{Cleared, Refused};
use games::Game;
use known::How;
use map::Map;
use moving::Moved;
use pc::{Drive, Pc};
use rules::{Finding, Verdict};
use scan::{Dir, Progress};
use shrink::Resized;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

pub struct Tree {
    pub root: PathBuf,
    pub dir: Dir,
}

/// Finds a folder by its full path in the scanned drives.
pub fn look_up<'a>(trees: &'a [Tree], path: &Path) -> Option<&'a Dir> {
    trees
        .iter()
        .find_map(|t| path.strip_prefix(&t.root).ok().and_then(|below| t.dir.find(below)))
}

/// The time right now, in Unix seconds.
pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub drives: Vec<Drive>,
    /// The ones among them this check left out. Nothing is known about those.
    pub skipped: Vec<PathBuf>,
    pub findings: Vec<Finding>,
    pub games: Vec<Game>,
    /// Programs that aren't games. They're a part of folders in `findings`, so don't add them up.
    pub apps: Vec<Installed>,
    pub scanned_files: u64,
    pub scanned_bytes: u64,
    pub unreadable: u64,
    pub seconds: f64,
    pub finished_at: i64,
    /// How many days temporary things had to be untouched to be listed.
    pub temp_days: u32,
}

/// Something picked to be cleared, by its number in the report.
#[derive(Debug, Clone, Deserialize)]
pub struct Chosen {
    pub id: usize,
    /// The numbers of its pieces, or `None` for all of it.
    pub pieces: Option<Vec<usize>>,
}

impl Report {
    /// Clears what was chosen, one finding at a time, and brings the report up to date.
    /// Stops early if `progress` is cancelled.
    pub fn clear(&mut self, pc: &Pc, chosen: &[Chosen], progress: &Progress) -> Vec<Cleared> {
        let mut results = Vec::new();
        for finding in &mut self.findings {
            let Some(choice) = chosen.iter().find(|c| c.id == finding.id) else { continue };
            if progress.cancelled() {
                break;
            }
            // What was too new during the check stays, however long the report was open.
            let cleared = clear::clear(pc, finding, choice.pieces.as_deref(), self.finished_at, progress);
            if cleared.refused == Some(Refused::Protected) {
                finding.how = Some(How::InTheApp);
            } else if cleared.refused.is_none() {
                clear::size_up_again(finding);
            }
            results.push(cleared);
        }
        self.findings.retain(|f| f.size >= rules::MIN_CACHE || !results.iter().any(|c| c.id == f.id));
        self.refresh_drives(pc);
        results
    }

    /// Makes a game smaller, or big again, and brings the report up to date.
    /// `None` if there's no game with this number. With `others`, it waits while this game or one with
    /// these numbers is being played, instead of stopping.
    pub fn resize(&mut self, pc: &Pc, game: usize, smaller: bool, others: Option<&[usize]>, progress: &Progress) -> Option<Resized> {
        let folders: Option<Vec<PathBuf>> =
            others.map(|ids| self.games.iter().filter(|g| ids.contains(&g.id)).map(|g| g.path.clone()).collect());
        let game = self.games.iter_mut().find(|g| g.id == game)?;
        let resized = shrink::resize(pc, game, smaller, folders.as_deref(), progress);
        game.size = (game.size + game.saved).saturating_sub(resized.saved);
        game.saved = resized.saved;
        self.refresh_drives(pc);
        Some(resized)
    }

    /// Moves a game to the drive with this number and brings the report up to date. `note` is a file of the app's own.
    /// `None` if there's no such game or drive.
    pub fn move_game(&mut self, pc: &Pc, game: usize, drive: usize, note: &Path, progress: &Progress) -> Option<Moved> {
        let drive = self.drives.get(drive)?.path.clone();
        let game = self.games.iter_mut().find(|g| g.id == game)?;
        let moved = moving::move_to(pc, game, &drive, note, progress);
        if let Some(to) = &moved.to {
            game.path = to.clone();
            // The copy is at its full size.
            (game.size, game.saved) = (game.size + game.saved, 0);
        }
        self.refresh_drives(pc);
        Some(moved)
    }

    /// Sizes up one finding again, after somebody cleared it in the program itself. Only looks.
    /// Returns how much smaller it got, or `None` if that can't be told.
    pub fn look_again(&mut self, pc: &Pc, id: usize) -> Option<u64> {
        let finding = self.findings.iter_mut().find(|f| f.id == id)?;
        // A folder that's gone is empty. One that can't be opened isn't.
        if finding.paths.iter().any(|p| std::fs::read_dir(p).is_err_and(|e| e.kind() != std::io::ErrorKind::NotFound)) {
            return None;
        }
        let before = finding.size;
        clear::size_up_again(finding);
        let freed = before.saturating_sub(finding.size);
        self.findings.retain(|f| f.size >= rules::MIN_CACHE || f.id != id);
        self.refresh_drives(pc);
        Some(freed)
    }

    /// Sizes up one game again, after somebody uninstalled it. Only looks. A game that's gone
    /// leaves the report. Returns how much smaller it got, or `None` if that can't be told.
    pub fn look_again_at_game(&mut self, pc: &Pc, id: usize) -> Option<u64> {
        let game = self.games.iter_mut().find(|g| g.id == id)?;
        let before = game.size;
        if is_still_there(pc, &game.path)? {
            let now = scan::deep(|| scan::measure(&game.path));
            game.saved = shrink::saved_in(&game.path, &now).min(now.size);
            game.size = now.size - game.saved;
        } else {
            game.size = 0;
        }
        let freed = before.saturating_sub(game.size);
        // Launchers often leave a few settings behind.
        self.games.retain(|g| g.id != id || g.size >= rules::MIN_CACHE);
        self.refresh_drives(pc);
        Some(freed)
    }

    /// The same for an app that isn't a game.
    pub fn look_again_at_app(&mut self, pc: &Pc, id: usize) -> Option<u64> {
        let app = self.apps.iter_mut().find(|a| a.id == id)?;
        let before = app.size;
        app.size = if is_still_there(pc, &app.path)? { before.min(scan::deep(|| scan::measure(&app.path)).size) } else { 0 };
        let freed = before - app.size;
        self.apps.retain(|a| a.id != id || a.size >= rules::MIN_CACHE);
        self.refresh_drives(pc);
        Some(freed)
    }

    /// Looks how much is free now. Every drive keeps its place in the list, because the map counts by it. One that
    /// was plugged in since comes last, and nobody has looked at it yet.
    pub fn refresh_drives(&mut self, pc: &Pc) {
        for now in pc.drives_now() {
            if let Some(drive) = self.drives.iter_mut().find(|d| d.path == now.path) {
                *drive = now;
            } else {
                self.skipped.push(now.path.clone());
                self.drives.push(now);
            }
        }
    }
}

/// Whether a folder is there. `None` if nobody can tell: on a drive that was unplugged, everything looks gone.
fn is_still_there(pc: &Pc, folder: &Path) -> Option<bool> {
    let is_there = |p: &Path| match std::fs::read_dir(p) {
        Ok(_) => Some(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(false),
        Err(_) => None,
    };
    let on_drive = pc.drives.iter().any(|d| games::is_inside(folder, &d.path) && is_there(&d.path) == Some(true));
    if on_drive { is_there(folder) } else { None }
}

/// Scans every drive at the same time and explains what was found.
/// Returns `None` if it was cancelled.
pub fn check(pc: &Pc, progress: &Progress) -> Option<Report> {
    check_and_map(pc, progress).map(|(report, _)| report)
}

/// The same, with a map of all drives to look around in.
pub fn check_and_map(pc: &Pc, progress: &Progress) -> Option<(Report, Map)> {
    let (report, trees) = look(pc, pc.drives.iter().map(|d| d.path.clone()).collect(), progress, |trees| {
        let mut games = games::find_games(trees, pc);
        for (id, game) in games.iter_mut().enumerate() {
            game.id = id;
        }
        let mut found = rules::find(&rules::Context { trees, pc, games: &games, now: now() });
        for finding in found.iter_mut().filter(|f| was_moved(f)) {
            (finding.verdict, finding.how) = (Verdict::Check, None);
        }
        let apps = apps::find_apps(trees, pc, &games, &found);
        (found, games, apps)
    })?;
    Some((report, Map::new(trees)))
}

/// Looks only at what can be cleared, which takes a moment instead of a full check.
pub fn quick_check(pc: &Pc, progress: &Progress) -> Option<Report> {
    let p = &pc.places;
    let mut roots = vec![p.local.clone(), p.roaming.clone(), p.local_low.clone()];
    for known in known::table(pc).into_iter().filter(|k| k.how == Some(How::Everything)) {
        for path in known.paths {
            if path.is_dir() && !roots.iter().any(|r| games::is_inside(&path, r)) {
                roots.push(path);
            }
        }
    }
    look(pc, roots, progress, |trees| {
        let mut found = rules::find_clearable(&rules::Context { trees, pc, games: &[], now: now() });
        found.retain(|f| !was_moved(f));
        (found, Vec::new(), Vec::new())
    })
    .map(|(report, _)| report)
}

/// Whether someone moved this cache and left a link behind. Clearing never goes through links.
fn was_moved(finding: &Finding) -> bool {
    matches!(finding.how, Some(How::Everything | How::OldThings)) && !finding.paths.iter().all(|p| clear::is_direct(p))
}

fn look(
    pc: &Pc,
    roots: Vec<PathBuf>,
    progress: &Progress,
    explain: impl FnOnce(&[Tree]) -> (Vec<Finding>, Vec<Game>, Vec<Installed>) + Send,
) -> Option<(Report, Vec<Tree>)> {
    let started = Instant::now();
    let mut trees: Vec<Tree> = std::thread::scope(|s| {
        let running: Vec<_> = roots
            .into_iter()
            .map(|root| s.spawn(move || Tree { dir: scan::scan(&root, progress), root }))
            .collect();
        running.into_iter().filter_map(|t| t.join().ok()).collect()
    });
    if progress.cancelled() {
        return None;
    }
    let drives = pc.drives_now();
    // A drive that was unplugged meanwhile was only seen in part, so nothing is said about it.
    let went_away = |d: &&Drive| !drives.is_empty() && drives.iter().all(|now| now.path != d.path);
    for gone in pc.drives.iter().filter(went_away) {
        trees.retain(|t| !games::is_inside(&t.root, &gone.path));
    }
    let (findings, games, apps) = scan::deep(|| explain(&trees));
    if progress.cancelled() {
        return None;
    }
    let was_checked = |drive: &Drive| pc.drives.iter().any(|d| d.path == drive.path);
    let report = Report {
        skipped: drives.iter().filter(|d| !was_checked(d)).map(|d| d.path.clone()).collect(),
        drives,
        findings,
        games,
        apps,
        scanned_files: progress.files.load(Relaxed),
        scanned_bytes: progress.bytes.load(Relaxed),
        unreadable: progress.unreadable.load(Relaxed),
        seconds: started.elapsed().as_secs_f64(),
        finished_at: now(),
        temp_days: pc.old_after.in_days(),
    };
    Some((report, trees))
}
