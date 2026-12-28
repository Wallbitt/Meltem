//! Clears things on a made-up PC in a temporary folder and compares it before and after.
#![cfg(windows)]

mod made_up;
mod waiting;

use cleanup_core::clear::{clear, Cleared, OldAfter, Refused};
use cleanup_core::games::App;
use cleanup_core::known::How;
use cleanup_core::pc::Pc;
use cleanup_core::places::straight;
use cleanup_core::rules::{Finding, Kind, Piece, Verdict};
use cleanup_core::scan::Progress;
use cleanup_core::{check, now, quick_check, Chosen, Report};
use made_up::{age, junction, DAY};
use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs::{self, File, FileTimes, OpenOptions};
use std::io::Read;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::Ordering::Relaxed;
use std::time::SystemTime;
use waiting::once_closed;
use windows_sys::Win32::Storage::FileSystem::{GetShortPathNameW, SetFileAttributesW, FILE_ATTRIBUTE_OFFLINE};

const MB: u64 = 1024 * 1024;
const LOCAL: &str = "C/Users/Sam/AppData/Local";

struct MadeUp {
    folder: tempfile::TempDir,
    pc: Pc,
}

impl MadeUp {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        for f in ["C/Windows", "C/Users/Sam/Documents", LOCAL] {
            fs::create_dir_all(folder.path().join(f)).unwrap();
        }
        let pc = Pc::pretend(folder.path());
        MadeUp { folder, pc }
    }

    fn at(&self, path: &str) -> PathBuf {
        self.folder.path().join(path)
    }

    fn put(&self, path: &str, size: u64) -> PathBuf {
        let full = self.at(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        File::create(&full).unwrap().set_len(size).unwrap();
        full
    }

    fn local(&self, path: &str, size: u64) -> PathBuf {
        self.put(&format!("{LOCAL}/{path}"), size)
    }

    fn check(&self) -> Report {
        check(&self.pc, &Progress::default()).unwrap()
    }

    fn find(&self, kind: Kind) -> Finding {
        let report = self.check();
        report.findings.into_iter().find(|f| f.kind == kind).unwrap_or_else(|| panic!("no {kind:?}"))
    }

    fn clear(&self, finding: &Finding) -> Cleared {
        clear(&self.pc, finding, None, now(), &Progress::default())
    }

    /// Clears only the pieces with these names.
    fn clear_pieces(&self, finding: &Finding, names: &[&str]) -> Cleared {
        let numbers: Vec<usize> = names.iter().map(|n| piece(finding, n).id).collect();
        clear(&self.pc, finding, Some(&numbers), now(), &Progress::default())
    }

    /// Something in Temp that's big enough for Temp to be listed.
    fn old_temp_file(&self) -> PathBuf {
        let file = self.local("Temp/old.tmp", 60 * MB);
        age(&file, 9);
        file
    }

    /// Clears Temp, which has to work on something, and checks that all of this is still there.
    fn temp_keeps(&self, kept: &[PathBuf]) -> Cleared {
        let cleared = self.clear(&self.find(Kind::TempFiles));
        assert!(cleared.freed >= 60 * MB, "{cleared:?}");
        let gone: Vec<_> = kept.iter().filter(|p| !p.exists()).collect();
        assert!(gone.is_empty(), "deleted: {gone:?}");
        cleared
    }

    /// Clears a finding and runs `change` as soon as the first file is gone.
    fn clear_while(&self, finding: &Finding, change: impl FnOnce(&Progress) + Send) -> Cleared {
        let progress = Progress::default();
        std::thread::scope(|s| {
            s.spawn(|| {
                while progress.files.load(Relaxed) == 0 {
                    std::hint::spin_loop();
                }
                change(&progress);
            });
            clear(&self.pc, finding, None, now(), &progress)
        })
    }

    /// Every file and folder there is.
    fn everything(&self) -> BTreeSet<PathBuf> {
        fn walk(path: &Path, out: &mut BTreeSet<PathBuf>) {
            for entry in fs::read_dir(path).unwrap().flatten() {
                out.insert(entry.path());
                if entry.file_type().unwrap().is_dir() {
                    walk(&entry.path(), out);
                }
            }
        }
        let mut out = BTreeSet::new();
        walk(self.folder.path(), &mut out);
        out
    }
}

fn all_of(id: usize) -> Chosen {
    Chosen { id, pieces: None }
}

fn piece<'a>(finding: &'a Finding, name: &str) -> &'a Piece {
    finding.pieces.iter().find(|p| p.name == name).unwrap_or_else(|| panic!("no {name:?} in {:?}", finding.pieces))
}

fn names(finding: &Finding) -> Vec<&str> {
    finding.pieces.iter().map(|p| p.name.as_str()).collect()
}

fn set_read_only(path: &Path) {
    let mut permissions = fs::metadata(path).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(path, permissions).unwrap();
}

/// A program that runs for half a minute unless it's stopped.
fn ping(program: &Path, folder: &Path) -> Child {
    let mut start = Command::new(program);
    let mut child = start.args(["-n", "30", "127.0.0.1"]).current_dir(folder).stdout(Stdio::piped()).spawn().unwrap();
    // A new program takes hold of its folder a moment after it was started. Once it says something, it has.
    child.stdout.as_mut().unwrap().read_exact(&mut [0]).unwrap();
    child
}

fn stop(mut program: Child) {
    program.kill().unwrap();
    program.wait().unwrap();
}

#[test]
fn clears_a_cache_and_nothing_else() {
    let pc = MadeUp::new();
    let cache = pc.local("NVIDIA/DXCache/game/a.bin", 60 * MB);
    let second = pc.local("NVIDIA/DXCache/b.bin", 20 * MB);
    pc.local("NVIDIA/settings.json", 10);
    pc.put("C/Users/Sam/Documents/letter.docx", 10);
    let before = pc.everything();

    let finding = pc.find(Kind::ShaderCache);
    assert_eq!((finding.verdict, finding.how, finding.size), (Verdict::Safe, Some(How::Everything), 80 * MB));
    let cleared = pc.clear(&finding);

    assert_eq!((cleared.freed, cleared.left, cleared.refused), (80 * MB, 0, None));
    let gone: BTreeSet<PathBuf> = before.difference(&pc.everything()).cloned().collect();
    assert_eq!(gone, BTreeSet::from([cache.parent().unwrap().to_path_buf(), cache, second]));
}

