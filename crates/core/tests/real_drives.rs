//! Real drives in states a folder can't imitate. GitHub's PCs make these drives just for the tests and
//! say in a variable which one it is. Without that, nothing here does anything. They only look.
#![cfg(all(windows, feature = "pretend"))]

use cleanup_core::pc::Pc;
use cleanup_core::scan::Progress;
use cleanup_core::{check_and_map, quick_check};
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

const MB: u64 = 1024 * 1024;

fn drive_from(variable: &str) -> Option<PathBuf> {
    std::env::var(variable).ok().map(|letter| PathBuf::from(format!(r"{letter}:\")))
}

/// Only this drive gets checked, so the test doesn't read all of the PC.
fn only(drive: &Path) -> Pc {
    let mut pc = Pc::this().unwrap();
    pc.drives.retain(|d| d.path == drive);
    pc
}

#[test]
fn a_locked_drive_does_not_get_in_the_way() {
    let Some(locked) = drive_from("LOCKED_DRIVE") else { return };
    assert!(fs::read_dir(&locked).is_err(), "it isn't locked");
    let pc = Pc::this().unwrap();
    println!("drives: {:?}", pc.drives);
    assert!(pc.drives.iter().any(|d| d.has_windows));
    assert!(pc.drives.iter().all(|d| d.path != locked), "nobody can say how full it is");
    let report = quick_check(&pc, &Progress::default()).unwrap();
    assert!(report.findings.iter().all(|f| f.paths.iter().all(|p| !p.starts_with(&locked))));
}

/// `UNPLUG_SCRIPT` is what `diskpart` needs to take the drive away.
#[test]
fn a_drive_can_be_unplugged_during_a_check() {
    let Some(drive) = drive_from("UNPLUG_THIS_DRIVE") else { return };
    let script = std::env::var("UNPLUG_SCRIPT").unwrap();
    // Enough to keep a check busy for a while.
    for folder in 0..120 {
        let folder = drive.join(format!("many/{folder}"));
        fs::create_dir_all(&folder).unwrap();
        (0..150).for_each(|file| drop(File::create(folder.join(format!("{file}.bin"))).unwrap()));
    }
    let game = drive.join("Trucks");
    fs::create_dir_all(&game).unwrap();
    File::create(game.join("data.pak")).unwrap().set_len(600 * MB).unwrap();

    let mut pc = only(&drive);
    pc.gog = vec![("Trucks".into(), game)];
    let look = || {
        let (report, map) = check_and_map(&pc, &Progress::default()).unwrap();
        let is_listed = report.drives.iter().any(|d| d.path == drive);
        let paths = report.findings.iter().flat_map(|f| &f.paths).chain(report.games.iter().map(|g| &g.path));
        let on_it = paths.filter(|p| p.starts_with(&drive)).count();
        let on_map = map.find(&report, "trucks", &[], &[]).all;
        println!("listed: {is_listed}, things on it: {on_it}, on the map: {on_map}, files seen: {}", report.scanned_files);
        assert!(is_listed || (on_it, on_map) == (0, 0), "{report:?}");
        (is_listed, on_it, on_map)
    };
    let (is_listed, on_it, on_map) = look();
    assert!(is_listed && on_it > 0 && on_map > 0);

    let started = Instant::now();
    let mut unplugging = Command::new("diskpart").args(["/s", &script]).spawn().unwrap();
    while look().0 {
        assert!(started.elapsed() < Duration::from_secs(60), "it's still there");
    }
    assert!(unplugging.wait().unwrap().success());
    assert!(!look().0);
}
