//! Makes up PCs at random, with things where nobody expects them, clears whatever Meltem lets go
//! of, and compares each PC before and after.
//!
//! What may go is written down here once more, on purpose without using the engine's own lists. If
//! one of the two is wrong, they disagree. A PC that fails says its number: `ONLY_PC=17` makes that
//! one again, and `PCS=1000` tries more of them.
#![cfg(feature = "pretend")]

#[cfg(windows)]
mod made_up;

use cleanup_core::games::App;
use cleanup_core::pc::Pc;
use cleanup_core::places::{as_on_drive, straight};
use cleanup_core::rules::Verdict;
use cleanup_core::scan::Progress;
use cleanup_core::{check, quick_check, Chosen, Report};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::path::{Path, PathBuf};

const MB: u64 = 1024 * 1024;
const LOCAL: &str = "C/Users/Sam/AppData/Local";
const ROAMING: &str = "C/Users/Sam/AppData/Roaming";
const LOW: &str = "C/Users/Sam/AppData/LocalLow";
const WEB_FILES: [&str; 5] = ["index", "data_0", "data_1", "data_2", "data_3"];
const WEB_FOLDERS: [&str; 7] =
    ["Cache", "Code Cache", "GPUCache", "DawnCache", "DawnGraphiteCache", "DawnWebGPUCache", "Media Cache"];
const BROWSERS: [&str; 4] =
    ["Google/Chrome/User Data", "Microsoft/Edge/User Data", "BraveSoftware/Brave-Browser/User Data", "Vivaldi/User Data"];
const BROWSER_SHARED: [&str; 3] = ["ShaderCache", "GrShaderCache", "GraphiteDawnCache"];

/// Folders that can be emptied wherever they are on this list, and nowhere else.
const CACHES: [&str; 15] = [
    "C/Users/Sam/AppData/Local/NVIDIA/DXCache",
    "C/Users/Sam/AppData/Local/NVIDIA/GLCache",
    "C/Users/Sam/AppData/LocalLow/NVIDIA/DXCache",
    "C/Users/Sam/AppData/LocalLow/NVIDIA/PerDriverVersion/DXCache",
    "C/Users/Sam/AppData/LocalLow/NVIDIA/PerDriverVersion/GLCache",
    "C/Users/Sam/AppData/Local/AMD/DxCache",
    "C/Users/Sam/AppData/Local/AMD/VkCache",
    "C/Users/Sam/AppData/LocalLow/Intel/ShaderCache",
    "C/Users/Sam/AppData/Local/D3DSCache",
    "C/Users/Sam/AppData/Local/CrashDumps",
    "C/Users/Sam/AppData/Local/npm-cache/_cacache",
    "C/Users/Sam/AppData/Local/pip/cache",
    "C/Users/Sam/.nuget/packages",
    "C/Users/Sam/.cargo/registry/cache",
    "C/Program Files (x86)/Steam/steamapps/shadercache",
];

/// Places that look a lot like the ones above but belong to somebody or something else.
const WRONG_PLACES: [&str; 9] = [
    "C/Users/Sam/Documents",
    "C/Users/Sam/Desktop/old pc",
    "C/Users/Alex/AppData/Local",
    "D/Backup/C/Users/Sam/AppData/Local",
    "D",
    "C/Users/Sam",
    "C/Program Files/Studio",
    "C/ProgramData",
    "C/Users/Sam/AppData/Local/Programs/Studio",
];

/// Made by people, or at least impossible to get back.
const YOURS: [&str; 12] = [
    "thesis.docx", "taxes.PDF", "budget.xlsx", "wedding.JPG", "birthday.mp4", "drawing.psd", "passwords.kdbx", "slot1.sav",
    "saves/slot1", "SavedGames/world/level", "project/.git/HEAD", "scene.blend",
];
/// Nobody can tell whether a person made these, so they stay in temporary folders.
const MAYBE: [&str; 8] = ["notes.txt", "song.mp3", "main.py", "photos.zip", "disk.vhdx", "shop.db", "logo.png", "page.md"];
const JUNK: [&str; 8] = ["a.tmp", "setup.log", "f_00001f", "data.bin", "lib.dll", "x/y/z.cache", "part.pak", "no ending"];

