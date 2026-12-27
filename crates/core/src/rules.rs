//! Decides what each big thing is and how careful to be with it.
//!
//! When in doubt a finding is `Check`, never `Safe`.

use crate::clear::{old_things, Thing};
use crate::games::{is_inside, Game};
use crate::known::{self, How, Known};
use crate::names::{is_from_archive, is_pile, is_unnamed_folder, says_enough, words};
use crate::pc::Pc;
use crate::scan::{holds, is_misread, marks, measure, same_name, BigFile, Dir};
use crate::within::{plain, Folders};
use crate::{look_up, twins, Tree};
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const MB: u64 = 1024 * 1024;
const GB: u64 = 1024 * MB;
const DAY: i64 = 24 * 60 * 60;

pub const MIN_CACHE: u64 = 50 * MB;
const MIN_BUILD: u64 = 100 * MB;
const MIN_FILE: u64 = 100 * MB;
const MIN_COPIES: u64 = 50 * MB;
const MIN_FORGOTTEN: u64 = 200 * MB;
const MIN_LEFTOVER: u64 = 500 * MB;
const MIN_UNKNOWN: u64 = 5 * GB;
const FORGOTTEN_AFTER: i64 = 30 * DAY;
const RECENT: i64 = 14 * DAY;
/// How many of the biggest things inside a finding are named.
const PARTS: usize = 5;
/// Temporary things that are smaller, or that come after this many, go together.
const MIN_PIECE: u64 = 10 * MB;
const MAX_PIECES: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    ShaderCache,
    TempFiles,
    CrashReports,
    BrowserCache,
    AppCache,
    WindowsUpdate,
    PackageCache,
    BuildOutput,
    RecycleBin,
    OldWindows,
    PhoneBackup,
    DriverFiles,
    /// Apps known for keeping a lot without saying so.
    AppStorage,
    ExtractedArchive,
    Archive,
    Installer,
    Copies,
    Forgotten,
    Leftover,
    /// A folder people fill themselves, such as Videos.
    Personal,
    /// Big, and none of the other rules can say what it is.
    Unknown,
    SystemFile,
    Windows,
    Programs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Verdict {
    /// Comes back by itself when needed.
    Safe,
    /// Probably not needed, but only the owner can tell.
    Check,
    /// The PC needs it.
    Keep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Caution {
    GameSaves,
    Documents,
    ProfileData,
    SourceCode,
    RecentlyUsed,
    /// Other findings or games are inside this folder and not in its size.
    HoldsOthers,
    Program,
    /// Deleting it here deletes it online and on other devices too.
    InOneDrive,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    pub id: usize,
    pub kind: Kind,
    pub verdict: Verdict,
    pub name: String,
    pub paths: Vec<PathBuf>,
    pub is_file: bool,
    pub size: u64,
    pub files: u64,
    /// Newest change inside, in Unix seconds.
    pub newest: i64,
    /// Last time something was added or changed, in Unix seconds.
    pub touched: i64,
    pub cautions: Vec<Caution>,
    /// For an archive: the folder it was probably unpacked to.
    pub unpacked_to: Option<PathBuf>,
    pub how: Option<How>,
    /// Size of what stays because it's too new or might matter.
    pub stays: u64,
    /// The biggest things inside.
    pub inside: Vec<Part>,
    /// What can be cleared separately, biggest first. If there's anything in here,
    /// only what's in here can be cleared.
    pub pieces: Vec<Piece>,
    /// How much of `size` is in each of `paths`, if there's more than one. They can be on different drives.
    pub sizes: Vec<u64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Part {
    pub name: String,
    pub size: u64,
}

/// A part of a finding that can be chosen on its own.
#[derive(Debug, Clone, Serialize)]
pub struct Piece {
    pub id: usize,
    /// Empty for what's left over, or shared by the others.
    pub name: String,
    pub size: u64,
    /// Last time something was added or changed, in Unix seconds.
    pub touched: i64,
    /// Stays on this side. The screens only know the number.
    #[serde(skip)]
    pub paths: Vec<PathBuf>,
}

impl Finding {
    /// The paths this finding speaks for, with the size of each.
    fn shares(&self) -> Vec<(&Path, u64)> {
        if self.sizes.is_empty() {
            return vec![(&self.paths[0], self.size)];
        }
        self.paths.iter().map(PathBuf::as_path).zip(self.sizes.iter().copied()).collect()
    }
}

pub struct Context<'a> {
    pub trees: &'a [Tree],
    pub pc: &'a Pc,
    pub games: &'a [Game],
    pub now: i64,
}

pub fn find(ctx: &Context) -> Vec<Finding> {
    let mut finder = Finder::new(ctx);
    for known in known::table(ctx.pc) {
        finder.add_known(&known);
    }
    finder.app_caches();
    finder.system();
    for tree in ctx.trees {
        finder.visit(&tree.root, &tree.dir, Whose::Unclear);
    }
    finder.leftovers();
    finder.copies();
    finder.big_files();
    finder.personal();
    let files = finder.listed_files();
    for tree in ctx.trees {
        finder.unknown(&tree.root, &tree.dir, false, &files);
    }
    finder.warn_about_onedrive();
    finder.finish()
}

/// Only what Meltem can clear itself, without looking at anything else.
pub fn find_clearable(ctx: &Context) -> Vec<Finding> {
    let mut finder = Finder::new(ctx);
    for known in known::table(ctx.pc) {
        finder.add_known(&known);
    }
    finder.app_caches();
    finder.found.retain(|f| f.verdict == Verdict::Safe && matches!(f.how, Some(How::Everything | How::OldThings)));
    finder.finish()
}

/// Whose folder something is in.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Whose {
    /// A folder like Downloads, where everything is separate.
    Pile,
    /// Somewhere people keep their own things.
    Yours,
    Unclear,
}

struct LooseFile<'a> {
    path: PathBuf,
    file: &'a BigFile,
    whose: Whose,
}

