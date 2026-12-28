//! Moves games between the drives of a made-up PC, breaks that off at every step, and checks that a whole copy is
//! always where the launcher looks.

use cleanup_core::moving::{mend, tidy_up, Leftover, Moved, Stays, TRIP};
use cleanup_core::pc::Pc;
use cleanup_core::places::straight;
use cleanup_core::scan::Progress;
use cleanup_core::{check, Report};
use std::collections::BTreeMap;
use std::fs::{self, File, FileTimes};
use std::io::{Seek, SeekFrom, Write};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, SystemTime};

const MB: usize = 1024 * 1024;
const EPIC: &str = "C/Epic/Sky Islands";
const LOOSE: &str = "C/Stuff/Games/Old Racer";
const STEPS: std::ops::RangeInclusive<u8> = 1..=7;

type Files = BTreeMap<PathBuf, (Vec<u8>, SystemTime)>;

struct MadeUp {
    folder: tempfile::TempDir,
}

impl MadeUp {
    /// A PC with three drives and a game from Epic on the first.
    fn new() -> Self {
        let pc = MadeUp { folder: tempfile::tempdir().unwrap() };
        for f in ["C/Windows", "C/Users/Sam/Documents", "C/Users/Sam/AppData/Local", "D", "E"] {
            fs::create_dir_all(pc.at(f)).unwrap();
        }
        let place = pc.at(EPIC).components().collect::<PathBuf>().to_string_lossy().replace('\\', "\\\\");
        let record = format!("{{\"DisplayName\": \"Sky Islands\", \"InstallLocation\": \"{place}\"}}");
        pc.write("C/ProgramData/Epic/EpicGamesLauncher/Data/Manifests/1.item", record.as_bytes());
        pc.write(&format!("{EPIC}/Islands.exe"), b"program");
        pc.write(&format!("{EPIC}/empty/nothing.txt"), b"");
        // More than is read at once, and exactly as much.
        pc.write(&format!("{EPIC}/data/world.pak"), &noise(5 * MB + 12_345, 1));
        pc.write(&format!("{EPIC}/data/exact.pak"), &noise(MB, 2));
        // A check doesn't list games that are too small. This one takes up nothing here.
        File::create(pc.at(EPIC).join("data/video.pak")).unwrap().set_len(40 * MB as u64).unwrap();
        pc.write(&format!("{EPIC}/data/deep/er/{}.txt", "long name ".repeat(12)), b"hello");
        pc.write(&format!("{EPIC}/saves/slot1.sav"), b"my island");
        fs::create_dir_all(pc.at(EPIC).join("really empty")).unwrap();
        let old = SystemTime::now() - Duration::from_secs(400 * 86400);
        File::options().write(true).open(pc.at(EPIC).join("data/world.pak")).unwrap().set_times(FileTimes::new().set_modified(old)).unwrap();
        pc
    }

    fn at(&self, path: &str) -> PathBuf {
        straight(self.folder.path()).unwrap().join(path).components().collect()
    }