/// The same numbers every time for the same start.
struct Dice(u64);

impl Dice {
    fn below(&mut self, most: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut x = self.0;
        x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((x ^ (x >> 31)) % most as u64) as usize
    }

    /// True this many times out of a hundred.
    fn often(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }

    fn one<'a>(&mut self, of: &[&'a str]) -> &'a str {
        of[self.below(of.len())]
    }
}

#[derive(Debug, PartialEq)]
enum Is {
    Folder,
    Link,
    /// Its size, and what's in it if that's little.
    File(u64, Vec<u8>),
}

struct MadeUp {
    folder: tempfile::TempDir,
    dice: Dice,
    pc: Pc,
    /// Things in the temporary folder that are old and hold nothing of anyone's.
    disposable: BTreeSet<String>,
    links: usize,
}

impl MadeUp {
    fn new(number: u64) -> Self {
        let folder = tempfile::tempdir().unwrap();
        for f in ["C/Windows", "C/Users/Sam/Documents", LOCAL, ROAMING, LOW, "D", "C/Program Files (x86)/Steam"] {
            fs::create_dir_all(folder.path().join(f)).unwrap();
        }
        let pc = Pc::pretend(folder.path());
        let mut made = MadeUp { folder, dice: Dice(number), pc, disposable: BTreeSet::new(), links: 0 };
        made.fill();
        made
    }

    fn at(&self, path: &str) -> PathBuf {
        self.folder.path().join(path).components().collect()
    }

    fn write(&self, path: &str) {
        let full = self.at(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, format!("only here: {path}")).unwrap();
    }

    fn big(&self, path: &str) {
        self.write(path);
        File::options().write(true).open(self.at(path)).unwrap().set_len(52 * MB).unwrap();
    }

    fn some_junk(&mut self, folder: &str) {
        for _ in 0..self.dice.below(4) {
            let name = self.dice.one(&JUNK);
            self.write(&format!("{folder}/{name}"));
        }
    }

    fn cache(&mut self, folder: &str) {
        let big = self.dice.one(&["big.bin", "deep/er/big.bin"]);
        self.big(&format!("{folder}/{big}"));
        self.some_junk(folder);
        self.surprise(folder, 15);
    }

    /// What a browser, or an app built like one, keeps for one person.
    fn web_cache(&mut self, folder: &str) {
        WEB_FILES.iter().for_each(|f| self.write(&format!("{folder}/Cache/Cache_Data/{f}")));
        self.big(&format!("{folder}/Cache/Cache_Data/f_000001"));
        // These are next to the caches and have to stay.
        ["Cookies", "Login Data", "Bookmarks", "Local Storage/leveldb/000003.log"].iter().for_each(|f| self.write(&format!("{folder}/{f}")));
        for _ in 0..self.dice.below(4) {
            let below = self.dice.one(&WEB_FOLDERS);
            self.some_junk(&format!("{folder}/{below}"));
        }
        let below = self.dice.one(&WEB_FOLDERS);
        self.surprise(&format!("{folder}/{below}"), 15);
    }

    /// Sometimes something that shouldn't be there: a file of yours, a link, or a second name for a document.
    fn surprise(&mut self, folder: &str, percent: usize) {
        if self.dice.often(percent) {
            let yours = self.dice.one(&YOURS);
            self.write(&format!("{folder}/{yours}"));
        }
        if self.dice.often(percent) {
            self.link(&format!("{folder}/link"), "C/Users/Sam/Documents");
        }
        if self.dice.often(percent) {
            self.links += 1;
            let letter = format!("C/Users/Sam/Documents/letter {}.docx", self.links);
            self.write(&letter);
            fs::create_dir_all(self.at(folder)).unwrap();
            fs::hard_link(self.at(&letter), self.at(&format!("{folder}/second name {}", self.links))).unwrap();
        }
    }

