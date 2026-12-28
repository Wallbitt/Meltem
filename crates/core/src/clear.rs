//! Empties the folders in `known`, and nothing else.
//!
//! This is the only part of Meltem that deletes anything, so it's careful: it looks
//! every folder up again, works without administrator rights, never follows links, and
//! leaves a file alone when any program has it open.

use crate::games::{is_inside, same_path};
use crate::known::{recall, How};
use crate::pc::Pc;
use crate::places::{straight, Places};
use crate::rules::{never_in, Finding, Kind, Verdict};
use crate::running::{alone, is_in_use, Running};
use crate::scan::{dates, deep, holds, is_link, is_misread, measure, Dir, Progress, MAX_DEPTH};
use rayon::prelude::*;
use serde::Serialize;
use std::collections::BTreeMap;
use std::fs::{self, File, Metadata, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, PoisonError};

const DAY: i64 = 24 * 60 * 60;

/// How long temporary things have to be untouched before they can go. Never less than a week.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OldAfter(i64);

impl OldAfter {
    const LEAST: u32 = 7;

    pub fn days(days: u32) -> Self {
        OldAfter(i64::from(days.max(Self::LEAST)) * DAY)
    }

    pub fn in_days(self) -> u32 {
        (self.0 / DAY) as u32
    }
}

