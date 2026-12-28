//! Walks a drive and builds a size tree, noting clues the rules need later.

use rayon::prelude::*;
use std::fs::{self, Metadata};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::{SystemTime, UNIX_EPOCH};

const MB: u64 = 1024 * 1024;

const MAYBE_YOURS: [&str; 52] = [
    "txt", "md", "csv", "tsv", "tex", "ics", "vcf", "png", "gif", "webp", "tif", "tiff", "bmp", "svg", "webm", "mp3", "m4a",
    "wav", "flac", "ogg", "opus", "aac", "ai", "indd", "xcf", "kra", "aep", "prproj", "py", "ipynb", "rs", "cs", "c", "cpp",
    "java", "js", "ts", "sql", "zip", "rar", "7z", "vhd", "vhdx", "vmdk", "vdi", "bak", "ess", "srm", "pfx", "p12", "db",
    "sqlite",
];

/// Smaller folders are added to their parent's total but not kept in the tree.
const KEEP_DIR: u64 = 32 * MB;
const KEEP_FILE: u64 = 20 * MB;

/// Folders nested deeper than this are left alone and count as unreadable. Real programs
/// stay far below it, but a broken one can nest thousands and use up all the memory a thread has.
pub const MAX_DEPTH: usize = 256;

/// Clues about what sits directly inside a folder.
pub mod marks {
    pub const CACHEDIR_TAG: u32 = 1;
    pub const CARGO_TOML: u32 = 1 << 1;
    pub const PACKAGE_JSON: u32 = 1 << 2;
    pub const UNITY_ASSETS: u32 = 1 << 3;
    pub const UNITY_SETTINGS: u32 = 1 << 4;
    pub const PROGRAM: u32 = 1 << 5;
    /// The exact package versions are written down, so they can be fetched again.
    pub const PACKAGE_LOCK: u32 = 1 << 6;
    pub const GIT: u32 = 1 << 7;
    /// "Cache" and "Code Cache" side by side, as in browsers and apps built like one.
    pub const CACHE: u32 = 1 << 8;
    pub const CODE_CACHE: u32 = 1 << 9;
}

/// Things worth a warning, found anywhere below a folder.
pub mod holds {
    pub const SAVES: u32 = 1;
    pub const PROFILE_DATA: u32 = 1 << 1;
    pub const GIT_REPO: u32 = 1 << 2;
    pub const DOCUMENTS: u32 = 1 << 3;
    pub const PROGRAM: u32 = 1 << 4;
    /// Links that lead somewhere else. Scanning doesn't follow them.
    pub const LINKS: u32 = 1 << 5;
    /// A folder that couldn't be opened, so anything could be in there.
    pub const UNREADABLE: u32 = 1 << 6;
    pub const PHOTOS_OR_VIDEOS: u32 = 1 << 7;
    /// Types people make themselves, but that programs bring along too.
    pub const MAYBE_YOURS: u32 = 1 << 8;
}

#[derive(Default)]
pub struct Progress {
    pub files: AtomicU64,
    pub bytes: AtomicU64,
    pub unreadable: AtomicU64,
    /// How many bytes there will be in the end, if that's known.
    pub total: AtomicU64,
    cancel: AtomicBool,
    paused: AtomicBool,
    /// Set while work waits for somebody to close a game.
    pub waiting: AtomicBool,
}

impl Progress {
    /// Lets work that can wait do so between two files, or go on.
    pub fn pause(&self, on: bool) {
        self.paused.store(on, Relaxed);
    }

    /// Returns once it's not paused, or cancelled.
    pub fn wait_while_paused(&self) {
        while self.paused.load(Relaxed) && !self.cancelled() {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Relaxed);
    }

    pub fn cancelled(&self) -> bool {
        self.cancel.load(Relaxed)
    }
}

#[derive(Debug, Clone)]
pub struct BigFile {
    pub name: String,
    pub size: u64,
    pub modified: i64,
    pub created: i64,
}

#[derive(Debug, Clone, Default)]
pub struct Dir {
    pub name: String,
    pub size: u64,
    pub files: u64,
    /// Newest file change anywhere below, in Unix seconds. 0 when there are no files.
    pub newest: i64,
    /// When the folder appeared on this drive.
    pub created: i64,
    /// Newest date on anything in here, changed or created. Unpacked files keep their
    /// old dates, so this says more about "how long has it been here" than `newest`.
    pub touched: i64,
    /// Last time something was added to, removed from or renamed in a folder here.
    pub changed: i64,
    pub marks: u32,
    pub holds: u32,
    /// Largest first.
    pub dirs: Vec<Dir>,
    /// Largest first.
    pub big_files: Vec<BigFile>,
}

impl Dir {
    pub fn has(&self, mark: u32) -> bool {
        self.marks & mark == mark
    }

