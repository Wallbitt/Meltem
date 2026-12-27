//! PCs that aren't set up like most: other drives, names, launchers and browsers. All of them are
//! made up, in a temporary folder.
//!
//! These also run with that folder on an exFAT drive, so they don't need links or rights.
#![cfg(feature = "pretend")]

use cleanup_core::clear::{clear, Cleared};
use cleanup_core::games::{App, Launcher};
use cleanup_core::known::How;
use cleanup_core::pc::Pc;
use cleanup_core::places::{as_on_drive, Places};
use cleanup_core::rules::{Caution, Finding, Kind, Verdict};
use cleanup_core::scan::Progress;
use cleanup_core::{check, now, quick_check, Report};
use std::fs::{self, File};
use std::path::{Path, PathBuf};

const MB: u64 = 1024 * 1024;
const LOCAL: &str = "C/Users/Sam/AppData/Local";
const WEB: [&str; 5] = ["index", "data_0", "data_1", "data_2", "data_3"];

struct MadeUp {
    folder: tempfile::TempDir,
}

impl MadeUp {
    fn new() -> Self {
        let pc = MadeUp { folder: tempfile::tempdir().unwrap() };
        for folder in ["C/Windows", "C/Users/Sam/Documents", LOCAL] {
            fs::create_dir_all(pc.at(folder)).unwrap();
        }
        pc
    }

    fn at(&self, path: &str) -> PathBuf {
        self.folder.path().join(path).components().collect()
    }