impl Default for OldAfter {
    fn default() -> Self {
        Self::days(Self::LEAST)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Refused {
    /// The program it belongs to is running.
    Open,
    /// The folder isn't what it was during the check.
    Changed,
    /// It isn't something Meltem clears.
    NotAllowed,
    /// Windows or an antivirus lets no other program touch it.
    Protected,
}

/// What was going on when Windows said no, with its own number for the reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Trouble {
    pub step: &'static str,
    pub code: Option<i32>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cleared {
    pub id: usize,
    pub freed: u64,
    /// Chosen but still there, because it was skipped or because of Stop.
    pub left: u64,
    /// Skipped because a program has it open.
    pub in_use: u64,
    /// Skipped because Windows or an antivirus didn't allow it.
    pub denied: u64,
    /// Skipped because something else went wrong.
    pub failed: u64,
    /// Gone here, but still taking up space, because the same files have another name somewhere else.
    pub shared: u64,
    /// Set when nothing was touched at all.
    pub refused: Option<Refused>,
    /// How often each thing went wrong, for the error report.
    #[serde(skip)]
    pub troubles: BTreeMap<Trouble, u64>,
}

/// Something directly inside a temporary folder.
pub struct Thing {
    pub path: PathBuf,
    pub is_dir: bool,
    pub size: u64,
    pub files: u64,
    pub touched: i64,
}

/// Clears one finding, or only the pieces with these numbers. `checked_at` is when the
/// check was that found it. `progress` counts what's gone so far and can stop it.
pub fn clear(pc: &Pc, finding: &Finding, pieces: Option<&[usize]>, checked_at: i64, progress: &Progress) -> Cleared {
    let refuse = |why| Cleared { id: finding.id, left: finding.size, refused: Some(why), ..Cleared::default() };

    let Some(known) = recall(pc, finding) else {
        // These are known by their files, and some of those may be gone since the check.
        let by_files = matches!(finding.kind, Kind::AppCache | Kind::BrowserCache);
        return refuse(if by_files { Refused::Changed } else { Refused::NotAllowed });
    };
    let how = match known.how {
        Some(how @ (How::Everything | How::OldThings)) if finding.verdict == Verdict::Safe => how,
        _ => return refuse(Refused::NotAllowed),
    };
    let Some(chosen) = chosen(finding, how, pieces) else {
        return refuse(Refused::NotAllowed);
    };
    if finding.paths.iter().any(|p| reaches_too_far(p, &pc.places)) {
        return refuse(Refused::NotAllowed);
    }
    // Before looking for open programs: a file nobody may look at would count as open.
    if finding.how == Some(How::InTheApp) || how == How::Everything && is_guarded(&finding.paths) {
        return refuse(Refused::Protected);
    }
    // From here on nobody can move these folders or put a link in their place.
    let held: io::Result<Vec<File>> = finding.paths.iter().map(|p| hold(p)).collect();
    if held.is_err() || !finding.paths.iter().all(|p| is_direct(p)) {
        return refuse(Refused::Changed);
    }
    if Running::now().includes(&known.owner) {
        return refuse(Refused::Open);
    }

    let job = Job {
        progress,
        only_older_than: (how == How::OldThings).then_some(checked_at - pc.old_after.0),
        in_use: AtomicU64::new(0),
        denied: AtomicU64::new(0),
        failed: AtomicU64::new(0),
        shared: AtomicU64::new(0),
        troubles: Mutex::default(),
    };
    deep(|| {
        // The sizes afterwards are measured, not assumed.
        let (before, left) = if how == How::OldThings {
            let mut before = 0;
            let mut things = Vec::new();
            for path in &chosen {
                match old_thing(pc, path.to_path_buf(), checked_at) {
                    Ok(thing) => {
                        before += thing.size;
                        things.push(thing);
                    }
                    // It changed since the check, so it doesn't count as old any more.
                    Err(size) => {
                        before += size;
                        job.in_use.fetch_add(size, Relaxed);
                    }
                }
            }
            things.iter().for_each(|thing| remove_thing(pc, thing, checked_at, &job));
            (before, chosen.iter().map(|p| measure(p).size).sum())
        } else {
            let folders: Vec<Dir> = finding.paths.iter().map(|p| measure(p)).collect();
            if folders.iter().any(|f| f.holds(never_in(finding.kind))) {
                return refuse(Refused::Changed);
            }
            let size = || chosen.iter().map(|p| measure(p).size).sum::<u64>();
            let before = size();
            for path in &chosen {
                if finding.paths.iter().any(|folder| folder == path) {
                    empty(path, 0, &job);
                } else {
                    remove_child(path, &job);
                }
            }
            (before, size())
        };
        let shared = job.shared.into_inner();
        Cleared {
            id: finding.id,
            freed: before.saturating_sub(left).saturating_sub(shared),
            left,
            in_use: job.in_use.into_inner(),
            denied: job.denied.into_inner(),
            failed: job.failed.into_inner(),
            shared,
            refused: None,
            troubles: job.troubles.into_inner().unwrap_or_else(PoisonError::into_inner),
        }
    })
}

/// The paths to clear: the finding's own folders, or things directly inside them.
/// `None` for pieces it doesn't have, or ones that are somewhere else.
fn chosen<'a>(finding: &'a Finding, how: How, pieces: Option<&[usize]>) -> Option<Vec<&'a Path>> {
    if finding.pieces.is_empty() && how == How::Everything {
        return pieces.is_none().then(|| finding.paths.iter().map(PathBuf::as_path).collect());
    }
    if pieces.is_some_and(|numbers| numbers.iter().any(|n| !finding.pieces.iter().any(|p| p.id == *n))) {
        return None;
    }
    let picked = finding.pieces.iter().filter(|p| pieces.is_none_or(|numbers| numbers.contains(&p.id)));
    let paths: Vec<&Path> = picked.flat_map(|p| &p.paths).map(PathBuf::as_path).collect();
    let is_ours = |path: &Path| {
        let is_folder = how == How::Everything && finding.paths.iter().any(|f| f == path);
        is_folder || path.file_name().is_some() && path.parent().is_some_and(|above| finding.paths.iter().any(|f| f == above))
    };
    paths.iter().all(|p| is_ours(p)).then_some(paths)
}

/// Looks up how big a finding is now, in each of its places. Pieces that are gone are forgotten.
pub fn size_up_again(finding: &mut Finding) {
    let sizes: Vec<u64> = deep(|| {
        if finding.pieces.is_empty() {
            return finding.paths.iter().map(|p| measure(p).size).collect();
        }
        let mut sizes = vec![0; finding.paths.len()];
        for piece in &mut finding.pieces {
            piece.size = 0;
            for path in &piece.paths {
                let size = measure(path).size;
                piece.size += size;
                if let Some(place) = finding.paths.iter().position(|p| is_inside(path, p)) {
                    sizes[place] += size;
                }
            }
        }
        sizes
    });
    finding.size = if finding.pieces.is_empty() { sizes.iter().sum() } else { finding.pieces.iter().map(|p| p.size).sum() };
    finding.pieces.retain(|p| p.size > 0);
    finding.sizes = if sizes.len() > 1 { sizes } else { Vec::new() };
}

