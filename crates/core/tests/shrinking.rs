//! Makes games smaller and big again on a made-up PC, and checks that nothing in them changed.
#![cfg(windows)]

use cleanup_core::games::Game;
use cleanup_core::pc::Pc;
use cleanup_core::scan::Progress;
use cleanup_core::shrink::{look, resize, Look, Resized, Unfit};
use cleanup_core::{check, Report};
use std::collections::BTreeMap;
use std::fs::{self, File, FileTimes, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::{FileExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, SystemTime};
use windows_sys::Win32::Storage::FileSystem::GetCompressedFileSizeW;

const MB: usize = 1024 * 1024;
const STEAM: &str = "C/Program Files (x86)/Steam/steamapps";

struct MadeUp {
    folder: tempfile::TempDir,
}

impl MadeUp {
    /// A PC with one game from Steam, "Space Truckers".
    fn new() -> Self {
        let pc = MadeUp { folder: tempfile::tempdir().unwrap() };
        for f in ["C/Windows", "C/Users/Sam/Documents", "C/Users/Sam/AppData/Local"] {
            fs::create_dir_all(pc.folder.path().join(f)).unwrap();
        }
        let record = "\"AppState\"\n{\n\t\"appid\"\t\t\"42\"\n\t\"name\"\t\t\"Space Truckers\"\n\t\"installdir\"\t\t\"Trucks\"\n}";
        pc.write(&format!("{STEAM}/appmanifest_42.acf"), record.as_bytes());
        pc.write_game("Trucks.exe", &soft(MB, 1));
        pc.write_game("data/world.pak", &soft(40 * MB, 2));
        pc.write_game("data/sounds.pak", &soft(3 * MB, 3));
        pc
    }

    fn write(&self, path: &str, bytes: &[u8]) -> PathBuf {
        let full: PathBuf = self.folder.path().join(path).components().collect();
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(&full, bytes).unwrap();
        full
    }

    fn write_game(&self, path: &str, bytes: &[u8]) -> PathBuf {
        self.write(&format!("{STEAM}/common/Trucks/{path}"), bytes)
    }

    fn pc(&self) -> Pc {
        Pc::pretend(self.folder.path())
    }

    fn check(&self) -> Report {
        check(&self.pc(), &Progress::default()).unwrap()
    }

    fn game(&self) -> Game {
        self.check().games.into_iter().find(|g| g.name == "Space Truckers").expect("the game is found")
    }

    fn look(&self) -> Look {
        look(&self.pc(), &self.game(), &Progress::default())
    }

    fn resize(&self, smaller: bool) -> Resized {
        resize(&self.pc(), &self.game(), smaller, None, &Progress::default())
    }

    /// What's in every file on the PC, and when it was changed.
    fn everything(&self) -> BTreeMap<PathBuf, (Vec<u8>, SystemTime)> {
        let mut out = BTreeMap::new();
        let mut folders = vec![self.folder.path().to_path_buf()];
        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(folder).unwrap().flatten() {
                if entry.file_type().unwrap().is_dir() {
                    folders.push(entry.path());
                } else {
                    let modified = entry.metadata().unwrap().modified().unwrap();
                    out.insert(entry.path(), (fs::read(entry.path()).unwrap(), modified));
                }
            }
        }
        out
    }

    /// Checks that the game is refused for this reason and that no file on the PC got smaller.
    fn refuses(&self, why: Unfit) {
        assert_eq!(self.look().refused, Some(why));
        let resized = self.resize(true);
        assert_eq!((resized.refused, resized.saved), (Some(why), 0));
        for path in self.everything().keys() {
            assert_eq!(on_disk(path), fs::metadata(path).unwrap().len(), "{path:?}");
        }
    }
}

/// Half noise and half pattern, so it packs well but not perfectly.
fn soft(size: usize, seed: u64) -> Vec<u8> {
    let noise = hard(size, seed);
    noise.iter().enumerate().map(|(i, n)| if i % 64 < 32 { *n } else { (i % 7) as u8 }).collect()
}

/// Noise, which can't be packed. The same megabyte over and over, but Windows never looks back that far.
fn hard(size: usize, seed: u64) -> Vec<u8> {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let next = |_| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 32) as u8
    };
    let once: Vec<u8> = (0..size.min(MB)).map(next).collect();
    once.iter().copied().cycle().take(size).collect()
}

fn on_disk(path: &Path) -> u64 {
    let name: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut high = 0;
    // SAFETY: the path ends with a zero and `high` outlives the call.
    let low = unsafe { GetCompressedFileSizeW(name.as_ptr(), &mut high) };
    u64::from(high) << 32 | u64::from(low)
}