    fn write(&self, path: &str, bytes: &[u8]) -> PathBuf {
        let full = self.at(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(&full, bytes).unwrap();
        full
    }

    fn pc(&self) -> Pc {
        Pc::pretend(self.folder.path())
    }

    fn check(&self) -> Report {
        check(&self.pc(), &Progress::default()).unwrap()
    }

    /// Next to the PC, as the app keeps it.
    fn note(&self) -> PathBuf {
        self.at("moving.json")
    }

    fn move_to(&self, drive: &str) -> Moved {
        self.move_watched(drive, &Progress::default())
    }

    fn move_watched(&self, drive: &str, progress: &Progress) -> Moved {
        self.move_named("Sky Islands", drive, progress)
    }

    fn move_named(&self, name: &str, drive: &str, progress: &Progress) -> Moved {
        let mut report = self.check();
        let game = report.games.iter().find(|g| g.name == name).expect("the game is found").id;
        let drive = report.drives.iter().position(|d| d.path == self.at(drive)).unwrap();
        let moved = report.move_game(&self.pc(), game, drive, &self.note(), progress).unwrap();
        if let Some(to) = &moved.to {
            let game = report.games.iter().find(|g| g.id == game).unwrap();
            let again = self.check().games.into_iter().find(|g| g.name == name).expect("a new check finds it too");
            assert_eq!((&game.path, game.size), (to, again.size));
            assert_eq!(&again.path, to);
        }
        moved
    }

    /// Adds a game that no launcher knows.
    fn with_loose(self) -> Self {
        self.write(&format!("{LOOSE}/Racer.exe"), b"program");
        self.write(&format!("{LOOSE}/saves/lap.sav"), b"my best lap");
        self.write(&format!("{LOOSE}/tracks.pak"), &noise(2 * MB + 7, 5));
        // Smaller folders aren't taken for games. This takes up nothing here.
        File::create(self.at(LOOSE).join("video.pak")).unwrap().set_len(201 * MB as u64).unwrap();
        self
    }

    fn move_loose(&self, drive: &str) -> Moved {
        self.move_named("Old Racer", drive, &Progress::default())
    }

    /// The game the way its launcher finds it.
    fn game(&self) -> Files {
        files(&self.at(EPIC))
    }

    /// Everything on the PC, links not followed, without the note.
    fn everything(&self) -> Files {
        let mut all = files(self.folder.path());
        all.retain(|path, _| path != Path::new("moving.json"));
        all
    }
}

/// What's in every file below a folder, with its date. Folders count too, with a slash. Links are only named.
fn files(root: &Path) -> Files {
    let mut out = BTreeMap::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).unwrap().flatten() {
            let name = entry.path().strip_prefix(root).unwrap().to_path_buf();
            let meta = entry.metadata().unwrap();
            if cleanup_core::scan::is_link(&meta) {
                out.insert(name, (b"link".to_vec(), SystemTime::UNIX_EPOCH));
            } else if meta.is_dir() {
                out.insert(name.join("folder"), (Vec::new(), SystemTime::UNIX_EPOCH));
                folders.push(entry.path());
            } else {
                // The biggest ones are empty and would fill the memory.
                let inside = if meta.len() > 200 * MB as u64 { meta.len().to_string().into_bytes() } else { fs::read(entry.path()).unwrap() };
                out.insert(name, (inside, meta.modified().unwrap()));
            }
        }
    }
    out
}

fn noise(size: usize, seed: u64) -> Vec<u8> {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let next = |_| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 32) as u8
    };
    (0..size).map(next).collect()
}

fn is_link(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| cleanup_core::scan::is_link(&meta))
}

/// Makes the next move on this thread fail or break off at a step.
fn trip(step: u8, is_crash: bool) -> Unset {
    TRIP.set(Some((step, is_crash)));
    Unset
}

struct Unset;

impl Drop for Unset {
    fn drop(&mut self) {
        TRIP.set(None);
    }
}

/// Real Windows has these links. What copies Windows, for trying things on other systems, may not.
fn has_links() -> bool {
    if cfg!(not(windows)) {
        return true;
    }
    let is_real = std::env::var_os("WINELOADER").is_none() && std::env::var_os("WINEPREFIX").is_none();
    assert!(is_real || std::env::var_os("GITHUB_ACTIONS").is_none(), "this has to run on real Windows");
    is_real
}

fn done(to: PathBuf) -> Moved {
    Moved { to: Some(to), ..Moved::default() }
}

fn refused(why: Stays) -> Option<Stays> {
    Some(why)
}

#[test]
fn a_game_moves_and_its_launcher_still_finds_it() {
    if !has_links() {
        return;
    }
    let pc = MadeUp::new();
    let before = pc.game();
    let progress = Progress::default();
    assert_eq!(pc.move_watched("D", &progress), done(pc.at("D/Games/Sky Islands")));
    assert!(is_link(&pc.at(EPIC)));
    assert!(pc.game() == before, "the same files with the same dates, through the link");
    assert!(files(&pc.at("D/Games/Sky Islands")) == before);
    assert_eq!(progress.bytes.load(Relaxed), progress.total.load(Relaxed));
    assert!(!pc.note().exists());
    let names: Vec<_> = fs::read_dir(pc.at("C/Epic")).unwrap().chain(fs::read_dir(pc.at("D/Games")).unwrap()).map(|e| e.unwrap().file_name()).collect();
    assert_eq!(names, ["Sky Islands", "Sky Islands"], "nothing else stays behind");

    // On to a third drive. The link leads there then.
    assert_eq!(pc.move_to("E"), done(pc.at("E/Games/Sky Islands")));
    assert!(is_link(&pc.at(EPIC)) && pc.game() == before);
    assert!(!pc.at("D/Games/Sky Islands").exists());

    // And back, to exactly where it was, without a link.
    assert_eq!(pc.move_to("C"), done(pc.at(EPIC)));
    assert!(!is_link(&pc.at(EPIC)) && pc.game() == before);
    assert!(!pc.at("E/Games/Sky Islands").exists());
    assert!(!pc.note().exists());
}