/// Things in a temporary folder that nobody has touched for a week or longer and that hold nothing
/// of yours, and the size of everything else. Call it inside `deep`.
pub fn old_things(pc: &Pc, folder: &Path, now: i64) -> (Vec<Thing>, u64) {
    let mut old = Vec::new();
    let mut rest = 0;
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        match old_thing(pc, entry.path(), now) {
            Ok(thing) => old.push(thing),
            Err(size) => rest += size,
        }
    }
    (old, rest)
}

/// Sizes up one thing in a temporary folder. If it has to stay, that's an error with its size.
fn old_thing(pc: &Pc, path: PathBuf, now: i64) -> Result<Thing, u64> {
    // Some programs keep the only copy of something here, such as a file edited inside a zip.
    const NEVER: u32 = holds::SAVES
        | holds::DOCUMENTS
        | holds::PHOTOS_OR_VIDEOS
        | holds::MAYBE_YOURS
        | holds::PROFILE_DATA
        | holds::GIT_REPO
        | holds::LINKS
        | holds::UNREADABLE;
    let dir = measure(&path);
    let has_program = pc.apps.iter().filter_map(|a| a.folder.as_ref()).any(|f| is_inside(f, &path));
    // On shared PCs everyone's own temporary folder can be inside this one.
    let is_temp_itself = straight(&std::env::temp_dir()).is_some_and(|temp| is_inside(&temp, &path));
    if dir.size == 0 || dir.touched == 0 || dir.holds(NEVER) || has_program || is_temp_itself || is_left_alone(&dir.name) {
        return Err(dir.size);
    }
    // Things keep their old dates when they're moved here, so that's looked up as well.
    let touched = dir.touched.max(dir.changed).max(arrived(&path));
    if now.saturating_sub(touched) < pc.old_after.0 {
        return Err(dir.size);
    }
    let is_dir = fs::symlink_metadata(&path).is_ok_and(|meta| meta.is_dir());
    Ok(Thing { path, is_dir, size: dir.size, files: dir.files, touched })
}

/// Folders where zip programs put files you opened from an archive, and the one Windows
/// sets up for programs with few rights.
fn is_left_alone(name: &str) -> bool {
    let name = name.to_lowercase();
    let from_windows = name.strip_prefix("temp").and_then(|n| n.split_once('_')).is_some_and(|(number, _)| {
        !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit())
    });
    let from_winzip = name.strip_prefix("wz").is_some_and(|n| n.len() == 4 && n.bytes().all(|b| b.is_ascii_hexdigit()));
    from_windows
        || from_winzip
        || name == "low"
        || ["rar$", "7zo", "7ze", "peazip-tmp", "bnz."].iter().any(|start| name.starts_with(start))
}

/// When this was last moved, renamed or changed in any other way. Far in the future if
/// Windows won't say, so it counts as new. Drives in other formats than NTFS don't all write that
/// down, or give another date instead, so nothing on them counts as old.
#[cfg(windows)]
fn arrived(path: &Path) -> i64 {
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        FileBasicInfo, GetFileInformationByHandleEx, FILE_BASIC_INFO, FILE_READ_ATTRIBUTES,
    };
    // Windows counts from 1601, in steps of 100 nanoseconds.
    const UNIX_START: i64 = 11_644_473_600;
    const PER_SECOND: i64 = 10_000_000;

    let mut options = OpenOptions::new();
    let Ok(file) = options.access_mode(FILE_READ_ATTRIBUTES).custom_flags(THE_FOLDER_ITSELF).open(path) else {
        return i64::MAX;
    };
    let mut info = FILE_BASIC_INFO::default();
    // SAFETY: the file is open, and Windows is told the real size of `info`.
    let worked = unsafe {
        let size = size_of::<FILE_BASIC_INFO>() as u32;
        GetFileInformationByHandleEx(file.as_raw_handle(), FileBasicInfo, (&raw mut info).cast(), size)
    };
    if worked == 0 || info.ChangeTime == 0 || !is_ntfs(&file) {
        return i64::MAX;
    }
    info.ChangeTime / PER_SECOND - UNIX_START
}

