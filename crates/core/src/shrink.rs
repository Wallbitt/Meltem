//! Makes games smaller with the compression that's built into Windows, and big again.
//!
//! Nothing gets deleted, and every file keeps its name, date and contents. Windows only stores
//! it smaller, and unpacks it whenever something reads it. This keeps away from games where
//! that could cause trouble, and from everything that isn't a game.

use crate::clear::{hold, is_direct, reaches_too_far, Trouble};
use crate::games::{is_inside, same_path, Game, Launcher};
use crate::launchers::records;
use crate::pc::Pc;
use crate::running::{is_in_use, is_program_in};
use crate::scan::{is_link, is_misread, is_save_folder, Dir, Progress, MAX_DEPTH};
use rayon::prelude::*;
use serde::Serialize;
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File, Metadata};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Smaller files hardly give anything.
const MIN_FILE: u64 = 64 * 1024;
/// Always left free, so Windows and other programs can go on working.
const SPARE: u64 = 1 << 30;
/// How often it looks whether the game was started in the meantime.
const LOOK_EVERY: Duration = Duration::from_secs(2);

/// Why a game stays as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Unfit {
    /// It's running.
    Open,
    /// The folder isn't what it was during the check.
    Changed,
    /// No launcher knows it, so nothing could repair it.
    NoLauncher,
    /// Its launcher may not be able to repair it, or keeps a close eye on its files.
    NotSure,
    /// It comes with something against cheating, which may not like changes.
    AntiCheat,
    /// It reads from the drive in a way that only works well with files as they are.
    DirectStorage,
    /// The drive isn't one where Windows can do this.
    Drive,
    /// Only an administrator may change the folder.
    Rights,
    /// There's no room to make it big again.
    NoRoom,
}

/// What making a game smaller would give.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Look {
    /// What it takes up now.
    pub size: u64,
    /// How much smaller it is already.
    pub saved: u64,
    /// About how much smaller it could still get, going by a sample.
    pub could: u64,
    /// About how many seconds that takes, going by the same sample.
    pub seconds: u64,
    /// Why it can't get smaller, if so. It can still be made big again.
    pub refused: Option<Unfit>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Resized {
    /// How much smaller it was before, and is now.
    pub before: u64,
    pub saved: u64,
    /// Skipped because a program has it open.
    pub in_use: u64,
    /// Skipped because Windows didn't allow it.
    pub denied: u64,
    /// Skipped because there wasn't enough room to work on it.
    pub no_room: u64,
    /// Skipped because something else went wrong.
    pub failed: u64,
    /// Set when nothing was touched at all, or when the game was started halfway.
    pub refused: Option<Unfit>,
    /// How often each thing went wrong, for the error report.
    #[serde(skip)]
    pub troubles: BTreeMap<Trouble, u64>,
}

struct Entry {
    path: PathBuf,
    size: u64,
    on_disk: u64,
}

impl Entry {
    fn saved(&self) -> u64 {
        self.size.saturating_sub(self.on_disk)
    }
}

/// What's in a game's folder.
#[derive(Default)]
struct Contents {
    /// The files that can get smaller, or already are.
    files: Vec<Entry>,
    /// Names of its programs, in lowercase.
    programs: HashSet<String>,
    anti_cheat: bool,
    direct_storage: bool,
}

impl Contents {
    fn of(folder: &Path) -> Self {
        let mut contents = Contents::default();
        contents.read(folder, 0);
        contents.files.par_iter_mut().for_each(|f| f.on_disk = windows::size_on_disk(&f.path).unwrap_or(f.size));
        contents
    }

    fn read(&mut self, folder: &Path, depth: usize) {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let Ok(meta) = entry.metadata() else { continue };
            // What a link leads to isn't part of the game.
            if is_link(&meta) || is_misread(&entry.file_name()) {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_lowercase();
            self.anti_cheat |= is_anti_cheat(&name);
            if meta.is_dir() {
                if depth < MAX_DEPTH && !is_save_folder(&name) {
                    self.read(&entry.path(), depth + 1);
                }
                continue;
            }
            self.direct_storage |= name.starts_with("dstorage") && name.ends_with(".dll");
            let kind = name.rsplit_once('.').map_or("", |(_, kind)| kind);
            if kind == "exe" {
                self.programs.insert(name);
            } else if meta.len() >= MIN_FILE && !stays(kind) && windows::is_plain(&meta) {
                self.files.push(Entry { path: entry.path(), size: meta.len(), on_disk: meta.len() });
            }
        }
    }