#[test]
fn a_mistake_at_any_step_leaves_everything_as_it_was() {
    let pc = MadeUp::new();
    let steps = |pc: &MadeUp, drive: &str| {
        let before = pc.everything();
        for step in STEPS.filter(|s| *s < 7) {
            let _unset = trip(step, false);
            let moved = pc.move_to(drive);
            assert_eq!((moved.refused, moved.to, moved.is_stopped), (refused(Stays::Failed), None, false), "step {step}");
            assert_eq!(moved.troubles.len(), 1);
            let mut after = pc.everything();
            after.remove(Path::new(&format!("{drive}/Games/folder")));
            assert!(after == without_games(&before, drive), "step {step} to {drive}");
            assert!(!pc.note().exists(), "step {step}");
        }
    };
    if !has_links() {
        // Without links it always fails, just before the end. That's a mistake too.
        let before = pc.game();
        assert_eq!(pc.move_to("D").refused, refused(Stays::Failed));
        assert!(pc.game() == before && !pc.note().exists() && files(&pc.at("D/Games")).is_empty());
    }
    steps(&pc, "D");
    if has_links() {
        assert!(pc.move_to("D").to.is_some());
        steps(&pc, "E");
        steps(&pc, "C");
    }
}

/// The folder for games stays once it's made, so it doesn't count.
fn without_games(all: &Files, drive: &str) -> Files {
    let mut all = all.clone();
    all.remove(Path::new(&format!("{drive}/Games/folder")));
    all
}

#[test]
fn a_game_that_could_not_be_put_back_is_put_back_later() {
    // Neither the folders nor, on the way on from a second drive, the link.
    for (step, drive) in [(8, "D"), (8, "E"), (9, "E")] {
        if !has_links() && drive == "E" {
            continue;
        }
        let pc = MadeUp::new();
        let before = pc.game();
        if drive == "E" {
            assert!(pc.move_to("D").to.is_some());
        }
        {
            let _unset = trip(step, false);
            assert_eq!(pc.move_to(drive).refused, refused(Stays::Astray));
            let leftover = mend(&pc.pc(), &pc.note()).unwrap().unwrap();
            assert!(leftover.is_astray && pc.note().exists());
            assert!(tidy_up(&pc.pc(), &pc.note()).is_err(), "nothing goes while it isn't back");
        }
        let leftover = mend(&pc.pc(), &pc.note()).unwrap();
        assert!(pc.game() == before, "step {step} to {drive}");
        assert_eq!(leftover.is_some(), step == 8);
        assert_eq!(tidy_up(&pc.pc(), &pc.note()).unwrap(), 0);
        assert!(pc.game() == before && !pc.note().exists());
    }
}

#[test]
fn a_pc_that_goes_off_at_any_step_has_the_game_when_it_is_back() {
    for step in STEPS {
        // From its first place, on from there, and back.
        for (n, drive) in ["D", "E", "C"].into_iter().enumerate() {
            if !has_links() && (n > 0 || step == 7) {
                continue;
            }
            let pc = MadeUp::new();
            let before = pc.game();
            if n > 0 {
                assert!(pc.move_to("D").to.is_some());
            }
            {
                let _unset = trip(step, true);
                assert!(catch_unwind(AssertUnwindSafe(|| pc.move_to(drive))).is_err(), "step {step} is reached");
            }
            assert!(pc.note().exists());

            // Nothing new starts before that's tidied up, and it doesn't break anything either.
            let leftover = mend(&pc.pc(), &pc.note()).unwrap();
            assert!(pc.game() == before, "step {step} to {drive}: the launcher finds the whole game");
            assert_eq!(mend(&pc.pc(), &pc.note()).unwrap(), leftover, "asking twice changes nothing");
            // On the way back there's no link to leave, so then it's in place one step sooner.
            let is_moved = step == 7 || step == 6 && drive == "C";
            if step == 1 {
                assert_eq!(leftover, None, "nothing was there yet");
                assert!(!pc.note().exists());
            } else {
                let Leftover { name, is_moved: moved, .. } = leftover.expect("something to tidy up");
                assert_eq!((name.as_str(), moved), ("Sky Islands", is_moved), "step {step}");
                assert_eq!(pc.move_to(if drive == "E" { "C" } else { "E" }).refused, refused(Stays::Unfinished));
                assert_eq!(tidy_up(&pc.pc(), &pc.note()).unwrap(), 0);
            }
            assert!(!pc.note().exists());
            assert!(pc.game() == before, "step {step} to {drive}: and after tidying up");
            let copies: usize = ["C/Epic", "D/Games", "E/Games"].iter().map(|f| fs::read_dir(pc.at(f)).map_or(0, Iterator::count)).sum();
            let has_link = is_link(&pc.at(EPIC));
            assert_eq!(copies, if has_link { 2 } else { 1 }, "step {step} to {drive}: one copy, and a link if it's elsewhere");

            // And then it works.
            if has_links() {
                let next = if drive == "E" { "C" } else { "E" };
                let moved = pc.move_to(next);
                assert!(moved.to.is_some() && pc.game() == before, "step {step} to {drive}, then {next}: {moved:?}");
            }
        }
    }
}