struct Finder<'a> {
    ctx: &'a Context<'a>,
    found: Vec<Finding>,
    files: Vec<LooseFile<'a>>,
    /// Folders an archive could have been unpacked to.
    folders: Vec<(PathBuf, &'a Dir)>,
    /// Everything that's been found.
    listed: Folders,
    games: Folders,
    /// Folders of installed programs, and of Windows and what programs keep.
    others: Folders,
}

impl<'a> Finder<'a> {
    fn new(ctx: &'a Context<'a>) -> Self {
        let p = &ctx.pc.places;
        // Some entries name a whole drive, which says nothing about one folder.
        let apps = ctx.pc.apps.iter().filter_map(|a| a.folder.as_ref()).filter(|f| f.parent().is_some());
        Finder {
            ctx,
            found: Vec::new(),
            files: Vec::new(),
            folders: Vec::new(),
            listed: Folders::default(),
            games: ctx.games.iter().map(|g| &g.path).collect(),
            others: [&p.windows, &p.program_data, &p.local, &p.roaming, &p.local_low].into_iter().chain(apps).collect(),
        }
    }

    fn push(&mut self, finding: Finding) {
        finding.paths.iter().for_each(|p| self.listed.add(p));
        self.found.push(finding);
    }

    fn add_known(&mut self, known: &Known) {
        if known.how == Some(How::OldThings) {
            return self.add_old_things(known);
        }
        let mut dirs: Vec<(PathBuf, &'a Dir)> = Vec::new();
        for path in &known.paths {
            dirs.extend(look_up(self.ctx.trees, path).map(|dir| (path.clone(), dir)));
        }
        if dirs.iter().map(|(_, d)| d.size).sum::<u64>() < MIN_CACHE {
            return;
        }
        self.add(known.kind, &known.name, &dirs, known.how);
        let Some(finding) = self.found.last_mut().filter(|f| f.how == Some(How::Everything)) else { return };
        finding.pieces = match known.kind {
            Kind::CrashReports => crashes(&finding.paths),
            _ => profiles(known, &dirs),
        };
        if !finding.pieces.is_empty() {
            finding.size = finding.pieces.iter().map(|p| p.size).sum();
        }
    }

    fn add_old_things(&mut self, known: &Known) {
        let (mut paths, mut sizes, mut things, mut stays) = (Vec::new(), Vec::new(), Vec::new(), 0);
        for path in known.paths.iter().filter(|p| look_up(self.ctx.trees, p).is_some()) {
            let (old, rest) = old_things(self.ctx.pc, path, self.ctx.now);
            sizes.push(old.iter().map(|t| t.size).sum());
            paths.push(path.clone());
            things.extend(old);
            stays += rest;
        }
        if paths.len() < 2 {
            sizes.clear();
        }
        let size = things.iter().map(|t| t.size).sum();
        let files = things.iter().map(|t| t.files).sum();
        let touched = things.iter().map(|t| t.touched).max().unwrap_or(0);
        if size >= MIN_CACHE {
            self.push(Finding {
                size,
                files,
                newest: touched,
                touched,
                stays,
                how: known.how,
                pieces: temporary(things),
                sizes,
                ..blank(known.kind, &known.name, paths)
            });
        }
    }

    /// Apps built like a browser, found by how their folder looks.
    fn app_caches(&mut self) {
        let places = &self.ctx.pc.places;
        let mut apps: Vec<Known> = Vec::new();
        for base in [&places.local, &places.roaming] {
            let Some(dir) = look_up(self.ctx.trees, base) else { continue };
            let mut folders = Vec::new();
            web_folders(base, dir, &mut folders);
            for folder in folders.iter().filter(|f| !self.is_listed(&f.join("Cache"))) {
                let Some(known) = known::web_cache(self.ctx.pc, folder) else { continue };
                match apps.iter_mut().find(|a| a.name == known.name) {
                    Some(app) => app.paths.extend(known.paths),
                    None => apps.push(known),
                }
            }
        }
        for app in &apps {
            // Most of these are too small for the tree, so they're sized up here.
            let dirs: Vec<(PathBuf, Dir)> =
                app.paths.iter().filter(|p| p.is_dir()).map(|p| (p.clone(), measure(p))).collect();
            if dirs.iter().map(|(_, d)| d.size).sum::<u64>() >= MIN_CACHE {
                let dirs: Vec<(PathBuf, &Dir)> = dirs.iter().map(|(p, d)| (p.clone(), d)).collect();
                self.add(app.kind, &app.name, &dirs, app.how);
            }
        }
    }

    fn system(&mut self) {
        for tree in self.ctx.trees {
            for file in &tree.dir.big_files {
                if ["pagefile.sys", "hiberfil.sys", "swapfile.sys"].iter().any(|n| same_name(n, &file.name)) {
                    self.add_file(Kind::SystemFile, tree.root.join(&file.name), file);
                }
            }
        }
        let p = &self.ctx.pc.places;
        self.add_place(Kind::Windows, "Windows", &p.windows);
        for folder in &p.program_files {
            let name = folder.file_name().unwrap_or_default().to_string_lossy();
            self.add_place(Kind::Programs, &name, folder);
        }
        self.add_place(Kind::Programs, "programData", &p.program_data);
    }

    fn add_place(&mut self, kind: Kind, name: &str, path: &Path) {
        if let Some(dir) = look_up(self.ctx.trees, path).filter(|d| d.size >= MIN_CACHE) {
            self.add(kind, name, &[(path.to_path_buf(), dir)], None);
        }
    }

    fn visit(&mut self, path: &Path, dir: &'a Dir, whose: Whose) {
        for file in &dir.big_files {
            self.files.push(LooseFile { path: path.join(&file.name), file, whose });
        }
        for child in &dir.dirs {
            let here = path.join(&child.name);
            if self.off_limits(&here) {
                continue;
            }
            self.folders.push((here.clone(), child));
            if is_build_output(child, dir) && self.listed_inside(&here) == 0 {
                self.add_build(here, child, dir);
            } else if self.is_game(&here) {
                continue;
            } else if (whose == Whose::Pile || is_unnamed_folder(&child.name)) && self.is_forgotten(&here, child) {
                self.add(Kind::Forgotten, &child.name, &[(here, child)], None);
            } else {
                let whose = self.whose(&here, child, whose);
                self.visit(&here, child, whose);
            }
        }
    }

    fn whose(&self, path: &Path, dir: &Dir, parent: Whose) -> Whose {
        let is_yours = self.ctx.pc.places.personal.iter().any(|(_, p)| crate::games::same_path(p, path));
        if is_pile(&dir.name) {
            Whose::Pile
        } else if is_yours {
            Whose::Yours
        } else if parent == Whose::Unclear || is_project(dir) || dir.has(marks::PROGRAM) {
            // Programs and projects need every file they have, even identical ones.
            Whose::Unclear
        } else {
            Whose::Yours
        }
    }

    fn add_build(&mut self, path: PathBuf, dir: &'a Dir, parent: &Dir) {
        if dir.size >= MIN_BUILD {
            let name = format!("{} / {}", parent.name, dir.name);
            self.add(Kind::BuildOutput, &name, &[(path, dir)], None);
            // This may be the only copy of a finished program. Downloaded packages
            // bring their own programs, and those can be fetched again.
            if dir.holds(holds::PROGRAM) && !same_name(&dir.name, "node_modules") {
                if let Some(finding) = self.found.last_mut() {
                    finding.cautions.push(Caution::Program);
                }
            }
        }
    }

    /// Application data that no installed program seems to own.
    fn leftovers(&mut self) {
        let p = &self.ctx.pc.places;
        for base in [&p.local, &p.roaming, &p.local_low] {
            let Some(dir) = look_up(self.ctx.trees, base) else { continue };
            for child in &dir.dirs {
                let here = base.join(&child.name);
                if child.size >= MIN_LEFTOVER
                    && self.ctx.now - child.newest >= RECENT
                    && !is_shared_app_folder(&child.name)
                    && !self.has_owner(&here, &child.name)
                    && self.listed_inside(&here) == 0
                {
                    self.add(Kind::Leftover, &child.name, &[(here, child)], None);
                }
            }
        }
    }

    fn has_owner(&self, path: &Path, name: &str) -> bool {
        let Some(first) = words(name).into_iter().next() else { return true };
        self.ctx.pc.apps.iter().any(|app| {
            app.folder.as_ref().is_some_and(|f| is_inside(f, path))
                || words(&format!("{} {}", app.name, app.publisher)).iter().any(|w| {
                    let long = w.chars().count() >= 4;
                    *w == first || (long && first.starts_with(w.as_str()))
                })
        })
    }

    /// Files of your own that you seem to have more than once.
    fn copies(&mut self) {
        let mine: Vec<&LooseFile> = self.files.iter().filter(|f| f.whose != Whose::Unclear).collect();
        let list: Vec<(&Path, u64)> = mine.iter().map(|f| (f.path.as_path(), f.file.size)).collect();
        let mut found = Vec::new();
        for group in twins::groups(&list) {
            let mut same: Vec<&LooseFile> = group.into_iter().map(|i| mine[i]).collect();
            // The oldest is most likely the original.
            same.sort_by_key(|f| (f.file.created, f.path.components().count()));
            let size = same[0].file.size * (same.len() as u64 - 1);
            if size >= MIN_COPIES {
                let touched = same.iter().map(|f| f.file.created.max(f.file.modified)).max().unwrap_or(0);
                found.push(Finding {
                    is_file: true,
                    size,
                    files: same.len() as u64,
                    newest: same[0].file.modified,
                    touched,
                    // One copy is meant to stay.
                    sizes: (0..same.len()).map(|n| if n == 0 { 0 } else { same[0].file.size }).collect(),
                    ..blank(Kind::Copies, &same[0].file.name, same.iter().map(|f| tidy(&f.path)).collect())
                });
            }
        }
        found.into_iter().for_each(|f| self.push(f));
    }

    /// Packed files, installers and big forgotten files.
    fn big_files(&mut self) {
        let names = unpacked_names(&self.folders);
        for LooseFile { path, file, whose } in std::mem::take(&mut self.files) {
            if file.size < MIN_FILE || self.is_listed(&path) {
                continue;
            }
            let old = self.is_old(file.created.max(file.modified));
            if is_archive(&file.name) {
                self.add_archive(path, file, old, &names);
            } else if old && whose == Whose::Pile && is_installer(&file.name) {
                self.add_file(Kind::Installer, path, file);
            } else if old && whose == Whose::Pile && file.size >= MIN_FORGOTTEN {
                self.add_file(Kind::Forgotten, path, file);
            }
        }
    }

    fn add_archive(&mut self, path: PathBuf, file: &BigFile, old: bool, names: &[(usize, Vec<String>)]) {
        let stem = words(&path.file_stem().unwrap_or_default().to_string_lossy());
        // Unpacked files are about the archive's size or bigger, but not wildly bigger.
        let fits = |d: &Dir| d.size >= file.size / 10 * 9 && d.size <= file.size.saturating_mul(4);
        let matches = names.iter().filter_map(|(place, name)| {
            let (folder, dir) = &self.folders[*place];
            (fits(dir) && is_from_archive(name, &stem) && !is_inside(&path, folder)).then_some(folder)
        });
        // One right next to the archive is the likeliest.
        let unpacked = matches.min_by_key(|p| p.parent() != path.parent()).cloned();

        if let Some(unpacked) = unpacked {
            self.add_file(Kind::ExtractedArchive, path, file);
            if let Some(finding) = self.found.last_mut() {
                finding.unpacked_to = Some(unpacked);
            }
        } else if file.size >= GB || old {
            self.add_file(Kind::Archive, path, file);
        }
    }

    fn warn_about_onedrive(&mut self) {
        let cloud = &self.ctx.pc.places.cloud;
        for finding in self.found.iter_mut().filter(|f| f.verdict == Verdict::Check) {
            // A folder that has OneDrive in it counts too.
            if finding.paths.iter().any(|p| cloud.iter().any(|c| is_inside(p, c) || is_inside(c, p))) {
                finding.cautions.insert(0, Caution::InOneDrive);
            }
        }
    }

    /// The folders people fill themselves, so they aren't called unknown.
    fn personal(&mut self) {
        let mut folders = self.ctx.pc.places.personal.clone();
        // OneDrive can hold Documents and Pictures, so go from the inside out.
        folders.sort_by_key(|(_, path)| std::cmp::Reverse(path.components().count()));
        for (name, path) in folders {
            if let Some(dir) = look_up(self.ctx.trees, &path) {
                let listed = self.listed_inside(&path);
                self.add_rest(Kind::Personal, name, &path, dir, listed);
            }
        }
    }

    /// Reports big folders nothing else explained, as deep down as possible but
    /// never deeper than the folder a program sits in.
    /// Returns how much of `dir` is now accounted for. `files` is what's listed directly in each folder.
    fn unknown(&mut self, path: &Path, dir: &'a Dir, in_program: bool, files: &HashMap<PathBuf, u64>) -> u64 {
        let mut explained = files.get(path).copied().unwrap_or(0);
        let is_program = dir.has(marks::PROGRAM);
        for child in &dir.dirs {
            let here = path.join(&child.name);
            explained += if self.off_limits(&here) || self.is_game(&here) {
                child.size
            } else {
                self.unknown(&here, child, in_program || is_program, files)
            };
        }
        // A whole drive or user account is never one "thing".
        let too_broad = path.parent().is_none() || is_inside(&self.ctx.pc.places.home, path);
        if in_program || too_broad || !self.add_rest(Kind::Unknown, &dir.name, path, dir, explained) {
            return explained;
        }
        if let Some(finding) = self.found.last_mut().filter(|_| is_program) {
            finding.cautions.insert(0, Caution::Program);
        }
        dir.size
    }

    /// How big the files are that are listed on their own, by the folder they're in.
    fn listed_files(&self) -> HashMap<PathBuf, u64> {
        let mut out: HashMap<PathBuf, u64> = HashMap::new();
        for (path, size) in self.found.iter().filter(|f| f.is_file).flat_map(Finding::shares) {
            if let Some(folder) = path.parent() {
                *out.entry(folder.to_path_buf()).or_default() += size;
            }
        }
        out
    }

    /// Adds a folder with the size of what isn't listed on its own, if that's a lot.
    fn add_rest(&mut self, kind: Kind, name: &str, path: &Path, dir: &Dir, listed: u64) -> bool {
        let rest = dir.size.saturating_sub(listed);
        if rest < MIN_UNKNOWN {
            return false;
        }
        self.add(kind, name, &[(path.to_path_buf(), dir)], None);
        if let Some(finding) = self.found.last_mut() {
            finding.size = rest;
            if listed > 0 {
                finding.cautions.push(Caution::HoldsOthers);
            }
        }
        true
    }

    /// How much of a folder is listed on its own. Listed things never overlap.
    fn listed_inside(&self, folder: &Path) -> u64 {
        let games = self.ctx.games.iter().map(|g| (g.path.as_path(), g.size));
        let findings = self.found.iter().flat_map(Finding::shares);
        games
            .chain(findings)
            .filter(|(path, _)| is_inside(path, folder) && !is_inside(folder, path))
            .map(|(_, size)| size)
            .sum()
    }

    fn finish(mut self) -> Vec<Finding> {
        // Caches and games live inside Windows and Program Files. Count them once.
        for i in 0..self.found.len() {
            if self.found[i].verdict == Verdict::Keep && !self.found[i].is_file {
                let listed = self.listed_inside(&self.found[i].paths[0]);
                self.found[i].size = self.found[i].size.saturating_sub(listed);
            }
        }
        self.found.sort_by_key(|f| std::cmp::Reverse(f.size));
        for (id, finding) in self.found.iter_mut().enumerate() {
            finding.id = id;
        }
        self.found
    }

    fn is_old(&self, touched: i64) -> bool {
        self.ctx.now - touched >= FORGOTTEN_AFTER
    }

    fn is_forgotten(&self, path: &Path, dir: &Dir) -> bool {
        dir.size >= MIN_FORGOTTEN
            && self.is_old(dir.touched)
            && !self.ctx.pc.apps.iter().filter_map(|a| a.folder.as_ref()).any(|f| is_inside(f, path))
            && !self.ctx.games.iter().any(|g| is_inside(&g.path, path))
    }

    fn is_game(&self, path: &Path) -> bool {
        self.games.hold(path)
    }

    /// Places that belong to Windows or to programs, or that are handled by path.
    fn off_limits(&self, path: &Path) -> bool {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let system_name = ["$Recycle.Bin", "System Volume Information", "Program Files", "Program Files (x86)", "steamapps"]
            .iter()
            .any(|n| same_name(n, &name));
        let path = plain(path);
        system_name || self.others.hold_plain(&path) || self.listed.hold_plain(&path)
    }

    /// Whether this is part of something already found.
    fn is_listed(&self, path: &Path) -> bool {
        self.listed.hold(path)
    }

    fn add(&mut self, kind: Kind, name: &str, parts: &[(PathBuf, &Dir)], how: Option<How>) {
        let newest = parts.iter().map(|(_, d)| d.newest).max().unwrap_or(0);
        let held = parts.iter().fold(0, |all, (_, d)| all | d.holds);
        let cautions = self.cautions(kind, held, newest);
        let verdict = verdict(kind, &cautions);
        self.push(Finding {
            verdict,
            size: parts.iter().map(|(_, d)| d.size).sum(),
            files: parts.iter().map(|(_, d)| d.files).sum(),
            newest,
            touched: parts.iter().map(|(_, d)| d.touched).max().unwrap_or(0),
            how: how.filter(|h| verdict == Verdict::Safe || *h == How::Windows),
            inside: if verdict == Verdict::Check { self.biggest_inside(parts) } else { Vec::new() },
            cautions,
            sizes: if parts.len() > 1 { parts.iter().map(|(_, d)| d.size).collect() } else { Vec::new() },
            ..blank(kind, name, parts.iter().map(|(p, _)| tidy(p)).collect())
        });
    }

    fn biggest_inside(&self, parts: &[(PathBuf, &Dir)]) -> Vec<Part> {
        let mut out: Vec<Part> = Vec::new();
        for (path, dir) in parts {
            let dirs = dir.dirs.iter().map(|d| (&d.name, d.size));
            let files = dir.big_files.iter().map(|f| (&f.name, f.size));
            let own = dirs.chain(files).filter(|(name, _)| {
                let here = path.join(name);
                !known::is_numbered(name) && !self.is_listed(&here) && !self.is_game(&here)
            });
            out.extend(own.map(|(name, size)| Part { name: name.clone(), size }));
        }
        out.sort_by_key(|p| std::cmp::Reverse(p.size));
        out.truncate(PARTS);
        out
    }

    fn add_file(&mut self, kind: Kind, path: PathBuf, file: &BigFile) {
        self.push(Finding {
            is_file: true,
            size: file.size,
            files: 1,
            newest: file.modified,
            touched: file.modified.max(file.created),
            ..blank(kind, &file.name, vec![tidy(&path)])
        });
    }

    fn cautions(&self, kind: Kind, held: u32, newest: i64) -> Vec<Caution> {
        use Kind::*;
        let mut out = Vec::new();
        if matches!(kind, SystemFile | Windows | Programs | Personal) {
            return out;
        }
        let personal = matches!(kind, Forgotten | Leftover | Unknown | AppCache | BrowserCache);
        if held & holds::SAVES != 0 {
            out.push(Caution::GameSaves);
        }
        if personal && held & holds::DOCUMENTS != 0 || held & never_in(kind) & holds::PHOTOS_OR_VIDEOS != 0 {
            out.push(Caution::Documents);
        }
        if personal && held & holds::GIT_REPO != 0 {
            out.push(Caution::SourceCode);
        }
        if kind == BuildOutput && held & holds::PROFILE_DATA != 0 {
            out.push(Caution::ProfileData);
        }
        if kind == BuildOutput && self.ctx.now - newest < RECENT {
            out.push(Caution::RecentlyUsed);
        }
        out
    }
}

/// What a cache can't hold if it really is one. Finding any of it means hands off.
pub fn never_in(kind: Kind) -> u32 {
    match kind {
        // Pages are kept under made-up names, so a real document was put there by somebody.
        Kind::AppCache | Kind::BrowserCache => holds::SAVES | holds::DOCUMENTS | holds::PHOTOS_OR_VIDEOS | holds::GIT_REPO,
        // Downloaded packages come with documents of their own.
        _ => holds::SAVES,
    }
}

fn verdict(kind: Kind, cautions: &[Caution]) -> Verdict {
    use Kind::*;
    match kind {
        SystemFile | Windows | Programs => Verdict::Keep,
        ShaderCache | TempFiles | CrashReports | BrowserCache | AppCache | WindowsUpdate | PackageCache
            if cautions.is_empty() =>
        {
            Verdict::Safe
        }
        _ => Verdict::Check,
    }
}

fn blank(kind: Kind, name: &str, paths: Vec<PathBuf>) -> Finding {
    Finding {
        id: 0,
        kind,
        verdict: verdict(kind, &[]),
        name: name.to_owned(),
        paths,
        is_file: false,
        size: 0,
        files: 0,
        newest: 0,
        touched: 0,
        cautions: Vec::new(),
        unpacked_to: None,
        how: None,
        stays: 0,
        inside: Vec::new(),
        pieces: Vec::new(),
        sizes: Vec::new(),
    }
}

/// Temporary things one by one, by the name of the file or folder.
fn temporary(things: Vec<Thing>) -> Vec<Piece> {
    let pieces = things.into_iter().map(|t| {
        let name = t.path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        Piece { id: 0, name, size: t.size, touched: t.touched, paths: vec![t.path] }
    });
    one_by_one(pieces.collect(), MIN_PIECE)
}

/// Crash reports one by one, by the program that crashed. Windows calls them "game.exe.1234.dmp".
fn crashes(folders: &[PathBuf]) -> Vec<Piece> {
    let entries = folders.iter().filter_map(|f| std::fs::read_dir(f).ok()).flatten().flatten();
    let entries = entries.filter(|e| !is_misread(&e.file_name()));
    let pieces = entries.map(|entry| {
        let file = entry.file_name().to_string_lossy().into_owned();
        let name = file.to_ascii_lowercase().find(".exe").map_or(file.as_str(), |end| &file[..end]).to_owned();
        let dir = measure(&entry.path());
        Piece { id: 0, name, size: dir.size, touched: dir.touched, paths: vec![entry.path()] }
    });
    one_by_one(pieces.collect(), 0)
}

/// The biggest first, and those smaller than `least` or after the first few together at the end.
fn one_by_one(mut pieces: Vec<Piece>, least: u64) -> Vec<Piece> {
    pieces.sort_by_key(|p| std::cmp::Reverse(p.size));
    let big = pieces.iter().take(MAX_PIECES).take_while(|p| p.size >= least).count();
    let small = pieces.split_off(big);
    if !small.is_empty() {
        pieces.push(Piece {
            id: 0,
            name: String::new(),
            size: small.iter().map(|p| p.size).sum(),
            touched: small.iter().map(|p| p.touched).max().unwrap_or(0),
            paths: small.into_iter().flat_map(|p| p.paths).collect(),
        });
    }
    numbered(pieces)
}

/// The cache of each person using a browser, if there's more than one.
fn profiles(known: &Known, dirs: &[(PathBuf, &Dir)]) -> Vec<Piece> {
    let pieces = known.profiles.iter().filter_map(|(name, paths)| {
        let own: Vec<&(PathBuf, &Dir)> = dirs.iter().filter(|(path, _)| paths.contains(path)).collect();
        (!own.is_empty()).then(|| Piece {
            id: 0,
            name: name.clone(),
            size: own.iter().map(|(_, d)| d.size).sum(),
            touched: own.iter().map(|(_, d)| d.touched).max().unwrap_or(0),
            paths: own.iter().map(|(path, _)| tidy(path)).collect(),
        })
    });
    let mut out: Vec<Piece> = pieces.collect();
    if out.iter().filter(|p| !p.name.is_empty()).count() < 2 {
        return Vec::new();
    }
    out.sort_by_key(|p| (p.name.is_empty(), std::cmp::Reverse(p.size)));
    numbered(out)
}

fn numbered(mut pieces: Vec<Piece>) -> Vec<Piece> {
    pieces.iter_mut().enumerate().for_each(|(id, piece)| piece.id = id);
    pieces
}

/// Finds folders that keep a "Cache" and a "Code Cache" side by side.
fn web_folders(path: &Path, dir: &Dir, out: &mut Vec<PathBuf>) {
    for child in &dir.dirs {
        let here = path.join(&child.name);
        if child.has(marks::CACHE | marks::CODE_CACHE) {
            out.push(here.clone());
        }
        web_folders(&here, child, out);
    }
}

fn is_project(dir: &Dir) -> bool {
    [marks::GIT, marks::CARGO_TOML, marks::PACKAGE_JSON, marks::UNITY_ASSETS | marks::UNITY_SETTINGS]
        .iter()
        .any(|m| dir.has(*m))
}

fn is_build_output(dir: &Dir, parent: &Dir) -> bool {
    dir.has(marks::CACHEDIR_TAG)
        || (same_name(&dir.name, "target") && parent.has(marks::CARGO_TOML))
        || (same_name(&dir.name, "node_modules") && parent.has(marks::PACKAGE_JSON | marks::PACKAGE_LOCK))
        || (same_name(&dir.name, "Library")
            && parent.has(marks::UNITY_ASSETS | marks::UNITY_SETTINGS)
            // Project templates ship their Library in a folder like "ProjectData~".
            && !parent.name.ends_with('~'))
}

/// The folders whose names say enough to tell what they were unpacked from, taken apart once for all archives.
fn unpacked_names(folders: &[(PathBuf, &Dir)]) -> Vec<(usize, Vec<String>)> {
    folders.iter().enumerate().map(|(place, (_, dir))| (place, words(&dir.name))).filter(|(_, name)| says_enough(name)).collect()
}

fn is_archive(name: &str) -> bool {
    ends_in(name, &["zip", "rar", "7z", "iso", "tar", "gz"])
}

fn is_installer(name: &str) -> bool {
    ends_in(name, &["exe", "msi", "msix", "msixbundle", "appx"])
}

fn ends_in(name: &str, extensions: &[&str]) -> bool {
    name.rsplit_once('.').is_some_and(|(_, ext)| extensions.iter().any(|e| ext.eq_ignore_ascii_case(e)))
}

/// Folders shared by many programs, where "no owner found" would mean nothing.
fn is_shared_app_folder(name: &str) -> bool {
    [
        "Microsoft", "Packages", "Programs", "Temp", "Google", "NVIDIA", "NVIDIA Corporation", "AMD", "Intel",
        "Apple", "Adobe", "Python", "pip", "npm", "npm-cache", "NuGet", "Yarn", "cache", "CrashDumps",
        "VirtualStore", "Publishers", "ConnectedDevicesPlatform", "Unity", "JetBrains", "Docker",
    ]
    .iter()
    .any(|n| same_name(n, name))
}

/// The same path with one kind of slash and none at the end.
pub fn tidy(path: &Path) -> PathBuf {
    path.components().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::{App, Launcher};
    use crate::places::Places;

    const NOW: i64 = 1_800_000_000;

    fn dir(name: &str, size_mb: u64, age_days: i64) -> Dir {
        let when = NOW - age_days * DAY;
        Dir { name: name.into(), size: size_mb * MB, files: 1, newest: when, created: when, touched: when, ..Dir::default() }
    }

    fn with(mut parent: Dir, children: Vec<Dir>) -> Dir {
        for c in &children {
            parent.size += c.size;
            parent.holds |= c.holds;
            parent.newest = parent.newest.max(c.newest);
            parent.touched = parent.touched.max(c.touched);
        }
        parent.dirs = children;
        parent
    }

    fn file(name: &str, size_mb: u64, age_days: i64) -> BigFile {
        let when = NOW - age_days * DAY;
        BigFile { name: name.into(), size: size_mb * MB, modified: when, created: when }
    }

    fn run(root: &str, dir: Dir, apps: &[App], games: &[Game]) -> Vec<Finding> {
        let trees = [Tree { root: root.into(), dir }];
        let pc = Pc {
            places: Places::usual(Path::new("/c"), "me"),
            drives: Vec::new(),
            apps: apps.to_vec(),
            steam: None,
            gog: Vec::new(),
            old_after: Default::default(),
            pretend: None,
        };
        find(&Context { trees: &trees, pc: &pc, games, now: NOW })
    }

    fn local(children: Vec<Dir>) -> Dir {
        let wrap = |name: &str, inner: Dir| with(dir(name, 0, 900), vec![inner]);
        wrap("/c", wrap("Users", wrap("me", wrap("AppData", with(dir("Local", 0, 900), children)))))
    }

    fn app(name: &str, folder: Option<&str>) -> App {
        App::new(name.into(), String::new(), folder.map(PathBuf::from))
    }

    #[test]
    fn a_shader_cache_is_safe() {
        let found = run("/c", local(vec![with(dir("NVIDIA", 0, 0), vec![dir("DXCache", 900, 0)])]), &[], &[]);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].kind, found[0].verdict), (Kind::ShaderCache, Verdict::Safe));
        assert_eq!(found[0].how, Some(How::Everything));
    }

    #[test]
    fn leftover_data_with_saves_is_flagged_with_a_warning() {
        let mut old = dir("oldport-nvidia", 900, 22);
        old.holds = holds::SAVES;
        let found = run("/c", local(vec![old]), &[app("NVIDIA Graphics Driver", None)], &[]);
        assert_eq!((found[0].kind, found[0].verdict), (Kind::Leftover, Verdict::Check));
        assert_eq!(found[0].cautions, [Caution::GameSaves]);
    }

    #[test]
    fn data_of_an_installed_app_is_left_alone() {
        let children = vec![dir("BraveSoftware", 900, 40), dir("multiviewer", 900, 40), dir("EA", 900, 40)];
        let apps = [app("Brave", None), app("MultiViewer", None), app("EA app", None)];
        assert!(run("/c", local(children), &apps, &[]).is_empty());
    }

    #[test]
    fn build_output_is_never_called_safe() {
        let build = |age, held| {
            let mut target = dir("target", 900, age);
            target.marks = marks::CACHEDIR_TAG;
            target.holds = held;
            run("/e", with(dir("/e", 0, 900), vec![with(dir("proj", 0, 900), vec![target])]), &[], &[]).remove(0)
        };
        assert_eq!((build(60, 0).verdict, build(60, 0).how), (Verdict::Check, None));
        assert_eq!(build(3, 0).cautions, [Caution::RecentlyUsed]);
        assert_eq!(build(60, holds::PROFILE_DATA).cautions, [Caution::ProfileData]);
        assert_eq!(build(60, holds::PROGRAM).cautions, [Caution::Program]);
    }

    #[test]
    fn a_cache_with_saves_in_it_is_not_offered_for_clearing() {
        let mut cache = dir("DXCache", 900, 0);
        cache.holds = holds::SAVES;
        let found = run("/c", local(vec![with(dir("NVIDIA", 0, 0), vec![cache])]), &[], &[]);
        assert_eq!((found[0].verdict, found[0].how), (Verdict::Check, None));
    }

    #[test]
    fn a_folder_called_target_is_not_build_output_by_name_alone() {
        let root = with(dir("/e", 0, 900), vec![with(dir("photos", 0, 900), vec![dir("target", 900, 90)])]);
        assert!(run("/e", root, &[], &[]).is_empty());
    }

    #[test]
    fn packages_inside_a_program_are_not_build_output() {
        let project = |marks| {
            let mut app = with(dir("app", 0, 900), vec![dir("node_modules", 900, 90)]);
            app.marks = marks;
            with(dir("/d", 0, 900), vec![with(dir("Programs", 0, 900), vec![with(dir("Editor", 0, 900), vec![app])])])
        };
        let packed = marks::PACKAGE_JSON;
        let source = marks::PACKAGE_JSON | marks::PACKAGE_LOCK;
        let installed = [app("Editor", Some("/d/Programs/Editor/"))];

        assert!(run("/d", project(packed), &[], &[]).is_empty(), "portable program");
        assert!(run("/d", project(source), &installed, &[]).is_empty(), "installed program");
        assert_eq!(run("/d", project(source), &[], &[])[0].kind, Kind::BuildOutput);
    }

    #[test]
    fn a_big_unexplained_folder_is_shown_once_at_the_right_level() {
        let music = with(dir("Music App", 0, 900), vec![dir("Storage", 38_000, 5)]);
        let found = run("/d", with(dir("/d", 0, 900), vec![with(dir("Stuff here", 0, 900), vec![music])]), &[], &[]);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].kind, found[0].verdict), (Kind::Unknown, Verdict::Check));
        assert!(found[0].paths[0].ends_with("Storage"));
    }

    #[test]
    fn an_unexplained_program_is_named_after_its_own_folder() {
        let mut tool = with(dir("Mod Manager", 0, 5), vec![with(dir("Mods", 0, 5), vec![dir("FC26", 20_000, 5)])]);
        tool.marks = marks::PROGRAM;
        let found = run("/d", with(dir("/d", 0, 900), vec![tool]), &[], &[]);
        assert_eq!(found.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["Mod Manager"]);
        assert_eq!(found[0].cautions, [Caution::Program]);
    }

    #[test]
    fn a_whole_user_account_is_never_a_finding() {
        let home = with(dir("Users", 0, 900), vec![dir("me", 20_000, 5)]);
        assert!(run("/c", with(dir("/c", 0, 900), vec![home]), &[], &[]).is_empty());
    }

    #[test]
    fn an_unexplained_folder_does_not_count_what_is_listed_separately() {
        let mut target = dir("target", 9_000, 60);
        target.marks = marks::CACHEDIR_TAG;
        let work = with(dir("work", 6_000, 5), vec![target]);
        let found = run("/e", with(dir("/e", 0, 900), vec![work]), &[], &[]);
        let unknown = found.iter().find(|f| f.kind == Kind::Unknown).unwrap();
        assert_eq!(unknown.size, 6_000 * MB);
        assert_eq!(unknown.cautions, [Caution::HoldsOthers]);
    }

    #[test]
    fn an_archive_is_matched_to_its_unpacked_folder_on_the_same_drive() {
        let mut root = with(
            dir("/e", 0, 900),
            vec![with(dir("Games", 0, 900), vec![dir("GTA VI", 5100, 30)]), dir("repacks", 0, 30)],
        );
        root.dirs[1].big_files = vec![file("GTA6.Xbox.v1.0.rar", 5000, 30)];
        let found = run("/e", root, &[], &[]);
        assert_eq!(found[0].kind, Kind::ExtractedArchive);
        assert_eq!(found[0].verdict, Verdict::Check);
        assert!(found[0].unpacked_to.as_ref().unwrap().ends_with("GTA VI"));
    }

    #[test]
    fn things_in_onedrive_get_a_warning() {
        let in_folder = |name: &str| {
            let mut folder = dir(name, 0, 900);
            folder.big_files = vec![file("old.zip", 5000, 60)];
            let me = with(dir("me", 0, 900), vec![folder]);
            let found = run("/c", with(dir("/c", 0, 900), vec![with(dir("Users", 0, 900), vec![me])]), &[], &[]);
            found[0].cautions.contains(&Caution::InOneDrive)
        };
        assert!(in_folder("OneDrive"));
        assert!(!in_folder("OneDrive backup"));
    }

    #[test]
    fn an_archive_much_bigger_than_the_folder_is_not_called_unpacked() {
        let mut root = with(dir("/e", 0, 900), vec![dir("GTA VI", 1000, 30)]);
        root.big_files = vec![file("GTA6.Xbox.v1.0.rar", 5000, 30)];
        assert_eq!(run("/e", root, &[], &[])[0].kind, Kind::Archive);
    }

    #[test]
    fn things_in_a_pile_are_judged_one_by_one() {
        let pile = with(
            dir("temp", 0, 900),
            vec![dir("New folder (8)", 900, 41), dir("yesterday", 900, 1), dir("Installed", 900, 90)],
        );
        let found = run("/e", with(dir("/e", 0, 900), vec![pile]), &[app("Thing", Some("/e/temp/Installed"))], &[]);
        assert_eq!(found.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["New folder (8)"]);
        assert_eq!(found[0].verdict, Verdict::Check);
    }

    #[test]
    fn games_are_never_called_forgotten() {
        let game = Game {
            id: 0,
            name: "Old Game".into(),
            launcher: Launcher::Folder,
            path: "/e/old/Old Game".into(),
            size: 900 * MB,
            saved: 0,
            last_played: None,
            updated: None,
            added: 0,
            steam_id: None,
        };
        let root = with(dir("/e", 0, 900), vec![with(dir("old", 0, 900), vec![dir("Old Game", 900, 400)])]);
        assert!(run("/e", root, &[], &[game]).is_empty());
    }

    #[test]
    fn windows_and_its_files_are_kept() {
        let mut root = with(dir("/c", 0, 900), vec![dir("Windows", 9000, 0), dir("Program Files", 9000, 0)]);
        root.big_files = vec![file("pagefile.sys", 16000, 0)];
        let found = run("/c", root, &[], &[]);
        assert_eq!(found.len(), 3);
        assert!(found.iter().all(|f| f.verdict == Verdict::Keep));
    }

    #[test]
    fn games_and_caches_inside_system_folders_are_counted_once() {
        let steam = with(dir("Steam", 1000, 0), vec![dir("Game", 6000, 0)]);
        let root = with(
            dir("/c", 0, 900),
            vec![
                with(dir("Program Files", 500, 0), vec![steam]),
                with(dir("Windows", 9000, 0), vec![dir("Temp", 700, 0)]),
            ],
        );
        let game = Game {
            id: 0,
            name: "Game".into(),
            launcher: Launcher::Steam,
            path: "/c/Program Files/Steam/Game".into(),
            size: 6000 * MB,
            saved: 0,
            last_played: None,
            updated: None,
            added: 0,
            steam_id: Some(1),
        };
        let found = run("/c", root, &[], &[game]);
        let size = |kind| found.iter().find(|f| f.kind == kind).unwrap().size / MB;
        assert_eq!((size(Kind::Programs), size(Kind::Windows), size(Kind::TempFiles)), (1500, 9000, 700));
        assert_eq!(found.iter().find(|f| f.kind == Kind::TempFiles).unwrap().how, Some(How::Windows));
    }

    #[test]
    fn a_finding_in_several_places_counts_in_each_of_them() {
        let driver = with(dir("NVIDIA Corporation", 0, 5), vec![with(dir("NVIDIA App", 0, 5), vec![with(dir("UpdateFramework", 0, 5), vec![dir("ota-artifacts", 2000, 5)])])]);
        let root = with(dir("/c", 0, 900), vec![with(dir("ProgramData", 1000, 5), vec![driver]), dir("NVIDIA", 3000, 5)]);
        let found = run("/c", root, &[], &[]);
        let sizes: Vec<_> = found.iter().map(|f| (f.kind, f.size / MB)).collect();
        assert_eq!(sizes, [(Kind::DriverFiles, 5000), (Kind::Programs, 1000)]);
    }

    #[test]
    fn your_own_folders_are_called_yours() {
        let videos = with(dir("Videos", 0, 5), vec![dir("Holiday", 9_000, 5), dir("Clips", 2_000, 5)]);
        let home = with(dir("me", 0, 5), vec![videos]);
        let found = run("/c", with(dir("/c", 0, 900), vec![with(dir("Users", 0, 900), vec![home])]), &[], &[]);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].kind, found[0].name.as_str()), (Kind::Personal, "videos"));
        assert_eq!(found[0].inside.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Holiday", "Clips"]);
    }

    #[test]
    fn old_installers_in_downloads_are_recognised() {
        let mut downloads = dir("Downloads", 400, 90);
        downloads.big_files = vec![file("setup.exe", 300, 90), file("new-setup.exe", 120, 2)];
        let home = with(dir("me", 0, 5), vec![downloads]);
        let found = run("/c", with(dir("/c", 0, 900), vec![with(dir("Users", 0, 900), vec![home])]), &[], &[]);
        assert_eq!(found.iter().map(|f| (f.kind, f.name.as_str())).collect::<Vec<_>>(), [(Kind::Installer, "setup.exe")]);
    }
}