#[cfg(windows)]
fn is_ntfs(file: &File) -> bool {
    use std::os::windows::io::AsRawHandle;
    use std::ptr::null_mut;
    use windows_sys::Win32::Storage::FileSystem::GetVolumeInformationByHandleW;
    let mut format = [0u16; 32];
    // SAFETY: the file is open, `format` has the length given, and Windows leaves out what's null.
    let worked = unsafe {
        let handle = file.as_raw_handle();
        GetVolumeInformationByHandleW(handle, null_mut(), 0, null_mut(), null_mut(), null_mut(), format.as_mut_ptr(), format.len() as u32)
    };
    worked != 0 && format.starts_with(&"NTFS\0".encode_utf16().collect::<Vec<_>>())
}

/// Whether a folder is on a drive with Windows' own file system.
#[cfg(windows)]
pub(crate) fn is_on_ntfs(folder: &Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_BACKUP_SEMANTICS, FILE_READ_ATTRIBUTES};
    let mut options = OpenOptions::new();
    options.access_mode(FILE_READ_ATTRIBUTES).custom_flags(FILE_FLAG_BACKUP_SEMANTICS);
    options.open(folder).is_ok_and(|folder| is_ntfs(&folder))
}

#[cfg(not(windows))]
pub(crate) fn is_on_ntfs(_: &Path) -> bool {
    true
}

#[cfg(not(windows))]
fn arrived(_: &Path) -> i64 {
    0
}

/// Lets folders be opened, and opens a link itself instead of what it leads to.
#[cfg(windows)]
const THE_FOLDER_ITSELF: u32 = 0x0220_0000;

/// While this is open, nobody can move or remove the folder or swap it for a link.
/// Fails if it's a link already.
#[cfg(windows)]
pub(crate) fn hold(folder: &Path) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    const LIST: u32 = 1;
    const OTHERS_MAY_READ_AND_WRITE: u32 = 3;
    let mut options = OpenOptions::new();
    options.access_mode(LIST).share_mode(OTHERS_MAY_READ_AND_WRITE).custom_flags(THE_FOLDER_ITSELF);
    let file = options.open(folder)?;
    if is_link(&file.metadata()?) {
        return Err(io::ErrorKind::NotADirectory.into());
    }
    Ok(file)
}

#[cfg(not(windows))]
pub(crate) fn hold(folder: &Path) -> io::Result<File> {
    File::open(folder)
}

/// Whether the path leads to its folder without going through a link.
pub fn is_direct(path: &Path) -> bool {
    straight(path).is_some_and(|real| same_path(&real, path))
}

/// Whether working on this folder would take one of the PC's important folders with it.
pub(crate) fn reaches_too_far(path: &Path, places: &Places) -> bool {
    let p = places;
    [&p.home, &p.local, &p.roaming, &p.local_low, &p.program_data, &p.windows]
        .into_iter()
        .chain(&p.program_files)
        .chain(p.personal.iter().map(|(_, folder)| folder))
        .chain(&p.cloud)
        .any(|important| is_inside(important, path))
}

struct Job<'a> {
    progress: &'a Progress,
    /// Set for temporary folders: files that changed after this moment stay.
    only_older_than: Option<i64>,
    /// Sizes of what was skipped, by reason.
    in_use: AtomicU64,
    denied: AtomicU64,
    failed: AtomicU64,
    /// Sizes of what's gone from here but kept by another name.
    shared: AtomicU64,
    troubles: Mutex<BTreeMap<Trouble, u64>>,
}