    fn saved(&self) -> u64 {
        self.files.iter().map(Entry::saved).sum()
    }

    fn is_running(&self, folder: &Path) -> bool {
        is_program_in(&[folder], &self.programs)
    }
}

/// Programs stay as they are: they're small, and what checks them can be picky. So do saves.
fn stays(kind: &str) -> bool {
    ["dll", "sys", "ocx", "drv", "sav", "save"].contains(&kind)
}

/// Names that protection against cheating uses. Games have no other reason to bring a driver.
pub(crate) fn is_anti_cheat(name: &str) -> bool {
    ["anticheat", "anti-cheat", "battleye", "gameguard", "nprotect", "xigncode", "punkbuster", "mhyprot", "faceit"]
        .iter()
        .any(|known| name.contains(known))
        || name.ends_with(".sys")
}

/// How much smaller a game already is. Looks closely only if one of its biggest files is.
pub fn saved_in(game: &Path, dir: &Dir) -> u64 {
    const ENOUGH: usize = 24;
    fn big(path: &Path, dir: &Dir, out: &mut Vec<(u64, PathBuf)>) {
        out.extend(dir.big_files.iter().map(|f| (f.size, path.join(&f.name))));
        dir.dirs.iter().for_each(|d| big(&path.join(&d.name), d, out));
    }
    let mut files = Vec::new();
    big(game, dir, &mut files);
    files.sort_by_key(|(size, _)| std::cmp::Reverse(*size));
    let is_smaller = |(size, path): &(u64, PathBuf)| windows::size_on_disk(path).is_some_and(|on_disk| on_disk < *size);
    if files.iter().take(ENOUGH).any(is_smaller) { Contents::of(game).saved() } else { 0 }
}

/// Works out what making a game smaller would give. Only reads.
pub fn look(pc: &Pc, game: &Game, progress: &Progress) -> Look {
    let (_held, contents) = match open_up(pc, game) {
        Ok(opened) => opened,
        Err(why) => return Look { size: game.size, saved: game.saved, refused: Some(why), ..Look::default() },
    };
    let saved = contents.saved();
    let refused = why_not(game, &contents, true);
    let (could, seconds) = if refused.is_none() { estimate(&contents, progress) } else { (0, 0) };
    Look {
        size: (game.size + game.saved).saturating_sub(saved),
        saved,
        could,
        seconds,
        refused,
    }
}

/// Makes a game smaller, or big again. `progress` counts what's done so far and can stop or pause it
/// between two files. Everything it did until then stays done.
///
/// It stops when the game is started. With `patience` for some folders with games it waits instead,
/// for as long as this game or one of those is open.
pub fn resize(pc: &Pc, game: &Game, smaller: bool, patience: Option<&[PathBuf]>, progress: &Progress) -> Resized {
    let refuse = |saved, why| Resized { before: saved, saved, refused: Some(why), ..Resized::default() };
    let folders: Vec<&Path> = std::iter::once(&game.path).chain(patience.unwrap_or_default()).map(PathBuf::as_path).collect();
    if patience.is_some() {
        wait_for(&folders, &HashSet::new(), progress);
    }
    let (_held, contents) = match open_up(pc, game) {
        Ok(opened) => opened,
        Err(why) => return refuse(game.saved, why),
    };
    let before = contents.saved();
    if progress.cancelled() {
        return Resized { before, saved: before, ..Resized::default() };
    }
    if let Some(why) = why_not(game, &contents, smaller) {
        return refuse(before, why);
    }

    // The small ones first: each one makes a bit more room for the next.
    let mut todo: Vec<&Entry> = contents.files.iter().filter(|f| (f.saved() == 0) == smaller).collect();
    todo.sort_by_key(|f| f.size);
    progress.total.store(todo.iter().map(|f| f.size).sum(), Relaxed);
    let job = Job {
        smaller,
        progress,
        folder: &game.path,
        folders,
        waits: patience.is_some(),
        contents: &contents,
        todo,
        next: AtomicUsize::new(0),
        reserved: AtomicU64::new(0),
        looked: Mutex::new(Instant::now()),
        result: Mutex::default(),
    };
    std::thread::scope(|s| (0..workers()).for_each(|_| drop(s.spawn(|| job.work()))));

    let result = job.result.into_inner().unwrap_or_else(PoisonError::into_inner);
    // Measured, not assumed.
    Resized { before, saved: Contents::of(&game.path).saved(), ..result }
}

