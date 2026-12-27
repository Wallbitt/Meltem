//! Finds installed games and apps from the records their launchers keep.

use crate::pc::Pc;
use crate::places::as_on_drive;
use crate::scan::{same_name, Dir};
use crate::shrink::saved_in;
use crate::{look_up, Tree};
use serde::Serialize;
use std::fs;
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
    pub added: i64,
    /// Steam's own number for the game.
    pub steam_id: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct App {
    pub name: String,
    pub publisher: String,
    pub folder: Option<PathBuf>,
}

impl App {
    pub fn new(name: String, publisher: String, folder: Option<PathBuf>) -> Self {
        App { name, publisher, folder: folder.map(as_on_drive) }
    }
}

/// The games launchers say are installed. A record can outlive its game.
pub fn records(pc: &Pc) -> Vec<Game> {
    let mut games: Vec<Game> = pc.steam.iter().flat_map(|root| steam(root)).collect();
    games.extend(epic(&pc.places.program_data));
    games.extend(riot(&pc.places.program_data));
    games.extend(pc.gog.iter().map(|(name, path)| record(name.clone(), Launcher::Gog, path.clone())));
    games.extend(ea(&pc.apps));
    games
}

pub fn find_games(trees: &[Tree], pc: &Pc) -> Vec<Game> {
    let mut out: Vec<Game> = Vec::new();
    for mut game in records(pc) {
        // Only believe it if the folder is there.
        let Some(dir) = look_up(trees, &game.path) else { continue };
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
            for game in child.dirs.iter().filter(|g| g.size >= MIN_LOOSE_GAME) {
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

fn record(name: String, launcher: Launcher, path: PathBuf) -> Game {
    Game { id: 0, name, launcher, path, size: 0, saved: 0, last_played: None, added: 0, steam_id: None }
}

/// Every folder Steam installs games in, by its own list.
pub fn steam_libraries(root: &Path) -> Vec<PathBuf> {
    let list = fs::read_to_string(root.join("steamapps/libraryfolders.vdf")).unwrap_or_default();
    let mut libraries: Vec<PathBuf> = vdf_values(&list, "path").into_iter().map(PathBuf::from).collect();
    if libraries.is_empty() {
        libraries.push(root.to_path_buf());
    }
    libraries
}

fn steam(root: &Path) -> Vec<Game> {
    let mut out = Vec::new();
    for library in steam_libraries(root) {
        let apps = library.join("steamapps");
        for entry in fs::read_dir(&apps).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with("appmanifest_") && name.ends_with(".acf") {
                if let Ok(text) = fs::read_to_string(entry.path()) {
                    out.extend(steam_game(&text, &apps));
                }
            }
        }
    }
    out
}

fn steam_game(manifest: &str, steamapps: &Path) -> Option<Game> {
    let first = |key| vdf_values(manifest, key).into_iter().next();
    let name = first("name")?;
    if name.starts_with("Steamworks Common") || name.starts_with("Steam Linux Runtime") {
        return None;
    }
    let path = steamapps.join("common").join(first("installdir")?);
    Some(Game {
        id: 0,
        last_played: first("LastPlayed").and_then(|t| t.parse().ok()).filter(|t| *t > 0),
        steam_id: first("appid").and_then(|id| id.parse().ok()),
        ..record(name, Launcher::Steam, path)
    })
}

/// Every value stored under `key` in Valve's `"key"  "value"` text format.
fn vdf_values(text: &str, key: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| {
            let rest = line.trim().strip_prefix('"')?;
            let (found, rest) = rest.split_once('"')?;
            if !found.eq_ignore_ascii_case(key) {
                return None;
            }
            let value = rest.trim().strip_prefix('"')?.strip_suffix('"')?;
            Some(value.replace("\\\\", "\\").replace("\\\"", "\""))
        })
        .collect()
}

fn epic(program_data: &Path) -> Vec<Game> {
    let folder = program_data.join("Epic/EpicGamesLauncher/Data/Manifests");
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "item"))
        .filter_map(|e| epic_game(&fs::read_to_string(e.path()).ok()?))
        .collect()
}

fn epic_game(manifest: &str) -> Option<Game> {
    let json: serde_json::Value = serde_json::from_str(manifest).ok()?;
    let text = |key: &str| json.get(key)?.as_str().map(str::to_owned);
    Some(record(text("DisplayName")?, Launcher::Epic, text("InstallLocation")?.into()))
}

fn riot(program_data: &Path) -> Vec<Game> {
    let folder = program_data.join("Riot Games/Metadata");
    let mut out = Vec::new();
    for product in fs::read_dir(folder).into_iter().flatten().flatten() {
        for file in fs::read_dir(product.path()).into_iter().flatten().flatten() {
            if file.file_name().to_string_lossy().ends_with(".product_settings.yaml") {
                out.extend(fs::read_to_string(file.path()).ok().and_then(|t| riot_game(&t)));
            }
        }
    }
    out
}

