//! PCs that aren't set up like most: other drives, names, launchers and browsers. All of them are
//! made up, in a temporary folder.
//!
//! These also run with that folder on drives in exFAT and FAT32, so they don't need links or rights.
#![cfg(feature = "pretend")]

#[cfg(windows)]
#[allow(dead_code)]
mod made_up;
mod waiting;

use cleanup_core::clear::{clear, Cleared};
use cleanup_core::games::{App, Launcher};
use cleanup_core::known::How;
use cleanup_core::pc::{Drive, Pc};
use cleanup_core::places::{as_on_drive, straight, Places};
use cleanup_core::rules::{self, Caution, Finding, Kind, Verdict};
use cleanup_core::scan::{self, Progress};
use cleanup_core::{check, check_and_map, games, now, quick_check, Chosen, Report, Tree};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use waiting::once_closed;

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
        let cleared = empty(&pc, finding);
        assert_eq!(cleared.left, 0, "{name}: {cleared:?}");
        assert!(cache.iter().all(|f| !f.exists()) && own.iter().all(|f| f.exists()), "{name}");
    }

    let made = MadeUp::new();
    let folder = format!("{LOCAL}/Mozilla/Firefox/Profiles/x1.default-release");
    let cache = made.put(&format!("{folder}/cache2/entries/A"), 60 * MB);
    let own = made.put(&format!("{folder}/thumbnails/1.png"), 10);
    let pc = made.pc();
    let cleared = once_closed("firefox.exe", || empty(&pc, find(&look(&pc), Kind::BrowserCache)));
    assert_eq!(cleared.left, 0, "Firefox: {cleared:?}");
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

#[test]
fn lists_installed_programs_with_what_is_theirs_alone() {
    let made = MadeUp::new();
    let folder = |file: &str, size| made.put(file, size * MB).parent().unwrap().to_path_buf();
    let editor = folder("C/Program Files/Studio/Editor/data.bin", 150);
    let suite = folder("C/Program Files/Studio/shared.bin", 120);
    let steam = folder("C/Program Files (x86)/Steam/steam.dll", 200);
    let trucks = folder("C/Program Files (x86)/Steam/steamapps/common/Trucks/data.pak", 150);
    let guessed = folder("D/Tools/Painter/painter.exe", 130);
    let shared = folder("C/Program Files/Common Files/Runtime/runtime.dll", 140);
    let system = folder("C/Windows/Tool/tool.dll", 140);
    let hidden = folder("C/Program Files/Driver/driver.sys", 140);
    let small = folder("C/Program Files/Small/small.exe", 20);
    let chat = folder(&format!("{LOCAL}/Chat/app/chat.exe"), 160);
    made.web_cache(&format!("{LOCAL}/Chat/app"));

    let mut pc = made.pc();
    let app = |name: &str, folder: &Path| App::new(name.into(), "Maker".into(), Some(folder.into()));
    pc.apps = vec![
        app("Studio Suite Language Pack", &suite), app("Studio Suite", &suite), app("Editor", &editor), app("Steam", &steam),
        app("Runtime", &shared), app("Tool", &system), app("Small", &small), app("Chat", &chat), app("Gone", &made.at("C/Gone")),
        app("Everything", &made.at("C/Program Files")), app("The drive", &made.at("D")), app("Meltem", &hidden),
        App { is_part: true, ..app("Driver", &hidden) },
        App { icon: format!("{},0", guessed.join("painter.exe").display()), ..App::new("Painter".into(), String::new(), None) },
        App { uninstall: "MsiExec.exe /X{1}".into(), ..App::new("Nowhere".into(), String::new(), None) },
    ];
    pc.gog = vec![("Trucks".into(), trucks.clone())];

    let mut report = look(&pc);
    let told = |report: &Report| report.apps.iter().map(|a| (a.name.clone(), a.size / MB)).collect::<Vec<_>>();
    let all = [("Chat", 160), ("Editor", 150), ("Painter", 130), ("Studio Suite", 120)].map(|(n, s)| (n.to_owned(), s));
    // The cache of the chat program is on its own page already.
    assert_eq!(find(&report, Kind::AppCache).size, 100 * MB);
    assert_eq!(told(&report), all);
    assert!(quick_check(&pc, &Progress::default()).unwrap().apps.is_empty());

    // Uninstalled in the meantime, with a few settings left behind.
    fs::remove_file(editor.join("data.bin")).unwrap();
    made.put("C/Program Files/Studio/Editor/settings.ini", 10);
    let id = |report: &Report, name: &str| report.apps.iter().find(|a| a.name == name).unwrap().id;
    let (painter, gone) = (id(&report, "Painter"), id(&report, "Editor"));
    assert_eq!(report.look_again_at_app(&pc, gone), Some(150 * MB - 10));
    assert_eq!(report.look_again_at_app(&pc, painter), Some(0));
    assert_eq!(report.look_again_at_app(&pc, gone), None);
    assert_eq!(told(&report), [&all[0], &all[2], &all[3]].map(Clone::clone));
    assert_eq!(id(&report, "Painter"), painter, "numbers stay the same");

    // Without any games, the launcher is a program like others.
    fs::remove_dir_all(&trucks).unwrap();
    pc.gog.clear();
    assert!(told(&look(&pc)).contains(&("Steam".to_owned(), 200)));
}

