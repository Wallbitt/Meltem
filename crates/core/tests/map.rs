//! Looks around on the map of a made-up PC in a temporary folder.
#![cfg(feature = "pretend")]

use cleanup_core::games::App;
use cleanup_core::map::{Item, Map, Place, What};
use cleanup_core::pc::Pc;
use cleanup_core::rules::Kind;
use cleanup_core::scan::Progress;
use cleanup_core::{check_and_map, now, Report};
use std::fs::{self, File};
use std::path::{Path, PathBuf};

const MB: u64 = 1024 * 1024;
const GB: u64 = 1024 * MB;
const DISCORD: &str = "C/Users/Sam/AppData/Roaming/discord/Cache";
const NVIDIA: &str = "C/Users/Sam/AppData/Local/NVIDIA/DXCache";
const TRUCKS: &str = "C/Program Files (x86)/Steam/steamapps/common/Trucks";

/// Files that take no time to write. On Windows they still need room on the drive, so not too big.
fn put(root: &Path, path: &str, size: u64) -> PathBuf {
    let full = root.join(path);
    fs::create_dir_all(full.parent().unwrap()).unwrap();
    File::create(&full).unwrap().set_len(size).unwrap();
    full
}

/// A made-up PC whose only drive has 100 GB, with `free` of them free.
fn look(root: &Path, free: u64) -> (Pc, Report, Map) {
    for folder in ["C/Windows", "C/Users/Sam/Documents"] {
        fs::create_dir_all(root.join(folder)).unwrap();
    }
    let pc = Pc::pretend(root);
    let (mut report, map) = check_and_map(&pc, &Progress::default()).unwrap();
    report.drives.truncate(1);
    (report.drives[0].total, report.drives[0].free) = (100 * GB, free);
    (pc, report, map)
}

fn item<'a>(place: &'a Place, name: &str) -> &'a Item {
    place.items.iter().find(|i| i.name == name).unwrap_or_else(|| panic!("no {name}: {place:#?}"))
}

/// Goes into one folder after the other.
fn steps(map: &Map, report: &Report, path: &str) -> Vec<usize> {
    path.split('/').skip(1).fold(vec![0], |mut steps, name| {
        steps.push(item(&map.place(report, &steps).unwrap(), name).step.unwrap());
        steps
    })
}

fn sum(items: &[Item]) -> u64 {
    items.iter().map(|i| i.size).sum()
}

#[test]
fn every_place_adds_up() {
    let folder = tempfile::tempdir().unwrap();
    for (path, size) in [("a/one.bin", 700), ("a/deep/two.bin", 300), ("a/small.txt", 1), ("b/three.bin", 2000), ("c.bin", 90)] {
        put(folder.path(), &format!("C/Things/{path}"), size * MB);
    }
    for n in 0..60 {
        put(folder.path(), &format!("C/Things/many/{n}/file.bin"), 40 * MB);
    }
    let (_, report, map) = look(folder.path(), 90 * GB);

    let drive = map.place(&report, &[0]).unwrap();
    assert_eq!(drive.size, 10 * GB, "all that's used");
    assert_eq!(sum(&drive.items), drive.size);
    let last = drive.items.last().unwrap();
    assert_eq!((last.what, last.step), (What::Unseen, None), "{drive:#?}");
    assert_eq!(last.size, 10 * GB - (700 + 300 + 1 + 2000 + 90 + 60 * 40) * MB);

    let things = map.place(&report, &steps(&map, &report, "C/Things")).unwrap();
    assert_eq!(things.items.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(), ["many", "b", "a", "c.bin"]);
    assert_eq!((things.size, item(&things, "a").files), (sum(&things.items), 3));
    for i in things.items.iter().filter(|i| !i.inside.is_empty()) {
        assert_eq!(sum(&i.inside), i.size, "{}", i.name);
    }
    assert!(item(&things, "many").opens && item(&things, "many").inside.is_empty(), "nothing in it stands out");
    let many = map.place(&report, &steps(&map, &report, "C/Things/many")).unwrap();
    assert_eq!((many.items.len(), many.items[30].what, many.items[30].size), (31, What::Rest, 30 * 40 * MB));
}

