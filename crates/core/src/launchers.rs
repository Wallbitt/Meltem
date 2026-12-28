//! Reads the records that game launchers keep of what they installed.

use crate::games::{record, same_path, App, Game, Launcher};
use crate::pc::Pc;
use crate::places::{as_on_drive, Places};
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

/// The games launchers say are installed. A record can outlive its game.
pub fn records(pc: &Pc) -> Vec<Game> {
    let mut games = written(pc);
    for game in &mut games {
        // Somebody may have moved the game to another drive and left a link behind.
        game.path = as_on_drive(std::mem::take(&mut game.path));
    }
    games
}

/// The same with the folders just as the launchers wrote them down.
pub(crate) fn written(pc: &Pc) -> Vec<Game> {
    let Places { program_data, local, roaming, program_files, .. } = &pc.places;
    let mut games: Vec<Game> = pc.steam.iter().flat_map(|root| steam(root)).collect();
    games.extend(epic(program_data));
    games.extend(new_epic(&local.join("com.epicgames.eglv2"), &pc.apps));
    games.extend(riot(program_data));
    games.extend(pc.gog.iter().map(|(name, path)| record(name.clone(), Launcher::Gog, path.clone())));
    games.extend(pc.apps.iter().filter_map(|a| Some(record(a.name.clone(), launcher_of(a)?, a.folder.clone()?))));
    games.extend(battle_net(program_data));
    let own = program_files.iter().map(|p| p.join("ModifiableWindowsApps"));
    games.extend(pc.drives.iter().flat_map(|d| xbox_folders(&d.path)).chain(own).flat_map(|folder| xbox(&folder)));
    games.extend(itch(&roaming.join("itch/apps")));
    games
}

/// The launcher behind a game in Windows' own list of apps.
fn launcher_of(app: &App) -> Option<Launcher> {
    let is_filed = |start: &str| app.key.get(..start.len()).is_some_and(|key| key.eq_ignore_ascii_case(start));
    if is_filed("Uplay Install ") {
        Some(Launcher::Ubisoft)
    } else if is_filed("AmazonGames/") {
        Some(Launcher::Amazon)
    } else if app.publisher.contains("Electronic Arts") && !app.name.eq_ignore_ascii_case("EA app") {
        Some(Launcher::Ea)
    } else if app.publisher.contains("Rockstar Games") && app.uninstall.contains("-uninstall=") {
        // Games from a disc or another shop don't go through the launcher.
        Some(Launcher::Rockstar)
    } else {
        None
    }
}

fn folders_in(path: &Path) -> impl Iterator<Item = PathBuf> {
    fs::read_dir(path).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir())
}