/// On a drive that was unplugged, everything looks deleted.
#[test]
fn a_drive_that_goes_away_does_not_count_as_freed() {
    let made = MadeUp::new();
    let game = made.put("D/GOG/Trucks/data.pak", 60 * MB);
    let tool = made.put("D/Tools/Painter/painter.exe", 130 * MB);
    let mut pc = made.pc();
    pc.gog = vec![("Trucks".into(), game.parent().unwrap().into())];
    pc.apps = vec![App::new("Painter".into(), String::new(), tool.parent().map(PathBuf::from))];
    let cache = made.put("D/npm/_cacache/content-v2/a", 60 * MB);
    let mut report = look(&pc);
    assert_eq!((report.games.len(), report.apps.len()), (1, 1));

    let away = made.folder.path().with_extension("away");
    fs::rename(made.at("D"), &away).unwrap();
    assert_eq!(report.look_again_at_game(&pc, report.games[0].id), None);
    assert_eq!(report.look_again_at_app(&pc, report.apps[0].id), None);
    assert_eq!((report.games.len(), report.apps.len()), (1, 1));
    assert!(look(&pc).games.is_empty(), "a check still works");
    fs::rename(&away, made.at("D")).unwrap();
    assert!([game, tool, cache].iter().all(|f| f.exists()));
}

/// It was there when the check began, but Windows doesn't list it any more at the end.
#[test]
fn a_drive_unplugged_during_a_check_is_left_out() {
    let made = MadeUp::new();
    made.put(&format!("{LOCAL}/NVIDIA/DXCache/data"), 60 * MB);
    let away = tempfile::tempdir().unwrap();
    let folder = straight(away.path()).unwrap();
    for file in ["Trucks/data.pak", "Painter/painter.exe", "Downloads/old/film.mkv"] {
        fs::create_dir_all(folder.join(file).parent().unwrap()).unwrap();
        File::create(folder.join(file)).unwrap().set_len(130 * MB).unwrap();
    }
    let mut pc = made.pc();
    pc.gog = vec![("Trucks".into(), folder.join("Trucks"))];
    pc.apps = vec![App::new("Painter".into(), String::new(), Some(folder.join("Painter")))];
    pc.drives.push(Drive { path: folder.clone(), label: String::new(), has_windows: false, ..pc.drives[0].clone() });

    let (report, map) = check_and_map(&pc, &Progress::default()).unwrap();
    assert!(report.games.is_empty() && report.apps.is_empty(), "{report:?}");
    assert!(report.findings.iter().all(|f| f.paths.iter().all(|p| !p.starts_with(&folder))), "{report:?}");
    assert_eq!((report.drives.len(), report.skipped.len(), clearable(&report).len()), (1, 0, 1));
    assert!(map.find(&report, "film", &[], &[]).found.is_empty() && map.place(&report, &[0]).is_some());
    assert_eq!(clearable(&quick_check(&pc, &Progress::default()).unwrap()).len(), 1);
}

/// The screens mustn't say anything about a drive nobody looked at.
#[test]
fn a_check_says_which_drives_it_left_out() {
    let made = MadeUp::new();
    let cache = made.put(&format!("{LOCAL}/NVIDIA/DXCache/data"), 60 * MB);
    made.put("D/Things/a.bin", MB);
    assert!(look(&made.pc()).skipped.is_empty());
    let mut pc = made.pc();
    pc.drives.retain(|d| d.has_windows);
    let mut report = look(&pc);
    let left_out = report.drives[1].path.clone();
    assert_eq!((report.drives.len(), &report.skipped), (2, &vec![left_out.clone()]));

    // Clearing works on a PC with all its drives, but nobody has looked at that one since.
    let chosen = [Chosen { id: find(&report, Kind::ShaderCache).id, pieces: None }];
    assert!(report.clear(&made.pc(), &chosen, &Progress::default())[0].freed > 0);
    assert!(!cache.exists());
    assert_eq!(report.skipped, [left_out]);
}