impl Job<'_> {
    fn skip(&self, step: &'static str, error: &io::Error, size: u64) {
        let which = match error {
            e if is_in_use(e) => &self.in_use,
            e if is_denied(e) => &self.denied,
            _ => &self.failed,
        };
        which.fetch_add(size, Relaxed);
        // An open program is nothing that went wrong.
        if !is_in_use(error) {
            let mut troubles = self.troubles.lock().unwrap_or_else(PoisonError::into_inner);
            *troubles.entry(Trouble { step, code: error.raw_os_error() }).or_default() += 1;
        }
    }

    /// Removes a folder that should be empty by now. If something in it was skipped, it stays.
    fn remove_folder(&self, folder: &Path) {
        // What stayed inside has its own reason. Without all rights, Windows calls that "not allowed" instead of "not empty".
        let has_something = || fs::read_dir(folder).is_ok_and(|mut inside| inside.next().is_some());
        match fs::remove_dir(folder) {
            Err(error) if !has_something() => self.skip("removing a folder", &error, 0),
            _ => {}
        }
    }

    /// A temporary folder that's half gone is no use to anyone, so those get finished.
    fn stopped(&self) -> bool {
        self.only_older_than.is_none() && self.progress.cancelled()
    }

    fn remove(&self, path: &Path, meta: &Metadata) -> io::Result<()> {
        let was_last = remove_file(path, meta).inspect_err(|error| self.skip("deleting a file", error, meta.len()))?;
        if !was_last {
            self.shared.fetch_add(meta.len(), Relaxed);
        }
        self.progress.files.fetch_add(1, Relaxed);
        self.progress.bytes.fetch_add(meta.len(), Relaxed);
        Ok(())
    }
}

/// Removes everything inside a folder, but not the folder itself.
fn empty(folder: &Path, depth: usize, job: &Job) {
    if depth >= MAX_DEPTH {
        return;
    }
    let _held = match hold(folder) {
        Ok(held) => held,
        Err(error) => return job.skip("opening a folder", &error, measure(folder).size),
    };
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) => return job.skip("listing a folder", &error, measure(folder).size),
    };
    let mut files = Vec::new();
    let mut folders = Vec::new();
    for entry in entries.flatten() {
        match entry.metadata() {
            Ok(meta) if is_link(&meta) || is_misread(&entry.file_name()) => {}
            Ok(meta) if meta.is_dir() => folders.push(entry.path()),
            Ok(meta) => files.push((entry.path(), meta)),
            Err(_) => {}
        }
    }
    // Programming tools mark a finished download with a file that sorts first, like
    // ".cargo-ok". With that gone, a half-removed download counts as missing, not broken.
    files.sort_by(|a, b| a.0.cmp(&b.0));
    for (path, meta) in files {
        if job.stopped() {
            return;
        }
        let (created, modified) = dates(&meta);
        if job.only_older_than.is_some_and(|limit| created.max(modified) > limit) {
            job.in_use.fetch_add(meta.len(), Relaxed);
            continue;
        }
        let is_marker = path.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'));
        if job.remove(&path, &meta).is_err() && is_marker {
            return;
        }
    }
    folders.into_par_iter().for_each(|below| {
        if !job.stopped() {
            empty(&below, depth + 1, job);
            job.remove_folder(&below);
        }
    });
}

/// Removes one file or folder from a folder that's being emptied.
fn remove_child(path: &Path, job: &Job) {
    let Some(Ok(_held)) = path.parent().map(hold) else { return };
    match fs::symlink_metadata(path) {
        _ if job.stopped() || path.file_name().is_some_and(is_misread) => {}
        Ok(meta) if is_link(&meta) => {}
        Ok(meta) if meta.is_dir() => {
            empty(path, 0, job);
            job.remove_folder(path);
        }
        Ok(meta) => drop(job.remove(path, &meta)),
        Err(_) => {}
    }
}

/// Removes one thing from a temporary folder, or leaves all of it if any part is in use.
fn remove_thing(pc: &Pc, thing: &Thing, checked_at: i64, job: &Job) {
    if job.progress.cancelled() {
        return;
    }
    // Clearing can take a while, so everything gets a second look right before it goes.
    if old_thing(pc, thing.path.clone(), checked_at).is_err() {
        job.in_use.fetch_add(thing.size, Relaxed);
    } else if let Err(error) = nothing_open(&thing.path, thing.is_dir, 0) {
        job.skip("asking for a file", &error, thing.size);
    } else if thing.is_dir {
        empty(&thing.path, 0, job);
        job.remove_folder(&thing.path);
    } else if let Ok(meta) = fs::symlink_metadata(&thing.path) {
        let _ = job.remove(&thing.path, &meta);
    }
}

