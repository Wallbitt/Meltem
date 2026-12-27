//! Clears things on a made-up PC in a temporary folder and compares it before and after.
#![cfg(windows)]

use cleanup_core::clear::{clear, Cleared, Refused};
use cleanup_core::games::App;
use cleanup_core::known::How;
use cleanup_core::pc::Pc;
use cleanup_core::rules::{Finding, Kind, Verdict};
use cleanup_core::scan::Progress;
use cleanup_core::{check, now, quick_check, Report};
use std::collections::BTreeSet;
use std::fs::{self, File, FileTimes, OpenOptions};
use std::os::windows::fs::{FileTimesExt, OpenOptionsExt};
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, SystemTime};
use windows_sys::Win32::Storage::FileSystem::{
    FileBasicInfo, SetFileInformationByHandle, FILE_BASIC_INFO, FILE_WRITE_ATTRIBUTES,
};

const MB: u64 = 1024 * 1024;
const LOCAL: &str = "C/Users/Sam/AppData/Local";
const DAY: u64 = 86400;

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
        clear(&self.pc, finding, now(), &Progress::default())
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
            clear(&self.pc, finding, now(), &progress)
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

/// Makes a file or folder look `days` old, inside and out, as if it was put there back then.
fn age(path: &Path, days: u64) {
    age_but_moved_now(path, days);
    if path.is_dir() {
        fs::read_dir(path).unwrap().flatten().for_each(|e| age(&e.path(), days));
    }
    // Windows counts from 1601, in steps of 100 nanoseconds.
    let then = (now() - (days * DAY) as i64 + 11_644_473_600) * 10_000_000;
    let info = FILE_BASIC_INFO { ChangeTime: then, ..Default::default() };
    let size = size_of::<FILE_BASIC_INFO>() as u32;
    // SAFETY: the file is open and `info` has the size given.
    let worked = unsafe {
        SetFileInformationByHandle(open_to_change(path).as_raw_handle(), FileBasicInfo, (&raw const info).cast(), size)
    };
    assert!(worked != 0, "{}", std::io::Error::last_os_error());
}

/// Only sets the dates a file keeps when it's moved.
fn age_but_moved_now(path: &Path, days: u64) {
    if path.is_dir() {
        fs::read_dir(path).unwrap().flatten().for_each(|e| age_but_moved_now(&e.path(), days));
    }
    let then = SystemTime::now() - Duration::from_secs(days * DAY);
    open_to_change(path).set_times(FileTimes::new().set_modified(then).set_created(then)).unwrap();
}

fn open_to_change(path: &Path) -> File {
    const ALLOW_FOLDERS: u32 = 0x0200_0000;
    OpenOptions::new().access_mode(FILE_WRITE_ATTRIBUTES).custom_flags(ALLOW_FOLDERS).open(path).unwrap()
}

fn set_read_only(path: &Path) {
    let mut permissions = fs::metadata(path).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(path, permissions).unwrap();
}

/// A program that runs for half a minute unless it's stopped.
fn ping(program: &Path, folder: &Path) -> Child {
    Command::new(program).args(["-n", "30", "127.0.0.1"]).current_dir(folder).stdout(Stdio::null()).spawn().unwrap()
}

fn stop(mut program: Child) {
    program.kill().unwrap();
    program.wait().unwrap();
}

fn junction(link: &Path, target: &Path) {
    // mklink reads "/" as the start of an option.
    let [link, target] = [link, target].map(|p| p.components().collect::<PathBuf>());
    let made = Command::new("cmd").args(["/c", "mklink", "/J"]).arg(link).arg(target).output().unwrap();
    assert!(made.status.success(), "{made:?}");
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
    assert_eq!(clear(&pc.pc, &finding, now(), &progress).freed, 0);
    assert!(report.clear(&pc.pc, &[finding.id], &progress).is_empty());
    assert!(file.exists());
}

#[test]
fn the_report_is_up_to_date_afterwards() {
    let pc = MadeUp::new();
    pc.local("NVIDIA/DXCache/a.bin", 60 * MB);
    let busy = pc.local("D3DSCache/b.bin", 70 * MB);
    let mut report = pc.check();
    let free = report.drives[0].free;
    let ids: Vec<usize> = report.findings.iter().filter(|f| f.how.is_some()).map(|f| f.id).collect();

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
    pc.pc.apps.push(App { name: "Tool".into(), publisher: String::new(), folder: program.parent().map(PathBuf::from) });
    pc.temp_keeps(&[program, online]);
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
    assert_eq!(report.clear(&pc.pc, &[id], &Progress::default())[0].freed, 60 * MB);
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