    fn link(&self, link: &str, target: &str) {
        let (link, target) = (self.at(link), self.at(target));
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        if link.symlink_metadata().is_err() {
            #[cfg(windows)]
            made_up::junction(&link, &target);
            #[cfg(not(windows))]
            std::os::unix::fs::symlink(target, link).unwrap();
        }
    }

    fn fill(&mut self) {
        for folder in ["Documents", "Pictures", "Saved Games/Farm", "Temp", "Cache", "Downloads"] {
            for _ in 0..1 + self.dice.below(3) {
                let name = [self.dice.one(&YOURS), self.dice.one(&MAYBE), self.dice.one(&JUNK)][self.dice.below(3)];
                self.write(&format!("C/Users/Sam/{folder}/{name}"));
            }
        }
        for cache in CACHES {
            match self.dice.below(10) {
                0..4 => self.cache(cache),
                // Somebody moved it and left a link.
                4 => {
                    self.links += 1;
                    let moved = format!("D/moved {}", self.links);
                    self.cache(&moved);
                    self.link(cache, &moved);
                }
                _ => {}
            }
        }
        for browser in BROWSERS {
            let data = format!("{LOCAL}/{browser}");
            for profile in ["Default", "Profile 1"] {
                if self.dice.often(30) {
                    self.web_cache(&format!("{data}/{profile}"));
                    let shared = self.dice.one(&BROWSER_SHARED);
                    self.cache(&format!("{data}/{shared}"));
                }
            }
        }
        if self.dice.often(50) {
            self.cache(&format!("{LOCAL}/Mozilla/Firefox/Profiles/abc.default-release/cache2"));
            self.write(&format!("{LOCAL}/Mozilla/Firefox/Profiles/abc.default-release/startupCache/x"));
            self.write(&format!("{ROAMING}/Mozilla/Firefox/Profiles/abc.default-release/logins.json"));
        }
        for app in ["discord", "Code", "Programs/Notes", "Packages/Maker.Chat_abc/LocalCache", "Temp App/Partitions/main"] {
            for base in [LOCAL, ROAMING] {
                if self.dice.often(25) {
                    self.web_cache(&format!("{base}/{app}"));
                }
            }
        }
        for place in WRONG_PLACES {
            if self.dice.often(50) {
                let cache = self.dice.one(&["NVIDIA/DXCache", "D3DSCache", "CrashDumps", "Temp", "npm-cache/_cacache", "AMD/VkCache"]);
                self.cache(&format!("{place}/{cache}"));
            }
            // In somebody's own AppData, an app that looks like this is one of the apps above.
            if !place.starts_with(LOCAL) && self.dice.often(30) {
                let browser = self.dice.one(&BROWSERS);
                self.web_cache(&format!("{place}/{browser}/Default"));
            }
        }
        // Without all of the usual files it isn't what it looks like.
        self.big(&format!("{ROAMING}/Studio/Cache/render.bin"));
        self.write(&format!("{ROAMING}/Studio/Cache/Cache_Data/index"));
        self.write(&format!("{ROAMING}/Studio/Code Cache/part"));
        self.write(&format!("{ROAMING}/Studio/GPUCache/scene"));
        self.temporary();
        // Some people keep a folder of their own in the oddest place.
        if self.dice.often(20) {
            let inside = [&format!("{LOCAL}/Temp"), &format!("{LOCAL}/D3DSCache"), &format!("{LOCAL}/CrashDumps")][self.dice.below(3)].clone();
            let mine = format!("{inside}/Mine");
            self.big(&format!("{mine}/render.bin"));
            let mine = as_on_drive(self.at(&mine));
            if self.dice.often(50) {
                self.pc.places.personal[1].1 = mine;
            } else {
                self.pc.places.cloud.push(mine);
            }
        }
    }

