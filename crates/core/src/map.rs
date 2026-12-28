//! What a full check saw, folder by folder, to look around in. It only reads.
//!
//! The screens point at things with steps: first the drive's place in the report, then the
//! place of each folder in the one before.

use crate::rules::{Kind, Verdict};
use crate::games::is_inside;
use crate::scan::{self, Dir};
use crate::within::{and_above, is_in, plain};
use crate::{Report, Tree};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// How many things are shown of a folder, and how small a part of it they can be.
const MOST: usize = 30;
const LEAST_PART: u64 = 200;
/// The same for what shows through of the folders in it.
const MOST_BELOW: usize = 14;
const LEAST_PART_BELOW: u64 = 50;
/// How many things a search shows.
const MOST_FOUND: usize = 50;
/// Smaller new things don't explain where the space went.
const BIG_AND_NEW: u64 = 500 * 1024 * 1024;

pub struct Map {
    trees: Vec<Tree>,
}

/// A drive or folder, and what's in it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Place {
    pub name: String,
    pub size: u64,
    /// Biggest first. What's too small to show comes last, together. They add up to `size`.
    pub items: Vec<Item>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub what: What,
    /// Empty for what doesn't have a name of its own.
    pub name: String,
    pub size: u64,
    /// 0 when nobody counted.
    pub files: u64,
    /// The next step to get here, if it can be pointed at.
    pub step: Option<usize>,
    /// The number of the finding this is, or is a part of.
    pub finding: Option<usize>,
    /// The number of the game this is, or is a part of.
    pub game: Option<usize>,
    /// Whether it's all of that finding or game, and not just a part.
    pub is_all: bool,
    /// Whether there's a place to look at inside.
    pub opens: bool,
    /// The biggest things in it, however deep. Folders that say nothing by themselves are left out:
    /// what's in them counts. They can't be pointed at from here.
    pub inside: Vec<Item>,
}

/// What a search gave: the biggest things, and how many there are in all.
#[derive(Debug, Serialize)]
pub struct Search {
    pub found: Vec<Found>,
    pub all: usize,
}

#[derive(Debug, Serialize)]
pub struct Found {
    /// The steps to get here, with the drive.
    pub steps: Vec<usize>,
    /// The names of the folders it's in, without the drive.
    pub trail: Vec<String>,
    pub item: Item,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum What {
    Folder,
    File,
    /// Everything that's too small to show on its own.
    Rest,
    /// Used space on a drive that no check gets to see.
    Unseen,
}

impl Map {
    pub(crate) fn new(trees: Vec<Tree>) -> Self {
        Map { trees }
    }

    /// Looks into a drive or folder of the report this map belongs to.
    pub fn place(&self, report: &Report, steps: &[usize]) -> Option<Place> {
        let (path, dir) = self.folder(report, steps)?;
        let known = Known::new(report);
        let mut items = known.items(&path, dir);
        let mut size = known.on_disk(&path, dir.size);
        if let [drive] = steps {
            let drive = &report.drives[*drive];
            let used = drive.total.saturating_sub(drive.free);
            if used >= size {
                items.push(Item { size: used - size, ..Item::unnamed(What::Unseen) });
            } else if let Some(windows) = items.iter_mut().find(|i| is_windows(report, i)) {
                // Windows lists some of its files twice, so its folder looks bigger than it is.
                windows.size = windows.size.saturating_sub(size - used);
            }
            items.retain(|i| i.size > 0);
            items.sort_by_key(|i| (!i.can_be_shown(), std::cmp::Reverse(i.size)));
            size = items.iter().map(|i| i.size).sum();
        }
        let name = if steps.len() == 1 { path.to_string_lossy().into_owned() } else { dir.name.clone() };
        Some(Place { name, size, items })
    }