/// Returns once no program from these folders is running, or when it's cancelled.
fn wait_for(folders: &[&Path], programs: &HashSet<String>, progress: &Progress) {
    while !progress.cancelled() && is_program_in(folders, programs) {
        progress.waiting.store(true, Relaxed);
        std::thread::sleep(LOOK_EVERY);
    }
    progress.waiting.store(false, Relaxed);
}

/// Few at a time, so the PC stays usable.
fn workers() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get() / 2).clamp(1, 4)
}

/// Looks the game up again and holds on to its folder, so nobody can put a link in its place.
fn open_up(pc: &Pc, game: &Game) -> Result<(File, Contents), Unfit> {
    if game.launcher == Launcher::Folder {
        return Err(Unfit::NoLauncher);
    }
    let path = &game.path;
    let is_listed = records(pc).iter().any(|g| same_path(&crate::rules::tidy(&g.path), path));
    if !is_listed || reaches_too_far(path, &pc.places) || is_inside(path, &pc.places.windows) {
        return Err(Unfit::Changed);
    }
    let held = hold(path).map_err(|_| Unfit::Changed)?;
    if !is_direct(path) {
        return Err(Unfit::Changed);
    }
    Ok((held, Contents::of(path)))
}

fn why_not(game: &Game, contents: &Contents, smaller: bool) -> Option<Unfit> {
    // Whatever made it smaller, going back to normal is always fine.
    if smaller {
        // Riot and Battle.net have protection that doesn't show in the games' folders.
        if contents.anti_cheat || matches!(game.launcher, Launcher::Riot | Launcher::BattleNet) {
            return Some(Unfit::AntiCheat);
        }
        if matches!(game.launcher, Launcher::Xbox | Launcher::Amazon | Launcher::Itch) {
            return Some(Unfit::NotSure);
        }
        if contents.direct_storage {
            return Some(Unfit::DirectStorage);
        }
    }
    if contents.is_running(&game.path) {
        return Some(Unfit::Open);
    }
    if smaller && !windows::is_drive_fit(&game.path) {
        return Some(Unfit::Drive);
    }
    let first = contents.files.iter().map(|f| windows::open(&f.path)).find(|f| !matches!(f, Err(e) if is_in_use(e)));
    if first.is_some_and(|f| f.is_err_and(|e| e.kind() == io::ErrorKind::PermissionDenied)) {
        return Some(Unfit::Rights);
    }
    let room = windows::free_space(&game.path).unwrap_or(0);
    (!smaller && room < contents.saved() + SPARE).then_some(Unfit::NoRoom)
}

struct Job<'a> {
    smaller: bool,
    progress: &'a Progress,
    folder: &'a Path,
    /// Folders whose programs mustn't run meanwhile, and whether it waits or stops if they do.
    folders: Vec<&'a Path>,
    waits: bool,
    contents: &'a Contents,
    todo: Vec<&'a Entry>,
    next: AtomicUsize,
    /// Room that's needed for the files being worked on.
    reserved: AtomicU64,
    /// When it last looked whether the game is running.
    looked: Mutex<Instant>,
    result: Mutex<Resized>,
}