#[test]
fn leaves_files_that_are_open() {
    let pc = MadeUp::new();
    let busy = pc.local("NVIDIA/DXCache/busy.bin", 30 * MB);
    pc.local("NVIDIA/DXCache/free.bin", 40 * MB);
    let finding = pc.find(Kind::ShaderCache);

    // Rust opens files in the friendliest way, where others may even delete them.
    let held = File::open(&busy).unwrap();
    let cleared = pc.clear(&finding);

    assert!(busy.exists());
    assert_eq!((cleared.freed, cleared.left, cleared.in_use), (40 * MB, 30 * MB, 30 * MB));
    drop(held);
    assert_eq!(pc.clear(&finding).left, 0);
}

#[test]
fn clears_read_only_files_too() {
    let pc = MadeUp::new();
    let file = pc.local("NVIDIA/DXCache/a.bin", 60 * MB);
    set_read_only(&file);

    assert_eq!(pc.clear(&pc.find(Kind::ShaderCache)).left, 0);
    assert!(!file.exists());
}

#[test]
fn never_follows_links_out_of_a_cache() {
    let pc = MadeUp::new();
    let photo = pc.put("C/Users/Sam/Pictures/photo.jpg", 10);
    pc.local("NVIDIA/DXCache/a.bin", 60 * MB);
    let link = pc.at(LOCAL).join("NVIDIA/DXCache/elsewhere");
    junction(&link, photo.parent().unwrap());

    assert_eq!(pc.clear(&pc.find(Kind::ShaderCache)).left, 0);
    assert!(photo.exists());
}

#[test]
fn refuses_a_cache_folder_that_became_a_link() {
    let pc = MadeUp::new();
    pc.local("NVIDIA/DXCache/a.bin", 60 * MB);
    let finding = pc.find(Kind::ShaderCache);

    let photo = pc.put("C/Users/Sam/Pictures/photo.jpg", 10);
    let cache = pc.at(LOCAL).join("NVIDIA/DXCache");
    fs::remove_dir_all(&cache).unwrap();
    junction(&cache, photo.parent().unwrap());

    assert_eq!(pc.clear(&finding).refused, Some(Refused::Changed));
    assert!(photo.exists());
}

#[test]
fn refuses_when_saves_turned_up_after_the_check() {
    let pc = MadeUp::new();
    let cache = pc.local("NVIDIA/DXCache/a.bin", 60 * MB);
    let finding = pc.find(Kind::ShaderCache);
    pc.local("NVIDIA/DXCache/saves/slot1.dat", 10);

    assert_eq!(pc.clear(&finding).refused, Some(Refused::Changed));
    assert!(cache.exists());
}

#[test]
fn refuses_anything_that_is_not_on_the_list() {
    let pc = MadeUp::new();
    pc.local("NVIDIA/DXCache/a.bin", 60 * MB);
    pc.put("C/Users/Sam/Documents/letter.docx", 10);
    let real = pc.find(Kind::ShaderCache);
    let before = pc.everything();

    let with = |change: &dyn Fn(&mut Finding)| {
        let mut finding = real.clone();
        change(&mut finding);
        pc.clear(&finding).refused
    };
    let no = Some(Refused::NotAllowed);
    assert_eq!(with(&|f| f.verdict = Verdict::Check), no);
    assert_eq!(with(&|f| f.kind = Kind::Forgotten), no);
    assert_eq!(with(&|f| f.name = "AMD".into()), no);
    assert_eq!(with(&|f| f.paths = vec![]), no);
    assert_eq!(with(&|f| f.paths = vec![pc.at("C/Users/Sam/Documents")]), no);
    assert_eq!(with(&|f| f.paths.push(pc.at("C/Users/Sam/Documents"))), no);
    assert_eq!(with(&|f| f.paths[0] = f.paths[0].parent().unwrap().into()), no);
    assert_eq!(with(&|f| f.paths[0] = f.paths[0].join("../../../../Documents")), no);
    assert_eq!(pc.everything(), before);
}

#[test]
fn clears_only_old_temporary_things_that_hold_nothing_of_yours() {
    let pc = MadeUp::new();
    let gone = [pc.local("Temp/old.tmp", 60 * MB), pc.local("Temp/old-setup/part.bin", 5 * MB)];
    let kept = [
        pc.local("Temp/new.tmp", 5 * MB),
        pc.local("Temp/mixed/old.bin", MB),
        pc.local("Temp/mixed/new.bin", MB),
        pc.local("Temp/zip/letter.docx", MB),
        pc.local("Temp/holiday.jpg", MB),
        pc.local("Temp/game/saves/slot1.dat", MB),
    ];
    for old in ["old.tmp", "old-setup", "zip", "holiday.jpg", "game"] {
        age(&pc.at(LOCAL).join("Temp").join(old), 9);
    }
    age(&kept[1], 9);

    let finding = pc.find(Kind::TempFiles);
    assert_eq!((finding.size, finding.stays, finding.how), (65 * MB, 10 * MB, Some(How::OldThings)));
    let cleared = pc.clear(&finding);

    assert_eq!((cleared.freed, cleared.left), (65 * MB, 0));
    assert!(gone.iter().all(|p| !p.exists()));
    assert!(kept.iter().all(|p| p.exists()));
    assert!(pc.at(LOCAL).join("Temp").is_dir());
}

#[test]
fn keeps_all_of_an_old_temporary_folder_if_one_file_is_open() {
    let pc = MadeUp::new();
    let parts = [pc.local("Temp/app/a.bin", 30 * MB), pc.local("Temp/app/z.bin", 30 * MB)];
    age(&pc.at(LOCAL).join("Temp/app"), 9);
    let finding = pc.find(Kind::TempFiles);

    let _held = File::open(&parts[1]).unwrap();
    let cleared = pc.clear(&finding);
    assert_eq!((cleared.freed, cleared.in_use), (0, 60 * MB));
    assert!(parts.iter().all(|p| p.exists()));
}

#[test]
fn keeps_all_of_an_old_temporary_folder_if_a_program_runs_from_it() {
    let pc = MadeUp::new();
    let data = pc.local("Temp/tool/data.bin", 60 * MB);
    let program = data.with_file_name("tool.exe");
    fs::copy(r"C:\Windows\System32\PING.EXE", &program).unwrap();
    age(&pc.at(LOCAL).join("Temp/tool"), 9);
    let finding = pc.find(Kind::TempFiles);

    let running = ping(&program, &pc.at("C"));
    let cleared = pc.clear(&finding);
    stop(running);

    assert_eq!(cleared.freed, 0);
    assert!(data.exists() && program.exists());
}

