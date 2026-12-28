//! Real programs on a made-up PC. Somebody signs in on a page, Meltem clears the browser's cache, and they come
//! back. And a program is made smaller like a game, and still has to start.
//!
//! They only run where `REAL_PROGRAMS` is set, as on GitHub's PCs. The browsers get a folder on the made-up
//! PC, so they never see the profile of whoever uses the real one.
#![cfg(feature = "pretend")]

use cleanup_core::clear::Refused;
use cleanup_core::pc::Pc;
use cleanup_core::rules::Kind;
use cleanup_core::scan::Progress;
use cleanup_core::{check, Chosen, Report};
use std::collections::BTreeMap;
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const MB: u64 = 1024 * 1024;
const LOCAL: &str = "C/Users/Sam/AppData/Local";
const PICTURES: usize = 30;
const PICTURE: usize = 4 * MB as usize;

/// Signs in the first time. Each time it says what it still remembers, and loads all pictures.
const PAGE: &str = r#"<!doctype html><title>A page</title><script src="/code.js"></script><script>
const db = () => new Promise((done, failed) => {
  const ask = indexedDB.open("notes", 1);
  ask.onupgradeneeded = () => ask.result.createObjectStore("notes");
  ask.onsuccess = () => done(ask.result);
  ask.onerror = () => failed(ask.error);
});
const asked = (ask) => new Promise((done, failed) => { ask.onsuccess = () => done(ask.result); ask.onerror = () => failed(ask.error); });
(async () => {
  const notes = await db();
  const offline = await caches.open("offline");
  const known = [
    document.cookie.includes("theme=dark"),
    localStorage.getItem("draft") === "hello",
    await asked(notes.transaction("notes").objectStore("notes").get("first")) === "kept",
    !!await offline.match("/offline"),
  ];
  document.cookie = "theme=dark; max-age=31536000";
  localStorage.setItem("draft", "hello");
  await asked(notes.transaction("notes", "readwrite").objectStore("notes").put("kept", "first"));
  await offline.put("/offline", new Response("a page for the train"));
  for (let i = 0; i < PICTURES; i++) await (await fetch("/picture/" + i)).arrayBuffer();
  await fetch("/done?" + known.map(Number).join(""));
})().catch((e) => fetch("/done?" + encodeURIComponent(e)));
</script>"#;

/// What the page and the browser asked for during one visit.
#[derive(Debug, Default, Clone)]
struct Visit {
    signed_in: bool,
    pictures: usize,
    /// One digit for each thing the page remembers: a cookie, a draft, a note and a page for offline.
    remembers: Option<String>,
}

struct Site {
    address: String,
    visit: Arc<Mutex<Visit>>,
}

impl Site {
    fn new() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/", listener.local_addr().unwrap());
        let visit = Arc::new(Mutex::new(Visit::default()));
        let for_all = visit.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let visit = for_all.clone();
                // Browsers also open connections they don't use yet, so one mustn't hold up the others.
                thread::spawn(move || answer(stream, &visit));
            }
        });
        Site { address, visit }
    }
}

fn answer(mut stream: TcpStream, visit: &Mutex<Visit>) -> Option<()> {
    let mut lines = BufReader::new(stream.try_clone().ok()?).lines().map_while(Result::ok);
    let asked = lines.next()?.split(' ').nth(1)?.to_owned();
    let signed_in = lines.take_while(|l| !l.is_empty()).any(|l| l.to_lowercase().starts_with("cookie:") && l.contains("session=sam"));
    let keep = "Cache-Control: public, max-age=31536000, immutable\r\n";
    let (kind, more, body) = if asked == "/" {
        *visit.lock().unwrap() = Visit { signed_in, ..Visit::default() };
        let page = PAGE.replace("PICTURES", &PICTURES.to_string());
        ("text/html", "Cache-Control: no-store\r\nSet-Cookie: session=sam; Max-Age=31536000; HttpOnly\r\n", page.into_bytes())
    } else if asked == "/code.js" {
        let code = (0..3000).map(|i| format!("function f{i}(a) {{ return a * {i} + {i}; }}\nf{i}(1);\n"));
        ("text/javascript", keep, code.collect::<String>().into_bytes())
    } else if let Some(number) = asked.strip_prefix("/picture/") {
        visit.lock().unwrap().pictures += 1;
        ("application/octet-stream", keep, noise(number.parse().ok()?))
    } else if let Some(remembers) = asked.strip_prefix("/done?") {
        visit.lock().unwrap().remembers = Some(remembers.to_owned());
        ("text/plain", "Cache-Control: no-store\r\n", Vec::new())
    } else {
        ("text/plain", "", Vec::new())
    };
    write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n{more}Connection: close\r\n\r\n", body.len()).ok()?;
    stream.write_all(&body).ok()
}