impl Job<'_> {
    fn work(&self) {
        loop {
            self.progress.wait_while_paused();
            if self.progress.cancelled() || self.was_started() {
                return;
            }
            let Some(file) = self.todo.get(self.next.fetch_add(1, Relaxed)) else { return };
            self.one(file);
            self.progress.files.fetch_add(1, Relaxed);
            self.progress.bytes.fetch_add(file.size, Relaxed);
        }
    }

    fn one(&self, entry: &Entry) {
        // Until the smaller one is finished, both are on the drive.
        let reserved = self.reserved.fetch_add(entry.size, Relaxed) + entry.size;
        if windows::free_space(self.folder).is_none_or(|free| free < reserved + SPARE) {
            self.note(|r| r.no_room += entry.size);
        } else {
            let done = windows::open(&entry.path).map_err(|e| ("opening a game's file", e)).and_then(|file| {
                let work = if self.smaller { windows::shrink } else { windows::grow };
                work(&file).map_err(|e| (if self.smaller { "making a file smaller" } else { "making a file big again" }, e))
            });
            if let Err((step, error)) = done {
                self.skip(step, &error, entry.size);
            }
        }
        self.reserved.fetch_sub(entry.size, Relaxed);
    }

    fn was_started(&self) -> bool {
        let mut looked = self.looked.lock().unwrap_or_else(PoisonError::into_inner);
        if looked.elapsed() >= LOOK_EVERY {
            if self.waits {
                // The others wait for this one to be done looking.
                wait_for(&self.folders, &self.contents.programs, self.progress);
            } else if self.contents.is_running(self.folder) {
                self.note(|r| r.refused = Some(Unfit::Open));
            }
            *looked = Instant::now();
        }
        self.result.lock().unwrap_or_else(PoisonError::into_inner).refused.is_some()
    }

    fn note(&self, change: impl FnOnce(&mut Resized)) {
        change(&mut self.result.lock().unwrap_or_else(PoisonError::into_inner));
    }

    fn skip(&self, step: &'static str, error: &io::Error, size: u64) {
        self.note(|r| {
            if is_in_use(error) {
                r.in_use += size;
                return;
            }
            match error.kind() {
                io::ErrorKind::NotFound => return,
                io::ErrorKind::PermissionDenied => r.denied += size,
                _ => r.failed += size,
            }
            *r.troubles.entry(Trouble { step, code: error.raw_os_error() }).or_default() += 1;
        });
    }
}

/// Packs small samples from all over the game in memory, the same way Windows would. Returns how many
/// bytes that would give for the whole game, and about how many seconds it would take.
fn estimate(contents: &Contents, progress: &Progress) -> (u64, u64) {
    const SAMPLES: u64 = 400;
    const SAMPLE: u64 = 64 * 1024;
    /// Bytes a second that any drive reads from one big file. Jumping around for samples is slower.
    const SLOWEST: f64 = 80e6;
    let files: Vec<&Entry> = contents.files.iter().filter(|f| f.saved() == 0).collect();
    let total: u64 = files.iter().map(|f| f.size).sum();
    let Some(packer) = windows::Packer::new() else { return (0, 0) };
    let samples = SAMPLES.min(total / SAMPLE);
    let (mut read, mut packed) = (0, 0);
    let (mut reading, mut packing) = (Duration::ZERO, Duration::ZERO);
    let mut buffer = vec![0; SAMPLE as usize];
    // The files as one long row, with the samples evenly spread over it.
    let (mut at, mut start) = (0, 0);
    for i in 0..samples {
        if progress.cancelled() {
            return (0, 0);
        }
        let wanted = total / samples * i;
        while wanted >= start + files[at].size {
            start += files[at].size;
            at += 1;
        }
        let from = (wanted - start).min(files[at].size - SAMPLE) / SAMPLE * SAMPLE;
        let started = Instant::now();
        if windows::read(&files[at].path, from, &mut buffer).is_ok() {
            read += SAMPLE;
            reading += started.elapsed();
            let started = Instant::now();
            packed += packer.size_of(&buffer);
            packing += started.elapsed();
        }
    }
    if read == 0 {
        return (0, 0);
    }
    let (total, read) = (total as f64, read as f64);
    // What was read is written again, only less of it.
    let each = (reading.as_secs_f64() / read).min(1.0 / SLOWEST) * (1.0 + packed as f64 / read) + packing.as_secs_f64() / read / workers() as f64;
    ((total * (1.0 - packed as f64 / read)) as u64, (total * each) as u64)
}