#[test]
fn a_browser_has_to_be_closed_first() {
    let pc = MadeUp::new();
    let data = "Google/Chrome/User Data";
    for f in ["index", "data_0", "data_1", "data_2", "data_3"] {
        pc.local(&format!("{data}/Default/Cache/Cache_Data/{f}"), 20 * MB);
    }
    let passwords = pc.local(&format!("{data}/Default/Login Data"), 10);
    let cookies = pc.local(&format!("{data}/Default/Network/Cookies"), 10);
    let offline = pc.local(&format!("{data}/Default/Service Worker/CacheStorage/x"), 10);
    let lock = pc.local(&format!("{data}/lockfile"), 0);
    let finding = pc.find(Kind::BrowserCache);
    let before = pc.everything();

    let running = File::open(&lock).unwrap();
    assert_eq!(pc.clear(&finding).refused, Some(Refused::Open));
    assert_eq!(pc.everything(), before);

    drop(running);
    assert_eq!(pc.clear(&finding).left, 0);
    assert!([passwords, cookies, offline].iter().all(|p| p.exists()));
}

#[test]
fn app_caches_are_found_by_their_layout_and_cleared_when_closed() {
    let pc = MadeUp::new();
    for f in ["index", "data_0", "data_1", "data_2", "data_3"] {
        pc.put(&format!("C/Users/Sam/AppData/Roaming/chatter/Cache/Cache_Data/{f}"), 20 * MB);
    }
    pc.put("C/Users/Sam/AppData/Roaming/chatter/Code Cache/js/x", MB);
    let messages = pc.put("C/Users/Sam/AppData/Roaming/chatter/Local Storage/leveldb/1.ldb", MB);
    let finding = pc.find(Kind::AppCache);
    assert_eq!((finding.name.as_str(), finding.verdict), ("chatter", Verdict::Safe));

    let index = File::open(pc.at("C/Users/Sam/AppData/Roaming/chatter/Cache/Cache_Data/index")).unwrap();
    assert_eq!(pc.clear(&finding).refused, Some(Refused::Open));
    drop(index);
    assert_eq!(pc.clear(&finding).left, 0);
    assert!(messages.exists());
}

#[test]
fn stop_really_stops() {
    let pc = MadeUp::new();
    let file = pc.local("NVIDIA/DXCache/a.bin", 60 * MB);
    let mut report = pc.check();
    let progress = Progress::default();
    progress.cancel();

    let finding = pc.find(Kind::ShaderCache);
    assert_eq!(clear(&pc.pc, &finding, None, now(), &progress).freed, 0);
    assert!(report.clear(&pc.pc, &[all_of(finding.id)], &progress).is_empty());
    assert!(file.exists());
}

#[test]
fn the_report_is_up_to_date_afterwards() {
    let pc = MadeUp::new();
    pc.local("NVIDIA/DXCache/a.bin", 60 * MB);
    let busy = pc.local("D3DSCache/b.bin", 70 * MB);
    let mut report = pc.check();
    let free = report.drives[0].free;
    let ids: Vec<Chosen> = report.findings.iter().filter(|f| f.how.is_some()).map(|f| all_of(f.id)).collect();

    let _held = File::open(busy).unwrap();
    let results = report.clear(&pc.pc, &ids, &Progress::default());

    assert_eq!(results.iter().map(|r| r.freed).sum::<u64>(), 60 * MB);
    assert_eq!(report.findings.iter().map(|f| (f.name.as_str(), f.size)).collect::<Vec<_>>(), [("Windows", 70 * MB)]);
    assert_eq!(report.drives[0].free, free + 60 * MB);
}

#[test]
fn copies_are_counted_without_the_one_to_keep() {
    let pc = MadeUp::new();
    for name in ["film.mp4", "film (1).mp4", "film (2).mp4"] {
        pc.put(&format!("C/Users/Sam/Downloads/{name}"), 40 * MB);
    }
    let copies = pc.find(Kind::Copies);
    assert_eq!((copies.size, copies.paths.len(), copies.verdict, copies.how), (80 * MB, 3, Verdict::Check, None));
}

#[test]
fn a_quick_check_finds_the_same_things_to_clear() {
    let pc = MadeUp::new();
    pc.local("NVIDIA/DXCache/a.bin", 60 * MB);
    pc.put("C/Users/Sam/.nuget/packages/thing/1.0/thing.dll", 70 * MB);
    pc.put("C/Windows/Temp/x.tmp", 80 * MB);
    pc.put("C/Users/Sam/Downloads/film.mp4", 300 * MB);
    age(&pc.local("Temp/old.tmp", 90 * MB), 9);

    let clearable = |r: Report| {
        let own = r.findings.into_iter().filter(|f| matches!(f.how, Some(How::Everything | How::OldThings)));
        own.map(|f| (f.name, f.size)).collect::<Vec<_>>()
    };
    let quick = clearable(quick_check(&pc.pc, &Progress::default()).unwrap());
    assert_eq!(quick.len(), 3);
    assert_eq!(quick, clearable(pc.check()));
}

#[test]
fn a_bottomless_folder_does_not_crash_anything() {
    let pc = MadeUp::new();
    pc.local("NVIDIA/DXCache/a.bin", 60 * MB);
    pc.local("Temp/old/b.tmp", 60 * MB);
    let nest = |start: &str| {
        let mut path = pc.at(LOCAL).join(start);
        for _ in 0..400 {
            path.push("a");
            fs::create_dir(&path).unwrap();
        }
        File::create(path.join("bottom.txt")).unwrap();
        path.join("bottom.txt")
    };
    let bottoms = [nest("NVIDIA/DXCache"), nest("Temp/old")];
    let unreadable = pc.check().unreadable;
    assert_eq!(unreadable, bottoms.len() as u64);
    assert!(quick_check(&pc.pc, &Progress::default()).is_some());

    // Nobody knows what's down there, so the temporary folder isn't touched.
    let report = pc.check();
    assert!(report.findings.iter().all(|f| f.kind != Kind::TempFiles));
    assert_eq!(pc.clear(&pc.find(Kind::ShaderCache)).freed, 60 * MB);
    assert!(bottoms.iter().all(|b| b.exists()));
}

#[test]
fn temp_keeps_anything_you_could_have_made() {
    let pc = MadeUp::new();
    pc.old_temp_file();
    let mut kept: Vec<PathBuf> = "txt md csv docm xlsm pptm xlsb odg epub one eml msg pst png gif webp tif cr2 nef arw dng avi \
        wmv webm m4v 3gp mp3 m4a wav py rs cs js ipynb sql blend ai dwg zip 7z vhdx bak ess srm kdb pfx db"
        .split_whitespace()
        .map(|kind| pc.local(&format!("Temp/{kind}/mine.{kind}"), 10))
        .collect();
    for folder in ["Temp1_work.zip", "Rar$DIa1.2", "7zO4C1B", "wz3a7f", "Low", "SavedGames", ".git"] {
        kept.push(pc.local(&format!("Temp/{folder}/thing.xyz"), 10));
    }
    age(&pc.at(LOCAL).join("Temp"), 9);
    pc.temp_keeps(&kept);
}

