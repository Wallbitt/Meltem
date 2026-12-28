//! The games on this PC, by their launchers' records and in folders called "Games".

use crate::clear::reaches_too_far;
use crate::launchers::records;
use crate::pc::Pc;
use crate::places::as_on_drive;
use crate::moving::COPY;
use crate::scan::{is_link, same_name, Dir};
use crate::shrink::saved_in;
use crate::{look_up, Tree};
use serde::Serialize;
use std::path::{Path, PathBuf};

const MIN_LOOSE_GAME: u64 = 200 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Launcher {
    Steam,
    Epic,
    Riot,
    Ea,
    Gog,
    Ubisoft,
    BattleNet,
    Rockstar,
    Xbox,
    Amazon,
    Itch,
    /// Found in a folder called "Games", with no launcher record.
    Folder,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Game {
    /// Its number in the report. It stays the same when other games go.
    pub id: usize,
    pub name: String,
    pub launcher: Launcher,
    pub path: PathBuf,
    /// What it takes up on the drive.
    pub size: u64,
    /// How much more it would take up if Windows didn't keep it smaller.
    pub saved: u64,
    /// Unix seconds. Only Steam keeps this.
    pub last_played: Option<i64>,
    /// When it was last updated or installed. Only Steam keeps this as well.
    pub updated: Option<i64>,
    pub added: i64,
    /// Steam's own number for the game.
    pub steam_id: Option<u32>,
}

/// A program in Windows' list of apps.
#[derive(Debug, Clone, Default)]
pub struct App {
    /// What Windows files it under. Some launchers have their own way to name these.
    pub key: String,
    pub name: String,
    pub publisher: String,
    pub folder: Option<PathBuf>,
    /// Where Windows takes its icon from, as its installer wrote it down.
    pub icon: String,
    /// The command that uninstalls it.
    pub uninstall: String,
    /// Whether Windows hides it, files it under another program or doesn't let anyone uninstall it.
    pub is_part: bool,
}

impl App {
    pub fn new(name: String, publisher: String, folder: Option<PathBuf>) -> Self {
        App { name, publisher, folder: folder.map(as_on_drive), ..App::default() }
    }
}

pub fn find_games(trees: &[Tree], pc: &Pc) -> Vec<Game> {
    let mut out: Vec<Game> = Vec::new();
    for mut game in records(pc) {
        // Only believe it if the folder is there.
        let Some(dir) = look_up(trees, &game.path) else { continue };
        // Some records name the folder with all the games, or even the drive.
        if game.path.parent().is_none() || reaches_too_far(&game.path, &pc.places) {
            continue;
        }
        if out.iter().any(|g| same_path(&g.path, &game.path)) {
            continue;
        }
        game.path = crate::rules::tidy(&game.path);
        game.saved = saved_in(&game.path, dir);
        game.size = dir.size.saturating_sub(game.saved);
        game.added = dir.created;
        out.push(game);
    }
    for tree in trees {
        loose_games(&tree.root, &tree.dir, 0, &mut out);
    }
    out.sort_by_key(|g| std::cmp::Reverse(g.size));
    out
}

pub fn same_path(a: &Path, b: &Path) -> bool {
    a.components().count() == b.components().count() && is_inside(a, b)
}

/// Whether `path` is `folder` or somewhere below it, ignoring letter case.
pub fn is_inside(path: &Path, folder: &Path) -> bool {
    let mut path = path.components();
    folder.components().all(|f| {
        path.next()
            .is_some_and(|p| same_name(&p.as_os_str().to_string_lossy(), &f.as_os_str().to_string_lossy()))
    })
}

fn loose_games(path: &Path, dir: &Dir, depth: u8, out: &mut Vec<Game>) {
    for child in &dir.dirs {
        let here = path.join(&child.name);
        if same_name(&child.name, "Games") {
            for game in child.dirs.iter().filter(|g| g.size >= MIN_LOOSE_GAME && !g.name.contains(COPY)) {
                let path = here.join(&game.name);
                if !out.iter().any(|g| is_inside(&g.path, &path)) {
                    out.push(Game {
                        id: 0,
                        name: game.name.clone(),
                        launcher: Launcher::Folder,
                        path,
                        size: game.size,
                        added: game.created,
                        ..record(String::new(), Launcher::Folder, PathBuf::new())
                    });
                }
            }
        } else if depth == 0 && !same_name(&child.name, "Windows") {
            loose_games(&here, child, depth + 1, out);
        }
    }
}

/// The folders where `loose_games` looks, as they are right now.
pub(crate) fn folders_for_games(drives: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for drive in drives {
        out.push(drive.join("Games"));
        let Ok(entries) = std::fs::read_dir(drive) else { continue };
        for entry in entries.flatten().filter(|e| e.metadata().is_ok_and(|meta| meta.is_dir() && !is_link(&meta))) {
            let name = entry.file_name();
            if !["Games", "Windows"].iter().any(|n| same_name(&name.to_string_lossy(), n)) {
                out.push(entry.path().join("Games"));
            }
        }
    }
    out.retain(|folder| std::fs::symlink_metadata(folder).is_ok_and(|meta| meta.is_dir() && !is_link(&meta)));
    out
}

pub fn record(name: String, launcher: Launcher, path: PathBuf) -> Game {
    Game { id: 0, name, launcher, path, size: 0, saved: 0, last_played: None, updated: None, added: 0, steam_id: None }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_whole_folder_names() {
        assert!(is_inside(Path::new("/games/One/data"), Path::new("/Games/one")));
        assert!(!is_inside(Path::new("/games/One2"), Path::new("/games/One")));
        assert!(!is_inside(Path::new("/games"), Path::new("/games/One")));
    }
}