fn is_smaller(path: &Path) -> bool {
    on_disk(path) < fs::metadata(path).unwrap().len()
}

/// Real Windows can do this. What copies Windows, for trying things on other systems, can't.
fn can_shrink() -> bool {
    let is_real = std::env::var_os("WINELOADER").is_none() && std::env::var_os("WINEPREFIX").is_none();
    assert!(is_real || std::env::var_os("GITHUB_ACTIONS").is_none(), "this has to run on real Windows");
    is_real
}

fn icacls(path: &Path, what: &[&str]) {
    let done = Command::new("icacls").arg(path).args(what).output().unwrap();
    assert!(done.status.success(), "{done:?}");
}

#[test]
fn a_game_gets_smaller_and_big_again_and_stays_the_same_inside() {
    if !can_shrink() {
        return;
    }
    let pc = MadeUp::new();
    let world = pc.write_game("data/world.pak", &soft(40 * MB, 2));
    let old = SystemTime::now() - Duration::from_secs(400 * 86400);
    OpenOptions::new().write(true).open(&world).unwrap().set_times(FileTimes::new().set_modified(old)).unwrap();
    let before = (pc.everything(), pc.check());

    let resized = pc.resize(true);
    assert_eq!((resized.refused, resized.failed, resized.denied, resized.in_use, resized.no_room), (None, 0, 0, 0, 0), "{resized:?}");
    assert!(resized.saved > 8 * MB as u64, "{resized:?}");
    assert!(is_smaller(&world));
    assert!(pc.everything() == before.0, "contents, names and dates stay");

    // A check afterwards still sees all of it, and says what it takes up now.
    let after = pc.check();
    assert_eq!(after.scanned_files, before.1.scanned_files);
    assert_eq!(after.scanned_bytes, before.1.scanned_bytes);
    let game = pc.game();
    assert_eq!(game.saved, resized.saved);
    assert_eq!(game.size + game.saved, before.1.games[0].size);

    let again = pc.resize(true);
    assert_eq!((again.before, again.saved, again.failed), (resized.saved, resized.saved, 0), "a second time changes nothing");

    let grown = pc.resize(false);
    assert_eq!((grown.refused, grown.before, grown.saved, grown.failed), (None, resized.saved, 0, 0), "{grown:?}");
    assert!(!is_smaller(&world));
    assert!(pc.everything() == before.0, "contents, names and dates stay");
}

#[test]
fn the_estimate_comes_close_and_only_reads() {
    if !can_shrink() {
        return;
    }
    let pc = MadeUp::new();
    pc.write_game("data/videos.pak", &hard(12 * MB, 9));
    let before = pc.everything();
    let look = pc.look();
    assert_eq!((look.refused, look.saved), (None, 0));
    assert!(pc.everything() == before);
    let saved = pc.resize(true).saved;
    assert!(look.could.abs_diff(saved) < saved / 7, "expected {} and got {saved}", look.could);
    let after = pc.look();
    assert_eq!(after.saved, saved);
    assert!(after.could < saved / 20, "nothing more to gain: {after:?}");
}

#[test]
fn programs_saves_and_small_files_stay_as_they_are() {
    if !can_shrink() {
        return;
    }
    let pc = MadeUp::new();
    let kept = [
        pc.write_game("Trucks.exe", &soft(2 * MB, 4)),
        pc.write_game("engine.dll", &soft(2 * MB, 5)),
        pc.write_game("slot1.sav", &soft(2 * MB, 6)),
        pc.write_game("SaveGames/world1.dat", &soft(2 * MB, 7)),
        pc.write_game("settings.ini", &soft(8 * 1024, 8)),
        pc.write_game("data/videos.pak", &hard(2 * MB, 9)),
        // Not in the game's folder.
        pc.write(&format!("{STEAM}/common/Trucks 2/data.pak"), &soft(2 * MB, 10)),
        pc.write("C/Users/Sam/Documents/thesis.bin", &soft(2 * MB, 11)),
    ];
    let resized = pc.resize(true);
    assert!(resized.saved > 0 && resized.failed == 0, "{resized:?}");
    for path in kept {
        assert!(!is_smaller(&path), "{path:?}");
    }
}

#[test]
fn games_that_could_get_into_trouble_are_left_alone() {
    for (file, why) in [
        ("EasyAntiCheat/settings.json", Unfit::AntiCheat),
        ("bin/BattlEye/BEService_x64.exe", Unfit::AntiCheat),
        ("bin/guard.sys", Unfit::AntiCheat),
        ("bin/dstorage.dll", Unfit::DirectStorage),
    ] {
        let pc = MadeUp::new();
        pc.write_game(file, b"x");
        pc.refuses(why);
    }
}