#[test]
fn temp_keeps_what_was_moved_there_lately() {
    let pc = MadeUp::new();
    pc.old_temp_file();
    let folder = pc.put("C/Work/backup/app.dat", 10);
    age(folder.parent().unwrap(), 400);
    let moved = pc.at(LOCAL).join("Temp/backup");
    fs::rename(folder.parent().unwrap(), &moved).unwrap();

    // Here it's only the folder's own date that gives it away.
    let queue = [pc.local("Temp/queue/deep/1.job", 10), pc.local("Temp/queue/deep/2.job", 10)];
    age(&pc.at(LOCAL).join("Temp/queue"), 9);
    fs::remove_file(&queue[0]).unwrap();

    pc.temp_keeps(&[moved.join("app.dat"), queue[1].clone()]);
}

#[test]
fn temp_keeps_installed_programs_and_what_it_cannot_judge() {
    let mut pc = MadeUp::new();
    pc.old_temp_file();
    let program = pc.local("Temp/Tool/tool.exe", 10);
    let online = pc.local("Temp/job/online.bin", 10);
    let offline: PathBuf = online.components().collect();
    assert!(Command::new("attrib").arg("+O").arg(offline).status().unwrap().success());
    age(&pc.at(LOCAL).join("Temp"), 9);
    pc.pc.apps.push(App::new("Tool".into(), String::new(), program.parent().map(PathBuf::from)));
    pc.temp_keeps(&[program, online]);
}

#[test]
fn temp_keeps_a_program_that_is_registered_with_a_short_name() {
    let mut pc = MadeUp::new();
    pc.old_temp_file();
    let program = pc.local("Temp/Tool With A Long Name/tool.exe", 10);
    age(&pc.at(LOCAL).join("Temp"), 9);
    // Such as TOOLWI~1. It stays the long one on drives that don't make short names.
    let long: Vec<u16> = program.parent().unwrap().as_os_str().encode_wide().chain([0]).collect();
    let mut short = [0; 1024];
    // SAFETY: the name ends with a zero, and Windows is told how much room there is.
    let length = unsafe { GetShortPathNameW(long.as_ptr(), short.as_mut_ptr(), short.len() as u32) };
    let short = PathBuf::from(OsString::from_wide(&short[..length as usize]));
    assert!(short.exists());
    pc.pc.apps.push(App::new("Tool".into(), String::new(), Some(short)));
    pc.temp_keeps(&[program]);
}

#[test]
fn temp_keeps_folders_that_a_program_works_in() {
    let pc = MadeUp::new();
    pc.old_temp_file();
    let script = pc.local("Temp/job/server.bin", 10);
    let [data, locked] = ["data.bin", "locked.bin"].map(|f| pc.local(&format!("Temp/app/{f}"), 10));
    set_read_only(&locked);
    age(&pc.at(LOCAL).join("Temp"), 9);

    let working = ping(Path::new(r"C:\Windows\System32\PING.EXE"), script.parent().unwrap());
    let _held = File::open(&locked).unwrap();
    let cleared = pc.temp_keeps(&[script, data, locked]);
    stop(working);
    assert_eq!((cleared.in_use, cleared.denied), (10, 20));
}

/// Only for finding out when Windows starts to protect a program's folder.
#[test]
#[ignore = "an experiment"]
fn when_a_program_takes_hold_of_its_folder() {
    use std::os::windows::fs::OpenOptionsExt;
    let pc = MadeUp::new();
    let folder = pc.at("C/Windows/work");
    fs::create_dir_all(&folder).unwrap();
    let may_go = || std::fs::OpenOptions::new().access_mode(0x1_0000).custom_flags(0x0220_0000).open(&folder).is_ok();
    let (mut at_once, mut later) = (0, 0);
    for _ in 0..300 {
        let mut start = Command::new(r"C:\Windows\System32\PING.EXE");
        let mut child = start.args(["-n", "30", "127.0.0.1"]).current_dir(&folder).stdout(Stdio::piped()).spawn().unwrap();
        at_once += u32::from(may_go());
        child.stdout.as_mut().unwrap().read_exact(&mut [0]).unwrap();
        later += u32::from(may_go());
        stop(child);
    }
    println!("of 300 programs, the folder was free right after starting {at_once} times, and after their first words {later} times");
}

#[test]
fn temp_keeps_what_arrives_while_clearing() {
    let pc = MadeUp::new();
    (0..2000).for_each(|i| drop(pc.local(&format!("Temp/a/{i}"), 1)));
    let big = pc.local("Temp/log.bin", 60 * MB);
    pc.local("Temp/z/old.bin", 10);
    age(&pc.at(LOCAL).join("Temp"), 9);
    let finding = pc.find(Kind::TempFiles);
    let letter = pc.at(LOCAL).join("Temp/z/letter.bin");

    // Open in a friendly way and written to in the meantime.
    let log = OpenOptions::new().write(true).open(&big).unwrap();
    let cleared = pc.clear_while(&finding, |_| {
        fs::write(&letter, "mine").unwrap();
        log.set_times(FileTimes::new().set_modified(SystemTime::now())).unwrap();
    });

    assert!(letter.exists() && big.exists());
    assert!(cleared.freed < MB && cleared.left >= 60 * MB, "it can't claim space that didn't come back: {cleared:?}");
}

#[test]
fn what_stayed_during_the_check_stays_however_late_it_is_cleared() {
    let pc = MadeUp::new();
    pc.old_temp_file();
    let new = pc.local("Temp/new.tmp", 5 * MB);
    age(&new, 6);
    let mut report = pc.check();
    // The same as leaving the report open for two days.
    report.finished_at -= 2 * DAY as i64;
    age(&new, 8);

    let id = report.findings.iter().find(|f| f.kind == Kind::TempFiles).unwrap().id;
    assert_eq!(report.clear(&pc.pc, &[all_of(id)], &Progress::default())[0].freed, 60 * MB);
    assert!(new.exists());
}

#[test]
fn stop_never_leaves_half_a_temporary_folder() {
    let pc = MadeUp::new();
    (0..2000).for_each(|i| drop(pc.local(&format!("Temp/app/{i}"), 40_000)));
    age(&pc.at(LOCAL).join("Temp"), 9);
    pc.clear_while(&pc.find(Kind::TempFiles), Progress::cancel);
    assert!(!pc.at(LOCAL).join("Temp/app").exists());
}