fn riot_game(settings: &str) -> Option<Game> {
    let path = settings
        .lines()
        .find_map(|l| l.trim().strip_prefix("product_install_full_path:"))
        .map(|p| PathBuf::from(p.trim().trim_matches('"')))?;
    // Some games live in ".../VALORANT/live", where the parent has the real name.
    let name = path
        .iter()
        .rev()
        .map(|p| p.to_string_lossy())
        .find(|p| !["live", "pbe"].iter().any(|n| p.eq_ignore_ascii_case(n)))?
        .into_owned();
    Some(record(name, Launcher::Riot, path))
}

fn ea(apps: &[App]) -> Vec<Game> {
    apps.iter()
        .filter(|a| a.publisher.contains("Electronic Arts") && !a.name.eq_ignore_ascii_case("EA app"))
        .filter_map(|a| Some(record(a.name.clone(), Launcher::Ea, a.folder.clone()?)))
        .collect()
}

pub use registry::{gog_games, installed_apps, steam_folder};

#[cfg(windows)]
mod registry {
    use super::App;
    use crate::places::as_on_drive;
    use std::path::PathBuf;
    use winreg::{enums::*, RegKey};

    pub fn steam_folder() -> Option<PathBuf> {
        let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey("Software\\Valve\\Steam").ok()?;
        key.get_value::<String, _>("SteamPath").ok().map(|path| as_on_drive(path.into()))
    }

    pub fn gog_games() -> Vec<(String, PathBuf)> {
        subkeys(HKEY_LOCAL_MACHINE, "SOFTWARE\\WOW6432Node\\GOG.com\\Games")
            .iter()
            .filter_map(|k| Some((text(k, "gameName")?, as_on_drive(text(k, "path")?.into()))))
            .collect()
    }

    pub fn installed_apps() -> Vec<App> {
        const UNINSTALL: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall";
        const UNINSTALL_32: &str = "Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall";
        [
            (HKEY_LOCAL_MACHINE, UNINSTALL),
            (HKEY_LOCAL_MACHINE, UNINSTALL_32),
            (HKEY_CURRENT_USER, UNINSTALL),
        ]
        .into_iter()
        .flat_map(|(hive, path)| subkeys(hive, path))
        .filter_map(|k| {
            let folder = text(&k, "InstallLocation").map(|p| p.trim_matches('"').into());
            Some(App::new(text(&k, "DisplayName")?, text(&k, "Publisher").unwrap_or_default(), folder))
        })
        .collect()
    }

    fn subkeys(hive: winreg::HKEY, path: &str) -> Vec<RegKey> {
        let Ok(key) = RegKey::predef(hive).open_subkey(path) else { return Vec::new() };
        key.enum_keys().flatten().filter_map(|name| key.open_subkey(name).ok()).collect()
    }

    fn text(key: &RegKey, name: &str) -> Option<String> {
        key.get_value::<String, _>(name).ok().filter(|v| !v.trim().is_empty())
    }
}

#[cfg(not(windows))]
mod registry {
    use super::App;
    use std::path::PathBuf;

    pub fn steam_folder() -> Option<PathBuf> {
        None
    }
    pub fn gog_games() -> Vec<(String, PathBuf)> {
        Vec::new()
    }
    pub fn installed_apps() -> Vec<App> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_steam_manifest() {
        let text = "\"AppState\"\n{\n\t\"appid\"\t\t\"1142710\"\n\t\"name\"\t\t\"Total War: WARHAMMER III\"\n\t\"installdir\"\t\t\"Total War WARHAMMER III\"\n\t\"LastPlayed\"\t\t\"1781568000\"\n}";
        let game = steam_game(text, Path::new("steamapps")).unwrap();
        assert_eq!(game.name, "Total War: WARHAMMER III");
        assert_eq!((game.last_played, game.steam_id), (Some(1781568000), Some(1142710)));
        assert!(game.path.ends_with("common/Total War WARHAMMER III"));
    }

    #[test]
    fn a_never_played_game_has_no_date() {
        let text = "\"name\" \"Some Game\"\n\"installdir\" \"some\"\n\"LastPlayed\" \"0\"";
        assert_eq!(steam_game(text, Path::new("x")).unwrap().last_played, None);
    }

    #[test]
    fn reads_steam_library_paths() {
        let text = "\"0\"\n{\n\t\"path\"\t\t\"D:\\\\SteamLibrary\"\n}\n\"1\"\n{\n\t\"path\"\t\t\"E:\\\\SteamLibrary\"\n}";
        assert_eq!(vdf_values(text, "path"), ["D:\\SteamLibrary", "E:\\SteamLibrary"]);
    }

    #[test]
    fn names_riot_games_after_the_real_folder() {
        let game = |p: &str| riot_game(&format!("a: b\nproduct_install_full_path: \"{p}\"\n")).unwrap().name;
        assert_eq!(game("D:/Riot Games/VALORANT/live"), "VALORANT");
        assert_eq!(game("D:/Riot Games/League of Legends"), "League of Legends");
    }

    #[test]
    fn compares_whole_folder_names() {
        assert!(is_inside(Path::new("/games/One/data"), Path::new("/Games/one")));
        assert!(!is_inside(Path::new("/games/One2"), Path::new("/games/One")));
        assert!(!is_inside(Path::new("/games"), Path::new("/games/One")));
    }
}