#[cfg(windows)]
mod windows {
    use super::*;
    use std::io::{Read, Seek, SeekFrom};
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    use std::os::windows::io::AsRawHandle;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::{
        GetLastError, SetLastError, ERROR_COMPRESSION_NOT_BENEFICIAL, ERROR_OBJECT_NOT_EXTERNALLY_BACKED, GENERIC_READ,
    };
    use windows_sys::Win32::Storage::Compression::{
        CloseCompressor, Compress, CreateCompressor, COMPRESSOR_HANDLE, COMPRESS_ALGORITHM_XPRESS_HUFF, COMPRESS_RAW,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        GetCompressedFileSizeW, GetDiskFreeSpaceExW, FILE_ATTRIBUTE_COMPRESSED, FILE_ATTRIBUTE_ENCRYPTED, FILE_ATTRIBUTE_OFFLINE,
        FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_RECALL_ON_OPEN, FILE_ATTRIBUTE_SPARSE_FILE,
        FILE_PROVIDER_COMPRESSION_XPRESS16K, FILE_SHARE_READ, FILE_WRITE_ATTRIBUTES, INVALID_FILE_SIZE, WOF_PROVIDER_FILE,
    };
    use windows_sys::Win32::System::Ioctl::{
        FILE_PROVIDER_CURRENT_VERSION, FILE_PROVIDER_EXTERNAL_INFO_V1, FSCTL_DELETE_EXTERNAL_BACKING, FSCTL_SET_EXTERNAL_BACKING,
        WOF_CURRENT_VERSION, WOF_EXTERNAL_INFO,
    };
    use windows_sys::Win32::System::IO::DeviceIoControl;

    fn wide(path: &Path) -> Vec<u16> {
        path.as_os_str().encode_wide().chain([0]).collect()
    }

    /// Whether nothing else already stores this file in a way of its own.
    pub fn is_plain(meta: &Metadata) -> bool {
        const SPECIAL: u32 = FILE_ATTRIBUTE_COMPRESSED
            | FILE_ATTRIBUTE_ENCRYPTED
            | FILE_ATTRIBUTE_SPARSE_FILE
            | FILE_ATTRIBUTE_OFFLINE
            | FILE_ATTRIBUTE_RECALL_ON_OPEN
            | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS;
        meta.file_attributes() & SPECIAL == 0
    }

    pub fn size_on_disk(path: &Path) -> Option<u64> {
        let mut high = 0;
        // SAFETY: the path ends with a zero and `high` outlives the call.
        let low = unsafe {
            SetLastError(0);
            GetCompressedFileSizeW(wide(path).as_ptr(), &mut high)
        };
        // SAFETY: only reads this thread's last error.
        let worked = low != INVALID_FILE_SIZE || unsafe { GetLastError() } == 0;
        worked.then_some(u64::from(high) << 32 | u64::from(low))
    }

    pub fn free_space(folder: &Path) -> Option<u64> {
        let mut free = 0;
        // SAFETY: the path ends with a zero, and what isn't asked for may be null.
        let worked = unsafe { GetDiskFreeSpaceExW(wide(folder).as_ptr(), &mut free, null_mut(), null_mut()) };
        (worked != 0).then_some(free)
    }

    /// Windows 10 or later, and a drive with Windows' own file system.
    pub fn is_drive_fit(path: &Path) -> bool {
        const WINDOWS_10: u32 = 10240;
        let Ok(disks) = sysinfo::Disks::new_with_refreshed_list() else { return false };
        // A drive can also be shown as a folder on another one.
        let disk = disks.iter().filter(|d| is_inside(path, d.mount_point())).max_by_key(|d| d.mount_point().components().count());
        crate::running::windows_build().is_some_and(|build| build >= WINDOWS_10)
            && disk.is_some_and(|d| d.file_system().eq_ignore_ascii_case("NTFS"))
    }

    /// Opens a file to change how it's stored. Fails without the right to change it, or while
    /// something is writing to it. Others can still read it.
    pub fn open(path: &Path) -> io::Result<File> {
        fs::OpenOptions::new().access_mode(GENERIC_READ | FILE_WRITE_ATTRIBUTES).share_mode(FILE_SHARE_READ).open(path)
    }