#[test]
fn says_what_things_are() {
    let folder = tempfile::tempdir().unwrap();
    put(folder.path(), &format!("{NVIDIA}/data"), 400 * MB);
    put(folder.path(), &format!("{TRUCKS}/world/world.pak"), 900 * MB);
    let record = put(folder.path(), "C/Program Files (x86)/Steam/steamapps/appmanifest_42.acf", 0);
    fs::write(record, "\"appid\" \"42\"\n\"name\" \"Space Truckers\"\n\"installdir\" \"Trucks\"\n").unwrap();
    let (_, mut report, map) = look(folder.path(), 50 * GB);
    let nvidia = report.findings.iter().find(|f| f.kind == Kind::ShaderCache).unwrap().id;

    let above = map.place(&report, &steps(&map, &report, "C/Users/Sam/AppData/Local/NVIDIA")).unwrap();
    let cache = item(&above, "DXCache");
    assert_eq!((cache.finding, cache.is_all), (Some(nvidia), true));
    let inside = map.place(&report, &steps(&map, &report, NVIDIA)).unwrap();
    assert_eq!((inside.items[0].what, inside.items[0].finding, inside.items[0].is_all), (What::File, Some(nvidia), false));
    let users = map.place(&report, &steps(&map, &report, "C/Users")).unwrap();
    let sam = item(&users, "Sam");
    assert_eq!((sam.finding, sam.opens), (None, true), "a folder that holds something safe isn't safe");
    // The folders in between say nothing, so the cache shows through.
    assert_eq!((sam.inside.len(), sam.inside[0].finding, sam.inside[0].is_all), (1, Some(nvidia), true), "{sam:#?}");

    let common = map.place(&report, &steps(&map, &report, "C/Program Files (x86)/Steam/steamapps/common")).unwrap();
    assert_eq!((item(&common, "Trucks").game, item(&common, "Trucks").is_all), (Some(0), true));
    let trucks = map.place(&report, &steps(&map, &report, TRUCKS)).unwrap();
    assert_eq!((item(&trucks, "world").game, item(&trucks, "world").is_all), (Some(0), false));

    // Made smaller, a game takes less everywhere around it too.
    let before = map.place(&report, &[0]).unwrap();
    report.games[0].saved = 300 * MB;
    let after = map.place(&report, &[0]).unwrap();
    let name = "Program Files (x86)";
    assert_eq!(item(&before, name).size - item(&after, name).size, 300 * MB);
    assert_eq!((before.size, sum(&after.items)), (after.size, after.size));
}

#[test]
fn windows_never_takes_more_than_there_is() {
    let folder = tempfile::tempdir().unwrap();
    put(folder.path(), "C/Windows/WinSxS/twice.bin", 1200 * MB);
    put(folder.path(), "C/Things/a.bin", 200 * MB);
    let (_, report, map) = look(folder.path(), 99 * GB);
    let drive = map.place(&report, &[0]).unwrap();
    assert_eq!((drive.size, item(&drive, "Windows").size, item(&drive, "Things").size), (GB, GB - 200 * MB, 200 * MB));
}

#[test]
fn only_leads_to_what_the_check_saw() {
    let folder = tempfile::tempdir().unwrap();
    let film = put(folder.path(), "C/Things/film.mkv", 500 * MB);
    let (_, report, map) = look(folder.path(), 50 * GB);
    let things = steps(&map, &report, "C/Things");
    let file = steps(&map, &report, "C/Things/film.mkv");
    let same = |a: Option<PathBuf>, b: &Path| assert_eq!(a.unwrap().canonicalize().unwrap(), b.canonicalize().unwrap());
    same(map.path(&report, &things), film.parent().unwrap());
    same(map.path(&report, &file), &film);
    assert!(map.place(&report, &file).is_none(), "a file has no inside");
    for wrong in [vec![], vec![1], vec![usize::MAX], vec![0, 99], [file, vec![0]].concat()] {
        assert!(map.place(&report, &wrong).is_none() && map.path(&report, &wrong).is_none(), "{wrong:?}");
    }
}