/// Fails if a program has any of these files open, runs from one of them or works in one
/// of the folders. It also fails for files marked read-only, because those can't be checked.
fn nothing_open(path: &Path, is_dir: bool, depth: usize) -> io::Result<()> {
    if depth >= MAX_DEPTH {
        return Err(io::Error::other("too deep to check"));
    }
    if is_dir {
        may_be_removed(path)?;
        return fs::read_dir(path)?.try_for_each(|entry| {
            let entry = entry?;
            nothing_open(&entry.path(), entry.file_type()?.is_dir(), depth + 1)
        });
    }
    not_in_use(path)
}

/// Asking to write is what fails for a running program. Nothing gets written.
#[cfg(windows)]
fn not_in_use(path: &Path) -> io::Result<()> {
    use std::os::windows::fs::OpenOptionsExt;
    const GENERIC_WRITE: u32 = 0x4000_0000;
    let mut options = OpenOptions::new();
    let file = alone(options.access_mode(GENERIC_WRITE | DELETE).custom_flags(OPEN_REPARSE_POINT)).open(path)?;
    // Only deleting fails for a file that a program closed but still has in its memory, so that's
    // asked too and taken back. Nobody else can open the file in between.
    goes_when_closed(&file, true)?;
    goes_when_closed(&file, false)
}

#[cfg(not(windows))]
fn not_in_use(path: &Path) -> io::Result<()> {
    alone(OpenOptions::new().write(true)).open(path).map(drop)
}

/// Whether Windows or an antivirus keeps this app away from everything in these folders.
/// Some guard the folders of browsers like that, although the rights look normal. It asks
/// about a few files, without changing them. Being open somewhere is something else.
pub fn is_guarded(folders: &[PathBuf]) -> bool {
    const ENOUGH: usize = 5;
    let mut files = Vec::new();
    for folder in folders {
        some_files(folder, ENOUGH, 0, &mut files);
    }
    !files.is_empty() && files.iter().all(|f| may_be_removed(f).is_err_and(|e| is_denied(&e)))
}

/// Adds up to `most` files from a folder and what's below it.
fn some_files(folder: &Path, most: usize, depth: usize, out: &mut Vec<PathBuf>) {
    let (mut found, mut below) = (Vec::new(), Vec::new());
    for entry in fs::read_dir(folder).into_iter().flatten().flatten().take(200) {
        match entry.file_type() {
            Ok(kind) if kind.is_file() && found.len() < most => found.push(entry.path()),
            Ok(kind) if kind.is_dir() => below.push(entry.path()),
            _ => {}
        }
    }
    let left = most - found.len();
    out.extend(found);
    if left > 0 && depth < 3 {
        below.iter().take(20).for_each(|f| some_files(f, left.min(2), depth + 1, out));
    }
}

/// Windows' codes for "you may not", and for an antivirus that stepped in.
fn is_denied(error: &io::Error) -> bool {
    const VIRUS_INFECTED: i32 = 225;
    const VIRUS_DELETED: i32 = 226;
    error.kind() == io::ErrorKind::PermissionDenied || matches!(error.raw_os_error(), Some(VIRUS_INFECTED | VIRUS_DELETED))
}

/// Asks Windows whether this file or folder could be removed right now, without doing it.
/// Programs that work in a folder don't allow it.
#[cfg(windows)]
pub(crate) fn may_be_removed(path: &Path) -> io::Result<()> {
    use std::os::windows::fs::OpenOptionsExt;
    OpenOptions::new().access_mode(DELETE).custom_flags(THE_FOLDER_ITSELF).open(path).map(drop)
}

#[cfg(not(windows))]
pub(crate) fn may_be_removed(_: &Path) -> io::Result<()> {
    Ok(())
}