#[test]
fn a_game_no_launcher_knows_is_left_alone() {
    let pc = MadeUp::new();
    let loose = pc.folder.path().join("D/Games/Castle Quest/data.pak");
    fs::create_dir_all(loose.parent().unwrap()).unwrap();
    // A big file that takes up nothing, as only its size matters here.
    let file = File::create(&loose).unwrap();
    file.set_len(300 * MB as u64).unwrap();
    drop(file);
    let mut report = pc.check();
    let game = report.games.iter().find(|g| g.name == "Castle Quest").unwrap().id;
    let resized = report.resize(&pc.pc(), game, true, None, &Progress::default()).unwrap();
    assert_eq!(resized.refused, Some(Unfit::NoLauncher));
}

/// The itch app and Battle.net keep their records in files, so they can be made up here.
#[test]
fn games_of_launchers_that_may_mind_are_left_alone() {
    let pc = MadeUp::new();
    let itch = "C/Users/Sam/AppData/Roaming/itch/apps/short-hike";
    pc.write(&format!("{itch}/.itch/receipt.json.gz"), b"");
    pc.write(&format!("{itch}/data.pak"), &soft(40 * MB, 4));
    let warcraft = pc.write("D/World of Warcraft/data.pak", &soft(40 * MB, 5)).parent().unwrap().to_string_lossy().into_owned();
    let field = |number: u8, value: &[u8]| [&[number << 3 | 2, value.len() as u8 | 128, (value.len() >> 7) as u8], value].concat();
    pc.write("C/ProgramData/Battle.net/Agent/product.db", &field(1, &[field(2, b"wow"), field(3, &field(1, warcraft.as_bytes()))].concat()));

    let mut report = pc.check();
    for (name, why) in [("short hike", Unfit::NotSure), ("World of Warcraft", Unfit::AntiCheat)] {
        let game = report.games.iter().find(|g| g.name == name).unwrap_or_else(|| panic!("no {name}")).id;
        let resized = report.resize(&pc.pc(), game, true, None, &Progress::default()).unwrap();
        assert_eq!((resized.refused, resized.saved), (Some(why), 0), "{name}");
    }
}

#[test]
fn a_game_uninstalled_since_the_check_is_left_alone() {
    let pc = MadeUp::new();
    let game = pc.game();
    fs::remove_file(pc.folder.path().join(format!("{STEAM}/appmanifest_42.acf"))).unwrap();
    assert_eq!(resize(&pc.pc(), &game, true, None, &Progress::default()).refused, Some(Unfit::Changed));
}

#[test]
fn links_are_never_followed() {
    if !can_shrink() {
        return;
    }
    let link = |at: &Path, to: &Path| {
        let made = Command::new("cmd").args(["/c", "mklink", "/J"]).arg(at).arg(to).output().unwrap();
        assert!(made.status.success(), "{made:?}");
    };
    let pc = MadeUp::new();
    let mine = pc.write("C/Users/Sam/Documents/work/film.bin", &soft(2 * MB, 12));
    let game = pc.game();
    link(&game.path.join("mods"), mine.parent().unwrap());
    assert!(pc.resize(true).saved > 0);
    assert!(!is_smaller(&mine), "a link inside the game");

    // The whole game is swapped for a link after the check.
    fs::rename(&game.path, game.path.with_file_name("Moved")).unwrap();
    link(&game.path, mine.parent().unwrap());
    assert_eq!(resize(&pc.pc(), &game, true, None, &Progress::default()).refused, Some(Unfit::Changed));
    assert!(!is_smaller(&mine), "a link in place of the game");
}

#[test]
fn a_running_game_is_left_alone() {
    let pc = MadeUp::new();
    let system = std::env::var_os("SystemRoot").unwrap();
    let program = pc.game().path.join("Trucks.exe");
    fs::copy(Path::new(&system).join("System32/ping.exe"), &program).unwrap();
    let mut game = Command::new(&program).args(["-n", "30", "127.0.0.1"]).stdout(Stdio::null()).spawn().unwrap();
    let refused = std::panic::catch_unwind(|| pc.refuses(Unfit::Open));
    game.kill().unwrap();
    game.wait().unwrap();
    refused.unwrap();
}