#[test]
fn a_folder_swapped_for_a_link_while_clearing_is_not_followed() {
    let pc = MadeUp::new();
    let photo = pc.put("C/Users/Sam/Pictures/photo.jpg", 10);
    pc.local("NVIDIA/DXCache/big.bin", 60 * MB);
    (0..2000).for_each(|i| drop(pc.local(&format!("NVIDIA/DXCache/{i}"), 1)));
    let sub = pc.at(LOCAL).join("NVIDIA/DXCache/sub");
    fs::create_dir(&sub).unwrap();

    pc.clear_while(&pc.find(Kind::ShaderCache), |_| {
        fs::remove_dir(&sub).unwrap();
        junction(&sub, photo.parent().unwrap());
    });
    assert!(photo.exists());
}

#[test]
fn your_own_files_in_an_app_cache_are_left_alone() {
    let pc = MadeUp::new();
    let studio = "C/Users/Sam/AppData/Roaming/studio";
    for f in ["index", "data_0", "data_1", "data_2", "data_3"] {
        pc.put(&format!("{studio}/Cache/Cache_Data/{f}"), 20 * MB);
    }
    pc.put(&format!("{studio}/Code Cache/js/x"), 1);
    let clean = pc.find(Kind::AppCache);
    assert_eq!(clean.verdict, Verdict::Safe);

    let thesis = pc.put(&format!("{studio}/Cache/Projects/thesis.docx"), 10);
    let found = pc.find(Kind::AppCache);
    assert_eq!((found.verdict, found.how), (Verdict::Check, None));
    assert_eq!(pc.clear(&clean).refused, Some(Refused::Changed), "added after the check");
    assert!(thesis.exists());
}

#[test]
fn a_download_is_never_left_half_removed_but_marked_complete() {
    for (kind, marker, part) in [
        ("NuGet", ".nuget/packages/thing/1.0/.nupkg.metadata", ".nuget/packages/thing/1.0/lib/thing.dll"),
        ("Cargo", ".cargo/registry/src/index/thing-1.0/.cargo-ok", ".cargo/registry/src/index/thing-1.0/src/lib.rs"),
    ] {
        let pc = MadeUp::new();
        let [marker, part] = [(marker, 7), (part, 60 * MB)].map(|(p, size)| pc.put(&format!("C/Users/Sam/{p}"), size));
        let finding = pc.find(Kind::PackageCache);
        assert_eq!(finding.name, kind);

        let _held = File::open(&marker).unwrap();
        // Nothing gets touched at all while the tools themselves are running.
        let cleared = pc.clear(&finding);
        assert!(cleared.refused.is_none_or(|why| why == Refused::Open), "{cleared:?}");
        assert!(part.exists());
    }
}

#[test]
fn a_cache_that_was_moved_to_another_drive_is_not_offered() {
    let pc = MadeUp::new();
    pc.local("NVIDIA/DXCache/a.bin", 60 * MB);
    fs::create_dir(pc.at("D")).unwrap();
    fs::rename(pc.at("C/Users/Sam/AppData"), pc.at("D/AppData")).unwrap();
    junction(&pc.at("C/Users/Sam/AppData"), &pc.at("D/AppData"));

    assert!(quick_check(&pc.pc, &Progress::default()).unwrap().findings.is_empty());
    assert!(pc.check().findings.iter().all(|f| f.how != Some(How::Everything)));
}

#[test]
fn trying_an_app_again_asks_for_a_new_check() {
    let pc = MadeUp::new();
    let app = "C/Users/Sam/AppData/Roaming/chatter";
    for f in ["index", "data_0", "data_1", "data_2", "data_3"] {
        pc.put(&format!("{app}/Cache/Cache_Data/{f}"), 20 * MB);
    }
    let busy = pc.put(&format!("{app}/Code Cache/js/x"), 70 * MB);
    let finding = pc.find(Kind::AppCache);
    let held = File::open(&busy).unwrap();
    assert_eq!(pc.clear(&finding).left, 70 * MB);
    drop(held);
    assert_eq!(pc.clear(&finding).refused, Some(Refused::Changed));
}

#[test]
fn only_the_chosen_temporary_things_go() {
    let pc = MadeUp::new();
    let [chosen, other, small, tiny] =
        [("setup/part.bin", 60), ("render.bin", 30), ("small.bin", 2), ("tiny.bin", 1)].map(|(f, mb)| pc.local(&format!("Temp/{f}"), mb * MB));
    age(&pc.at(LOCAL).join("Temp"), 9);
    let mut report = pc.check();
    let finding = report.findings.iter().find(|f| f.kind == Kind::TempFiles).unwrap().clone();
    // The biggest first, and the small ones together at the end.
    assert_eq!(names(&finding), ["setup", "render.bin", ""]);
    assert_eq!(finding.pieces.iter().map(|p| p.size).sum::<u64>(), finding.size);

    let choice = Chosen { id: finding.id, pieces: Some(vec![piece(&finding, "setup").id]) };
    let cleared = report.clear(&pc.pc, &[choice], &Progress::default());
    assert_eq!((cleared[0].freed, cleared[0].left), (60 * MB, 0));
    assert!(!chosen.exists() && !chosen.parent().unwrap().exists());
    assert!([&other, &small, &tiny].iter().all(|p| p.exists()));

    // Too little is left to be worth listing.
    assert!(report.findings.iter().all(|f| f.kind != Kind::TempFiles));
    assert_eq!(pc.clear_pieces(&finding, &[""]).freed, 3 * MB);
    assert!(other.exists() && !small.exists() && !tiny.exists());
}

#[test]
fn what_is_left_of_a_finding_can_still_be_chosen() {
    let pc = MadeUp::new();
    let [first, second] = [("a.bin", 70), ("b.bin", 60)].map(|(f, mb)| pc.local(&format!("Temp/{f}"), mb * MB));
    age(&pc.at(LOCAL).join("Temp"), 9);
    let mut report = pc.check();
    let id = report.findings[0].id;
    let number = piece(&report.findings[0], "a.bin").id;
    let only = |number| [Chosen { id, pieces: Some(vec![number]) }];

    report.clear(&pc.pc, &only(number), &Progress::default());
    assert_eq!((names(&report.findings[0]), report.findings[0].size), (vec!["b.bin"], 60 * MB));
    assert!(!first.exists() && second.exists());
    // Its number is gone with it, and nothing else took it over.
    assert_eq!(report.clear(&pc.pc, &only(number), &Progress::default())[0].refused, Some(Refused::NotAllowed));
    assert!(second.exists());
}