#[test]
fn stopping_removes_the_unfinished_copy() {
    let pc = MadeUp::new();
    pc.write(&format!("{EPIC}/data/huge.pak"), &noise(60 * MB, 3));
    let before = pc.game();
    // While copying, and while comparing.
    for part in [0, 1] {
        let progress = Progress::default();
        let moved = std::thread::scope(|s| {
            let job = s.spawn(|| pc.move_watched("D", &progress));
            while !job.is_finished() && (progress.total.load(Relaxed) == 0 || progress.bytes.load(Relaxed) <= progress.total.load(Relaxed) / 2 * part) {
                std::hint::spin_loop();
            }
            progress.cancel();
            job.join().unwrap()
        });
        assert_eq!(moved, Moved { is_stopped: true, ..Moved::default() });
        assert!(pc.game() == before && !pc.note().exists() && files(&pc.at("D/Games")).is_empty());
    }
}

#[test]
fn a_damaged_copy_is_noticed() {
    let pc = MadeUp::new();
    pc.write(&format!("{EPIC}/data/huge.pak"), &noise(60 * MB, 3));
    let before = pc.game();
    let copy = pc.at("D/Games/Sky Islands.meltem-new/data/huge.pak");
    let moved = std::thread::scope(|s| {
        let job = s.spawn(|| pc.move_to("D"));
        // One wrong byte at the start, while the rest is still being copied.
        while !fs::metadata(&copy).is_ok_and(|m| m.len() > MB as u64) {
            assert!(!job.is_finished(), "too late");
            std::hint::spin_loop();
        }
        let wrong = [before[Path::new("data/huge.pak")].0[1000] ^ 1];
        let mut file = File::options().write(true).open(&copy).unwrap();
        file.seek(SeekFrom::Start(1000)).unwrap();
        file.write_all(&wrong).unwrap();
        drop(file);
        job.join().unwrap()
    });
    assert_eq!((moved.refused, moved.to), (refused(Stays::Failed), None));
    assert!(pc.game() == before && files(&pc.at("D/Games")).is_empty() && !pc.note().exists());
}

#[test]
fn a_game_that_changes_meanwhile_stays() {
    let pc = MadeUp::new();
    pc.write(&format!("{EPIC}/data/huge.pak"), &noise(60 * MB, 3));
    let progress = Progress::default();
    // Its launcher brings a new file after everything was listed.
    let moved = std::thread::scope(|s| {
        let job = s.spawn(|| pc.move_watched("D", &progress));
        while progress.bytes.load(Relaxed) == 0 {
            assert!(!job.is_finished(), "too late");
            std::hint::spin_loop();
        }
        pc.write(&format!("{EPIC}/update.pak"), b"new");
        job.join().unwrap()
    });
    assert_eq!((moved.refused, moved.to), (refused(Stays::Changed), None));
    assert_eq!(fs::read(pc.at(EPIC).join("update.pak")).unwrap(), b"new");
    assert!(!is_link(&pc.at(EPIC)) && files(&pc.at("D/Games")).is_empty() && !pc.note().exists());
}