    fn temporary(&mut self) {
        for n in 0..self.dice.below(12) {
            let name = match self.dice.below(12) {
                0 => format!("Rar$EXa{n}"),
                1 => format!("Temp{n}_photos.zip"),
                2 => format!("wz12a{n:x}"),
                3 => format!("7zO{n}"),
                _ => format!("thing {n}"),
            };
            let thing = format!("{LOCAL}/Temp/{name}");
            self.big(&format!("{thing}/big.tmp"));
            self.some_junk(&thing);
            let mut is_disposable = name.starts_with("thing");
            if self.dice.often(30) {
                let odd = [self.dice.one(&YOURS), self.dice.one(&MAYBE)][self.dice.below(2)];
                self.write(&format!("{thing}/some/where/{odd}"));
                is_disposable = false;
            }
            if self.dice.often(10) {
                // Some programs leave their entry in Windows' list when they go.
                if self.dice.often(50) {
                    self.write(&format!("{thing}/tool/run.dll"));
                }
                self.pc.apps.push(App::new("Tool".into(), "Maker".into(), Some(self.at(&format!("{thing}/tool")))));
                is_disposable = false;
            }
            is_disposable &= self.make_old(&thing);
            if self.dice.often(10) {
                self.link(&format!("{thing}/link"), "C/Users/Sam/Documents");
                is_disposable = false;
            }
            if is_disposable {
                self.disposable.insert(thing);
            }
        }
    }

    /// Gives something an age, and says whether that makes it old enough to go.
    #[cfg(windows)]
    fn make_old(&mut self, thing: &str) -> bool {
        let path = self.at(thing);
        match self.dice.below(10) {
            0 => made_up::age(&path, 5),
            1 => made_up::age_but_moved_now(&path, 30),
            2 => {
                made_up::age(&path, 30);
                self.write(&format!("{thing}/new.tmp"));
            }
            3 => {}
            _ => {
                made_up::age(&path, 8 + self.dice.below(400) as u64);
                return true;
            }
        }
        false
    }

    /// Other systems don't let anyone set the day a file was made, so there nothing is old.
    #[cfg(not(windows))]
    fn make_old(&mut self, _thing: &str) -> bool {
        false
    }

    /// The PC goes on being used between the check and clearing.
    fn change_something(&mut self) {
        let before = self.everything();
        let caches: Vec<&str> = CACHES.iter().filter(|c| before.get(&c.to_lowercase()) == Some(&Is::Folder)).copied().collect();
        for _ in 0..self.dice.below(4) {
            match self.dice.below(4) {
                0 => {
                    for index in before.keys().filter(|p| p.ends_with("/cache/cache_data/index")) {
                        let folder = index.trim_end_matches("/cache/cache_data/index");
                        if self.dice.often(30) && !folder.contains("/link/") {
                            let yours = self.dice.one(&YOURS);
                            let spelled = format!("{}/{yours}", self.spelled(folder, "Code Cache"));
                            self.write(&spelled);
                        }
                    }
                }
                1 if !self.disposable.is_empty() => {
                    let which = self.dice.below(self.disposable.len());
                    let thing = self.disposable.iter().nth(which).unwrap().clone();
                    self.disposable.remove(&thing);
                    self.write(&format!("{thing}/came later.tmp"));
                }
                2 if !caches.is_empty() => {
                    let cache = self.dice.one(&caches);
                    self.links += 1;
                    let moved = format!("C/Users/Sam/Documents/swapped {}", self.links);
                    // Something swapped before is a link by now.
                    if fs::symlink_metadata(self.at(cache)).is_ok_and(|m| !m.is_symlink()) && fs::rename(self.at(cache), self.at(&moved)).is_ok() {
                        self.link(cache, &moved);
                    }
                }
                _ if !caches.is_empty() => {
                    let cache = self.dice.one(&caches);
                    self.write(&format!("{cache}/saves/slot9"));
                }
                _ => {}
            }
        }
    }

    /// Paths are compared in small letters. This finds one again on drives that care about them.
    fn spelled(&self, small: &str, below: &str) -> String {
        let mut path = String::new();
        for part in small.split('/') {
            let here = fs::read_dir(self.at(&path)).unwrap().flatten().map(|e| e.file_name().into_string().unwrap());
            let found = here.into_iter().find(|n| n.to_lowercase() == part).unwrap();
            path = if path.is_empty() { found } else { format!("{path}/{found}") };
        }
        format!("{path}/{below}")
    }