#[test]
fn refuses_pieces_it_does_not_know() {
    let pc = MadeUp::new();
    let letter = pc.put("C/Users/Sam/Documents/letter.docx", 10);
    let save = pc.local("Game/slot.bin", 10);
    pc.local("Temp/a.bin", 60 * MB);
    age(&pc.at(LOCAL), 9);
    pc.local("NVIDIA/DXCache/a.bin", 60 * MB);
    pc.local("CrashDumps/game.exe.1.dmp", 60 * MB);
    let before = pc.everything();
    let refused = |finding: &Finding, pieces: &[usize]| {
        let cleared = clear(&pc.pc, finding, Some(pieces), now(), &Progress::default());
        assert_eq!((cleared.freed, cleared.refused), (0, Some(Refused::NotAllowed)));
    };

    let caches = pc.find(Kind::ShaderCache);
    refused(&caches, &[0]);
    refused(&caches, &[]);
    for kind in [Kind::TempFiles, Kind::CrashReports] {
        let real = pc.find(kind);
        refused(&real, &[7]);
        refused(&real, &[0, 7]);
        // Even if the report itself were wrong, nothing outside these folders can be reached.
        let above = real.paths[0].join("..");
        for outside in [letter.clone(), save.clone(), above.clone(), above.join("Game"), real.paths[0].join("a/../../Game")] {
            let mut finding = real.clone();
            finding.pieces[0].paths.push(outside);
            refused(&finding, &[0]);
        }
    }
    let nothing = clear(&pc.pc, &pc.find(Kind::TempFiles), Some(&[]), now(), &Progress::default());
    assert_eq!((nothing.freed, nothing.refused), (0, None));
    assert_eq!(pc.everything(), before);
}

#[test]
fn a_chosen_thing_that_changed_since_the_check_stays() {
    let pc = MadeUp::new();
    let log = pc.local("Temp/log.bin", 60 * MB);
    let folder = pc.local("Temp/work/a.bin", 20 * MB);
    let other = pc.local("Temp/other.bin", 30 * MB);
    let papers = pc.local("Temp/papers/letter.docx", 10);
    age(&pc.at(LOCAL).join("Temp"), 9);
    let finding = pc.find(Kind::TempFiles);

    OpenOptions::new().write(true).open(&log).unwrap().set_times(FileTimes::new().set_modified(SystemTime::now())).unwrap();
    let mine = pc.local("Temp/work/mine.docx", 10);
    // This would be fine to clear now, but it wasn't on the list.
    let leftover = papers.with_file_name("part.bin");
    fs::rename(&papers, &leftover).unwrap();
    age(leftover.parent().unwrap(), 9);

    let cleared = pc.clear(&finding);
    assert_eq!((cleared.freed, cleared.left), (30 * MB, 80 * MB + 10));
    assert!([log, folder, mine, leftover].iter().all(|p| p.exists()));
    assert!(!other.exists());
}

#[test]
fn temporary_things_can_be_given_more_time_but_never_less_than_a_week() {
    assert_eq!([0, 1, 7, 14, 30].map(|d| OldAfter::days(d).in_days()), [7, 7, 7, 14, 30]);

    let mut pc = MadeUp::new();
    let [old, newer] = [("old.bin", 40), ("newer.bin", 9)].map(|(f, days)| {
        let file = pc.local(&format!("Temp/{f}"), 60 * MB);
        age(&file, days);
        file
    });
    pc.pc.old_after = OldAfter::days(30);
    let report = pc.check();
    assert_eq!((report.temp_days, report.findings[0].size, report.findings[0].stays), (30, 60 * MB, 60 * MB));
    assert_eq!(quick_check(&pc.pc, &Progress::default()).unwrap().findings[0].size, 60 * MB);
    pc.clear(&report.findings[0]);
    assert!(!old.exists() && newer.exists());

    let recent = pc.local("Temp/recent.bin", 60 * MB);
    age(&recent, 5);
    pc.pc.old_after = OldAfter::days(1);
    pc.clear(&pc.find(Kind::TempFiles));
    assert!(!newer.exists() && recent.exists());
}

#[test]
fn crash_reports_can_be_cleared_one_by_one() {
    let pc = MadeUp::new();
    let [first, second] = [1, 2].map(|n| pc.local(&format!("CrashDumps/Game.exe.{n}.dmp"), (20 + n) * MB));
    let editor = pc.local("CrashDumps/editor.exe.77.dmp", 30 * MB);
    let odd = pc.local("CrashDumps/odd/notes.bin", 5 * MB);
    let finding = pc.find(Kind::CrashReports);
    assert_eq!((names(&finding), finding.size), (vec!["editor", "Game", "Game", "odd"], 78 * MB));

    // The bigger of the two from the same program.
    assert_eq!(pc.clear_pieces(&finding, &["Game"]).freed, 22 * MB);
    assert!(!second.exists() && first.exists() && editor.exists() && odd.exists());
    assert_eq!(pc.clear(&finding).freed, 56 * MB);
    assert!(pc.at(LOCAL).join("CrashDumps").is_dir());
    assert!([first, editor, odd].iter().all(|p| !p.exists()));
}

#[test]
fn a_crash_report_that_became_a_link_is_left_alone() {
    let pc = MadeUp::new();
    let report = pc.local("CrashDumps/game.exe.1.dmp/part.bin", 60 * MB);
    let save = pc.local("Game/slot.bin", 10);
    let finding = pc.find(Kind::CrashReports);
    let folder = report.parent().unwrap();
    fs::remove_dir_all(folder).unwrap();
    junction(folder, save.parent().unwrap());
    pc.clear(&finding);
    assert!(save.exists());
}

#[test]
fn a_browser_cache_can_be_cleared_for_one_person() {
    let pc = MadeUp::new();
    let data = "Google/Chrome/User Data";
    let person = |folder: &str| {
        let files = ["index", "data_0", "data_1", "data_2", "data_3"];
        files.map(|f| pc.local(&format!("{data}/{folder}/Cache/Cache_Data/{f}"), 10 * MB))
    };
    let [first, second] = ["Default", "Profile 1"].map(person);
    let login = pc.local(&format!("{data}/Profile 1/Login Data"), 10);
    let state = r#"{"profile":{"info_cache":{"Default":{"name":"Sam"},"Profile 1":{"name":"Alex"}}}}"#;
    fs::write(pc.at(LOCAL).join(data).join("Local State"), state).unwrap();

    let finding = pc.find(Kind::BrowserCache);
    assert_eq!((names(&finding).len(), finding.size), (2, 100 * MB));
    assert_eq!(pc.clear_pieces(&finding, &["Alex"]).freed, 50 * MB);
    assert!(first.iter().all(|p| p.exists()) && second.iter().all(|p| !p.exists()) && login.exists());
}