#[test]
fn what_could_go_wrong_is_refused_before_anything_happens() {
    let stays = |why, change: &dyn Fn(&MadeUp)| {
        let pc = MadeUp::new();
        change(&pc);
        let before = pc.everything();
        assert_eq!(pc.move_to("D"), Moved { refused: Some(why), ..Moved::default() });
        assert!(pc.everything() == before && !pc.note().exists(), "{why:?}");
    };
    stays(Stays::AntiCheat, &|pc| drop(pc.write(&format!("{EPIC}/EasyAntiCheat/settings.json"), b"x")));
    stays(Stays::AntiCheat, &|pc| drop(pc.write(&format!("{EPIC}/bin/guard.sys"), b"x")));
    // The other drive has 10 GB. This takes up nothing here, as only its size matters.
    stays(Stays::NoRoom, &|pc| {
        let at = pc.write("D/films/long.mkv", b"");
        File::create(at).unwrap().set_len(9 << 30).unwrap();
        File::create(pc.at(EPIC).join("data/big.pak")).unwrap().set_len(1000 << 20).unwrap();
    });

    // To the drive it's on already.
    let pc = MadeUp::new();
    assert_eq!(pc.move_to("C").refused, refused(Stays::Drive));
    // A name that's taken gets a number, and what's there stays as it is.
    let other = pc.write("D/Games/Sky Islands/mine.txt", b"mine");
    if has_links() {
        assert_eq!(pc.move_to("D"), done(pc.at("D/Games/Sky Islands 2")));
    }
    assert_eq!(fs::read(other).unwrap(), b"mine");
}

#[test]
fn a_game_with_a_link_in_it_stays_and_what_it_leads_to_is_never_touched() {
    if !has_links() {
        return;
    }
    let pc = MadeUp::new();
    let mine = pc.write("C/Users/Sam/Documents/work/thesis.doc", b"mine");
    link(&pc.at(EPIC).join("mods"), mine.parent().unwrap());
    assert_eq!(pc.move_to("D").refused, refused(Stays::Special));
    assert_eq!(fs::read(&mine).unwrap(), b"mine");

    // A folder for games that leads somewhere else.
    let pc = MadeUp::new();
    let mine = pc.write("C/Users/Sam/Documents/work/thesis.doc", b"mine");
    link(&pc.at("D/Games"), mine.parent().unwrap());
    assert_eq!(pc.move_to("D").refused, refused(Stays::Special));
    assert_eq!(files(mine.parent().unwrap()).len(), 1);
}

#[test]
fn a_broken_or_foreign_note_removes_nothing() {
    let pc = MadeUp::new();
    let before = pc.everything();
    fs::write(pc.note(), b"{\"name\": \"Sky").unwrap();
    assert_eq!(mend(&pc.pc(), &pc.note()).unwrap(), None);
    assert!(!pc.note().exists());
    // Somebody else's folders in it.
    let mine = pc.at("C/Users/Sam/Documents").to_string_lossy().replace('\\', "\\\\");
    fs::write(pc.note(), format!("{{\"name\":\"x\",\"from\":\"{mine}\",\"old\":\"{mine}\",\"new\":\"{mine}\",\"to\":\"{mine}\",\"place\":\"{mine}\"}}")).unwrap();
    assert_eq!(tidy_up(&pc.pc(), &pc.note()).unwrap(), 0);
    assert!(pc.everything() == before && !pc.note().exists());
}

#[test]
fn a_drive_that_is_not_connected_is_not_forgotten() {
    if !has_links() {
        return;
    }
    let pc = MadeUp::new();
    let before = pc.game();
    assert!(pc.move_to("D").to.is_some());
    {
        let _unset = trip(7, false);
        let moved = pc.move_to("E");
        assert!(moved.to.is_some() && moved.left > 0 && pc.note().exists(), "moved, but the old copy is still there: {moved:?}");
    }
    let away = pc.folder.path().with_extension("away");
    fs::rename(pc.at("D"), &away).unwrap();
    assert_eq!(mend(&pc.pc(), &pc.note()).unwrap(), None);
    assert!(pc.note().exists());
    assert_eq!(pc.move_to("C").refused, refused(Stays::Unfinished));
    fs::rename(&away, pc.at("D")).unwrap();
    let leftover = mend(&pc.pc(), &pc.note()).unwrap().unwrap();
    assert!(leftover.is_moved && leftover.size > 0);
    assert_eq!(tidy_up(&pc.pc(), &pc.note()).unwrap(), 0);
    assert!(!pc.note().exists() && pc.game() == before);

    // Half a copy on a drive that never comes back doesn't stand in the way for ever.
    {
        let _unset = trip(3, true);
        catch_unwind(AssertUnwindSafe(|| pc.move_to("D"))).unwrap_err();
    }
    fs::rename(pc.at("D"), &away).unwrap();
    assert!(pc.move_to("C").to.is_some() && pc.game() == before);
    fs::remove_dir_all(away).unwrap();
}

