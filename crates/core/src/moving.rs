//! Moves a game to another drive and leaves a link where it was, so its launcher and shortcuts still find it.
//!
//! The game is copied and every file compared with the original. Only then do the two change places, and only after
//! that does the old copy go. At every moment one whole copy is there, and a note says what was going on. If the PC
//! goes off halfway, `mend` puts the whole copy back where the launcher looks for it.

use crate::clear::{hold, is_direct, is_on_ntfs, may_be_removed, reaches_too_far, remove_file, Trouble};
use crate::games::{folders_for_games, is_inside, same_path, Game, Launcher};
use crate::launchers::written;
use crate::pc::Pc;
use crate::places::{as_on_drive, straight};
use crate::rules::tidy;
use crate::running::{alone, is_in_use, is_program_in};
use crate::scan::{is_link, is_misread, Progress, MAX_DEPTH};
use crate::shrink::is_anti_cheat;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File, FileTimes, Metadata, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant, SystemTime};

/// Always left free on the other drive.
const SPARE: u64 = 1 << 30;
/// What the smallest file takes up.
const CLUSTER: u64 = 4096;
/// How much is copied and compared at once.
const AT_ONCE: usize = 1 << 20;
/// No drive reads less than this at once, or needs more.
const SECTOR: usize = 4096;
const BACK: &str = "putting the game back";
const ASIDE: &str = "moving the old copy aside";
const LOOK_EVERY: Duration = Duration::from_secs(2);
/// Ends of the names of a copy that isn't finished, and of an old one that's on its way out.
/// In the name of every folder that's only there during a move.
pub(crate) const COPY: &str = ".meltem-";
const NEW: &str = ".meltem-new";
const OLD: &str = ".meltem-old";

/// Why a game stays where it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Stays {
    /// It's running.
    Open,
    /// The folder isn't what it was during the check, or changed while it was copied.
    Changed,
    /// Its launcher moves games itself, or may not cope with a link.
    NotThis,
    /// It comes with something against cheating, which may not like links.
    AntiCheat,
    /// There are links or odd files in it, so a copy wouldn't be the same.
    Special,
    /// The other drive isn't one where this works.
    Drive,
    /// Only an administrator may change the folder.
    Rights,
    /// There's not enough room on the other drive.
    NoRoom,
    /// A program has some of its files open.
    InUse,
    /// The last move isn't tidied up yet.
    Unfinished,
    /// The copy wasn't the same, or something else went wrong. The game is as it was.
    Failed,
    /// It couldn't be put back yet. It's whole, but its launcher doesn't find it until `mend` worked.
    Astray,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Moved {
    /// Set when the game stays where it was.
    pub refused: Option<Stays>,
    /// Where it is now, if it moved.
    #[serde(skip)]
    pub to: Option<PathBuf>,
    /// Whether somebody stopped it. The game stays where it was then, too.
    pub is_stopped: bool,
    /// How much of the old copy couldn't be removed yet.
    pub left: u64,
    /// How often each thing went wrong, for the error report.
    #[serde(skip)]
    pub troubles: BTreeMap<Trouble, u64>,
}

/// What's going on, written down before anything changes.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Note {
    name: String,
    /// Where the game is, and what that folder is called while it's on its way out.
    from: PathBuf,
    old: PathBuf,
    /// What the copy is called until it's whole, and where it goes.
    new: PathBuf,
    to: PathBuf,
    /// Where the launcher looks: the same as `from`, or a link that was left there last time.
    place: PathBuf,
}

/// Half a copy, or an old one, that a move left behind.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Leftover {
    pub name: String,
    pub size: u64,
    /// Whether the game did get to its new place.
    pub is_moved: bool,
    /// Whether the launcher doesn't find the game yet, because putting it back didn't work.
    pub is_astray: bool,
}

/// Something in the game's folder, by its path from there. Folders come before what's in them.
#[derive(Debug, Clone, PartialEq)]
struct Entry {
    path: PathBuf,
    /// Size and date of a file. `None` for a folder.
    file: Option<(u64, SystemTime)>,
}