/// Something no browser can pack.
fn noise(seed: u64) -> Vec<u8> {
    let mut x = (seed + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let next = |_| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 32) as u8
    };
    (0..PICTURE).map(next).collect()
}

struct Browser {
    program: PathBuf,
    /// The name Meltem gives it.
    name: &'static str,
    /// Where it keeps its things, on the made-up PC.
    data: PathBuf,
}

impl Browser {
    fn is_firefox(&self) -> bool {
        self.name == "Firefox"
    }

    /// Opens the page and waits until it's done. The browser stays open.
    fn visit(&self, site: &Site) -> Visit {
        *site.visit.lock().unwrap() = Visit::default();
        let mut start = Command::new(&self.program);
        if self.is_firefox() {
            start.arg("-no-remote").arg("-profile").arg(&self.data);
        } else {
            start.arg(format!("--user-data-dir={}", self.data.display())).args(["--no-first-run", "--no-default-browser-check"]);
        }
        let mut started = start.arg(&site.address).spawn().unwrap();
        thread::spawn(move || started.wait());
        wait_until("the page is done", || site.visit.lock().unwrap().remembers.is_some());
        // It writes down some things a moment later.
        thread::sleep(Duration::from_secs(3));
        site.visit.lock().unwrap().clone()
    }

    /// Closes it the way a person does, and waits until all of it is gone.
    fn close(&self) {
        wait_until("the browser is closed", || {
            let open = programs_using(&self.data);
            for id in &open {
                let mut ask = Command::new(if cfg!(windows) { "taskkill" } else { "kill" });
                let _ = if cfg!(windows) { ask.args(["/PID", id]) } else { ask.arg(id) }.output();
            }
            open.is_empty()
        });
    }
}

fn wait_until(what: &str, is_it: impl Fn() -> bool) {
    let started = Instant::now();
    while !is_it() {
        assert!(started.elapsed() < Duration::from_secs(120), "waited too long until {what}");
        thread::sleep(Duration::from_millis(500));
    }
}

/// The numbers of the programs that were started with this folder.
fn programs_using(folder: &Path) -> Vec<String> {
    let folder = folder.to_string_lossy();
    let found = if cfg!(windows) {
        let ask = "Get-CimInstance Win32_Process | Where-Object { $_.CommandLine -and $_.CommandLine.Contains($env:LOOK_FOR) -and $_.ProcessId -ne $PID } | ForEach-Object ProcessId";
        Command::new("powershell").args(["-NoProfile", "-Command", ask]).env("LOOK_FOR", &*folder).output()
    } else {
        Command::new("pgrep").args(["-f", "--", &folder]).output()
    };
    String::from_utf8_lossy(&found.unwrap().stdout).split_whitespace().map(str::to_owned).collect()
}

/// A number for what's in each file, except in these folders.
fn everything(folder: &Path, except: &[PathBuf]) -> BTreeMap<PathBuf, u64> {
    let mut out = BTreeMap::new();
    let mut folders = vec![folder.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap().flatten() {
            let path = entry.path();
            if entry.file_type().unwrap().is_dir() {
                if !except.contains(&path) {
                    folders.push(path);
                }
            } else {
                let mut hash = DefaultHasher::new();
                fs::read(&path).unwrap_or_default().hash(&mut hash);
                out.insert(path, hash.finish());
            }
        }
    }
    out
}

fn changes<'a>(before: &'a BTreeMap<PathBuf, u64>, after: &'a BTreeMap<PathBuf, u64>) -> Vec<&'a Path> {
    before.keys().chain(after.keys()).filter(|p| before.get(*p) != after.get(*p)).map(PathBuf::as_path).collect()
}