    pub fn shrink(file: &File) -> io::Result<()> {
        #[repr(C)]
        struct How(WOF_EXTERNAL_INFO, FILE_PROVIDER_EXTERNAL_INFO_V1);
        let how = How(
            WOF_EXTERNAL_INFO { Version: WOF_CURRENT_VERSION, Provider: WOF_PROVIDER_FILE },
            // The strongest of the quick ones. There's a stronger one, but games load slower with it.
            FILE_PROVIDER_EXTERNAL_INFO_V1 {
                Version: FILE_PROVIDER_CURRENT_VERSION,
                Algorithm: FILE_PROVIDER_COMPRESSION_XPRESS16K,
                Flags: 0,
            },
        );
        ask(file, FSCTL_SET_EXTERNAL_BACKING, (&raw const how).cast(), size_of::<How>(), ERROR_COMPRESSION_NOT_BENEFICIAL)
    }

    pub fn grow(file: &File) -> io::Result<()> {
        ask(file, FSCTL_DELETE_EXTERNAL_BACKING, null(), 0, ERROR_OBJECT_NOT_EXTERNALLY_BACKED)
    }

    /// `fine` is the error that means there was nothing to do.
    fn ask(file: &File, what: u32, how: *const core::ffi::c_void, size: usize, fine: u32) -> io::Result<()> {
        let mut got = 0;
        // SAFETY: the file is open, `how` is as big as `size` says, and nothing comes back.
        let worked =
            unsafe { DeviceIoControl(file.as_raw_handle(), what, how, size as u32, null_mut(), 0, &mut got, null_mut()) };
        if worked != 0 {
            return Ok(());
        }
        let error = io::Error::last_os_error();
        if error.raw_os_error() == Some(fine as i32) { Ok(()) } else { Err(error) }
    }

    pub fn read(path: &Path, from: u64, into: &mut [u8]) -> io::Result<()> {
        let mut file = File::open(path)?;
        file.seek(SeekFrom::Start(from))?;
        file.read_exact(into)
    }

    /// Packs data the way `shrink` does, but only to see how small it gets.
    pub struct Packer(COMPRESSOR_HANDLE);

    impl Packer {
        pub fn new() -> Option<Self> {
            let mut handle = null_mut();
            // SAFETY: `handle` outlives the call, and null means Windows' own way to get memory.
            let worked = unsafe { CreateCompressor(COMPRESS_ALGORITHM_XPRESS_HUFF | COMPRESS_RAW, null(), &mut handle) };
            (worked != 0).then_some(Packer(handle))
        }

        pub fn size_of(&self, data: &[u8]) -> u64 {
            const AT_ONCE: usize = 16 * 1024;
            let mut out = [0u8; AT_ONCE];
            let pack = |part: &[u8]| {
                let mut size = 0;
                // SAFETY: both buffers are as big as Windows is told.
                let worked = unsafe {
                    Compress(self.0, part.as_ptr().cast(), part.len(), out.as_mut_ptr().cast(), out.len(), &mut size)
                };
                // What doesn't get smaller is kept as it is.
                if worked != 0 { size.min(part.len()) as u64 } else { part.len() as u64 }
            };
            data.chunks(AT_ONCE).map(pack).sum()
        }
    }

    impl Drop for Packer {
        fn drop(&mut self) {
            // SAFETY: the handle came from CreateCompressor and is closed once.
            unsafe { CloseCompressor(self.0) };
        }
    }
}

/// Only Windows can do this. Elsewhere it's here so the rest can be built.
#[cfg(not(windows))]
mod windows {
    use super::*;

    pub fn is_plain(_: &Metadata) -> bool {
        true
    }
    pub fn size_on_disk(path: &Path) -> Option<u64> {
        fs::metadata(path).ok().map(|m| m.len())
    }
    pub fn free_space(_: &Path) -> Option<u64> {
        None
    }
    pub fn is_drive_fit(_: &Path) -> bool {
        false
    }
    pub fn open(path: &Path) -> io::Result<File> {
        File::open(path)
    }
    pub fn shrink(_: &File) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }
    pub fn grow(_: &File) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }
    pub fn read(_: &Path, _: u64, _: &mut [u8]) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }

    pub struct Packer;
    impl Packer {
        pub fn new() -> Option<Self> {
            None
        }
        pub fn size_of(&self, data: &[u8]) -> u64 {
            data.len() as u64
        }
    }
}