    pub fn holds(&self, what: u32) -> bool {
        self.holds & what != 0
    }

    pub fn child(&self, name: &str) -> Option<&Dir> {
        self.dirs.iter().find(|d| same_name(&d.name, name))
    }

    /// Finds a folder by its path below this one, ignoring upper and lower case.
    pub fn find(&self, below: &Path) -> Option<&Dir> {
        below
            .components()
            .try_fold(self, |dir, part| dir.child(&part.as_os_str().to_string_lossy()))
    }
}

pub fn same_name(a: &str, b: &str) -> bool {
    // Most names are plain letters, and there are millions to compare.
    a.eq_ignore_ascii_case(b) || !(a.is_ascii() && b.is_ascii()) && a.to_lowercase() == b.to_lowercase()
}

/// Scans everything below `root`. Folders that can't be opened are counted in
/// `progress.unreadable` and skipped.
pub fn scan(root: &Path, progress: &Progress) -> Dir {
    let dates = fs::metadata(root).map_or((0, 0), |meta| dates(&meta));
    deep(|| walk(root, root.to_string_lossy().into_owned(), dates, 0, progress))
}

/// Runs `work` with room for very deep folders. Worker threads normally get only 2 MB.
pub fn deep<T: Send>(work: impl FnOnce() -> T + Send) -> T {
    match rayon::ThreadPoolBuilder::new().stack_size(16 * MB as usize).build() {
        Ok(pool) => pool.install(work),
        Err(_) => work(),
    }
}

/// Sizes up one folder, or one file as if it were alone in a folder. Call it inside `deep`.
pub fn measure(path: &Path) -> Dir {
    let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned();
    match fs::symlink_metadata(path) {
        _ if path.file_name().is_some_and(is_misread) => Dir { name, holds: holds::UNREADABLE, ..Dir::default() },
        Ok(meta) if is_link(&meta) => Dir { name, holds: holds::LINKS, ..Dir::default() },
        Ok(meta) if meta.is_dir() => {
            let mut dir = walk(path, name, dates(&meta), 0, &Progress::default());
            dir.holds |= held_by_name(&dir);
            dir
        }
        Ok(meta) => {
            let mut alone = Dir { name: name.clone(), created: dates(&meta).0, ..Dir::default() };
            note_file(&mut alone, name, &meta);
            if only_in_cloud(&meta) {
                alone.holds |= holds::UNREADABLE;
            }
            alone
        }
        Err(_) => Dir { name, holds: holds::UNREADABLE, ..Dir::default() },
    }
}

/// Whether this is a link, junction or anything else that stands in for the real thing.
#[cfg(windows)]
pub fn is_link(meta: &Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const REPARSE_POINT: u32 = 0x400;
    meta.file_type().is_symlink() || meta.file_attributes() & REPARSE_POINT != 0
}

#[cfg(not(windows))]
pub fn is_link(meta: &Metadata) -> bool {
    meta.file_type().is_symlink()
}

/// Whether Windows would read this name as another one. It drops dots and spaces at the end, so ".. " could
/// become the folder above. Few programs can make such names, and what has one is always left alone.
#[cfg(windows)]
pub fn is_misread(name: &std::ffi::OsStr) -> bool {
    use std::os::windows::ffi::OsStrExt;
    name.encode_wide().last().is_some_and(|end| end == u16::from(b'.') || end == u16::from(b' '))
}

#[cfg(not(windows))]
pub fn is_misread(_: &std::ffi::OsStr) -> bool {
    false
}