    /// A file that takes no time to write. On Windows it still needs room, so not too big.
    fn put(&self, path: &str, size: u64) -> PathBuf {
        let full = self.at(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        File::create(&full).unwrap().set_len(size).unwrap();
        full
    }

    fn write(&self, path: &str, text: impl AsRef<[u8]>) {
        fs::write(self.put(path, 0), text).unwrap();
    }

    /// What a browser, or an app built like one, keeps for one person.
    fn web_cache(&self, folder: &str) -> Vec<PathBuf> {
        let mut files: Vec<PathBuf> = WEB.iter().map(|f| self.put(&format!("{folder}/Cache/Cache_Data/{f}"), 12 * MB)).collect();
        files.push(self.put(&format!("{folder}/Code Cache/js/x"), 40 * MB));
        files
    }

    fn pc(&self) -> Pc {
        Pc::pretend(self.folder.path())
    }
}

fn look(pc: &Pc) -> Report {
    check(pc, &Progress::default()).unwrap()
}

fn find(report: &Report, kind: Kind) -> &Finding {
    report.findings.iter().find(|f| f.kind == kind).unwrap_or_else(|| panic!("no {kind:?} in {:#?}", report.findings))
}

fn empty(pc: &Pc, finding: &Finding) -> Cleared {
    clear(pc, finding, None, now(), &Progress::default())
}

/// What could be cleared here, as one long list of folders.
fn clearable(report: &Report) -> Vec<&Path> {
    report.findings.iter().filter(|f| matches!(f.how, Some(How::Everything | How::OldThings))).flat_map(|f| &f.paths).map(PathBuf::as_path).collect()
}

#[test]
fn finds_the_games_of_every_launcher() {
    let made = MadeUp::new();
    let steam = "C/Program Files (x86)/Steam/steamapps";
    let game = |folder: &str| made.put(&format!("{folder}/data.pak"), 40 * MB).parent().unwrap().to_path_buf();
    let quoted = |path: &Path| serde_json::to_string(path).unwrap();

    // Steam, with a second library on another drive and one on a drive that isn't plugged in.
    let libraries = [made.at("C/Program Files (x86)/Steam"), made.at("D/SteamLibrary"), made.at("X/SteamLibrary")];
    let list: String = libraries.iter().map(|l| format!("\"path\"\t\t{}\n", quoted(l))).collect();
    made.write(&format!("{steam}/libraryfolders.vdf"), list);
    for (library, id, folder) in [(steam, 1, "Trucks"), ("D/SteamLibrary/steamapps", 2, "Harbour")] {
        made.write(&format!("{library}/appmanifest_{id}.acf"), format!("\"appid\" \"{id}\"\n\"name\" \"Steam {folder}\"\n\"installdir\" \"{folder}\""));
        game(&format!("{library}/common/{folder}"));
    }
    // Epic's old launcher and its new one, side by side.
    let old = game("D/Epic/Old");
    made.write("C/ProgramData/Epic/EpicGamesLauncher/Data/Manifests/1.item", format!("{{\"DisplayName\":\"Epic Old\",\"InstallLocation\":{}}}", quoted(&old)));
    let new = game("D/Epic/New");
    let lines = [&old, &new].map(|dir| format!("{{\"installationId\":{0},\"dir\":{0},\"complete\":true}}\n", quoted(dir)));
    made.write(&format!("{LOCAL}/com.epicgames.eglv2/installations.jsonl"), lines.concat());

    let riot = game("C/Riot Games/VALORANT/live").to_string_lossy().replace('\\', "/");
    made.write("C/ProgramData/Riot Games/Metadata/valorant.live/valorant.live.product_settings.yaml", format!("product_install_full_path: \"{riot}\"\n"));

    let warcraft = game("D/World of Warcraft").to_string_lossy().into_owned().into_bytes();
    let field = |number: u8, value: &[u8]| [&[number << 3 | 2, value.len() as u8 | 128, (value.len() >> 7) as u8], value].concat();
    made.write("C/ProgramData/Battle.net/Agent/product.db", field(1, &[field(2, b"wow"), field(3, &field(1, &warcraft))].concat()));

    game("D/XboxGames/Forza/Content");
    made.write("D/XboxGames/Forza/Content/appxmanifest.xml", "");
    made.write("D/.GamingRoot", [b"RGBX\x01\0\0\0".to_vec(), "XboxGames\0".encode_utf16().flat_map(u16::to_le_bytes).collect()].concat());

    game("C/Users/Sam/AppData/Roaming/itch/apps/short-hike");
    made.write("C/Users/Sam/AppData/Roaming/itch/apps/short-hike/.itch/receipt.json.gz", "");

    let mut pc = made.pc();
    let app = |key: &str, name: &str, folder| App { key: key.into(), ..App::new(name.into(), String::new(), Some(folder)) };
    pc.apps = vec![app("Uplay Install 1", "Anno", game("D/Ubisoft/Anno")), app("AmazonGames/2", "Fallout", game("D/Amazon/Fallout"))];
    pc.apps.push(App { publisher: "Rockstar Games".into(), uninstall: "Launcher.exe -uninstall=x".into(), ..app("{3}", "Red Dead", game("D/Rockstar/Red Dead")) });
    pc.apps.push(App { publisher: "Electronic Arts".into(), ..app("{4}", "Mass Effect", game("D/EA/Mass Effect")) });
    pc.gog = vec![("Witcher".into(), game("D/GOG/Witcher"))];

    let report = look(&pc);
    let mut found: Vec<_> = report.games.iter().map(|g| (g.name.as_str(), g.launcher)).collect();
    found.sort_by_key(|(name, _)| *name);
    assert_eq!(found, [
        ("Anno", Launcher::Ubisoft),
        ("Epic Old", Launcher::Epic),
        ("Fallout", Launcher::Amazon),
        ("Forza", Launcher::Xbox),
        ("Mass Effect", Launcher::Ea),
        ("New", Launcher::Epic),
        ("Red Dead", Launcher::Rockstar),
        ("Steam Harbour", Launcher::Steam),
        ("Steam Trucks", Launcher::Steam),
        ("VALORANT", Launcher::Riot),
        ("Witcher", Launcher::Gog),
        ("World of Warcraft", Launcher::BattleNet),
        ("short hike", Launcher::Itch),
    ]);
    assert!(report.games.iter().all(|g| g.size >= 40 * MB));
    assert!(clearable(&report).is_empty(), "{:#?}", report.findings);
}

#[test]
fn a_record_that_names_too_much_is_not_a_game() {
    let made = MadeUp::new();
    made.put("C/Program Files/Thing/data.pak", 60 * MB);
    let mut pc = made.pc();
    pc.gog = ["C", "C/Program Files", "C/Users", "C/Users/Sam/Documents"].map(|f| (f.to_owned(), made.at(f))).to_vec();
    assert!(look(&pc).games.is_empty());
}

#[test]
fn a_game_that_was_moved_with_a_link_is_found_where_it_is() {
    let made = MadeUp::new();
    made.put("D/Moved/Trucks/data.pak", 60 * MB);
    let (link, target) = (made.at("C/GOG/Trucks"), made.at("D/Moved/Trucks"));
    fs::create_dir_all(link.parent().unwrap()).unwrap();
    if !can_link(&link, &target) {
        return println!("skipped: this drive has no links");
    }
    let mut pc = made.pc();
    pc.gog = vec![("Trucks".into(), link)];
    let games = look(&pc).games;
    assert_eq!((games.len(), games[0].size), (1, 60 * MB));
    assert!(games[0].path.ends_with("D/Moved/Trucks"), "{:?}", games[0].path);
}

#[cfg(windows)]
fn can_link(link: &Path, target: &Path) -> bool {
    let made = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).args([link, target]).output().unwrap();
    made.status.success() && link.exists()
}