/// Making many games smaller takes a while, so it waits until somebody is done playing.
#[test]
fn with_patience_it_waits_until_games_are_closed() {
    let pc = MadeUp::new();
    let system = std::env::var_os("SystemRoot").unwrap();
    let ping = Path::new(&system).join("System32/ping.exe");
    let here = pc.game();
    fs::copy(&ping, here.path.join("Trucks.exe")).unwrap();
    // Another one that's on the list.
    let other = pc.write("D/Other/Other.exe", b"").parent().unwrap().to_path_buf();
    fs::copy(&ping, other.join("Other.exe")).unwrap();
    for program in [here.path.join("Trucks.exe"), other.join("Other.exe")] {
        let mut playing = Command::new(&program).args(["-n", "60", "127.0.0.1"]).stdout(Stdio::null()).spawn().unwrap();
        let progress = Progress::default();
        let (waited, resized) = std::thread::scope(|s| {
            let job = s.spawn(|| resize(&pc.pc(), &here, true, Some(std::slice::from_ref(&other)), &progress));
            std::thread::sleep(Duration::from_secs(3));
            let waited = progress.waiting.load(Relaxed) && progress.files.load(Relaxed) == 0 && !job.is_finished();
            playing.kill().unwrap();
            playing.wait().unwrap();
            (waited, job.join().unwrap())
        });
        assert!(waited, "{program:?}");
        assert_ne!(resized.refused, Some(Unfit::Open));
        assert!(!progress.waiting.load(Relaxed));
        if can_shrink() {
            assert!(resized.saved > 0 && resized.refused.is_none(), "{resized:?}");
        }

        // Stopping doesn't wait for the game.
        let mut playing = Command::new(&program).args(["-n", "60", "127.0.0.1"]).stdout(Stdio::null()).spawn().unwrap();
        let progress = Progress::default();
        progress.cancel();
        let before = pc.game().saved;
        let resized = resize(&pc.pc(), &here, true, Some(std::slice::from_ref(&other)), &progress);
        playing.kill().unwrap();
        playing.wait().unwrap();
        assert_eq!((resized.refused, resized.before, resized.saved), (None, before, before));
    }
}

#[test]
fn a_file_being_written_is_skipped_and_the_rest_goes_on() {
    if !can_shrink() {
        return;
    }
    let pc = MadeUp::new();
    let sounds = pc.write_game("data/sounds.pak", &soft(3 * MB, 3));
    let writing = OpenOptions::new().write(true).open(&sounds).unwrap();
    let resized = pc.resize(true);
    assert_eq!((resized.refused, resized.in_use, resized.failed), (None, 3 * MB as u64, 0), "{resized:?}");
    assert!(resized.saved > 0 && !is_smaller(&sounds));
    drop(writing);
}

#[test]
fn a_file_being_read_is_no_problem_for_anyone() {
    if !can_shrink() {
        return;
    }
    let pc = MadeUp::new();
    let bytes = soft(3 * MB, 3);
    let sounds = pc.write_game("data/sounds.pak", &bytes);
    let reading = File::open(&sounds).unwrap();
    let read = || {
        let mut now = vec![0; bytes.len()];
        assert_eq!(reading.seek_read(&mut now, 0).unwrap(), bytes.len());
        assert!(now == bytes);
    };
    for smaller in [true, false] {
        let resized = pc.resize(smaller);
        assert_eq!(resized.refused, None);
        read();
    }
}

#[test]
fn a_game_can_go_on_changing_its_files() {
    if !can_shrink() {
        return;
    }
    let pc = MadeUp::new();
    let mut bytes = soft(3 * MB, 3);
    let sounds = pc.write_game("data/sounds.pak", &bytes);
    assert!(pc.resize(true).saved > 0);
    let mut file = OpenOptions::new().write(true).open(&sounds).unwrap();
    file.seek(SeekFrom::Start(100_000)).unwrap();
    file.write_all(b"patched").unwrap();
    drop(file);
    bytes[100_000..100_007].copy_from_slice(b"patched");
    assert!(fs::read(&sounds).unwrap() == bytes);
    assert_eq!(pc.resize(false).saved, 0);
    assert!(fs::read(&sounds).unwrap() == bytes);
}

#[test]
fn a_folder_only_administrators_may_change_is_refused() {
    if !can_shrink() {
        return;
    }
    let pc = MadeUp::new();
    let game = pc.game().path;
    // Takes away the right to change anything in there, as in Program Files.
    let me = std::env::var("USERNAME").unwrap();
    icacls(&game, &["/deny", &format!("{me}:(OI)(CI)(WD,AD,WA,WEA)")]);
    let refused = std::panic::catch_unwind(|| pc.refuses(Unfit::Rights));
    icacls(&game, &["/remove:d", &me, "/T"]);
    refused.unwrap();
}