fn walk(path: &Path, name: String, (created, changed): (i64, i64), depth: usize, progress: &Progress) -> Dir {
    let mut dir = Dir { name, created, touched: created, changed, ..Dir::default() };
    if progress.cancelled() {
        return dir;
    }
    let entries = if depth < MAX_DEPTH { fs::read_dir(path).ok() } else { None };
    let Some(entries) = entries else {
        progress.unreadable.fetch_add(1, Relaxed);
        dir.holds |= holds::UNREADABLE;
        return dir;
    };

    let mut below: Vec<(PathBuf, String, (i64, i64))> = Vec::new();
    for entry in entries {
        // Whatever Windows won't tell about could be anything.
        let Ok(entry) = entry else {
            dir.holds |= holds::UNREADABLE;
            break;
        };
        let Ok(kind) = entry.file_type() else {
            dir.holds |= holds::UNREADABLE;
            continue;
        };
        // Links and junctions point at files that are counted where they really live.
        if kind.is_symlink() {
            dir.holds |= holds::LINKS;
            continue;
        }
        if is_misread(&entry.file_name()) {
            dir.holds |= holds::UNREADABLE;
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            dir.holds |= holds::UNREADABLE;
            continue;
        };
        let name = entry.file_name().to_string_lossy().into_owned();
        if kind.is_dir() {
            note_folder(&mut dir, &name);
            below.push((entry.path(), name, dates(&meta)));
        } else if only_in_cloud(&meta) {
            dir.holds |= holds::UNREADABLE;
        } else {
            note_file(&mut dir, name, &meta);
        }
    }
    progress.files.fetch_add(dir.files, Relaxed);
    progress.bytes.fetch_add(dir.size, Relaxed);

    let children: Vec<Dir> = below
        .into_par_iter()
        .map(|(path, name, dates)| walk(&path, name, dates, depth + 1, progress))
        .collect();

    for child in children {
        dir.size += child.size;
        dir.files += child.files;
        dir.newest = dir.newest.max(child.newest);
        dir.touched = dir.touched.max(child.touched);
        dir.changed = dir.changed.max(child.changed);
        dir.holds |= child.holds | held_by_name(&child);
        if child.size >= KEEP_DIR {
            dir.dirs.push(child);
        }
    }
    dir.dirs.sort_by_key(|d| std::cmp::Reverse(d.size));
    dir.big_files.sort_by_key(|f| std::cmp::Reverse(f.size));
    dir
}

/// What a folder's own name says about what's in it.
fn held_by_name(dir: &Dir) -> u32 {
    if dir.name.eq_ignore_ascii_case(".git") {
        holds::GIT_REPO
    } else if dir.files > 0 && is_save_folder(&dir.name) {
        holds::SAVES
    } else {
        0
    }
}

fn note_folder(dir: &mut Dir, name: &str) {
    if name.eq_ignore_ascii_case(".git") {
        dir.marks |= marks::GIT;
    } else if name.eq_ignore_ascii_case("Assets") {
        dir.marks |= marks::UNITY_ASSETS;
    } else if name.eq_ignore_ascii_case("ProjectSettings") {
        dir.marks |= marks::UNITY_SETTINGS;
    } else if name.eq_ignore_ascii_case("Cache") {
        dir.marks |= marks::CACHE;
    } else if name.eq_ignore_ascii_case("Code Cache") {
        dir.marks |= marks::CODE_CACHE;
    }
}

fn note_file(dir: &mut Dir, name: String, meta: &Metadata) {
    let size = meta.len();
    let (created, modified) = dates(meta);
    dir.size += size;
    dir.files += 1;
    dir.newest = dir.newest.max(modified);
    dir.touched = dir.touched.max(modified).max(created);

    if name.eq_ignore_ascii_case("CACHEDIR.TAG") {
        dir.marks |= marks::CACHEDIR_TAG;
    } else if name.eq_ignore_ascii_case("Cargo.toml") {
        dir.marks |= marks::CARGO_TOML;
    } else if name.eq_ignore_ascii_case("package.json") {
        dir.marks |= marks::PACKAGE_JSON;
    } else if ["package-lock.json", "yarn.lock", "pnpm-lock.yaml", "bun.lock", "bun.lockb"]
        .iter()
        .any(|n| name.eq_ignore_ascii_case(n))
    {
        dir.marks |= marks::PACKAGE_LOCK;
    }

    if let Some((_, ext)) = name.rsplit_once('.') {
        let is = |list: &[&str]| list.iter().any(|e| ext.eq_ignore_ascii_case(e));
        if is(&["exe"]) {
            dir.marks |= marks::PROGRAM;
            dir.holds |= holds::PROGRAM;
        } else if is(&["sav", "save"]) {
            dir.holds |= holds::SAVES;
        } else if is(&["profdata", "profraw", "pgd"]) {
            dir.holds |= holds::PROFILE_DATA;
        } else if is(&[
            "doc", "docx", "docm", "xls", "xlsx", "xlsm", "xlsb", "ppt", "pptx", "pptm", "odt", "ods", "odp", "odg", "rtf",
            "pdf", "epub", "one", "eml", "msg", "pst", "psd", "blend", "dwg", "kdb", "kdbx",
        ]) {
            dir.holds |= holds::DOCUMENTS;
        } else if is(&["jpg", "jpeg", "heic", "raw", "cr2", "cr3", "nef", "arw", "dng", "mp4", "mov", "mkv", "avi", "wmv", "m4v", "3gp"]) {
            dir.holds |= holds::PHOTOS_OR_VIDEOS;
        } else if is(&MAYBE_YOURS) {
            dir.holds |= holds::MAYBE_YOURS;
        }
    }

    if size >= KEEP_FILE {
        dir.big_files.push(BigFile { name, size, modified, created });
    }
}

pub fn is_save_folder(name: &str) -> bool {
    ["saves", "savegames", "savedgames", "saved games", "savedata"]
        .iter()
        .any(|s| name.eq_ignore_ascii_case(s))
}