/// Says in the log what's big in a browser's folder, to see what Meltem doesn't know yet.
fn print_sizes(folder: &Path) {
    let mut sizes: BTreeMap<PathBuf, u64> = BTreeMap::new();
    for file in everything(folder, &[]).keys() {
        let size = file.metadata().map_or(0, |m| m.len());
        for above in file.ancestors().skip(1).take_while(|p| *p != folder) {
            *sizes.entry(above.to_path_buf()).or_default() += size;
        }
    }
    for (path, size) in sizes {
        let is_cache = path.to_string_lossy().to_lowercase().contains("cache");
        if size > MB || is_cache && size > 0 && path.strip_prefix(folder).unwrap().components().count() < 4 {
            println!("{:>8} KB  {}", size / 1024, path.strip_prefix(folder).unwrap().display());
        }
    }
}

struct MadeUp {
    folder: tempfile::TempDir,
}

impl MadeUp {
    fn new() -> Self {
        let pc = MadeUp { folder: tempfile::tempdir().unwrap() };
        for folder in ["C/Windows", "C/Users/Sam/Documents", LOCAL] {
            fs::create_dir_all(pc.at(folder)).unwrap();
        }
        pc
    }

    fn at(&self, path: &str) -> PathBuf {
        cleanup_core::places::straight(self.folder.path()).unwrap().join(path).components().collect()
    }

    fn pc(&self) -> Pc {
        Pc::pretend(self.folder.path())
    }

    fn check(&self) -> Report {
        check(&self.pc(), &Progress::default()).unwrap()
    }
}

/// The browser's real program, or nothing if these tests aren't meant to run here.
fn real(program: &str) -> Option<PathBuf> {
    let wanted = std::env::var_os("REAL_PROGRAMS")?;
    if Path::new(&wanted).is_absolute() {
        // For trying the test itself on other systems.
        return Some(wanted.into());
    }
    Some(cleanup_core::places::program(program).unwrap_or_else(|| panic!("{program} isn't on this PC")))
}

fn clearing_keeps_everything_else(name: &'static str, folder: &str) {
    let Some(program) = real(cleanup_core::known::browser_program(name).unwrap()) else { return };
    let made = MadeUp::new();
    let browser = Browser { program, name, data: made.at(LOCAL).join(folder) };
    fs::create_dir_all(&browser.data).unwrap();
    let site = Site::new();

    let first = browser.visit(&site);
    println!("first visit: {first:?}");
    assert_eq!((first.signed_in, first.pictures, first.remembers.as_deref()), (false, PICTURES, Some("0000")));

    let find = |report: &Report| report.findings.iter().find(|f| f.kind == Kind::BrowserCache).cloned();
    let clear = |report: &mut Report, id| report.clear(&made.pc(), &[Chosen { id, pieces: None }], &Progress::default()).remove(0);
    // Open: nothing may go.
    let mut report = made.check();
    let found = find(&report);
    if let Some(found) = &found {
        assert_eq!(clear(&mut report, found.id).refused, Some(Refused::Open));
    }
    browser.close();
    print_sizes(&browser.data);
    let found = find(&made.check()).expect("its cache is found");
    println!("found: {} MB in {:?}", found.size / MB, found.paths);
    assert!(found.size > 100 * MB && found.name == name, "{found:?}");

    // It really was the cache: nothing gets loaded again.
    let second = browser.visit(&site);
    println!("second visit: {second:?}");
    assert_eq!((second.signed_in, second.pictures, second.remembers.as_deref()), (true, 0, Some("1111")));
    browser.close();

    let mut report = made.check();
    let found = find(&report).unwrap();
    let before = everything(&made.at("C"), &found.paths);
    let cleared = clear(&mut report, found.id);
    println!("cleared: {cleared:?}");
    assert_eq!((cleared.refused, cleared.left), (None, 0));
    assert!(cleared.freed > 100 * MB);
    let after = everything(&made.at("C"), &found.paths);
    assert_eq!(changes(&before, &after), [] as [&Path; 0], "something else changed");
    assert!(before.len() > 20);

    let third = browser.visit(&site);
    println!("visit after clearing: {third:?}");
    assert_eq!((third.signed_in, third.pictures, third.remembers.as_deref()), (true, PICTURES, Some("1111")));
    browser.close();
    assert!(find(&made.check()).is_some_and(|f| f.size > 100 * MB), "the browser has a cache again");
}