/// Why it stopped: a reason to say, or something Windows didn't do.
enum Halt {
    Stays(Stays),
    Stopped,
    Error(&'static str, io::Error),
}

impl From<Stays> for Halt {
    fn from(why: Stays) -> Self {
        Halt::Stays(why)
    }
}

/// Names the step for the error report.
trait Doing<T> {
    fn doing(self, step: &'static str) -> Result<T, Halt>;
}

impl<T> Doing<T> for io::Result<T> {
    fn doing(self, step: &'static str) -> Result<T, Halt> {
        self.map_err(|e| Halt::Error(step, e))
    }
}

/// Moves a game to the drive at `drive`. `note` is a file of the app's own. `progress` counts every byte twice, once
/// for copying and once for comparing, and can stop it until the last file is compared.
pub fn move_to(pc: &Pc, game: &Game, drive: &Path, note: &Path, progress: &Progress) -> Moved {
    let mut moved = Moved::default();
    if note.exists() && !may_forget(pc, note) {
        return Moved { refused: Some(Stays::Unfinished), ..moved };
    }
    match try_to(pc, game, drive, note, progress) {
        Ok((to, left)) => (moved.to, moved.left) = (Some(to), left),
        Err(Halt::Stopped) => moved.is_stopped = true,
        Err(Halt::Stays(why)) => moved.refused = Some(why),
        Err(Halt::Error(step, error)) => {
            moved.refused = Some(match error.kind() {
                _ if step == BACK => Stays::Astray,
                _ if is_in_use(&error) => Stays::InUse,
                // The rights were fine before. Windows says this about a folder with an open file in it, too.
                io::ErrorKind::PermissionDenied if step == ASIDE => Stays::InUse,
                io::ErrorKind::PermissionDenied => Stays::Rights,
                io::ErrorKind::StorageFull => Stays::NoRoom,
                _ => Stays::Failed,
            });
            moved.troubles.insert(Trouble { step, code: error.raw_os_error() }, 1);
        }
    }
    moved
}

fn try_to(pc: &Pc, game: &Game, drive: &Path, note: &Path, progress: &Progress) -> Result<(PathBuf, u64), Halt> {
    let from = &game.path;
    // The others move games themselves, or may not cope with a link. Nothing looks for a game without a launcher but
    // its shortcuts, and they follow the link. The screen warns that nothing can repair it.
    use Launcher::{Ea, Epic, Folder, Gog, Rockstar, Ubisoft};
    if !matches!(game.launcher, Epic | Ea | Gog | Ubisoft | Rockstar | Folder) {
        return Err(Stays::NotThis.into());
    }
    let place = if game.launcher == Folder { loose_place_of(pc, from) } else { place_of(pc, from) }.ok_or(Stays::Changed)?;
    let name = from.file_name().ok_or(Stays::Changed)?.to_string_lossy().into_owned();
    if reaches_too_far(from, &pc.places) || is_inside(from, &pc.places.windows) || !is_direct(from) {
        return Err(Stays::Changed.into());
    }
    may_be_removed(from).doing("asking whether the game may be moved")?;
    let held = hold(from).map_err(|_| Stays::Changed)?;

    let drives = pc.drives_now();
    let target = drives.iter().find(|d| same_path(&d.path, drive)).ok_or(Stays::Drive)?;
    // Only Windows' own file system has links like these. The link stands on the drive the launcher looks at.
    if is_inside(from, &target.path) || !is_on_ntfs(&target.path) || !place.parent().is_some_and(is_on_ntfs) {
        return Err(Stays::Drive.into());
    }
    let entries = look(from)?;
    let program = |e: &Entry| e.path.file_name().map(|n| n.to_string_lossy().to_lowercase()).filter(|n| n.ends_with(".exe"));
    let programs: HashSet<String> = entries.iter().filter_map(program).collect();
    let is_open = || is_program_in(&[from, &place], &programs);
    if is_open() {
        return Err(Stays::Open.into());
    }
    let size: u64 = entries.iter().filter_map(|e| e.file).map(|(size, _)| size).sum();
    let needed: u64 = entries.iter().map(|e| e.file.map_or(CLUSTER, |(size, _)| size.next_multiple_of(CLUSTER))).sum();
    if target.free < needed.saturating_add(SPARE) {
        return Err(Stays::NoRoom.into());
    }

    // Back to where it came from, or into a folder for games.
    let is_back = !same_path(&place, from) && is_inside(&place, &target.path);
    let to = if is_back {
        place.clone()
    } else {
        let games = target.path.join("Games");
        if !games.exists() {
            fs::create_dir(&games).doing("making a folder for games")?;
        }
        free_name(&games, &name).ok_or(Stays::Drive)?
    };
    let above = |path: &Path| path.parent().map(Path::to_path_buf).ok_or(Stays::Changed);
    // Nobody can swap the folders around it for links meanwhile.
    let mut around = Vec::new();
    for folder in [above(from)?, above(&place)?, above(&to)?] {
        if !is_direct(&folder) {
            return Err(Stays::Special.into());
        }
        around.push(hold(&folder).doing("opening the folder around it")?);
    }
    let end = |folder: PathBuf, name: &str, end: &str| free_name(&folder, &format!("{name}{end}")).ok_or(Stays::Failed);
    let trial = end(above(&place)?, &name, ".meltem-test")?;
    let plan = Note { new: end(above(&to)?, &name, NEW)?, old: end(above(from)?, &name, OLD)?, name: game.name.clone(), from: from.clone(), to, place: place.clone() };
    // Not after hours of copying: may anything be made and removed here?
    for folder in [&plan.old, &trial] {
        fs::create_dir(folder).and_then(|()| fs::remove_dir(folder)).doing("trying whether folders may be changed")?;
    }
    for entry in &entries {
        may_be_removed(&from.join(&entry.path)).doing("asking whether the old copy may go")?;
    }

    let noted = write_note(note, &plan).doing("writing down what's going on")?;
    progress.total.store(size * 2, Relaxed);
    let copied = copy_all(from, &plan.new, &entries, progress, &is_open)
        .and_then(|()| compare_all(from, &plan.new, &entries, progress, &is_open))
        // From here on it can't be stopped any more, and it only takes a moment.
        .and_then(|()| if progress.cancelled() { Err(Halt::Stopped) } else { Ok(()) })
        .and_then(|()| if is_open() { Err(Stays::Open.into()) } else { Ok(()) })
        .and_then(|()| {
            drop(held);
            switch(&plan, &entries)
        });
    if let Err(why) = copied {
        // Usually the game is where it was. If it couldn't be put back, both copies stay until `mend` can do it.
        if is_folder(&plan.from) {
            remove_all(&plan.new, &entries);
        }
        forget(note, noted, &plan);
        return Err(why);
    }
    let left = match trip(7) {
        Ok(()) => remove_all(&plan.old, &entries),
        Err(_) => size,
    };
    forget(note, noted, &plan);
    Ok((plan.to, left))
}

/// Removes the note, unless there's still something to tidy up.
fn forget(note: &Path, noted: File, plan: &Note) {
    drop(noted);
    if !is_folder(&plan.new) && !is_folder(&plan.old) && (is_in_place(plan) || is_back(plan)) {
        let _ = fs::remove_file(note);
    }
}

/// Where the launcher looks for the game that's in this folder: right there, or at a link that leads to it.
fn place_of(pc: &Pc, folder: &Path) -> Option<PathBuf> {
    first_place(written(pc).into_iter().map(|g| tidy(&g.path)), folder)
}

/// The same for a game without a launcher. Nobody wrote down where it was, but a link in a folder for games says so.
fn loose_place_of(pc: &Pc, folder: &Path) -> Option<PathBuf> {
    let drives: Vec<PathBuf> = pc.drives_now().into_iter().map(|d| d.path).collect();
    let around = folders_for_games(&drives);
    if !around.iter().any(|f| folder.parent().is_some_and(|above| same_path(f, above))) {
        return None;
    }
    let links = around.iter().filter_map(|f| fs::read_dir(f).ok()).flatten().flatten();
    let links = links.filter(|e| e.metadata().is_ok_and(|meta| is_link(&meta))).map(|e| e.path());
    first_place(links.chain([folder.to_path_buf()]), folder)
}

/// The first link that leads to the folder, or the folder itself if it's one of the places.
fn first_place(places: impl Iterator<Item = PathBuf>, folder: &Path) -> Option<PathBuf> {
    let places: Vec<PathBuf> = places.filter(|p| same_path(&tidy(&as_on_drive(p.clone())), folder)).collect();
    let link = places.iter().find(|p| fs::symlink_metadata(p).is_ok_and(|meta| is_link(&meta)));
    match link {
        Some(link) => {
            // Links further up are resolved, so only the last one is left.
            let around = straight(link.parent()?)?;
            Some(around.join(link.file_name()?))
        }
        None => (!places.is_empty()).then(|| folder.to_path_buf()),
    }
}

/// A name that isn't taken yet.
fn free_name(folder: &Path, name: &str) -> Option<PathBuf> {
    let names = std::iter::once(name.to_owned()).chain((2..10).map(|n| format!("{name} {n}")));
    names.map(|n| folder.join(n)).find(|p| fs::symlink_metadata(p).is_err_and(|e| e.kind() == io::ErrorKind::NotFound))
}

// ---- Looking at what's there

/// Everything in the game's folder, or why it can't be copied as it is.
fn look(folder: &Path) -> Result<Vec<Entry>, Halt> {
    fn read(root: &Path, below: &Path, depth: usize, out: &mut Vec<Entry>) -> Result<(), Halt> {
        if depth >= MAX_DEPTH {
            return Err(Stays::Special.into());
        }
        for entry in fs::read_dir(root.join(below)).doing("listing a folder")? {
            let entry = entry.doing("listing a folder")?;
            let meta = entry.metadata().doing("looking at a file")?;
            let name = entry.file_name();
            if is_anti_cheat(&name.to_string_lossy().to_lowercase()) {
                return Err(Stays::AntiCheat.into());
            }
            if is_link(&meta) || is_misread(&name) || is_special(&meta) {
                return Err(Stays::Special.into());
            }
            let path = below.join(name);
            if meta.is_dir() {
                out.push(Entry { path: path.clone(), file: None });
                read(root, &path, depth + 1, out)?;
            } else {
                out.push(Entry { path, file: Some((meta.len(), meta.modified().doing("looking at a file")?)) });
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    read(folder, Path::new(""), 0, &mut out)?;
    Ok(out)
}

/// Whether the folder still holds exactly this.
fn is_same(folder: &Path, entries: &[Entry]) -> bool {
    let sorted = |mut all: Vec<Entry>| {
        all.sort_by(|a, b| a.path.cmp(&b.path));
        all
    };
    look(folder).is_ok_and(|now| sorted(now) == sorted(entries.to_vec()))
}

// ---- Copying and comparing

fn copy_all(from: &Path, new: &Path, entries: &[Entry], progress: &Progress, is_open: &dyn Fn() -> bool) -> Result<(), Halt> {
    trip(1).doing("making a folder")?;
    fs::create_dir(new).doing("making a folder")?;
    let mut watch = Watch::new(progress, is_open);
    let mut buffer = vec![0; AT_ONCE];
    for Entry { path, file } in entries {
        watch.look()?;
        let (source, copy) = (from.join(path), new.join(path));
        let Some((_, modified)) = file else {
            fs::create_dir(copy).doing("making a folder")?;
            continue;
        };
        trip(2).doing("copying a file")?;
        let mut input = open_still(&source).doing("opening a game's file")?;
        let meta = input.metadata().doing("looking at a file")?;
        let mut output = create_like(&copy, &meta).doing("making a file")?;
        loop {
            let read = input.read(&mut buffer).doing("reading a game's file")?;
            if read == 0 {
                break;
            }
            output.write_all(&buffer[..read]).doing("copying a file")?;
            progress.bytes.fetch_add(read as u64, Relaxed);
            watch.look()?;
        }
        output.set_times(times(&meta, *modified)).doing("copying a file's dates")?;
    }
    Ok(())
}

/// Reads both copies in full. Any difference at all means it stays where it is.
fn compare_all(from: &Path, new: &Path, entries: &[Entry], progress: &Progress, is_open: &dyn Fn() -> bool) -> Result<(), Halt> {
    let mut watch = Watch::new(progress, is_open);
    let (mut one, mut two) = (Aligned::new(), Aligned::new());
    for Entry { path, file } in entries {
        let Some((size, _)) = file else { continue };
        trip(3).doing("comparing a file")?;
        let mut source = open_still(&from.join(path)).doing("opening a game's file")?;
        let mut copy = open_from_drive(&new.join(path)).doing("opening the copy")?;
        let mut done = 0;
        loop {
            let a = fill(&mut source, one.bytes()).doing("reading a game's file")?;
            let b = fill(&mut copy, two.bytes()).doing("reading the copy")?;
            if a != b || one.bytes()[..a] != two.bytes()[..b] {
                return Err(Halt::Error("comparing a file", io::ErrorKind::InvalidData.into()));
            }
            done += a as u64;
            progress.bytes.fetch_add(a as u64, Relaxed);
            watch.look()?;
            if a < AT_ONCE {
                break;
            }
        }
        if done != *size {
            return Err(Stays::Changed.into());
        }
        progress.files.fetch_add(1, Relaxed);
    }
    Ok(())
}

/// Reads until the buffer is full or the file ends. Past Windows' own memory, only whole sectors can be asked for, so
/// anything else has to be the end.
fn fill(file: &mut File, buffer: &mut [u8]) -> io::Result<usize> {
    let mut at = 0;
    while at < buffer.len() {
        match file.read(&mut buffer[at..])? {
            0 => break,
            read => at += read,
        }
        if at % SECTOR != 0 {
            break;
        }
    }
    Ok(at)
}

/// Looks now and then whether somebody pressed Stop or started the game.
struct Watch<'a> {
    progress: &'a Progress,
    is_open: &'a dyn Fn() -> bool,
    looked: Instant,
}

impl<'a> Watch<'a> {
    fn new(progress: &'a Progress, is_open: &'a dyn Fn() -> bool) -> Self {
        Watch { progress, is_open, looked: Instant::now() }
    }

    fn look(&mut self) -> Result<(), Halt> {
        if self.progress.cancelled() {
            return Err(Halt::Stopped);
        }
        if self.looked.elapsed() >= LOOK_EVERY {
            if (self.is_open)() {
                return Err(Stays::Open.into());
            }
            self.looked = Instant::now();
        }
        Ok(())
    }
}

/// Memory that starts where a drive's sectors would, which reading past Windows' own memory needs.
struct Aligned(Vec<u8>, usize);

impl Aligned {
    fn new() -> Self {
        let memory = vec![0; AT_ONCE + SECTOR];
        let start = memory.as_ptr().align_offset(SECTOR).min(SECTOR);
        Aligned(memory, start)
    }

    fn bytes(&mut self) -> &mut [u8] {
        &mut self.0[self.1..self.1 + AT_ONCE]
    }
}

// ---- Changing places

/// Puts the copy where the game was. If anything goes wrong, everything goes back to how it was.
fn switch(plan: &Note, entries: &[Entry]) -> Result<(), Halt> {
    trip(4).doing(ASIDE)?;
    patiently(|| fs::rename(&plan.from, &plan.old)).doing(ASIDE)?;
    let switched = (|| {
        // Nothing in there can be open now, or it couldn't have been renamed.
        if !is_same(&plan.old, entries) {
            return Err(Stays::Changed.into());
        }
        trip(5).doing("putting the copy in place")?;
        if !same_path(&plan.place, &plan.from) {
            remove_link(&plan.place).doing("removing the old link")?;
        }
        patiently(|| fs::rename(&plan.new, &plan.to)).doing("putting the copy in place")?;
        trip(6).doing("leaving a link")?;
        if !same_path(&plan.to, &plan.place) {
            make_link(&plan.place, &plan.to).doing("leaving a link")?;
        }
        if is_in_place(plan) { Ok(()) } else { Err(Stays::Failed.into()) }
    })();
    if switched.is_err() {
        put_back(plan).doing(BACK)?;
    }
    switched
}

/// Whether the launcher finds the game in its new place.
fn is_in_place(plan: &Note) -> bool {
    is_folder(&plan.to) && straight(&plan.place).is_some_and(|real| same_path(&real, &plan.to))
}

/// Whether the launcher finds the game where it was before.
fn is_back(plan: &Note) -> bool {
    is_folder(&plan.from) && straight(&plan.place).is_some_and(|real| same_path(&real, &plan.from))
}

/// Undoes as much of `switch` as was done. Nothing is deleted, only renamed.
fn put_back(plan: &Note) -> io::Result<()> {
    if is_folder(&plan.old) {
        put_folders_back(plan)?;
    }
    if is_folder(&plan.from) && fs::symlink_metadata(&plan.place).is_err() {
        trip(9)?;
        make_link(&plan.place, &plan.from)?;
    }
    Ok(())
}

fn put_folders_back(plan: &Note) -> io::Result<()> {
    trip(8)?;
    if fs::symlink_metadata(&plan.place).is_ok_and(|meta| is_link(&meta)) {
        remove_link(&plan.place)?;
    }
    if is_folder(&plan.to) && !plan.new.exists() {
        patiently(|| fs::rename(&plan.to, &plan.new))?;
    }
    patiently(|| fs::rename(&plan.old, &plan.from))
}

/// A folder itself, not a link to one.
fn is_folder(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.is_dir() && !is_link(&meta))
}

/// A search or an antivirus may just be looking at it.
fn patiently(work: impl Fn() -> io::Result<()>) -> io::Result<()> {
    for _ in 0..8 {
        match work() {
            Err(e) if is_in_use(&e) || e.kind() == io::ErrorKind::PermissionDenied => std::thread::sleep(Duration::from_millis(250)),
            done => return done,
        }
    }
    work()
}

// ---- Removing copies

/// Removes what was copied from a copy, and nothing else: whatever turned up since stays. Returns how much is left.
fn remove_all(copy: &Path, entries: &[Entry]) -> u64 {
    let Ok(held) = hold(copy) else { return 0 };
    let mut left = 0;
    // What's in a folder comes after it, so the other way round every folder is empty when it's its turn.
    for Entry { path, file } in entries.iter().rev() {
        let path = copy.join(path);
        let Ok(meta) = fs::symlink_metadata(&path) else { continue };
        if is_link(&meta) || meta.is_dir() != file.is_none() {
            continue;
        }
        if file.is_none() {
            let _ = fs::remove_dir(&path);
        } else if remove_file(&path, &meta).is_err() {
            left += meta.len();
        }
    }
    drop(held);
    let _ = fs::remove_dir(copy);
    left
}

// ---- After it was cut off

/// Nobody else can open the note until the file is dropped, so a second window of this app leaves it alone.
fn write_note(note: &Path, plan: &Note) -> io::Result<File> {
    if let Some(folder) = note.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut file = alone(OpenOptions::new().write(true).create_new(true)).open(note)?;
    file.write_all(&serde_json::to_vec(plan)?)?;
    // It has to be there before anything else happens.
    file.sync_all()?;
    Ok(file)
}

/// `None` if there's nothing in it that this app wrote.
fn read_note(note: &Path) -> io::Result<Option<Note>> {
    let Ok(plan) = serde_json::from_slice::<Note>(&fs::read(note)?) else { return Ok(None) };
    let is_ours = |path: &Path, end: &str| path.is_absolute() && path.file_name().is_some_and(|n| n.to_string_lossy().contains(end));
    Ok((is_ours(&plan.new, NEW) && is_ours(&plan.old, OLD)).then_some(plan))
}

/// Call it before anything else. If a move was cut off, this puts the game back where its launcher looks, and says
/// what's left to tidy up. It deletes nothing but its own note, once there's nothing left. Fails while a move is
/// going on in another window.
pub fn mend(pc: &Pc, note: &Path) -> io::Result<Option<Leftover>> {
    if !note.exists() {
        return Ok(None);
    }
    let Some(plan) = read_note(note)? else {
        // It was cut off while writing the note, so nothing had begun.
        fs::remove_file(note)?;
        return Ok(None);
    };
    if !is_in_place(&plan) && put_back(&plan).is_err() {
        return Ok(Some(Leftover { name: plan.name, size: 0, is_moved: false, is_astray: true }));
    }
    let is_moved = is_in_place(&plan) && !is_folder(&plan.from);
    let copy = if is_moved { &plan.old } else { &plan.new };
    // Without one of the drives it can't tell, so the note stays until that's back.
    if [&plan.old, &plan.new, &plan.place].into_iter().any(|path| is_away(pc, path)) {
        return Ok(None);
    }
    if !is_folder(copy) {
        fs::remove_file(note)?;
        return Ok(None);
    }
    Ok(Some(Leftover { name: plan.name, size: crate::scan::deep(|| crate::scan::measure(copy)).size, is_moved, is_astray: false }))
}

/// Whether the drive this is on isn't connected right now.
fn is_away(pc: &Pc, path: &Path) -> bool {
    !pc.drives_now().iter().any(|d| is_inside(path, &d.path))
}

/// Removes the note if there's nothing to tidy up, or only half a copy on a drive that may never come back.
fn may_forget(pc: &Pc, note: &Path) -> bool {
    let is_known = |plan: Note| !is_folder(&plan.old) && !is_away(pc, &plan.old) && !is_away(pc, &plan.place) && is_away(pc, &plan.new);
    matches!(mend(pc, note), Ok(None))
        && (!note.exists() || read_note(note).is_ok_and(|plan| plan.is_some_and(is_known)) && fs::remove_file(note).is_ok())
}

/// Removes what a move left behind, after somebody said so. Returns how much is still there.
pub fn tidy_up(pc: &Pc, note: &Path) -> io::Result<u64> {
    let Some(leftover) = mend(pc, note)? else { return Ok(0) };
    let Some(plan) = read_note(note)? else { return Ok(0) };
    if leftover.is_astray {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let (copy, whole) = if leftover.is_moved { (&plan.old, &plan.to) } else { (&plan.new, &plan.from) };
    // Never the only copy.
    if !is_folder(whole) || !is_direct(copy) || same_path(copy, whole) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut entries = look(copy).map_err(|_| io::Error::from(io::ErrorKind::InvalidData))?;
    if leftover.is_moved {
        // Whatever came into the old copy after the move began isn't the game's.
        let began = fs::metadata(note)?.modified()?;
        let is_new = |e: &Entry| fs::metadata(copy.join(&e.path)).and_then(|meta| meta.created()).is_ok_and(|at| at > began);
        entries.retain(|e| e.file.is_none() || !is_new(e));
    }
    let left = remove_all(copy, &entries);
    if !is_folder(copy) {
        fs::remove_file(note)?;
    }
    Ok(left)
}

// ---- Tests can make it fail or break off at any step

#[cfg(not(any(test, feature = "pretend")))]
fn trip(_: u8) -> io::Result<()> {
    Ok(())
}

#[cfg(any(test, feature = "pretend"))]
thread_local! {
    /// The step to stop at, and whether that looks like a PC that went off instead of a mistake.
    pub static TRIP: std::cell::Cell<Option<(u8, bool)>> = const { std::cell::Cell::new(None) };
}

#[cfg(any(test, feature = "pretend"))]
fn trip(step: u8) -> io::Result<()> {
    match TRIP.get() {
        Some((at, true)) if at == step => std::panic::panic_any("the PC went off"),
        // Nothing is put back before something else went wrong.
        Some((at, false)) if at == step || at > 7 && step == 6 => Err(io::Error::other("made to fail")),
        _ => Ok(()),
    }
}

// ---- What only Windows can do

#[cfg(windows)]
use on_windows::*;

#[cfg(windows)]
mod on_windows {
    use super::*;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::fs::{FileTimesExt, MetadataExt, OpenOptionsExt};
    use std::os::windows::io::AsRawHandle;
    use std::ptr::null_mut;
    use windows_sys::Win32::Foundation::GENERIC_WRITE;
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_ENCRYPTED, FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_READONLY, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS,
        FILE_ATTRIBUTE_RECALL_ON_OPEN, FILE_ATTRIBUTE_SYSTEM, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_NO_BUFFERING, FILE_FLAG_OPEN_REPARSE_POINT,
        FILE_SHARE_READ,
    };
    use windows_sys::Win32::System::Ioctl::FSCTL_SET_REPARSE_POINT;
    use windows_sys::Win32::System::IO::DeviceIoControl;

    /// Files that aren't really here, or that only this Windows can read.
    pub fn is_special(meta: &Metadata) -> bool {
        const SPECIAL: u32 =
            FILE_ATTRIBUTE_ENCRYPTED | FILE_ATTRIBUTE_OFFLINE | FILE_ATTRIBUTE_RECALL_ON_OPEN | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS;
        meta.file_attributes() & SPECIAL != 0
    }

    /// Nobody can write to it while it's open.
    pub fn open_still(path: &Path) -> io::Result<File> {
        OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(path)
    }

    /// Reads what's really on the drive, not what Windows still remembers of it.
    pub fn open_from_drive(path: &Path) -> io::Result<File> {
        OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).custom_flags(FILE_FLAG_NO_BUFFERING).open(path)
    }

    /// A new file that's hidden or read-only if the other one is.
    pub fn create_like(path: &Path, meta: &Metadata) -> io::Result<File> {
        const KEPT: u32 = FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_READONLY | FILE_ATTRIBUTE_SYSTEM;
        OpenOptions::new().write(true).create_new(true).attributes(meta.file_attributes() & KEPT).open(path)
    }

    pub fn times(meta: &Metadata, modified: SystemTime) -> FileTimes {
        let times = FileTimes::new().set_modified(modified);
        meta.created().map_or(times, |created| times.set_created(created))
    }

    /// Makes a junction, which needs no administrator, unlike other links.
    pub fn make_link(at: &Path, to: &Path) -> io::Result<()> {
        const MOUNT_POINT: u32 = 0xA000_0003;
        let shown: Vec<u16> = to.as_os_str().encode_wide().collect();
        let real: Vec<u16> = r"\??\".encode_utf16().chain(shown.iter().copied()).collect();
        let bytes = |text: &[u16]| (text.len() * 2) as u16;
        // Where each name starts and how long it is, then both names, each with a zero at the end.
        let head = [0, bytes(&real), bytes(&real) + 2, bytes(&shown)];
        let body: Vec<u8> = head.iter().chain(&real).chain(&[0]).chain(&shown).chain(&[0]).flat_map(|n| n.to_le_bytes()).collect();
        let data: Vec<u8> = [&MOUNT_POINT.to_le_bytes()[..], &(body.len() as u16).to_le_bytes(), &[0, 0], &body].concat();

        fs::create_dir(at)?;
        let made = (|| {
            let flags = FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT;
            let folder = OpenOptions::new().access_mode(GENERIC_WRITE).custom_flags(flags).open(at)?;
            let mut got = 0;
            // SAFETY: the folder is open, `data` is as long as Windows is told, and nothing comes back.
            let worked = unsafe {
                let handle = folder.as_raw_handle();
                DeviceIoControl(handle, FSCTL_SET_REPARSE_POINT, data.as_ptr().cast(), data.len() as u32, null_mut(), 0, &mut got, null_mut())
            };
            if worked == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
        })();
        if made.is_err() {
            let _ = fs::remove_dir(at);
        }
        made
    }

    /// Removes a link and nothing of what it leads to.
    pub fn remove_link(at: &Path) -> io::Result<()> {
        if !is_link(&fs::symlink_metadata(at)?) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        fs::remove_dir(at)
    }
}

/// Elsewhere this is here so most of it can be tried.
#[cfg(not(windows))]
use elsewhere::*;

#[cfg(not(windows))]
mod elsewhere {
    use super::*;

    pub fn is_special(_: &Metadata) -> bool {
        false
    }
    pub fn open_still(path: &Path) -> io::Result<File> {
        File::open(path)
    }
    pub fn open_from_drive(path: &Path) -> io::Result<File> {
        File::open(path)
    }
    pub fn create_like(path: &Path, _: &Metadata) -> io::Result<File> {
        OpenOptions::new().write(true).create_new(true).open(path)
    }
    pub fn times(_: &Metadata, modified: SystemTime) -> FileTimes {
        FileTimes::new().set_modified(modified)
    }
    pub fn make_link(at: &Path, to: &Path) -> io::Result<()> {
        std::os::unix::fs::symlink(to, at)
    }
    pub fn remove_link(at: &Path) -> io::Result<()> {
        if !is_link(&fs::symlink_metadata(at)?) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        fs::remove_file(at)
    }
}