    /// Finds folders and files on all drives by their names, biggest first. Every word has to be in the
    /// name. The screens call some things differently, so they can ask for findings and games by number too.
    pub fn find(&self, report: &Report, words: &str, findings: &[usize], games: &[usize]) -> Search {
        let words = bare(words);
        let words: Vec<&str> = words.split_whitespace().collect();
        if words.is_empty() {
            return Search { found: Vec::new(), all: 0 };
        }
        let known = Known::new(report);
        let asked_findings = report.findings.iter().filter(|f| findings.contains(&f.id)).flat_map(|f| &f.paths);
        let asked_games = report.games.iter().filter(|g| games.contains(&g.id)).map(|g| &g.path);
        let asked: HashSet<String> = asked_findings.chain(asked_games).map(|p| plain(p)).collect();

        let mut found = Vec::new();
        for (drive, root) in report.drives.iter().map(|d| &d.path).enumerate() {
            let Some(tree) = self.trees.iter().find(|t| t.root == *root) else { continue };
            let mut open = vec![(root.clone(), vec![drive], Vec::new(), &tree.dir)];
            while let Some((path, steps, trail, dir)) = open.pop() {
                for entry in known.entries(&path, dir, 0) {
                    let name = entry.name();
                    let steps = [steps.as_slice(), &[entry.step]].concat();
                    if let Some(inside) = entry.dir {
                        let trail = [trail.as_slice(), std::slice::from_ref(&name)].concat();
                        open.push((entry.path.clone(), steps.clone(), trail, inside));
                    }
                    let name = bare(&name);
                    if words.iter().all(|w| name.contains(w)) || (!asked.is_empty() && asked.contains(&plain(&entry.path))) {
                        let item = Item { step: Some(entry.step), opens: entry.dir.is_some_and(can_be_opened), ..known.item(&entry) };
                        found.push(Found { steps, trail: trail.clone(), item });
                    }
                }
            }
        }
        for f in found.iter_mut().filter(|f| is_windows(report, &f.item)) {
            // Its real size depends on how full the drive is.
            let place = f.steps.split_last().and_then(|(_, before)| self.place(report, before));
            if let Some(same) = place.and_then(|p| p.items.into_iter().find(|i| i.step == f.item.step)) {
                f.item.size = same.size;
            }
        }
        found.sort_by(|a, b| b.item.size.cmp(&a.item.size).then_with(|| a.steps.cmp(&b.steps)));
        let all = found.len();
        found.truncate(MOST_FOUND);
        Search { found, all }
    }

    /// Big folders and files that turned up on these drives after `since`, biggest first. What the report lists
    /// by itself is left out, and so is what's in games, programs and caches: those explain themselves.
    pub fn new_since(&self, report: &Report, since: i64) -> Search {
        let known = Known::new(report);
        let speaks_for_itself = |path: &Path, item: &Item| {
            let finding = report.findings.iter().find(|f| Some(f.id) == item.finding);
            let is_yours = finding.is_none_or(|f| f.verdict == Verdict::Check && matches!(f.kind, Kind::Personal | Kind::Unknown));
            item.game.is_some() || !is_yours || report.apps.iter().any(|a| is_inside(path, &a.path))
        };
        // Then what's in it is listed, not the folder.
        let holds_listed = |path: &Path| {
            let path = plain(path);
            known.places.keys().any(|listed| is_in(listed, &path)) || report.apps.iter().any(|a| is_in(&plain(&a.path), &path))
        };

        let mut found = Vec::new();
        for (drive, root) in report.drives.iter().map(|d| &d.path).enumerate() {
            let Some(tree) = self.trees.iter().find(|t| t.root == *root) else { continue };
            let mut open = vec![(root.clone(), vec![drive], Vec::new(), &tree.dir)];
            while let Some((path, steps, trail, dir)) = open.pop() {
                for entry in known.entries(&path, dir, BIG_AND_NEW) {
                    let item = known.item(&entry);
                    if speaks_for_itself(&entry.path, &item) {
                        continue;
                    }
                    let steps = [steps.as_slice(), &[entry.step]].concat();
                    let created = entry.dir.map_or_else(|| dir.big_files[entry.step - dir.dirs.len()].created, |d| d.created);
                    if created > since && !item.is_all && !holds_listed(&entry.path) {
                        let item = Item { step: Some(entry.step), opens: entry.dir.is_some_and(can_be_opened), ..item };
                        found.push(Found { steps, trail: trail.clone(), item });
                    } else if let Some(inside) = entry.dir {
                        let trail = [trail.as_slice(), &[item.name]].concat();
                        open.push((entry.path, steps, trail, inside));
                    }
                }
            }
        }
        found.sort_by_key(|f| std::cmp::Reverse(f.item.size));
        let all = found.len();
        found.truncate(MOST_FOUND);
        Search { found, all }
    }

    /// Where a folder or file is.
    pub fn path(&self, report: &Report, steps: &[usize]) -> Option<PathBuf> {
        if let Some((path, _)) = self.folder(report, steps) {
            return Some(path);
        }
        let (last, before) = steps.split_last()?;
        let (path, dir) = self.folder(report, before)?;
        Some(path.join(&dir.big_files.get(last.checked_sub(dir.dirs.len())?)?.name))
    }