/// The map counts by a drive's place in the list, so plugging one in or out mustn't move the others.
#[test]
fn drives_keep_their_place_until_the_next_check() {
    let made = MadeUp::new();
    let cache = format!("{LOCAL}/NVIDIA/DXCache/data");
    for path in [cache.as_str(), "E/Films/a.bin", "F/Songs/b.bin"] {
        made.put(path, 60 * MB);
    }
    let pc = made.pc();
    let mut report = look(&pc);
    let before: Vec<PathBuf> = report.drives.iter().map(|d| d.path.clone()).collect();
    fs::rename(made.at("E"), made.folder.path().with_extension("away")).unwrap();
    let new = made.put("D/New/c.bin", MB);

    let chosen = [Chosen { id: find(&report, Kind::ShaderCache).id, pieces: None }];
    let free = report.drives[0].free;
    report.clear(&pc, &chosen, &Progress::default());
    let after: Vec<PathBuf> = report.drives.iter().map(|d| d.path.clone()).collect();
    assert_eq!(after[..3], before);
    assert_eq!((after.len(), report.drives[0].free), (4, free + 60 * MB));
    assert!(new.starts_with(made.at("D")) && after[3].ends_with("D"));
    assert_eq!(report.skipped, after[3..]);
    fs::remove_dir_all(made.folder.path().with_extension("away")).unwrap();
}

/// Which drive gets room matters to somebody whose drive is full.
#[test]
fn a_finding_on_two_drives_says_how_much_is_on_each() {
    let made = MadeUp::new();
    let near = made.web_cache(&format!("{LOCAL}/discord"));
    let far = made.web_cache("D/Moved/Roaming/discord");
    made.put("D/Moved/Roaming/discord/Cache/Cache_Data/f_000001", 30 * MB);
    let first = made.put("C/Users/Sam/Videos/holiday.mkv", 60 * MB);
    let second = made.put("D/Downloads/holiday.mkv", 60 * MB);
    let mut pc = made.pc();
    pc.places.roaming = as_on_drive(made.at("D/Moved/Roaming"));

    let drive = |path: &Path| if path.starts_with(&pc.drives[0].path) { 0 } else { 1 };
    let shares = |f: &Finding| {
        assert_eq!((f.sizes.len(), f.sizes.iter().sum()), (f.paths.len(), f.size), "{f:#?}");
        f.paths.iter().zip(&f.sizes).fold([0, 0], |mut on, (path, size)| {
            on[drive(path)] += size / MB;
            on
        })
    };
    let mut report = look(&pc);
    let cache = find(&report, Kind::AppCache);
    assert_eq!(shares(cache), [100, 130]);
    let copies = find(&report, Kind::Copies);
    // The one that's meant to stay takes nothing that could go.
    assert_eq!(copies.sizes[0], 0);
    assert_eq!(shares(copies)[1 - drive(&copies.paths[0])], 60);
    assert!(first.exists() && second.exists());

    let id = cache.id;
    fs::remove_file(&near[5]).unwrap();
    assert_eq!(report.look_again(&pc, id), Some(40 * MB));
    assert_eq!(shares(find(&report, Kind::AppCache)), [60, 130]);
    let cleared = report.clear(&pc, &[Chosen { id, pieces: None }], &Progress::default());
    assert_eq!((cleared[0].freed, cleared[0].left), (190 * MB, 0));
    assert!(near.iter().chain(&far).all(|f| !f.exists()));
}

/// A file can have a second name somewhere else. Then it's still there, and so is the space it takes.
#[test]
fn files_kept_by_another_name_do_not_count_as_freed() {
    let made = MadeUp::new();
    let shared = made.put(&format!("{LOCAL}/NVIDIA/DXCache/a.bin"), 60 * MB);
    let own = made.put(&format!("{LOCAL}/NVIDIA/DXCache/b.bin"), 70 * MB);
    let other = made.at("C/Users/Sam/Documents/kept.bin");
    if fs::hard_link(&shared, &other).is_err() {
        return println!("skipped: files on this drive have one name only");
    }
    // Two names for the same file, and both go.
    fs::hard_link(&own, own.with_file_name("c.bin")).unwrap();
    let pc = made.pc();
    let cleared = empty(&pc, find(&look(&pc), Kind::ShaderCache));
    assert!(!shared.exists() && !own.exists() && other.exists());
    assert_eq!((cleared.freed, cleared.shared, cleared.left), (70 * MB, 130 * MB, 0));
    assert_eq!(fs::metadata(other).unwrap().len(), 60 * MB);
}