    /// Everything there is, by its path in small letters. Links are listed, not followed.
    fn everything(&self) -> BTreeMap<String, Is> {
        fn walk(path: &Path, name: &str, out: &mut BTreeMap<String, Is>) {
            for entry in fs::read_dir(path).unwrap().flatten() {
                let name = format!("{name}{}", entry.file_name().to_string_lossy().to_lowercase());
                let meta = entry.metadata().unwrap();
                if cleanup_core::scan::is_link(&meta) {
                    out.insert(name, Is::Link);
                } else if meta.is_dir() {
                    walk(&entry.path(), &format!("{name}/"), out);
                    out.insert(name, Is::Folder);
                } else {
                    let text = if meta.len() < MB { fs::read(entry.path()).unwrap() } else { Vec::new() };
                    out.insert(name, Is::File(meta.len(), text));
                }
            }
        }
        let mut out = BTreeMap::new();
        walk(self.folder.path(), "", &mut out);
        out
    }

    /// A path the way `everything` lists it.
    fn short(&self, path: &Path) -> String {
        let root = straight(self.folder.path()).unwrap();
        let below = path.strip_prefix(&root).or(path.strip_prefix(self.folder.path())).unwrap();
        below.to_string_lossy().replace('\\', "/").to_lowercase()
    }

    /// Why this may be gone, or `None` if it had to stay.
    fn may_go(&self, path: &str, before: &BTreeMap<String, Is>) -> Option<&'static str> {
        let small = |p: &str| p.to_lowercase();
        let is_in = |folder: &str| path.strip_prefix(folder).is_some_and(|rest| rest.starts_with('/'));
        let own = self.pc.places.personal.iter().map(|(_, p)| p).chain(&self.pc.places.cloud);
        for mine in own.map(|p| self.short(p)) {
            if path == mine || is_in(&mine) {
                return None;
            }
        }
        if before[path] == Is::Link || path.ends_with(".sav") || ["/saves/", "/savedgames/"].iter().any(|s| path.contains(s)) {
            return None;
        }
        if self.disposable.iter().any(|t| path == small(t) || is_in(&small(t))) {
            return Some("temporary");
        }
        if CACHES.iter().any(|c| is_in(&small(c))) {
            return Some("cache");
        }
        let is_yours = path.contains("/.git/") || YOURS.iter().any(|y| y.rsplit_once('.').is_some_and(|(_, end)| path.ends_with(&small(&format!(".{end}")))));
        if is_yours {
            return None;
        }
        if is_in(&small(&format!("{LOCAL}/Mozilla/Firefox/Profiles/abc.default-release/cache2"))) {
            return Some("firefox");
        }
        for browser in BROWSERS {
            if BROWSER_SHARED.iter().any(|s| is_in(&small(&format!("{LOCAL}/{browser}/{s}")))) {
                return Some("browser");
            }
        }
        // Anything built like a browser, but only in this person's AppData.
        let is_app = |folder: &str| WEB_FILES.iter().all(|f| before.contains_key(&format!("{folder}/cache/cache_data/{f}")));
        let is_web = path.match_indices('/').any(|(at, _)| {
            WEB_FOLDERS.iter().any(|w| path[at + 1..].strip_prefix(&small(w)).is_some_and(|rest| rest.starts_with('/'))) && is_app(&path[..at])
        });
        (is_web && [LOCAL, ROAMING].iter().any(|base| is_in(&small(base)))).then_some("web")
    }
}

/// The screens split each finding by drive, so what's in each place has to add up to all of it.
fn adds_up(report: &Report, when: &str) {
    for f in &report.findings {
        let places = if f.paths.len() > 1 { f.paths.len() } else { 0 };
        assert_eq!(f.sizes.len(), places, "{when}: {f:?}");
        assert!(places == 0 || f.sizes.iter().sum::<u64>() == f.size, "{when}: {f:?}");
        assert!(f.pieces.is_empty() || f.pieces.iter().map(|p| p.size).sum::<u64>() == f.size, "{when}: {f:?}");
    }
}