    /// Sizes up folders again, after something in them was cleared.
    pub fn look_again(&mut self, paths: &[PathBuf]) {
        for path in paths {
            // A game that moved left a link behind. What that leads to is on another drive.
            let is_link = std::fs::symlink_metadata(path).is_ok_and(|meta| scan::is_link(&meta));
            let now = match std::fs::read_dir(path) {
                Ok(_) if is_link => Dir::default(),
                Ok(_) => scan::deep(|| scan::measure(path)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Dir::default(),
                // Nobody knows, so what was seen last stands.
                Err(_) => continue,
            };
            for tree in &mut self.trees {
                if let Ok(below) = path.strip_prefix(&tree.root) {
                    let steps: Vec<String> = below.iter().map(|part| part.to_string_lossy().into_owned()).collect();
                    replace(&mut tree.dir, &steps, &now);
                }
            }
        }
    }

    fn folder(&self, report: &Report, steps: &[usize]) -> Option<(PathBuf, &Dir)> {
        let (drive, below) = steps.split_first()?;
        let root = &report.drives.get(*drive)?.path;
        let tree = self.trees.iter().find(|t| t.root == *root)?;
        below.iter().try_fold((root.clone(), &tree.dir), |(path, dir), step| {
            let next = dir.dirs.get(*step)?;
            Some((path.join(&next.name), next))
        })
    }
}

/// Puts a folder's new sizes in. Everything keeps its place, so steps to other folders stay right.
fn replace(dir: &mut Dir, steps: &[String], now: &Dir) -> Option<(u64, u64)> {
    let (first, rest) = steps.split_first()?;
    let child = dir.dirs.iter_mut().find(|d| scan::same_name(&d.name, first))?;
    let (size, files) = if rest.is_empty() {
        let before = (child.size, child.files);
        *child = Dir { name: std::mem::take(&mut child.name), ..now.clone() };
        (before.0.saturating_sub(child.size), before.1.saturating_sub(child.files))
    } else {
        replace(child, rest, now)?
    };
    dir.size = dir.size.saturating_sub(size);
    dir.files = dir.files.saturating_sub(files);
    Some((size, files))
}

/// Something in a folder.
struct Entry<'a> {
    path: PathBuf,
    size: u64,
    step: usize,
    /// Empty for a file.
    dir: Option<&'a Dir>,
}

impl Entry<'_> {
    fn name(&self) -> String {
        self.path.file_name().unwrap_or_default().to_string_lossy().into_owned()
    }
}

/// What the report says about places. Kept ready to compare, because there are many.
struct Known {
    /// The number of the finding that's there, or of the game if there's none.
    places: HashMap<String, (Option<usize>, Option<usize>)>,
    /// Games that were made smaller, and by how much.
    saved: Vec<(String, u64)>,
}

impl Known {
    fn new(report: &Report) -> Self {
        let findings = report.findings.iter().flat_map(|f| f.paths.iter().map(|p| (plain(p), (Some(f.id), None))));
        let games = report.games.iter().map(|g| (plain(&g.path), (None, Some(g.id))));
        let mut places = HashMap::new();
        for (path, what) in findings.chain(games) {
            places.entry(path).or_insert(what);
        }
        let saved = report.games.iter().filter(|g| g.saved > 0).map(|g| (plain(&g.path), g.saved)).collect();
        Known { places, saved }
    }

    /// What the closest thing around it is, or an item without any of that.
    fn about(&self, path: &Path, what: What) -> Item {
        let path = plain(path);
        let around = and_above(&path).find_map(|around| self.places.get(around).map(|there| (around, there)));
        let Some((around, (finding, game))) = around else {
            return Item::unnamed(what);
        };
        Item { finding: *finding, game: *game, is_all: path == around, ..Item::unnamed(what) }
    }

    /// The size of a folder with smaller games in it. Windows says how big their files are for programs.
    fn on_disk(&self, path: &Path, size: u64) -> u64 {
        if self.saved.is_empty() {
            return size;
        }
        let path = plain(path);
        size.saturating_sub(self.saved.iter().filter(|(game, _)| is_in(game, &path)).map(|(_, saved)| saved).sum())
    }