/// The old copy goes file by file, so whatever somebody put there since is safe.
#[test]
fn a_copy_that_got_mixed_with_something_else_keeps_that() {
    if !has_links() {
        return;
    }
    let pc = MadeUp::new();
    {
        let _unset = trip(7, true);
        catch_unwind(AssertUnwindSafe(|| pc.move_to("D"))).unwrap_err();
    }
    // A link in the old copy: it's not what this app left there any more.
    let mine = pc.write("C/Users/Sam/Documents/work/thesis.doc", b"mine");
    let old = pc.at("C/Epic/Sky Islands.meltem-old");
    link(&old.join("mods"), mine.parent().unwrap());
    assert!(tidy_up(&pc.pc(), &pc.note()).is_err());
    assert!(mine.exists() && old.join("data/world.pak").exists() && pc.note().exists());
}

#[test]
fn a_game_without_a_launcher_moves_on_and_back_to_where_it_was() {
    if !has_links() {
        return;
    }
    let pc = MadeUp::new().with_loose();
    let before = files(&pc.at(LOOSE));
    // Links to other things mustn't be taken for its old place.
    fs::create_dir_all(pc.at("E/Games")).unwrap();
    link(&pc.at("E/Games/Another"), &pc.at(EPIC));
    for drive in ["D", "E"] {
        assert_eq!(pc.move_loose(drive), done(pc.at(drive).join("Games/Old Racer")));
        assert!(is_link(&pc.at(LOOSE)) && files(&pc.at(LOOSE)) == before, "shortcuts still find it");
        assert_eq!(pc.check().games.iter().filter(|g| g.name == "Old Racer").count(), 1, "the link isn't a second game");
    }
    assert!(!pc.at("D/Games/Old Racer").exists());
    assert_eq!(pc.move_loose("C"), done(pc.at(LOOSE)));
    assert!(!is_link(&pc.at(LOOSE)) && files(&pc.at(LOOSE)) == before);
    assert!(!pc.at("E/Games/Old Racer").exists() && is_link(&pc.at("E/Games/Another")) && !pc.note().exists());
}

#[test]
fn a_cut_off_move_of_a_game_without_a_launcher_loses_nothing() {
    // The copy is there, the old one is aside, the link stands, and before the old one goes.
    for (step, drive) in [(3, "D"), (5, "D"), (6, "D"), (7, "D"), (5, "E"), (6, "C")] {
        if !has_links() && (step > 5 || drive != "D") {
            continue;
        }
        let pc = MadeUp::new().with_loose();
        let before = files(&pc.at(LOOSE));
        if drive != "D" {
            assert!(pc.move_loose("D").to.is_some());
        }
        {
            let _unset = trip(step, true);
            assert!(catch_unwind(AssertUnwindSafe(|| pc.move_loose(drive))).is_err(), "step {step} is reached");
        }
        mend(&pc.pc(), &pc.note()).unwrap().expect("something to tidy up");
        assert!(files(&pc.at(LOOSE)) == before, "step {step} to {drive}");
        let names: Vec<_> = pc.check().games.into_iter().map(|g| g.name).filter(|n| n != "Sky Islands").collect();
        assert_eq!(names, ["Old Racer"], "what's left over isn't a game");
        assert_eq!(tidy_up(&pc.pc(), &pc.note()).unwrap(), 0);
        assert!(files(&pc.at(LOOSE)) == before && !pc.note().exists());
    }
}