/// Keeps every program away from these files, the way an antivirus does. Undone at the end, so the folder can go.
struct Guard(PathBuf);

impl Guard {
    fn on(path: &Path) -> Self {
        let guard = Guard(path.to_path_buf());
        // For everyone. A file can also be deleted by whoever may change its folder, so that's refused as well.
        guard.icacls(&["/deny", if path.is_dir() { "*S-1-1-0:(OI)(CI)(DE,DC)" } else { "*S-1-1-0:(DE)" }]);
        guard
    }

    fn icacls(&self, what: &[&str]) {
        let done = Command::new("icacls").arg(&self.0).args(what).stdout(Stdio::null()).status().unwrap();
        // A second panic would end all the tests, and hide what the first one said.
        assert!(done.success() || std::thread::panicking());
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        self.icacls(&["/remove:d", "*S-1-1-0"]);
    }
}

#[test]
fn a_guarded_browser_says_so_and_loses_nothing() {
    let pc = MadeUp::new();
    let profile = format!("{LOCAL}/Mozilla/Firefox/Profiles/ab12.default-release");
    pc.put(&format!("{profile}/cache2/entries/A1"), 60 * MB);
    pc.put(&format!("{profile}/cache2/index"), 10);
    let before = pc.find(Kind::BrowserCache);
    assert_eq!(before.how, Some(How::Everything));

    let _guard = Guard::on(&pc.at(&profile));
    let all = pc.everything();
    let mut report = pc.check();
    // It's listed like on any other PC. Only trying shows that something is in the way.
    let found = report.findings.iter().find(|f| f.kind == Kind::BrowserCache).unwrap();
    assert_eq!((found.how, found.size), (before.how, before.size));

    let id = found.id;
    let cleared = report.clear(&pc.pc, &[all_of(id)], &Progress::default());
    assert_eq!((cleared[0].refused, cleared[0].freed, cleared[0].left), (Some(Refused::Protected), 0, before.size));
    assert_eq!(report.findings[id].how, Some(How::InTheApp));
    assert_eq!(pc.everything(), all);
}

#[test]
fn looking_again_counts_what_the_browser_cleared_itself() {
    let pc = MadeUp::new();
    let cache = format!("{LOCAL}/Mozilla/Firefox/Profiles/ab12.default-release/cache2");
    let first = pc.put(&format!("{cache}/entries/A1"), 60 * MB);
    let second = pc.put(&format!("{cache}/entries/A2"), 70 * MB);
    let mut report = pc.check();
    let id = report.findings.iter().find(|f| f.kind == Kind::BrowserCache).unwrap().id;
    let others = report.findings.len() - 1;

    let all = pc.everything();
    assert_eq!(report.look_again(&pc.pc, id), Some(0));
    assert_eq!(report.look_again(&pc.pc, 999), None, "not in the report");
    assert_eq!(pc.everything(), all, "it only looks");

    fs::remove_file(first).unwrap();
    assert_eq!(report.look_again(&pc.pc, id), Some(60 * MB));
    assert_eq!(report.findings.iter().find(|f| f.id == id).unwrap().size, 70 * MB);

    // Firefox removes the whole folder.
    fs::remove_file(second).unwrap();
    fs::remove_dir_all(pc.at(&cache)).unwrap();
    assert_eq!(report.look_again(&pc.pc, id), Some(70 * MB));
    assert_eq!(report.findings.len(), others, "nothing left to list");
}

#[test]
fn every_browser_has_a_program_to_open() {
    use cleanup_core::{known::browser_program, places::program};
    for name in ["Google Chrome", "Microsoft Edge", "Brave", "Vivaldi", "Firefox"] {
        assert!(browser_program(name).is_some(), "{name}");
    }
    assert_eq!(browser_program("cmd"), None);
    assert_eq!(program("no-such-program.exe"), None);
    // GitHub's PCs have these. Others may not.
    if cfg!(windows) && std::env::var_os("GITHUB_ACTIONS").is_some() {
        for name in ["msedge.exe", "chrome.exe", "firefox.exe"] {
            assert!(program(name).is_some_and(|p| p.is_file()), "{name}");
        }
    }
}

#[test]
fn a_file_that_is_refused_stays_with_its_true_reason() {
    let pc = MadeUp::new();
    let entries = format!("{LOCAL}/Mozilla/Firefox/Profiles/ab12.default-release/cache2/entries");
    let goes: Vec<PathBuf> = (0..9).map(|i| pc.put(&format!("{entries}/A{i}"), 10 * MB)).collect();
    let guarded = pc.put(&format!("{entries}/guarded/B"), 5 * MB);
    let open = pc.put(&format!("{entries}/C"), 7 * MB);
    let finding = pc.find(Kind::BrowserCache);

    let _guard = Guard::on(guarded.parent().unwrap());
    let _open = File::open(&open).unwrap();
    let cleared = once_closed("firefox.exe", || pc.clear(&finding));
    assert_eq!((cleared.freed, cleared.denied, cleared.in_use, cleared.failed), (90 * MB, 5 * MB, 7 * MB, 0));
    let troubles: Vec<_> = cleared.troubles.iter().map(|(t, times)| (t.step, t.code, *times)).collect();
    assert_eq!(troubles, [("deleting a file", Some(5), 1)]);
    assert!(goes.iter().all(|p| !p.exists()) && guarded.exists() && open.exists());
}