/// Clearing is needed most when there's no room for anything any more. This fills the whole drive,
/// so it asks for a small one of its own.
/// Things keep their old dates when they're moved. Not every kind of drive says that they were.
#[cfg(windows)]
#[test]
fn what_was_moved_to_temp_lately_stays_on_every_kind_of_drive() {
    let made = MadeUp::new();
    let work = made.put("C/Work/backup/app.dat", 60 * MB);
    made_up::age_but_moved_now(work.parent().unwrap(), 400);
    fs::create_dir_all(made.at(LOCAL).join("Temp")).unwrap();
    let moved = made.at(LOCAL).join("Temp/backup");
    fs::rename(work.parent().unwrap(), &moved).unwrap();

    let mut report = look(&made.pc());
    let all: Vec<Chosen> = report.findings.iter().map(|f| Chosen { id: f.id, pieces: None }).collect();
    let cleared = report.clear(&made.pc(), &all, &Progress::default());
    assert!(moved.join("app.dat").exists(), "{cleared:?}");
}

#[test]
fn a_completely_full_drive_can_be_cleared() {
    if std::env::var_os("FILL_THIS_DRIVE").is_none() {
        return println!("skipped: only on a drive made for it");
    }
    let made = MadeUp::new();
    let old = made.put(&format!("{LOCAL}/Temp/setup/part.tmp"), 0);
    let new = made.put(&format!("{LOCAL}/Temp/new.tmp"), 0);
    let shader = made.put(&format!("{LOCAL}/NVIDIA/DXCache/a.bin"), 0);
    let own = made.put("C/Users/Sam/Documents/letter.docx", 0);
    for (path, size) in [(&old, 60), (&shader, 70), (&own, 1)] {
        fs::write(path, vec![7; size * MB as usize]).unwrap();
    }

    let mut rest = File::create(made.at("C/Users/Sam/rest.bin")).unwrap();
    let mut filled = 0;
    for size in [MB as usize, 512] {
        let part = vec![7; size];
        while rest.write_all(&part).is_ok() {
            filled += size as u64;
            assert!(filled < 1024 * MB, "this drive is too big to be made for it");
        }
    }
    let _ = rest.sync_all();
    assert!(fs::write(made.at("C/more.bin"), vec![7; MB as usize]).is_err(), "the drive is full");

    // Nothing here is really old, so the check happens in forty days.
    let then = now() + 40 * 24 * 60 * 60;
    File::options().write(true).open(&new).unwrap().set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(39 * 24 * 60 * 60)).unwrap();
    let pc = made.pc();
    let trees: Vec<Tree> =
        pc.drives.iter().map(|d| Tree { root: d.path.clone(), dir: scan::scan(&d.path, &Progress::default()) }).collect();
    let games = games::find_games(&trees, &pc);
    let found = rules::find(&rules::Context { trees: &trees, pc: &pc, games: &games, now: then });
    for (kind, size) in [(Kind::TempFiles, 60), (Kind::ShaderCache, 70)] {
        let finding = found.iter().find(|f| f.kind == kind).unwrap_or_else(|| panic!("no {kind:?} in {found:#?}"));
        let cleared = clear(&pc, finding, None, then, &Progress::default());
        assert_eq!((cleared.freed, cleared.left), (size * MB, 0), "{kind:?}: {cleared:?}");
    }
    assert!(!old.exists() && !shader.exists() && new.exists() && own.exists());
    fs::write(made.at("C/more.bin"), vec![7; 100 * MB as usize]).expect("there's room again");
}

#[test]
fn a_name_with_broken_letters_does_not_stop_a_check() {
    #[cfg(windows)]
    let broken: std::ffi::OsString = std::os::windows::ffi::OsStringExt::from_wide(&[0x61, 0xD800, 0x62]);
    #[cfg(unix)]
    let broken: std::ffi::OsString = std::os::unix::ffi::OsStringExt::from_vec(vec![0x61, 0xFF, 0x62]);
    let made = MadeUp::new();
    for place in ["C/Users/Sam/Downloads", "C/Program Files (x86)/Steam/steamapps/common", "D/Games", "D", &format!("{LOCAL}/CrashDumps")] {
        let folder = made.at(place).join(&broken);
        if fs::create_dir_all(&folder).is_err() {
            // Not every drive takes such names.
            return;
        }
        let mut name = broken.clone();
        name.push(".iso");
        File::create(folder.join(&name)).unwrap().set_len(60 * MB).unwrap();
        File::create(made.at(place).join(name)).unwrap().set_len(120 * MB).unwrap();
    }
    let report = look(&made.pc());
    assert!(!report.findings.is_empty(), "{report:?}");
    // This is how it gets to the screens.
    serde_json::to_string(&report).unwrap();
}