#[cfg(unix)]
fn can_link(link: &Path, target: &Path) -> bool {
    std::os::unix::fs::symlink(target, link).is_ok()
}

#[test]
fn a_new_pc_with_nothing_on_it_is_fine() {
    let made = MadeUp::new();
    let report = look(&made.pc());
    assert!(report.findings.is_empty() && report.games.is_empty(), "{report:#?}");
    // Not even the usual folders.
    let bare = tempfile::tempdir().unwrap();
    fs::create_dir(bare.path().join("C")).unwrap();
    assert!(look(&Pc::pretend(bare.path())).findings.is_empty());
}

/// Windows isn't always on C, and people have names in every script.
#[test]
fn windows_on_another_drive_and_a_name_in_greek() {
    let made = MadeUp::new();
    let home = "E/Users/Άννα Παπά";
    fs::create_dir_all(made.at("E/Windows")).unwrap();
    let cache = made.web_cache(&format!("{home}/AppData/Local/Google/Chrome/User Data/Προφίλ 1"));
    let shaders = made.put(&format!("{home}/AppData/Local/NVIDIA/DXCache/a.bin"), 60 * MB);
    let cookies = made.put(&format!("{home}/AppData/Local/Google/Chrome/User Data/Προφίλ 1/Network/Cookies"), 10);
    let photo = made.put(&format!("{home}/Pictures/καλοκαίρι.jpg"), 10);

    let mut pc = made.pc();
    let drive = pc.drives.iter().find(|d| d.path.ends_with("E")).unwrap().path.clone();
    pc.places = Places::usual(&drive, "Άννα Παπά");
    let report = look(&pc);
    for (kind, size) in [(Kind::BrowserCache, 100 * MB), (Kind::ShaderCache, 60 * MB)] {
        let cleared = empty(&pc, find(&report, kind));
        assert_eq!((cleared.left, cleared.freed), (0, size), "{kind:?}");
    }
    assert!(cache.iter().all(|f| !f.exists()) && !shaders.exists());
    assert!(cookies.exists() && photo.exists());
    let quick = quick_check(&pc, &Progress::default()).unwrap();
    assert!(quick.findings.is_empty(), "{:?}", quick.findings);
}