#[test]
fn knows_when_something_was_cleared() {
    let folder = tempfile::tempdir().unwrap();
    put(folder.path(), &format!("{DISCORD}/data"), 400 * MB);
    let stays = put(folder.path(), "C/Users/Sam/AppData/Roaming/discord/big.log", 200 * MB);
    let (pc, report, mut map) = look(folder.path(), 50 * GB);
    let at = steps(&map, &report, "C/Users/Sam/AppData/Roaming/discord");
    let users = |map: &Map| item(&map.place(&report, &[0]).unwrap(), "Users").size;
    assert_eq!(users(&map), 600 * MB);

    // Not cleared by the app: this is about what the map says afterwards.
    let cache = pc.places.roaming.join("discord").join("Cache");
    fs::remove_file(cache.join("data")).unwrap();
    map.look_again(std::slice::from_ref(&cache));
    assert_eq!(users(&map), 200 * MB);
    fs::remove_dir(&cache).unwrap();
    map.look_again(&[cache, folder.path().join("elsewhere")]);
    assert_eq!(users(&map), 200 * MB);
    let discord = map.place(&report, &at).unwrap();
    assert_eq!(discord.items.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(), ["big.log"]);
    assert!(stays.exists());
}

#[test]
fn notices_when_a_game_was_uninstalled() {
    let folder = tempfile::tempdir().unwrap();
    for name in ["Trucks", "Boats"] {
        put(folder.path(), &format!("C/Games/{name}/world.pak"), 300 * MB);
        put(folder.path(), &format!("C/Games/{name}/settings.ini"), 1);
        put(folder.path(), &format!("C/Games/{name}/{name}.exe"), 1);
    }
    let (mut pc, mut report, _) = look(folder.path(), 50 * GB);
    let of = |report: &Report, name: &str| report.games.iter().find(|g| g.name == name).map(|g| (g.id, g.path.clone()));
    let (trucks, path) = of(&report, "Trucks").unwrap();
    let (boats, _) = of(&report, "Boats").unwrap();
    assert_eq!(report.look_again_at_game(&pc, trucks), Some(0), "still there");
    assert_eq!(report.look_again_at_game(&pc, 99), None, "not in the report");

    // A launcher leaves settings behind. The other game keeps its number.
    fs::remove_file(path.join("world.pak")).unwrap();
    assert!(report.look_again_at_game(&pc, trucks).unwrap() >= 300 * MB);
    assert_eq!((of(&report, "Trucks"), of(&report, "Boats").unwrap().0), (None, boats));

    // An unplugged drive isn't an uninstalled game.
    pc.drives[0].path = folder.path().join("unplugged");
    assert_eq!(report.look_again_at_game(&pc, boats), None);
    assert!(of(&report, "Boats").is_some());
}