fn secs(time: std::io::Result<SystemTime>) -> i64 {
    time.ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs() as i64)
}

/// When it was created and when it last changed.
pub(crate) fn dates(meta: &Metadata) -> (i64, i64) {
    (secs(meta.created()), secs(meta.modified()))
}

/// OneDrive files that haven't been downloaded report a size but use no space.
#[cfg(windows)]
pub(crate) fn only_in_cloud(meta: &Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const OFFLINE: u32 = 0x1000;
    const RECALL_ON_DATA_ACCESS: u32 = 0x40_0000;
    meta.file_attributes() & (OFFLINE | RECALL_ON_DATA_ACCESS) != 0
}

#[cfg(not(windows))]
pub(crate) fn only_in_cloud(_: &Metadata) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;

    fn put(root: &Path, path: &str, size: u64) {
        let full = root.join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        File::create(full).unwrap().set_len(size).unwrap();
    }

    #[test]
    fn adds_up_sizes_and_drops_small_folders() {
        let t = tempfile::tempdir().unwrap();
        put(t.path(), "big/one.bin", 40 * MB);
        put(t.path(), "big/deep/two.bin", 5 * MB);
        put(t.path(), "small/three.bin", MB);
        put(t.path(), "big/clip.mp4", 0);

        let progress = Progress::default();
        let tree = scan(t.path(), &progress);

        assert_eq!(tree.size, 46 * MB);
        assert_eq!(tree.files, 4);
        assert_eq!(progress.files.load(Relaxed), 4);
        assert_eq!(progress.bytes.load(Relaxed), 46 * MB);
        assert_eq!(tree.dirs.len(), 1);
        assert_eq!(tree.dirs[0].size, 45 * MB);
    }

    #[test]
    fn saves_buried_in_a_cache_folder_are_noticed_at_the_top() {
        let t = tempfile::tempdir().unwrap();
        put(t.path(), "old-build/cache/shaders.bin", 40 * MB);
        put(t.path(), "old-build/data/user/saves/slot1/0", 300);
        put(t.path(), "clean/cache/shaders.bin", 40 * MB);

        let tree = scan(t.path(), &Progress::default());

        assert!(tree.child("old-build").unwrap().holds(holds::SAVES));
        assert!(!tree.child("clean").unwrap().holds(holds::SAVES));
    }

    #[test]
    fn an_empty_saves_folder_is_not_a_warning() {
        let t = tempfile::tempdir().unwrap();
        put(t.path(), "game/data.bin", 40 * MB);
        fs::create_dir_all(t.path().join("game/saves")).unwrap();

        let tree = scan(t.path(), &Progress::default());
        assert!(!tree.child("game").unwrap().holds(holds::SAVES));
    }

    #[test]
    fn finds_folders_whatever_the_letter_case() {
        let t = tempfile::tempdir().unwrap();
        put(t.path(), "Users/Me/AppData/cache.bin", 40 * MB);

        let tree = scan(t.path(), &Progress::default());
        assert!(tree.find(Path::new("users/me/appdata")).is_some());
        assert!(tree.find(Path::new("users/me/other")).is_none());
    }

    #[test]
    fn measures_a_folder_or_a_single_file() {
        let t = tempfile::tempdir().unwrap();
        put(t.path(), "thing/letter.docx", 5);
        put(t.path(), "thing/deep/data.bin", 7);

        let folder = measure(&t.path().join("thing"));
        assert_eq!((folder.size, folder.files), (12, 2));
        assert!(folder.holds(holds::DOCUMENTS) && !folder.holds(holds::UNREADABLE));
        assert!(folder.touched > 0);

        let file = measure(&t.path().join("thing/letter.docx"));
        assert_eq!((file.size, file.files), (5, 1));
        assert!(file.holds(holds::DOCUMENTS));

        assert!(measure(&t.path().join("missing")).holds(holds::UNREADABLE));
    }

    #[test]
    fn a_cancelled_scan_stops() {
        let t = tempfile::tempdir().unwrap();
        put(t.path(), "a/one.bin", 40 * MB);

        let progress = Progress::default();
        progress.cancel();
        assert_eq!(scan(t.path(), &progress).size, 0);
    }

    #[test]
    fn a_pause_lasts_until_it_goes_on_or_stops() {
        for end in [|p: &Progress| p.pause(false), |p: &Progress| p.cancel()] {
            let progress = Progress::default();
            progress.wait_while_paused();
            progress.pause(true);
            std::thread::scope(|s| {
                let waiting = s.spawn(|| progress.wait_while_paused());
                std::thread::sleep(std::time::Duration::from_millis(50));
                assert!(!waiting.is_finished());
                end(&progress);
            });
        }
    }
}
