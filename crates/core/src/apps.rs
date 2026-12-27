//! The programs on this PC that aren't games, from Windows' own list of apps, and how much space
//! each one really takes. It only looks: uninstalling them is up to Windows.

use crate::clear::reaches_too_far;
use crate::games::{is_inside, same_path, App, Game, Launcher};
use crate::pc::Pc;
use crate::places::as_on_drive;
use crate::rules::{tidy, Finding, Kind, Verdict};
use crate::within::{is_in, plain};
use crate::{look_up, Tree};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// Uninstalling smaller ones hardly makes room.
const WORTH_LISTING: u64 = 100 * 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Installed {
    /// Its number in the report. It stays the same when other apps go.
    pub id: usize,
    pub name: String,
    pub publisher: String,
    pub path: PathBuf,
    /// Its own folder, without other apps and without what the report lists apart from it.
    pub size: u64,
}

pub fn find_apps(trees: &[Tree], pc: &Pc, games: &[Game], findings: &[Finding]) -> Vec<Installed> {
    // Every folder goes with a form that's quick to compare, because each one is compared with all others.
    let mut placed: Vec<(&App, PathBuf, String)> = Vec::new();
    for app in pc.apps.iter().filter(|a| !a.is_part && !is_needed(a, games)) {
        let Some(folder) = folder_of(app, pc) else { continue };
        let key = plain(&folder);
        match placed.iter_mut().find(|(.., k)| *k == key) {
            // Extras of a program are often listed too, with longer names and the same folder.
            Some((other, ..)) if app.name.len() < other.name.len() => *other = app,
            Some(_) => {}
            None => placed.push((app, folder, key)),
        }
    }

    let game_keys: Vec<String> = games.iter().map(|g| plain(&g.path)).collect();
    let listed = findings.iter().filter(|f| f.verdict != Verdict::Keep && f.kind != Kind::Personal).flat_map(|f| &f.paths);
    let listed: Vec<(&PathBuf, String)> = listed.map(|p| (p, plain(p))).collect();
    let mut out: Vec<Installed> = Vec::new();
    for (app, path, key) in &placed {
        let is_game = game_keys.iter().any(|g| is_in(g, key) || is_in(key, g));
        if is_game || listed.iter().any(|(_, f)| is_in(key, f)) {
            continue;
        }
        let Some(dir) = look_up(trees, path) else { continue };
        // Only the outermost ones, or what's in them would count twice.
        let all = placed.iter().map(|(_, f, k)| (f, k)).chain(listed.iter().map(|(f, k)| (*f, k)));
        let within: Vec<(&PathBuf, &String)> = all.filter(|(_, k)| is_in(k, key) && *k != key).collect();
        let apart = within.iter().filter(|(_, k)| !within.iter().any(|(_, o)| is_in(k, o) && k != o));
        let others: u64 = apart.filter_map(|(f, _)| look_up(trees, f)).map(|d| d.size).sum();
        let size = dir.size.saturating_sub(others);
        if size >= WORTH_LISTING {
            out.push(Installed { id: 0, name: app.name.clone(), publisher: app.publisher.clone(), path: path.clone(), size });
        }
    }
    out.sort_by_key(|a| std::cmp::Reverse(a.size));
    for (id, app) in out.iter_mut().enumerate() {
        app.id = id;
    }
    out
}

/// The entry of Windows' list behind an app in the report.
pub(crate) fn entry_of<'a>(pc: &'a Pc, app: &Installed) -> Option<&'a App> {
    pc.apps.iter().find(|a| !a.is_part && a.name == app.name && folder_of(a, pc).is_some_and(|f| same_path(&f, &app.path)))
}

/// Meltem itself, and launchers whose games are still here: those wouldn't start without them.
fn is_needed(app: &App, games: &[Game]) -> bool {
    // Whole words only: there's more than one program that starts with "Origin".
    let is_called = |name: &str| {
        app.name.get(..name.len()).is_some_and(|start| start.eq_ignore_ascii_case(name))
            && !app.name[name.len()..].starts_with(char::is_alphanumeric)
    };
    is_called("Meltem") || games.iter().any(|g| launcher_names(g.launcher).iter().any(|name| is_called(name)))
}

fn launcher_names(launcher: Launcher) -> &'static [&'static str] {
    match launcher {
        Launcher::Steam => &["Steam"],
        Launcher::Epic => &["Epic Games Launcher", "Epic Online Services"],
        Launcher::Riot => &["Riot Client", "Riot Vanguard"],
        Launcher::Ea => &["EA app", "Origin"],
        Launcher::Gog => &["GOG GALAXY"],
        Launcher::Ubisoft => &["Ubisoft Connect", "Uplay"],
        Launcher::BattleNet => &["Battle.net"],
        Launcher::Rockstar => &["Rockstar Games"],
        Launcher::Amazon => &["Amazon Games"],
        Launcher::Itch => &["itch"],
        Launcher::Xbox | Launcher::Folder => &[],
    }
}

/// Where an app is. Many don't write it down, but do say where their icon or uninstaller is.
fn folder_of(app: &App, pc: &Pc) -> Option<PathBuf> {
    let places = &pc.places;
    let is_its_own = |folder: &Path| {
        let is_shared = places.program_files.iter().any(|p| is_inside(folder, &p.join("Common Files")));
        folder.parent().is_some() && !is_shared && !is_inside(folder, &places.windows) && !reaches_too_far(folder, places)
    };
    if let Some(folder) = app.folder.as_deref().map(tidy).filter(|f| is_its_own(f)) {
        return Some(folder);
    }
    [&app.icon, &app.uninstall].into_iter().find_map(|text| {
        let folder = tidy(&as_on_drive(program_in(text)?.parent()?.to_path_buf()));
        // Installers wait there for the day somebody uninstalls.
        (is_its_own(&folder) && !is_inside(&folder, &places.program_data)).then_some(folder)
    })
}

/// The program in something like `"C:\Tool\unins000.exe" /quiet` or `C:\Tool\tool.exe,0`.
fn program_in(text: &str) -> Option<PathBuf> {
    let text = text.trim();
    let path = match text.strip_prefix('"') {
        Some(quoted) => quoted.split('"').next()?,
        None => &text[..text.to_ascii_lowercase().find(".exe")? + 4],
    };
    let path = PathBuf::from(path);
    (path.is_absolute() && path.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"))).then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_program_in_what_installers_write_down() {
        let root = if cfg!(windows) { "C:\\" } else { "/" };
        let of = |text: &str| program_in(&text.replace('~', root));
        let tool = |name: &str| Some(Path::new(root).join("My Tool").join(name));
        assert_eq!(of("\"~My Tool/unins000.exe\" /quiet"), tool("unins000.exe"));
        assert_eq!(of("~My Tool/tool.EXE,0"), tool("tool.EXE"));
        assert_eq!(of("~My Tool/Uninstall.exe /S --all"), tool("Uninstall.exe"));
        for none in ["", "\"", "MsiExec.exe /X{1234}", "~My Tool/tool.ico", "ΑΒΓ", "~My Tool"] {
            assert_eq!(of(none), None, "{none}");
        }
    }
}