#[test]
fn finds_things_by_name() {
    let folder = tempfile::tempdir().unwrap();
    put(folder.path(), &format!("{NVIDIA}/data"), 300 * MB);
    let film = put(folder.path(), "C/Things/Μουσική/Holiday Film.mkv", 200 * MB);
    put(folder.path(), "C/Things/film scraps/a.bin", 90 * MB);
    put(folder.path(), "C/Things/film.txt", 1);
    for n in 0..60 {
        put(folder.path(), &format!("C/Things/many/part {n}.bin"), 21 * MB);
    }
    let (_, report, map) = look(folder.path(), 90 * GB);
    let names = |words: &str| map.find(&report, words, &[], &[]).found.into_iter().map(|f| f.item.name).collect::<Vec<_>>();

    assert_eq!(names("FILM"), ["Holiday Film.mkv", "film scraps"], "biggest first, without what's too small to know");
    assert_eq!(names(" film  holi "), ["Holiday Film.mkv"], "every word counts, in any order");
    assert_eq!(names("μουσικη"), ["Μουσική"], "accents don't matter");
    assert_eq!((names("nowhere").len(), names("  ").len()), (0, 0));

    let found = map.find(&report, "holiday", &[], &[]).found.remove(0);
    assert_eq!((found.trail, found.item.what, found.item.size), (vec!["Things".into(), "Μουσική".into()], What::File, 200 * MB));
    assert_eq!(map.path(&report, &found.steps).unwrap().canonicalize().unwrap(), film.canonicalize().unwrap());
    let many = map.find(&report, "part", &[], &[]);
    assert_eq!((many.found.len(), many.all), (50, 60));

    // The screens call this one something else.
    let nvidia = report.findings.iter().find(|f| f.kind == Kind::ShaderCache).unwrap().id;
    let cache = map.find(&report, "graphics", &[nvidia], &[]).found;
    assert_eq!((cache.len(), cache[0].item.name.as_str(), cache[0].item.finding, cache[0].item.is_all), (1, "DXCache", Some(nvidia), true));
}

#[test]
fn names_big_new_things_that_no_list_has() {
    let folder = tempfile::tempdir().unwrap();
    let film = put(folder.path(), "C/Users/Sam/Downloads/film.mkv", 700 * MB);
    put(folder.path(), "C/Users/Sam/Downloads/small.mkv", 90 * MB);
    put(folder.path(), "C/Work/project/scenes/a.bin", 400 * MB);
    put(folder.path(), "C/Work/project/scenes/b.bin", 200 * MB);
    // All of these have a list of their own.
    put(folder.path(), &format!("{NVIDIA}/data"), 600 * MB);
    put(folder.path(), "C/Games/Boats/world.pak", 600 * MB);
    put(folder.path(), "C/Windows/new.bin", 600 * MB);
    put(folder.path(), "C/Tools/Painter/painter.dll", 600 * MB);
    for folder_name in ["C/Windows", "C/Users/Sam/Documents"] {
        fs::create_dir_all(folder.path().join(folder_name)).unwrap();
    }
    let mut pc = Pc::pretend(folder.path());
    pc.apps = vec![App::new("Painter".into(), String::new(), Some(folder.path().join("C/Tools/Painter")))];
    let (report, map) = check_and_map(&pc, &Progress::default()).unwrap();
    assert_eq!((report.games.len(), report.apps.len()), (1, 1));

    // Everything here is new, so a folder is named once, where nothing listed is in it.
    let new = map.new_since(&report, 0);
    let told: Vec<_> = new.found.iter().map(|f| (f.trail.join("/"), f.item.name.as_str(), f.item.size / MB)).collect();
    assert_eq!(told, [("Users/Sam".into(), "Downloads", 790), (String::new(), "Work", 600)]);
    let same = map.path(&report, &new.found[0].steps).unwrap();
    assert_eq!(same.canonicalize().unwrap(), film.parent().unwrap().canonicalize().unwrap());

    assert_eq!(map.new_since(&report, now() + 60).all, 0, "nothing turned up since then");
}

/// Somebody's own project in a folder called "Games" can be both.
#[test]
fn finds_what_is_a_finding_and_a_game_by_either_number() {
    let folder = tempfile::tempdir().unwrap();
    put(folder.path(), "C/Games/Mine/CACHEDIR.TAG", 0);
    put(folder.path(), "C/Games/Mine/data.bin", 300 * MB);
    let (_, report, map) = look(folder.path(), 50 * GB);
    let (finding, game) = (report.findings.iter().find(|f| f.kind == Kind::BuildOutput).unwrap(), &report.games[0]);
    assert_eq!(finding.paths[0], game.path);
    for (findings, games) in [(vec![finding.id], vec![]), (vec![], vec![game.id])] {
        let found = map.find(&report, "goes by another name", &findings, &games).found;
        assert_eq!(found.iter().map(|f| f.item.name.as_str()).collect::<Vec<_>>(), ["Mine"]);
    }
}