#[test]
fn a_game_without_a_launcher_is_refused_like_the_others() {
    let pc = MadeUp::new().with_loose();
    pc.write(&format!("{LOOSE}/bin/guard.sys"), b"x");
    let before = pc.everything();
    assert_eq!(pc.move_loose("D").refused, refused(Stays::AntiCheat));
    assert!(pc.everything() == before);

    // Nobody can move a folder by calling it a game.
    let pc = MadeUp::new().with_loose();
    let mut report = pc.check();
    pc.write("C/Users/Sam/Documents/work/thesis.doc", b"mine");
    let game = report.games.iter_mut().find(|g| g.name == "Old Racer").unwrap();
    (game.path, game.size) = (pc.at("C/Users/Sam/Documents/work"), 4);
    let (id, to) = (game.id, report.drives.iter().position(|d| d.path == pc.at("D")).unwrap());
    let before = pc.everything();
    let moved = report.move_game(&pc.pc(), id, to, &pc.note(), &Progress::default()).unwrap();
    assert_eq!(moved.refused, refused(Stays::Changed));
    assert!(pc.everything() == before && !pc.note().exists());
}

#[test]
fn a_file_put_into_the_old_copy_later_stays() {
    if !has_links() {
        return;
    }
    let pc = MadeUp::new();
    let before = pc.game();
    {
        let _unset = trip(7, true);
        catch_unwind(AssertUnwindSafe(|| pc.move_to("D"))).unwrap_err();
    }
    std::thread::sleep(Duration::from_millis(50));
    let mine = pc.write("C/Epic/Sky Islands.meltem-old/data/mine.txt", b"mine");
    tidy_up(&pc.pc(), &pc.note()).unwrap();
    assert_eq!(fs::read(&mine).unwrap(), b"mine");
    assert_eq!(files(&pc.at("C/Epic/Sky Islands.meltem-old")).len(), 2, "that file, and the folder it's in");
    assert!(pc.game() == before);
}

#[cfg(windows)]
fn link(at: &Path, to: &Path) {
    let made = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(at).arg(to).output().unwrap();
    assert!(made.status.success(), "{made:?}");
}

#[cfg(not(windows))]
fn link(at: &Path, to: &Path) {
    std::os::unix::fs::symlink(to, at).unwrap();
}

#[cfg(windows)]
mod on_windows {
    use super::*;
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    use std::process::{Command, Stdio};

    #[test]
    fn a_running_game_stays() {
        let pc = MadeUp::new();
        let program = pc.at(EPIC).join("Islands.exe");
        fs::copy(Path::new(&std::env::var_os("SystemRoot").unwrap()).join("System32/ping.exe"), &program).unwrap();
        let mut game = Command::new(&program).args(["-n", "30", "127.0.0.1"]).stdout(Stdio::null()).spawn().unwrap();
        let moved = catch_unwind(AssertUnwindSafe(|| pc.move_to("D")));
        game.kill().unwrap();
        game.wait().unwrap();
        assert_eq!(moved.unwrap(), Moved { refused: Some(Stays::Open), ..Moved::default() });
    }

    #[test]
    fn a_game_with_an_open_file_stays() {
        let pc = MadeUp::new();
        let before = pc.everything();
        // Opened like most programs do: others may read, but not remove it.
        let open = File::options().read(true).share_mode(1).open(pc.at(EPIC).join("data/world.pak")).unwrap();
        assert_eq!(pc.move_to("D").refused, refused(Stays::InUse));
        drop(open);
        assert!(without_games(&pc.everything(), "D") == before && !pc.note().exists());
    }

    #[test]
    fn read_only_and_hidden_files_come_along_and_go() {
        const READ_ONLY_AND_HIDDEN: u32 = 1 | 2;
        let pc = MadeUp::new();
        let file = pc.at(EPIC).join("data/exact.pak");
        let done = Command::new("attrib").args(["+r", "+h"]).arg(&file).status().unwrap();
        if !done.success() || fs::metadata(&file).unwrap().file_attributes() & 3 != READ_ONLY_AND_HIDDEN || !has_links() {
            return;
        }
        let before = pc.game();
        let moved = pc.move_to("D");
        assert_eq!((moved.left, moved.to.is_some()), (0, true), "{moved:?}");
        assert!(pc.game() == before);
        assert_eq!(fs::metadata(&file).unwrap().file_attributes() & 3, READ_ONLY_AND_HIDDEN);
    }

    /// A second window of the app mustn't take a move that's going on for one that was cut off.
    #[test]
    fn a_note_in_use_is_left_alone() {
        let pc = MadeUp::new();
        fs::write(pc.note(), b"half").unwrap();
        let held = File::options().read(true).share_mode(0).open(pc.note()).unwrap();
        assert!(mend(&pc.pc(), &pc.note()).is_err() && tidy_up(&pc.pc(), &pc.note()).is_err());
        drop(held);
        assert!(pc.note().exists());
    }
}