#[test]
fn spotify_shows_all_of_its_songs_and_clears_none() {
    let mut pc = MadeUp::new();
    let pages = ["index", "data_0", "data_1", "data_2", "data_3"].map(|f| pc.local(&format!("Spotify/Browser/Cache/Cache_Data/{f}"), 14 * MB));
    pc.local("Spotify/Browser/Code Cache/js/page", MB);
    pc.local("Spotify/Data/a1/a1ff.file", 80 * MB);
    pc.put("D/Music/Spotify/00/00ab.file", 300 * MB);
    pc.put("D/Music/Spotify/ff/ffab.file", 100 * MB);
    pc.put("D/Music/Spotify/index.dat", 10);
    pc.pc = Pc::pretend(pc.folder.path());
    let settings = pc.at("C/Users/Sam/AppData/Roaming/Spotify/prefs");
    let choose = |folder: &str| {
        fs::create_dir_all(settings.parent().unwrap()).unwrap();
        let folder = serde_json::to_string(&pc.at(folder)).unwrap();
        fs::write(&settings, format!("app.volume=50\r\nstorage.last-location={folder}\r\nstorage.location={folder}\r\n")).unwrap();
    };
    choose("D/Music/Spotify");

    let report = pc.check();
    let songs: Vec<_> = report.findings.iter().filter(|f| f.kind == Kind::AppStorage).collect();
    let seen: Vec<_> = songs.iter().map(|f| (f.name.as_str(), f.size, f.verdict, f.how)).collect();
    assert_eq!(seen, [("spotifyDownloads", 400 * MB + 10, Verdict::Check, None), ("spotifyCache", 80 * MB, Verdict::Check, None)]);
    assert!(songs.iter().all(|f| f.inside.is_empty()), "numbers say nothing");

    let all = pc.everything();
    for finding in songs {
        assert_eq!(pc.clear(finding).refused, Some(Refused::NotAllowed));
    }
    assert_eq!(pc.everything(), all);
    // Its pages are a cache like any other.
    let cleared = pc.clear(&pc.find(Kind::AppCache));
    assert_eq!(cleared.freed, 71 * MB);
    assert!(pages.iter().all(|p| !p.exists()));
    let browser = pc.at(LOCAL).join("Spotify/Browser");
    assert!(all.difference(&pc.everything()).all(|p| p.starts_with(&browser)), "nothing else went");

    // A folder with other things in it isn't Spotify's, whatever the settings say.
    pc.put("D/Music/holiday/song.mp3", 10);
    choose("D/Music");
    assert!(pc.check().findings.iter().all(|f| f.name != "spotifyDownloads"));
}

/// OneDrive shows files that are only online with their full size, but they take up nothing here.
#[test]
fn files_that_are_only_online_do_not_count_and_stay() {
    let pc = MadeUp::new();
    pc.old_temp_file();
    let online = [
        pc.put("C/Users/Sam/OneDrive/film.mkv", 6 * MB),
        pc.put("C/Users/Sam/Downloads/film.mkv", 6 * MB),
        pc.local("Temp/shared/film.tmp", 6 * MB),
    ];
    let before = pc.check().scanned_bytes;
    for file in &online {
        let path: Vec<u16> = file.as_os_str().encode_wide().chain([0]).collect();
        // SAFETY: the path ends with a zero.
        assert!(unsafe { SetFileAttributesW(path.as_ptr(), FILE_ATTRIBUTE_OFFLINE) } != 0, "{}", std::io::Error::last_os_error());
    }
    assert_eq!(pc.check().scanned_bytes, before - 18 * MB);
    // Old enough to go, so being online is the only reason to stay.
    age(online[2].parent().unwrap(), 9);
    pc.temp_keeps(&online);
}

/// Windows drops spaces and dots at the end of a name, so it would take ".. " for the folder above. Programs can still make
/// such names.
#[test]
fn names_that_windows_misreads_are_left_alone() {
    let pc = MadeUp::new();
    let odd = |path: PathBuf| PathBuf::from(format!(r"\\?\{}", straight(path.parent().unwrap()).unwrap().join(path.file_name().unwrap()).display()));
    let cache = pc.local("NVIDIA/DXCache/a.bin", 60 * MB);
    let folder = cache.parent().unwrap();
    let kept = [pc.local("NVIDIA/keep.txt", 10), pc.local("NVIDIA/Other/keep.txt", 10), pc.local("keep.txt", 10)];
    for name in [".. ", "... ", "Other.", "x "] {
        let made = odd(folder.join("place")).with_file_name(name);
        fs::create_dir(&made).unwrap();
        File::create(made.join("inside")).unwrap();
    }
    fs::write(odd(folder.join("place")).with_file_name("a.bin."), "odd").unwrap();

    let old = pc.old_temp_file();
    let thing = pc.local("Temp/thing/big.tmp", 60 * MB);
    let stays = pc.local("Temp/new.tmp", 10);
    fs::create_dir(odd(thing.with_file_name("place")).with_file_name(".. ")).unwrap();
    age(old.parent().unwrap(), 9);
    fs::write(&stays, "new").unwrap();

    let mut report = pc.check();
    let all: Vec<Chosen> = report.findings.iter().map(|f| all_of(f.id)).collect();
    let cleared = report.clear(&pc.pc, &all, &Progress::default());
    assert!(!cache.exists(), "{cleared:?}");
    assert!(kept.iter().all(|f| f.exists()) && stays.exists() && thing.exists(), "{cleared:?}");
    assert_eq!(fs::read_dir(odd(folder.join("place")).parent().unwrap()).unwrap().count(), 5, "the odd ones stay");
    // The temporary folder can't remove these itself.
    fs::remove_dir_all(odd(folder.to_path_buf())).unwrap();
    fs::remove_dir_all(odd(thing.parent().unwrap().to_path_buf())).unwrap();
    assert!(!old.exists(), "{cleared:?}");
}

/// A program can close a file and still use it, if Windows keeps it in its memory.
#[test]
fn a_file_in_a_programs_memory_stays() {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Memory::{CreateFileMappingW, MapViewOfFile, UnmapViewOfFile, FILE_MAP_READ, PAGE_READONLY};
    let pc = MadeUp::new();
    let goes = pc.local("NVIDIA/DXCache/a.bin", 60 * MB);
    let used = [pc.local("NVIDIA/DXCache/used.bin", MB), pc.local("Temp/thing/used.bin", MB)];
    let whole = pc.local("Temp/thing/big.tmp", 60 * MB);
    let old = pc.old_temp_file();
    age(old.parent().unwrap(), 9);
    // SAFETY: the file is open while it's mapped, and what's mapped is given back below.
    let views = used.each_ref().map(|path| unsafe {
        let file = File::open(path).unwrap();
        let map = CreateFileMappingW(file.as_raw_handle(), std::ptr::null(), PAGE_READONLY, 0, 0, std::ptr::null());
        let view = MapViewOfFile(map, FILE_MAP_READ, 0, 0, 0);
        assert!(!view.Value.is_null(), "{}", std::io::Error::last_os_error());
        CloseHandle(map);
        view
    });
    let mut report = pc.check();
    let all: Vec<Chosen> = report.findings.iter().map(|f| all_of(f.id)).collect();
    let cleared = report.clear(&pc.pc, &all, &Progress::default());
    let there: Vec<bool> = used.iter().chain([&whole]).map(|p| p.exists()).collect();
    // SAFETY: they were mapped above and aren't used any more.
    views.into_iter().for_each(|view| assert!(unsafe { UnmapViewOfFile(view) } != 0));
    assert!(!goes.exists(), "{cleared:?}");
    assert_eq!(there, [true; 3], "used in a cache, used in Temp, and next to that one: {cleared:?}");
    assert!(!old.exists(), "{cleared:?}");
}