#[test]
fn stopping_leaves_every_file_whole() {
    if !can_shrink() {
        return;
    }
    let pc = MadeUp::new();
    for i in 0..60 {
        pc.write_game(&format!("data/part{i}.pak"), &soft(MB, 20 + i));
    }
    let before = pc.everything();
    let game = pc.game();
    let progress = Progress::default();
    let resized = std::thread::scope(|s| {
        s.spawn(|| {
            while progress.files.load(Relaxed) == 0 {
                std::hint::spin_loop();
            }
            progress.cancel();
        });
        resize(&pc.pc(), &game, true, None, &progress)
    });
    assert!(resized.saved > 0, "what was done stays done");
    assert!(progress.files.load(Relaxed) < 62, "it stopped");
    assert!(pc.everything() == before);
}

#[test]
fn a_pause_waits_between_two_files() {
    if !can_shrink() {
        return;
    }
    let pc = MadeUp::new();
    for i in 0..60 {
        pc.write_game(&format!("data/part{i}.pak"), &soft(MB, 20 + i));
    }
    let before = pc.everything();
    let game = pc.game();
    let progress = Progress::default();
    let resized = std::thread::scope(|s| {
        s.spawn(|| {
            while progress.files.load(Relaxed) == 0 {
                std::hint::spin_loop();
            }
            progress.pause(true);
            // What was being worked on gets finished.
            std::thread::sleep(Duration::from_secs(1));
            let done = progress.files.load(Relaxed);
            std::thread::sleep(Duration::from_secs(1));
            let still = progress.files.load(Relaxed);
            // Goes on before it can fail, or the other side would wait for ever.
            progress.pause(false);
            assert_eq!(done, still, "nothing happens meanwhile");
            assert!(done < 62, "it paused");
        });
        resize(&pc.pc(), &game, true, None, &progress)
    });
    assert_eq!((resized.refused, resized.failed, progress.files.load(Relaxed)), (None, 0, 62), "it finished: {resized:?}");
    assert!(pc.everything() == before);
}

/// An update brings its files at full size.
#[test]
fn only_what_an_update_brought_is_counted_and_done_again() {
    if !can_shrink() {
        return;
    }
    let pc = MadeUp::new();
    let first = pc.resize(true).saved;
    let new = pc.write_game("data/update.pak", &soft(20 * MB, 30));
    let look = pc.look();
    assert_eq!(look.saved, first);
    assert!(look.could > 4 * MB as u64 && look.could < 20 * MB as u64, "{look:?}");
    let again = pc.resize(true);
    assert_eq!(again.before, first);
    assert!(again.saved > first && is_smaller(&new), "{again:?}");
    assert!(pc.look().could < look.could / 10);
}

/// Not a test of its own: the next one runs it as a program that's ended halfway.
#[test]
#[ignore = "only runs as part of another test"]
fn shrinks_until_it_is_ended() {
    let Some(folder) = std::env::var_os("SHRINK_THIS") else { return };
    let pc = Pc::pretend(Path::new(&folder));
    let game = check(&pc, &Progress::default()).unwrap().games.remove(0);
    println!("started");
    resize(&pc, &game, true, None, &Progress::default());
}

#[test]
fn being_ended_halfway_leaves_every_file_whole() {
    if !can_shrink() {
        return;
    }
    let pc = MadeUp::new();
    let big = pc.write_game("data/huge.pak", &soft(200 * MB, 90));
    let before = pc.everything();
    for wait in [20, 150, 400] {
        let mut other = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "shrinks_until_it_is_ended", "--ignored", "--nocapture"])
            .env("SHRINK_THIS", pc.folder.path())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut said = std::io::BufReader::new(other.stdout.take().unwrap());
        let mut line = String::new();
        while !line.contains("started") {
            line.clear();
            assert!(std::io::BufRead::read_line(&mut said, &mut line).unwrap() > 0, "it didn't start");
        }
        std::thread::sleep(Duration::from_millis(wait));
        other.kill().unwrap();
        other.wait().unwrap();
        assert!(pc.everything() == before, "ended after {wait} ms");
    }
    // And it can still go on afterwards.
    let resized = pc.resize(true);
    assert_eq!((resized.refused, resized.failed), (None, 0), "{resized:?}");
    assert!(is_smaller(&big) && pc.everything() == before);
}

#[test]
fn opening_a_file_for_this_keeps_writers_out() {
    // The engine opens files like this, so a launcher that's updating a game wins.
    let pc = MadeUp::new();
    let sounds = pc.write_game("data/sounds.pak", &soft(MB, 3));
    let _held = OpenOptions::new().read(true).share_mode(1).open(&sounds).unwrap();
    assert!(OpenOptions::new().write(true).open(&sounds).is_err());
    assert!(File::open(&sounds).is_ok());
}