#[test]
fn every_usual_browser_is_found_and_only_its_cache_goes() {
    for (name, kind, person) in [
        ("Google Chrome", Kind::BrowserCache, "Local/Google/Chrome/User Data/Default"),
        ("Microsoft Edge", Kind::BrowserCache, "Local/Microsoft/Edge/User Data/Default"),
        ("Brave", Kind::BrowserCache, "Local/BraveSoftware/Brave-Browser/User Data/Default"),
        ("Vivaldi", Kind::BrowserCache, "Local/Vivaldi/User Data/Default"),
        // These are recognised by their folders, like any app that's built like a browser.
        ("Opera Stable", Kind::AppCache, "Local/Opera Software/Opera Stable/Default"),
        ("Opera GX Stable", Kind::AppCache, "Local/Opera Software/Opera GX Stable"),
        ("Yandex", Kind::AppCache, "Local/Yandex/YandexBrowser/User Data/Default"),
        ("Chromium", Kind::AppCache, "Local/Chromium/User Data/Default"),
    ] {
        let made = MadeUp::new();
        let folder = format!("C/Users/Sam/AppData/{person}");
        let cache = made.web_cache(&folder);
        let own = ["Login Data", "Bookmarks", "Network/Cookies", "Local Storage/leveldb/1.ldb"].map(|f| made.put(&format!("{folder}/{f}"), 10));
        let pc = made.pc();
        let report = look(&pc);
        let finding = find(&report, kind);
        assert_eq!((finding.name.as_str(), finding.verdict), (name, Verdict::Safe));
        assert_eq!(empty(&pc, finding).left, 0, "{name}");
        assert!(cache.iter().all(|f| !f.exists()) && own.iter().all(|f| f.exists()), "{name}");
    }

    let made = MadeUp::new();
    let folder = format!("{LOCAL}/Mozilla/Firefox/Profiles/x1.default-release");
    let cache = made.put(&format!("{folder}/cache2/entries/A"), 60 * MB);
    let own = made.put(&format!("{folder}/thumbnails/1.png"), 10);
    let pc = made.pc();
    assert_eq!(empty(&pc, find(&look(&pc), Kind::BrowserCache)).left, 0);
    assert!(!cache.exists() && own.exists());
}

#[test]
fn nothing_of_another_person_on_the_pc_can_be_cleared() {
    let made = MadeUp::new();
    let theirs = "C/Users/Alex/AppData";
    made.web_cache(&format!("{theirs}/Local/Google/Chrome/User Data/Default"));
    made.web_cache(&format!("{theirs}/Roaming/discord"));
    made.put(&format!("{theirs}/Local/Temp/old.tmp"), 60 * MB);
    made.put(&format!("{theirs}/Local/NVIDIA/DXCache/a.bin"), 60 * MB);
    let pc = made.pc();
    let report = look(&pc);
    assert!(clearable(&report).is_empty(), "{:?}", clearable(&report));
    assert!(quick_check(&pc, &Progress::default()).unwrap().findings.is_empty());
}

/// Documents, Pictures and the rest can be on another drive, or in OneDrive.
#[test]
fn personal_folders_somewhere_else_are_still_yours() {
    let made = MadeUp::new();
    let moved = [("videos", "D/Mine/Films"), ("documents", "C/Users/Sam/OneDrive/Documents")];
    for ((_, folder), size) in moved.into_iter().zip([60 * MB, 70 * MB]) {
        made.put(&format!("{folder}/holiday.mkv"), size);
        made.put(&format!("{folder}/holiday (1).mkv"), size);
    }
    let mut pc = made.pc();
    for (name, folder) in &mut pc.places.personal {
        if let Some((_, new)) = moved.iter().find(|(known, _)| known == name) {
            // The way Windows spells it: a temporary folder can have a short name in its path.
            *folder = as_on_drive(made.at(new));
        }
    }
    let report = look(&pc);
    assert!(clearable(&report).is_empty());
    for (_, folder) in moved {
        let copies = report.findings.iter().find(|f| f.kind == Kind::Copies && f.paths[0].ends_with(format!("{folder}/{}", f.name)));
        let copies = copies.unwrap_or_else(|| panic!("no copies in {folder}: {:#?}", report.findings));
        assert_eq!(copies.verdict, Verdict::Check);
        assert_eq!(copies.cautions.contains(&Caution::InOneDrive), folder.contains("OneDrive"));
    }
}

/// Windows' own limit used to be 260 letters, and many programs still stop there.
#[test]
fn very_long_paths_are_counted_and_cleared() {
    let made = MadeUp::new();
    let deep = (0..12).map(|n| format!("a folder with a rather long name {n}")).collect::<Vec<_>>().join("/");
    let file = made.put(&format!("{LOCAL}/NVIDIA/DXCache/{deep}/shader.bin"), 60 * MB);
    assert!(file.as_os_str().len() > 400);
    let pc = made.pc();
    let cleared = empty(&pc, find(&look(&pc), Kind::ShaderCache));
    assert_eq!((cleared.freed, cleared.left), (60 * MB, 0));
    assert!(!file.exists());
}