fn name_of(folder: &Path) -> Option<String> {
    Some(folder.file_name()?.to_string_lossy().into_owned())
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
    let time = |key| first(key).and_then(|t| t.parse().ok()).filter(|t| *t > 0);
    let name = first("name")?;
    if name.starts_with("Steamworks Common") || name.starts_with("Steam Linux Runtime") {
        return None;
    }
    let path = steamapps.join("common").join(first("installdir")?);
    Some(Game {
        last_played: time("LastPlayed"),
        updated: time("LastUpdated"),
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
    let json: Value = serde_json::from_str(manifest).ok()?;
    let text = |key: &str| json.get(key)?.as_str().map(str::to_owned);
    Some(record(text("DisplayName")?, Launcher::Epic, text("InstallLocation")?.into()))
}

/// Version 2 of Epic's launcher writes a line for every change instead. The last one about
/// a game counts, and there are no names in it.
fn new_epic(data: &Path, apps: &[App]) -> Vec<Game> {
    let log = fs::read(data.join("installations.jsonl")).unwrap_or_default();
    let mut order = Vec::new();
    let mut last: HashMap<String, Value> = HashMap::new();
    // The launcher may be writing the last line right now.
    for line in log.split(|b| *b == b'\n').filter_map(|l| serde_json::from_slice::<Value>(l).ok()) {
        let Some(id) = line["installationId"].as_str().map(str::to_owned) else { continue };
        if last.insert(id.clone(), line).is_none() {
            order.push(id);
        }
    }
    let shop: Option<Value> = fs::read(data.join("cache/prod/catalog-cache.json")).ok().and_then(|c| serde_json::from_slice(&c).ok());
    let game = |id: String| {
        let line = &last[&id];
        // Extras for a game are in the game's own folder.
        if line["deleted"] == true || line["parentInstallationId"].is_string() {
            return None;
        }
        let folder = PathBuf::from(line["dir"].as_str()?);
        let listed = || apps.iter().find(|a| a.folder.as_ref().is_some_and(|f| same_path(f, &folder))).map(|a| a.name.clone());
        let sold = || Some(shop.as_ref()?["items"][line["itemId"].as_str()?]["item"]["title"].as_str()?.to_owned());
        let name = listed().or_else(sold).or_else(|| name_of(&folder))?;
        Some(record(name, Launcher::Epic, folder))
    };
    order.into_iter().filter_map(game).collect()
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

/// Battle.net keeps a list of everything it installed, in Google's "Protocol Buffers" format.
fn battle_net(program_data: &Path) -> Vec<Game> {
    let list = fs::read(program_data.join("Battle.net/Agent/product.db")).unwrap_or_default();
    fn text(message: &[u8], number: u64) -> Option<String> {
        fields(message, number).first().map(|t| String::from_utf8_lossy(t).into_owned())
    }
    let game = |product: &[u8]| {
        // The launcher itself is on the list too.
        if ["agent", "bna"].contains(&text(product, 2)?.as_str()) {
            return None;
        }
        let folder = PathBuf::from(text(fields(product, 3).first()?, 1)?);
        Some(record(name_of(&folder)?, Launcher::BattleNet, folder))
    };
    fields(&list, 1).into_iter().filter_map(game).collect()
}

/// Everything filed under this number in a message, as far as it can be read.
fn fields(mut message: &[u8], wanted: u64) -> Vec<&[u8]> {
    let mut found = Vec::new();
    while let Some(tag) = number(&mut message) {
        let length = match tag & 7 {
            0 => number(&mut message).map(|_| 0),
            1 => Some(8),
            2 => number(&mut message).and_then(|n| usize::try_from(n).ok()),
            5 => Some(4),
            _ => None,
        };
        let Some((value, rest)) = length.and_then(|n| message.split_at_checked(n)) else { break };
        if tag >> 3 == wanted && tag & 7 == 2 {
            found.push(value);
        }
        message = rest;
    }
    found
}

/// Takes a number off the start: seven bits in every byte, lowest first, until one is below 128.
fn number(message: &mut &[u8]) -> Option<u64> {
    let mut value = 0;
    for shift in (0..64).step_by(7) {
        let (byte, rest) = message.split_first()?;
        *message = rest;
        value |= u64::from(byte & 127) << shift;
        if *byte < 128 {
            return Some(value);
        }
    }
    None
}

/// The folders on a drive the Xbox app installs games in, by its own note there: four letters,
/// how many there are, and their names in UTF-16.
fn xbox_folders(drive: &Path) -> Vec<PathBuf> {
    let note = fs::read(drive.join(".GamingRoot")).unwrap_or_default();
    let Some(names) = note.strip_prefix(b"RGBX").and_then(|rest| rest.get(4..)) else { return Vec::new() };
    let letters: Vec<u16> = names.as_chunks().0.iter().map(|two| u16::from_le_bytes(*two)).collect();
    let names = String::from_utf16_lossy(&letters);
    let is_plain = |name: &&str| !name.is_empty() && Path::new(name).components().all(|c| matches!(c, Component::Normal(_)));
    names.split('\0').filter(is_plain).map(|name| drive.join(name)).collect()
}

/// Saves can be next to the games, but only games say what they are.
fn xbox(folder: &Path) -> Vec<Game> {
    folders_in(folder)
        .filter(|f| f.join("Content/appxmanifest.xml").is_file() || f.join("appxmanifest.xml").is_file())
        .filter_map(|f| Some(record(name_of(&f)?, Launcher::Xbox, f)))
        .collect()
}

/// The itch app leaves a receipt in every game's folder. The folders are called "like-this".
fn itch(folder: &Path) -> Vec<Game> {
    folders_in(folder)
        .filter(|f| f.join(".itch").is_dir())
        .filter_map(|f| Some(record(name_of(&f)?.replace('-', " "), Launcher::Itch, f)))
        .collect()
}

pub use registry::{gog_games, installed_apps, steam_folder};

#[cfg(windows)]
mod registry {
    use crate::games::App;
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
            .filter_map(|(_, k)| Some((text(k, "gameName")?, as_on_drive(text(k, "path")?.into()))))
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
        .flat_map(|(hive, path)| apps_in(hive, path))
        .collect()
    }

    pub(super) fn apps_in(hive: winreg::HKEY, path: &str) -> Vec<App> {
        let apps = subkeys(hive, path).into_iter().filter_map(|(key, k)| {
            let folder = text(&k, "InstallLocation").map(|p| p.trim_matches('"').into());
            let uninstall = text(&k, "UninstallString").unwrap_or_default();
            let icon = text(&k, "DisplayIcon").unwrap_or_default();
            let is_set = |name| k.get_value::<u32, _>(name).is_ok_and(|v| v != 0);
            let is_part = is_set("SystemComponent") || is_set("NoRemove") || text(&k, "ParentKeyName").is_some();
            Some(App { key, icon, uninstall, is_part, ..App::new(text(&k, "DisplayName")?, text(&k, "Publisher").unwrap_or_default(), folder) })
        });
        apps.collect()
    }

    fn subkeys(hive: winreg::HKEY, path: &str) -> Vec<(String, RegKey)> {
        let Ok(key) = RegKey::predef(hive).open_subkey(path) else { return Vec::new() };
        key.enum_keys().flatten().filter_map(|name| Some((name.clone(), key.open_subkey(name).ok()?))).collect()
    }

    fn text(key: &RegKey, name: &str) -> Option<String> {
        key.get_value::<String, _>(name).ok().filter(|v| !v.trim().is_empty())
    }
}

#[cfg(not(windows))]
mod registry {
    use crate::games::App;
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
        let text = "\"AppState\"\n{\n\t\"appid\"\t\t\"1142710\"\n\t\"name\"\t\t\"Total War: WARHAMMER III\"\n\t\"installdir\"\t\t\"Total War WARHAMMER III\"\n\t\"LastPlayed\"\t\t\"1781568000\"\n\t\"LastUpdated\"\t\t\"1781000000\"\n}";
        let game = steam_game(text, Path::new("steamapps")).unwrap();
        assert_eq!(game.name, "Total War: WARHAMMER III");
        assert_eq!((game.last_played, game.updated, game.steam_id), (Some(1781568000), Some(1781000000), Some(1142710)));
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

    fn put(root: &Path, path: &str, text: impl AsRef<[u8]>) -> PathBuf {
        let full = root.join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(&full, text).unwrap();
        full
    }

    fn told(games: &[Game]) -> Vec<(&str, Launcher, &str)> {
        games.iter().map(|g| (g.name.as_str(), g.launcher, g.path.to_str().unwrap())).collect()
    }

    fn app(key: &str, name: &str, publisher: &str, uninstall: &str) -> App {
        App { key: key.into(), uninstall: uninstall.into(), ..App::new(name.into(), publisher.into(), Some("/g".into())) }
    }

    #[test]
    fn knows_whose_game_it_is_by_how_windows_lists_it() {
        let of = |key, name, publisher, uninstall| launcher_of(&app(key, name, publisher, uninstall));
        assert_eq!(of("Uplay Install 635", "Siege", "Ubisoft", ""), Some(Launcher::Ubisoft));
        assert_eq!(of("AmazonGames/Fallout", "Fallout", "", ""), Some(Launcher::Amazon));
        assert_eq!(of("{1}", "Mass Effect", "Electronic Arts", ""), Some(Launcher::Ea));
        assert_eq!(of("{2}", "Red Dead", "Rockstar Games", "\"C:\\R\\Launcher.exe\" -uninstall=rdr2"), Some(Launcher::Rockstar));
        for (key, name, publisher, uninstall) in [
            ("EA", "EA app", "Electronic Arts", ""),
            ("Uplay", "Ubisoft Connect", "Ubisoft", "Uninstall.exe"),
            ("Rockstar Games Launcher", "Rockstar Games Launcher", "Rockstar Games", "uninstall.exe"),
            ("{3}", "Old game from a disc", "Rockstar Games", "setup.exe"),
            ("ü", "Something", "", ""),
        ] {
            assert_eq!(of(key, name, publisher, uninstall), None, "{name}");
        }
    }

    #[test]
    fn reads_what_the_new_epic_launcher_wrote_last() {
        let temp = tempfile::tempdir().unwrap();
        let lines = [
            r#"{"version":1,"writtenAt":"2026-12-10T16:55:52Z","entries":5}"#,
            r#"{"installationId":"A","complete":false,"dir":"/old/One","itemId":"i1"}"#,
            r#"{"installationId":"B","complete":true,"dir":"/g/Two","itemId":"i2"}"#,
            r#"{"installationId":"C","complete":true,"dir":"/g/Three","itemId":"i3"}"#,
            r#"{"installationId":"D","complete":true,"dir":"/g/Four","itemId":"i4"}"#,
            r#"{"installationId":"E","complete":true,"dir":"/g/Two/extra","itemId":"i5","parentInstallationId":"B"}"#,
            r#"{"installationId":"C","deleted":true}"#,
            r#"{"installationId":"A","complete":true,"dir":"/g/One","itemId":"i1"}"#,
            r#"{"installationId":"F","comp"#,
        ];
        put(temp.path(), "installations.jsonl", lines.join("\n"));
        put(temp.path(), "cache/prod/catalog-cache.json", r#"{"items":{"i1":{"item":{"title":"The First: One"}}}}"#);
        let apps = [App::new("Two, by its name in Windows".into(), String::new(), Some("/g/Two".into()))];
        assert_eq!(told(&new_epic(temp.path(), &apps)), [
            ("The First: One", Launcher::Epic, "/g/One"),
            ("Two, by its name in Windows", Launcher::Epic, "/g/Two"),
            ("Four", Launcher::Epic, "/g/Four"),
        ]);
    }

    /// A field with something in it, the way Battle.net writes it.
    fn field(number: u8, value: &[u8]) -> Vec<u8> {
        [&[number << 3 | 2, value.len() as u8 & 127 | 128, (value.len() >> 7) as u8], value].concat()
    }

    fn product(code: &str, folder: &str) -> Vec<u8> {
        let settings = [field(1, folder.as_bytes()), field(2, b"eu"), vec![3 << 3, 2]].concat();
        field(1, &[field(1, code.as_bytes()), field(2, code.as_bytes()), field(3, &settings), vec![6 << 3 | 1, 0, 0, 0, 0, 0, 0, 0, 0]].concat())
    }

    #[test]
    fn reads_the_list_battle_net_keeps() {
        let temp = tempfile::tempdir().unwrap();
        let long = format!("/{}/Diablo IV", "g".repeat(150));
        let list = [product("agent", "/ProgramData/Battle.net/Agent"), product("wow", "/g/World of Warcraft"), field(4, b"else"), product("fenris", &long)].concat();
        let read = |list: &[u8]| {
            put(temp.path(), "Battle.net/Agent/product.db", list);
            battle_net(temp.path())
        };
        assert_eq!(told(&read(&list)), [("World of Warcraft", Launcher::BattleNet, "/g/World of Warcraft"), ("Diablo IV", Launcher::BattleNet, &long)]);
        // Cut off or damaged, it has to stop reading, not crash.
        for end in 0..list.len() {
            assert!(read(&list[..end]).len() <= 2);
            read(&list[end..]);
        }
        read(&[255; 40]);
    }

    #[test]
    fn finds_xbox_games_but_not_their_saves() {
        let temp = tempfile::tempdir().unwrap();
        let note = |names: &str| [b"RGBX\x01\0\0\0".to_vec(), names.encode_utf16().flat_map(u16::to_le_bytes).collect()].concat();
        put(temp.path(), ".GamingRoot", note("My Xbox games\0"));
        put(temp.path(), "My Xbox games/Forza Horizon 5/Content/appxmanifest.xml", "");
        put(temp.path(), "My Xbox games/GameSave/save.bin", "");
        let folders = xbox_folders(temp.path());
        assert_eq!(folders, [temp.path().join("My Xbox games")]);
        assert_eq!(xbox(&folders[0]).iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), ["Forza Horizon 5"]);

        for (bad, why) in [(note("..\0"), "leads out"), (note("/etc\0"), "leads elsewhere"), (note("\0"), "empty"), (b"RGBX".to_vec(), "cut off"), (b"other".to_vec(), "not a note")] {
            put(temp.path(), ".GamingRoot", bad);
            assert!(xbox_folders(temp.path()).is_empty(), "{why}");
        }
    }

    #[test]
    fn finds_itch_games_by_their_receipt() {
        let temp = tempfile::tempdir().unwrap();
        put(temp.path(), "a-short-hike/.itch/receipt.json.gz", "");
        put(temp.path(), "downloads/half.zip", "");
        assert_eq!(itch(temp.path()).iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), ["a short hike"]);
    }

    /// Reads a list in a corner of its own, and removes it again.
    #[cfg(windows)]
    #[test]
    fn reads_the_list_of_apps_windows_keeps() {
        use winreg::{enums::HKEY_CURRENT_USER, RegKey};
        let corner = format!("Software\\Meltem test {}", std::process::id());
        let user = RegKey::predef(HKEY_CURRENT_USER);
        let folder = tempfile::tempdir().unwrap();
        let real = as_on_drive(folder.path().into());
        for (key, values) in [
            ("Uplay Install 635", vec![("DisplayName", "Siege"), ("Publisher", "Ubisoft"), ("InstallLocation", real.to_str().unwrap())]),
            ("AmazonGames/Fallout", vec![("DisplayName", "Fallout"), ("UninstallString", "remove.exe -m Game")]),
            ("No name", vec![("Publisher", "Somebody")]),
        ] {
            let (made, _) = user.create_subkey(format!("{corner}\\{key}")).unwrap();
            values.iter().for_each(|(name, value)| made.set_value(name, value).unwrap());
        }
        let mut apps = registry::apps_in(HKEY_CURRENT_USER, &corner);
        user.delete_subkey_all(&corner).unwrap();
        apps.sort_by(|a, b| a.name.cmp(&b.name));
        assert_eq!(apps.iter().map(|a| (a.name.as_str(), launcher_of(a))).collect::<Vec<_>>(), [("Fallout", Some(Launcher::Amazon)), ("Siege", Some(Launcher::Ubisoft))]);
        assert_eq!((apps[0].uninstall.as_str(), &apps[0].folder), ("remove.exe -m Game", &None));
        assert_eq!(apps[1].folder.as_ref(), Some(&real));
    }
}