/// Makes up one PC, clears it and says what kinds of things went.
fn try_one(number: u64) -> BTreeSet<&'static str> {
    let mut made = MadeUp::new(number);
    let look = if made.dice.often(50) { check } else { quick_check };
    let mut report = look(&made.pc, &Progress::default()).unwrap();
    adds_up(&report, &format!("PC {number}, checked"));
    made.change_something();

    let mut went = BTreeSet::new();
    for round in 1..=2 {
        let before = made.everything();
        let mut chosen = Vec::new();
        let mut places = Vec::new();
        // Also what only the person can decide about: asking for that has to change nothing.
        for finding in &report.findings {
            if made.dice.often(80) {
                let pieces = match made.dice.below(4) {
                    0 => Some(finding.pieces.iter().map(|p| p.id).filter(|_| made.dice.often(50)).collect()),
                    1 if made.dice.often(20) => Some(vec![0, 9999]),
                    _ => None,
                };
                if finding.verdict == Verdict::Safe {
                    let picked = |ids: &Vec<usize>| finding.pieces.iter().filter(|p| ids.contains(&p.id)).flat_map(|p| p.paths.clone()).collect();
                    let paths: Vec<PathBuf> = pieces.as_ref().map_or(finding.paths.clone(), picked);
                    places.extend(paths.iter().map(|p| made.short(p)));
                }
                chosen.push(Chosen { id: finding.id, pieces });
            }
        }
        let results = report.clear(&made.pc, &chosen, &Progress::default());
        let after = made.everything();
        adds_up(&report, &format!("PC {number}, round {round}"));

        let (mut size, mut shared) = (0, 0);
        for (path, was) in &before {
            if after.get(path) == Some(was) {
                continue;
            }
            assert!(!after.contains_key(path), "PC {number}, round {round}: {path} was changed");
            let Some(why) = made.may_go(path, &before) else { panic!("PC {number}, round {round}: {path} is gone, and it should have stayed") };
            let was_chosen = places.iter().any(|p: &String| path.strip_prefix(p.as_str()).is_some_and(|rest| rest.is_empty() || rest.starts_with('/')));
            assert!(was_chosen, "PC {number}, round {round}: {path} is gone, and nobody chose that");
            if let Is::File(bytes, _) = was {
                // A second name for a letter that's still there gives nothing back.
                *if path.contains("/second name ") { &mut shared } else { &mut size } += bytes;
            }
            went.insert(why);
        }
        assert!(after.keys().all(|p| before.contains_key(p)), "PC {number}, round {round}: something new is there");
        let said = (results.iter().map(|r| r.freed).sum(), results.iter().map(|r| r.shared).sum());
        assert!(said == (size, shared), "PC {number}, round {round}: it said {said:?}, but {size} and {shared} are gone: {results:?}");
    }
    went
}

#[test]
fn whatever_is_on_a_pc_only_what_may_go_is_gone() {
    if let Some(number) = std::env::var("ONLY_PC").ok().and_then(|n| n.parse().ok()) {
        println!("{:?}", try_one(number));
        return;
    }
    let most: u64 = std::env::var("PCS").ok().and_then(|n| n.parse().ok()).unwrap_or(60);
    // Several at once, because most of the time goes into making them up.
    let each: Vec<_> = std::thread::scope(|s| {
        let threads: Vec<_> = (0..4).map(|t| s.spawn(move || (t..most).step_by(4).flat_map(try_one).collect::<Vec<_>>())).collect();
        threads.into_iter().flat_map(|t| t.join().expect("a PC failed, see above")).collect()
    });
    let mut went = BTreeMap::new();
    each.into_iter().for_each(|what| *went.entry(what).or_insert(0) += 1);
    println!("{most} PCs: {went:?}");
    // It only says something if things really went.
    let mut expected = vec!["browser", "cache", "firefox", "web"];
    if cfg!(windows) {
        expected.push("temporary");
    }
    for what in expected {
        assert!(went.get(what).is_some_and(|n| *n >= most / 20), "{what} hardly ever went: {went:?}");
    }
}