#[cfg(windows)]
const DELETE: u32 = 0x0001_0000;
/// Opens a link itself instead of what it leads to.
#[cfg(windows)]
const OPEN_REPARSE_POINT: u32 = 0x0020_0000;

/// Says whether that was the file's last name. Until then its space stays taken.
pub(crate) fn remove_file(path: &Path, meta: &Metadata) -> io::Result<bool> {
    let mut permissions = meta.permissions();
    match remove_if_unused(path) {
        Err(error) if !is_in_use(&error) && permissions.readonly() => {
            // Windows won't delete a file marked read-only until the mark is gone.
            #[allow(clippy::permissions_set_readonly_false)]
            permissions.set_readonly(false);
            fs::set_permissions(path, permissions)?;
            remove_if_unused(path).inspect_err(|_| {
                let _ = fs::set_permissions(path, meta.permissions());
            })
        }
        result => result,
    }
}

/// Deletes a file only if no program has it open, in one step so nothing can slip in between.
#[cfg(windows)]
fn remove_if_unused(path: &Path) -> io::Result<bool> {
    use std::os::windows::fs::OpenOptionsExt;
    let mut options = OpenOptions::new();
    let file = alone(options.access_mode(DELETE).custom_flags(OPEN_REPARSE_POINT)).open(path)?;
    // Drives don't agree on how to count a name that's on its way out, so this comes first.
    let was_last = other_names(&file) == 0;
    goes_when_closed(&file, true).map(|()| was_last)
}

/// Marks an open file so that closing it deletes it, or takes that back. Windows refuses for a file
/// that a program has in its memory. Asking for it while opening the file would hide that.
#[cfg(windows)]
fn goes_when_closed(file: &File, goes: bool) -> io::Result<()> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Wdk::Storage::FileSystem::{FileDispositionInformation, NtSetInformationFile, FILE_DISPOSITION_INFORMATION};
    use windows_sys::Win32::Foundation::{RtlNtStatusToDosError, ERROR_ACCESS_DENIED, ERROR_SHARING_VIOLATION, STATUS_CANNOT_DELETE};
    use windows_sys::Win32::System::IO::IO_STATUS_BLOCK;
    let mark = FILE_DISPOSITION_INFORMATION { DeleteFile: goes };
    let mut done = IO_STATUS_BLOCK::default();
    // SAFETY: the file is open, and Windows is told the real size of `mark`.
    let status = unsafe {
        let size = size_of::<FILE_DISPOSITION_INFORMATION>() as u32;
        NtSetInformationFile(file.as_raw_handle(), &raw mut done, (&raw const mark).cast(), size, FileDispositionInformation)
    };
    let code = match status {
        0.. => return Ok(()),
        // The same answer means two things: it's marked read-only, or a program still uses it.
        STATUS_CANNOT_DELETE if file.metadata().is_ok_and(|m| !m.permissions().readonly()) => ERROR_SHARING_VIOLATION,
        STATUS_CANNOT_DELETE => ERROR_ACCESS_DENIED,
        // SAFETY: this only looks up a number.
        other => unsafe { RtlNtStatusToDosError(other) },
    };
    Err(io::Error::from_raw_os_error(code as i32))
}

/// How many other names a file has. 0 if Windows won't say, as on drives without them.
#[cfg(windows)]
fn other_names(file: &File) -> u32 {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{FileStandardInfo, GetFileInformationByHandleEx, FILE_STANDARD_INFO};
    let mut info = FILE_STANDARD_INFO::default();
    // SAFETY: the file is open, and Windows is told the real size of `info`.
    let worked = unsafe {
        let size = size_of::<FILE_STANDARD_INFO>() as u32;
        GetFileInformationByHandleEx(file.as_raw_handle(), FileStandardInfo, (&raw mut info).cast(), size)
    };
    if worked == 0 { 0 } else { info.NumberOfLinks.saturating_sub(1) }
}

#[cfg(not(windows))]
fn remove_if_unused(path: &Path) -> io::Result<bool> {
    use std::os::unix::fs::MetadataExt;
    let names = fs::symlink_metadata(path)?.nlink();
    fs::remove_file(path).map(|()| names < 2)
}