    /// What's directly in a folder and big enough, biggest first.
    fn entries<'a>(&self, path: &Path, dir: &'a Dir, least: u64) -> Vec<Entry<'a>> {
        let folders = dir.dirs.iter().enumerate().map(|(step, d)| {
            let path = path.join(&d.name);
            Entry { size: self.on_disk(&path, d.size), path, step, dir: Some(d) }
        });
        let files = dir.big_files.iter().enumerate();
        let files = files.map(|(n, f)| Entry { path: path.join(&f.name), size: f.size, step: dir.dirs.len() + n, dir: None });
        let mut all: Vec<_> = folders.chain(files).filter(|e| e.size > 0 && e.size >= least).collect();
        all.sort_by_key(|e| std::cmp::Reverse(e.size));
        all
    }

    fn items(&self, path: &Path, dir: &Dir) -> Vec<Item> {
        let mut entries = self.entries(path, dir, dir.size / LEAST_PART);
        entries.truncate(MOST);
        let mut out: Vec<Item> = entries
            .iter()
            .map(|e| Item {
                step: Some(e.step),
                opens: e.dir.is_some_and(can_be_opened),
                inside: e.dir.map_or(Vec::new(), |d| self.below(&e.path, d)),
                ..self.item(e)
            })
            .collect();
        self.add_rest(&mut out, path, self.on_disk(path, dir.size));
        out
    }

    /// What shows through of a folder.
    fn below(&self, path: &Path, dir: &Dir) -> Vec<Item> {
        let least = dir.size / LEAST_PART_BELOW;
        let mut shown: Vec<(Item, Entry)> = Vec::new();
        let mut open = Some((path.to_path_buf(), dir));
        while let Some((path, dir)) = open.take() {
            shown.extend(self.entries(&path, dir, least).into_iter().map(|e| (self.item(&e), e)));
            if shown.len() >= MOST_BELOW {
                break;
            }
            // The biggest folder that says nothing by itself makes room for what's in it.
            let next = shown
                .iter()
                .enumerate()
                .filter(|(_, (item, e))| item.finding.is_none() && item.game.is_none() && e.dir.is_some_and(can_be_opened))
                .max_by_key(|(_, (item, _))| item.size)
                .map(|(n, _)| n);
            open = next.and_then(|n| {
                let (_, entry) = shown.swap_remove(n);
                entry.dir.map(|d| (entry.path, d))
            });
        }
        let mut out: Vec<Item> = shown.into_iter().map(|(item, _)| item).collect();
        out.sort_by_key(|i| std::cmp::Reverse(i.size));
        out.truncate(MOST_BELOW);
        if !out.is_empty() {
            self.add_rest(&mut out, path, self.on_disk(path, dir.size));
        }
        out
    }

    fn item(&self, entry: &Entry) -> Item {
        Item {
            name: entry.name(),
            size: entry.size,
            files: entry.dir.map_or(1, |d| d.files),
            ..self.about(&entry.path, if entry.dir.is_some() { What::Folder } else { What::File })
        }
    }

    /// What's too small to show is still a part of whatever the whole folder is.
    fn add_rest(&self, items: &mut Vec<Item>, path: &Path, size: u64) {
        let rest = size.saturating_sub(items.iter().map(|i| i.size).sum());
        if rest > 0 {
            items.push(Item { size: rest, is_all: false, ..self.about(path, What::Rest) });
        }
    }
}

fn can_be_opened(dir: &Dir) -> bool {
    !dir.dirs.is_empty() || !dir.big_files.is_empty()
}

/// A name the way people type it: small letters without accents.
fn bare(name: &str) -> String {
    let with = "àáâãäåçèéêëìíîïñòóôõöùúûüýÿάέήίόύώϊϋΐΰς";
    let without = "aaaaaaceeeeiiiinooooouuuuyyαεηιουωιυιυσ";
    let bare = |c| with.chars().zip(without.chars()).find(|(w, _)| *w == c).map_or(c, |(_, plain)| plain);
    name.to_lowercase().chars().map(|c| if c.is_ascii() { c } else { bare(c) }).collect()
}

fn is_windows(report: &Report, item: &Item) -> bool {
    item.is_all && report.findings.iter().any(|f| Some(f.id) == item.finding && f.kind == Kind::Windows)
}

impl Item {
    fn unnamed(what: What) -> Self {
        Item { what, name: String::new(), size: 0, files: 0, step: None, finding: None, game: None, is_all: false, opens: false, inside: Vec::new() }
    }

    fn can_be_shown(&self) -> bool {
        self.step.is_some()
    }
}