#[test]
fn chrome_only_loses_its_cache() {
    clearing_keeps_everything_else("Google Chrome", "Google/Chrome/User Data");
}

#[test]
fn edge_only_loses_its_cache() {
    clearing_keeps_everything_else("Microsoft Edge", "Microsoft/Edge/User Data");
}

#[test]
fn firefox_only_loses_its_cache() {
    clearing_keeps_everything_else("Firefox", "Mozilla/Firefox/Profiles/ab12.default-release");
}

/// These came with Windows' own installer, which doesn't write down where a program is.
#[cfg(windows)]
#[test]
fn programs_are_found_where_they_are() {
    if real("chrome.exe").is_none() {
        return;
    }
    let mut pc = None;
    for time in ["first", "second"] {
        let started = Instant::now();
        pc = Pc::this();
        println!("asking Windows about the PC, the {time} time: {:.3} s", started.elapsed().as_secs_f32());
    }
    for (name, program) in [("Google Chrome", "chrome.exe"), ("PowerShell 7", "7/pwsh.exe")] {
        let apps = &pc.as_ref().unwrap().apps;
        let app = apps.iter().find(|a| !a.is_part && a.name.starts_with(name)).unwrap_or_else(|| panic!("no {name}"));
        println!("{} is in {:?}", app.name, app.folder);
        assert!(app.folder.as_ref().is_some_and(|f| f.join(program).is_file()));
    }
}

/// Games can't be had without an account, so a copy of Firefox plays one. Its files are as real.
#[cfg(windows)]
#[test]
fn a_real_program_still_starts_when_it_is_smaller() {
    use cleanup_core::shrink::{look, resize};
    let Some(program) = real("firefox.exe") else { return };
    let made = MadeUp::new();
    let steam = made.at("C/Program Files (x86)/Steam/steamapps");
    let game = steam.join("common/Fox");
    copy(program.parent().unwrap(), &game);
    // It would change its own files in the middle of this.
    fs::create_dir_all(game.join("distribution")).unwrap();
    fs::write(game.join("distribution/policies.json"), r#"{"policies":{"DisableAppUpdate":true}}"#).unwrap();
    let record = "\"AppState\"\n{\n\t\"appid\"\t\t\"42\"\n\t\"name\"\t\t\"Fox\"\n\t\"installdir\"\t\t\"Fox\"\n}";
    fs::write(steam.join("appmanifest_42.acf"), record).unwrap();

    let find = || made.check().games.into_iter().find(|g| g.name == "Fox").expect("the game is found");
    let site = Site::new();
    let start = |when: &str| {
        let data = made.at("profile");
        fs::create_dir_all(&data).unwrap();
        let browser = Browser { program: game.join("firefox.exe"), name: "Firefox", data };
        let started = Instant::now();
        assert_eq!(browser.visit(&site).pictures, PICTURES, "{when}");
        println!("{when}: started and loaded the page in {:.1} s", started.elapsed().as_secs_f32() - 3.0);
        // While it's open, none of it may change.
        let while_open = resize(&made.pc(), &find(), true, None, &Progress::default());
        assert!(while_open.refused.is_some(), "{while_open:?}");
        browser.close();
        fs::remove_dir_all(&browser.data).unwrap();
    };
    start("as it was");
    let before = everything(&game, &[]);
    let could = look(&made.pc(), &find(), &Progress::default());
    let smaller = resize(&made.pc(), &find(), true, None, &Progress::default());
    assert_eq!(changes(&before, &everything(&game, &[])), [] as [&Path; 0]);
    println!("{could:?}\n{smaller:?}");
    assert!(smaller.refused.is_none() && smaller.saved > 50 * MB);
    assert!(smaller.saved.abs_diff(could.could) < could.could / 4, "it said about how much");
    start("smaller");
    let before = everything(&game, &[]);
    let big = resize(&made.pc(), &find(), false, None, &Progress::default());
    assert_eq!((big.refused, big.saved), (None, 0));
    assert_eq!(changes(&before, &everything(&game, &[])), [] as [&Path; 0]);
    start("big again");
}

#[cfg(windows)]
fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().flatten() {
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}
