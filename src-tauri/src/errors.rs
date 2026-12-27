//! Writes down what went wrong, in a small file that never leaves this PC by itself.
//! Names of files, folders and people are taken out before anything is written.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

const MOST_BYTES: usize = 1 << 20;
const MOST_LINES: usize = 25;
const MOST_LETTERS: usize = 300;
/// Shorter names would take out half of every sentence.
const SHORTEST_NAME: usize = 3;

struct Errors {
    folder: PathBuf,
    /// The app, Windows and WebView2, with their versions.
    about: String,
    /// What the app is busy with, in English for whoever reads the report.
    doing: &'static str,
    /// The account and the PC, and what the last check found.
    people: Vec<String>,
    found: Vec<String>,
}

static ERRORS: OnceLock<Mutex<Errors>> = OnceLock::new();

/// Starts writing down crashes, and errors passed to `note`, in `folder`.
pub fn set_up(folder: PathBuf, about: String) {
    let people = ["USERNAME", "COMPUTERNAME"].iter().filter_map(|name| std::env::var(name).ok());
    let home = std::env::var("USERPROFILE").ok();
    let home = home.as_deref().and_then(|h| h.rsplit(['\\', '/']).next()).map(str::to_owned);
    let people = people.chain(home).collect();
    let _ = ERRORS.set(Mutex::new(Errors { folder, about, doing: "starting", people, found: Vec::new() }));

    std::panic::set_hook(Box::new(|info| {
        let text = info.payload();
        let text = text.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| text.downcast_ref::<String>().cloned());
        let place = info.location().map(|l| format!("\nat {}:{}", file_name(l.file()), l.line())).unwrap_or_default();
        note(&format!("Crash: {}{place}", text.unwrap_or_default()));
        // Anything else that breaks off is caught, and the screens say so.
        if std::thread::current().name() == Some("main") {
            with(|errors| drop(fs::write(errors.crashed(), "")));
        }
    }));
}

/// Does something with the errors, unless that would mean waiting for ourselves in a crash.
fn with<T>(action: impl FnOnce(&mut Errors) -> T) -> Option<T> {
    let mut tries = 0;
    let mut errors = loop {
        match ERRORS.get()?.try_lock() {
            Ok(errors) => break errors,
            Err(std::sync::TryLockError::Poisoned(errors)) => break PoisonError::into_inner(errors),
            Err(_) if tries < 50 => tries += 1,
            Err(_) => return None,
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    };
    Some(action(&mut errors))
}

pub fn doing(what: &'static str) {
    with(|errors| errors.doing = what);
}

/// Remembers names that a check found, so they can be kept out of the file.
pub fn never_write(names: Vec<String>) {
    with(|errors| errors.found = names);
}

pub fn note(error: &str) {
    with(|errors| {
        let names: Vec<&str> = errors.people.iter().chain(&errors.found).map(String::as_str).collect();
        let entry = format!("{}\nWhile: {}\n{}", errors.about, errors.doing, clean(error, &names));
        // Without room on the drive there's nothing left to try.
        let _ = add(&errors.file(), &entry, now());
    });
}

/// Everything written down so far, oldest first. Empty if nothing went wrong.
pub fn read() -> String {
    with(|errors| fs::read_to_string(errors.file()).unwrap_or_default()).unwrap_or_default()
}

pub fn delete() -> io::Result<()> {
    match with(|errors| fs::remove_file(errors.file())) {
        Some(Err(error)) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Whether the app crashed last time. Says so only once.
pub fn crashed_last_time() -> bool {
    with(|errors| fs::remove_file(errors.crashed()).is_ok()).unwrap_or(false)
}

impl Errors {
    fn file(&self) -> PathBuf {
        self.folder.join("errors.txt")
    }

    fn crashed(&self) -> PathBuf {
        self.folder.join("crashed")
    }
}

/// Adds an entry, unless it says the same as the last one. The oldest go when there are too many.
fn add(file: &Path, entry: &str, at: i64) -> io::Result<()> {
    let before = fs::read_to_string(file).unwrap_or_default();
    let last = before.trim_end().rsplit("\n\n").next().and_then(|e| e.split_once('\n'));
    if last.is_some_and(|(_, same)| same == entry) {
        return Ok(());
    }
    let new = format!("{}\n{entry}\n\n", date(at));
    let room = MOST_BYTES.saturating_sub(new.len());
    let mut kept = before.as_str();
    if kept.len() > room {
        // Half at once, so it doesn't happen again right away.
        let start = (kept.len() - room / 2..kept.len()).find(|i| kept.is_char_boundary(*i)).unwrap_or(kept.len());
        kept = kept[start..].split_once("\n\n").map_or("", |(_, rest)| rest);
    }
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    let beside = file.with_extension("new");
    let mut out = fs::File::create(&beside)?;
    out.write_all(kept.as_bytes())?;
    out.write_all(new.as_bytes())?;
    drop(out);
    fs::rename(beside, file)
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// "2026-12-27 07:45 UTC"
fn date(seconds: i64) -> String {
    let (day, second) = (seconds.div_euclid(86400), seconds.rem_euclid(86400));
    // Counts in years that start in March, so a leap day comes last.
    let days = day + 719_468;
    let era = days.div_euclid(146_097);
    let of_era = days.rem_euclid(146_097);
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let month = (5 * of_year + 2) / 153;
    let (d, m) = (of_year - (153 * month + 2) / 5 + 1, if month < 10 { month + 3 } else { month - 9 });
    let y = year + era * 400 + i64::from(m <= 2);
    format!("{y}-{m:02}-{d:02} {:02}:{:02} UTC", second / 3600, second % 3600 / 60)
}

fn file_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

/// Takes out everything that could name a file, a folder or a person. When in doubt it
/// takes out too much: where in the code it happened says more than the words do.
fn clean(text: &str, names: &[&str]) -> String {
    let lines = text.lines().map(str::trim).filter(|l| !l.is_empty()).take(MOST_LINES);
    let lines: Vec<String> = lines.map(|line| clean_line(line, names)).collect();
    lines.join("\n")
}

fn clean_line(line: &str, names: &[&str]) -> String {
    // The app's own screens: "at draw (http://tauri.localhost/app.js:12:3)".
    let line = line.replace("http://tauri.localhost/", "").replace("https://tauri.localhost/", "");
    let line = without_names(&line, names);
    let mut line = without_paths(&line);
    if !is_in_our_code(&line) {
        line = without_quotes(&line);
        line = line.split(' ').map(|word| if is_file(word) { "[file]" } else { word }).collect::<Vec<_>>().join(" ");
    }
    line.chars().take(MOST_LETTERS).collect()
}

/// "at draw (app.js:12:3)" or "at main.rs:40", with nothing else on the line.
fn is_in_our_code(line: &str) -> bool {
    let Some(place) = line.strip_prefix("at ") else { return false };
    let place = place.rsplit(' ').next().unwrap_or(place).trim_matches(['(', ')']);
    let mut parts = place.split(':');
    let file = parts.next().unwrap_or_default();
    let has_line = parts.clone().count() > 0 && parts.all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
    let is_plain = |c: char| c.is_ascii_alphanumeric() || " .:_-<>()[]$#".contains(c);
    has_line && (file.ends_with(".js") || file.ends_with(".rs")) && line.chars().all(is_plain)
}

fn without_names(line: &str, names: &[&str]) -> String {
    let mut line = line.to_owned();
    for name in names.iter().filter(|n| n.chars().count() >= SHORTEST_NAME) {
        let mut rest = line.as_str();
        let mut out = String::new();
        while let Some((start, end)) = find_word(rest, name) {
            out.push_str(&rest[..start]);
            out.push_str("[name]");
            rest = &rest[end..];
        }
        out.push_str(rest);
        line = out;
    }
    line
}

/// Where `name` stands as a word of its own, in any mix of capitals.
fn find_word(text: &str, name: &str) -> Option<(usize, usize)> {
    let wanted: Vec<char> = name.chars().flat_map(alike).collect();
    let mut before = None;
    for (start, first) in text.char_indices() {
        if !before.is_some_and(char::is_alphanumeric) {
            let mut left = wanted.as_slice();
            for (at, c) in text[start..].char_indices() {
                let letters: Vec<char> = alike(c).collect();
                let Some(next) = left.strip_prefix(letters.as_slice()) else { break };
                left = next;
                if left.is_empty() {
                    let end = start + at + c.len_utf8();
                    if !text[end..].chars().next().is_some_and(char::is_alphanumeric) {
                        return Some((start, end));
                    }
                    break;
                }
            }
        }
        before = Some(first);
    }
    None
}

/// The letter without capitals. Greek capitals have no accents, and lose the other shape of ς.
fn alike(letter: char) -> impl Iterator<Item = char> {
    letter.to_lowercase().map(|c| match c {
        'ά' => 'α',
        'έ' => 'ε',
        'ή' => 'η',
        'ί' | 'ϊ' | 'ΐ' => 'ι',
        'ό' => 'ο',
        'ύ' | 'ϋ' | 'ΰ' => 'υ',
        'ώ' => 'ω',
        'ς' => 'σ',
        c => c,
    })
}

/// Paths can have spaces in them, so there's no telling where one ends. The rest of the
/// line goes with it, except for Windows' own error number.
fn without_paths(line: &str) -> String {
    let bytes = line.as_bytes();
    let slash = |i: usize| matches!(bytes.get(i), Some(b'\\' | b'/'));
    let drive = (0..bytes.len()).find(|&i| {
        bytes[i].is_ascii_alphabetic() && bytes.get(i + 1) == Some(&b':') && slash(i + 2) && !(i > 0 && bytes[i - 1].is_ascii_alphanumeric())
    });
    let other = ["://", "//", "%", "/Users/", "/home/"].iter().filter_map(|p| line.find(p)).min();
    // Here the start is unknown too: "My letters\to Maria.docx".
    let start = if line.contains('\\') && drive.is_none() { Some(0) } else { drive.into_iter().chain(other).min() };
    let Some(start) = start else { return line.to_owned() };
    let number = line.find("(os error ").and_then(|at| line[at..].find(')').map(|end| &line[at..=at + end]));
    let digits = |n: &&str| n["(os error ".len()..n.len() - 1].bytes().all(|b| b.is_ascii_digit());
    [&line[..start], "[path]", number.filter(digits).unwrap_or_default()].iter().map(|p| p.trim()).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ")
}

/// Quoted words are often names. Words of the programming language may stay.
fn without_quotes(line: &str) -> String {
    const PAIRS: [(char, char); 6] = [('"', '"'), ('\'', '\''), ('`', '`'), ('“', '”'), ('‘', '’'), ('«', '»')];
    let mut out = String::new();
    let mut rest = line;
    let mut before = ' ';
    while let Some(c) = rest.chars().next() {
        let after = &rest[c.len_utf8()..];
        let pair = PAIRS.iter().find(|(open, _)| *open == c);
        // "doesn't" has an apostrophe, not a quote.
        let Some((_, close)) = pair.filter(|_| c != '\'' || !before.is_alphanumeric()) else {
            out.push(c);
            before = c;
            rest = after;
            continue;
        };
        let Some(end) = after.find(*close) else {
            out.push_str("[…]");
            return out;
        };
        let inside = &after[..end];
        let is_field = (out.ends_with("(reading ") || out.ends_with("(setting ")) && inside.bytes().all(|b| b.is_ascii_alphanumeric());
        let is_code = c == '`' && (["None", "Some", "Ok", "Err"].contains(&inside) || ["Option::unwrap()", "Result::unwrap()", "left == right", "left != right"].contains(&inside));
        out.push_str(&if is_field || is_code { format!("{c}{inside}{close}") } else { "[…]".into() });
        before = *close;
        rest = &after[end + close.len_utf8()..];
    }
    out
}

/// "letter.docx" or "letter.docx:12", but not "0.2.0" or "e.g.".
fn is_file(word: &str) -> bool {
    let word = word.split(':').find(|part| part.contains('.')).unwrap_or(word).trim_matches(|c: char| !c.is_alphanumeric());
    word.rsplit_once('.').is_some_and(|(name, kind)| {
        !name.is_empty() && (1..=8).contains(&kind.chars().count()) && kind.chars().all(char::is_alphanumeric) && word.chars().any(char::is_alphabetic) && name != "e"
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMES: [&str; 4] = ["Maria", "ΓΙΩΡΓΟΣ", "MARIAS-LAPTOP", "Old Farm Game"];

    #[test]
    fn nothing_private_is_left() {
        let secret = ["maria", "γιώργος", "γιωργος", "laptop", "farm", "letter", "tax", "docx", "my folder", "secret"];
        for text in [
            r"could not open C:\Users\Maria\my folder\tax letter.docx: Access is denied. (os error 5)",
            r"c:/Users/Maria/secret/a.txt is gone",
            r"\\MARIAS-LAPTOP\share\letter.docx",
            r"\\?\D:\secret stuff\Old Farm Game",
            r"my folder\tax letter.docx failed",
            r#"called `Result::unwrap()` on an `Err` value: Custom { kind: NotFound, error: "tax letter" }"#,
            "could not read letter.docx, or tax.pdf.",
            "'tax letter' isn't there",
            "“my folder” and «secret» and ‘letter’ and `secret`",
            "Hello maria, this is marias-laptop",
            "ο λογαριασμός Γιωργος δεν άνοιξε",
            "Old farm game crashed",
            "it's the 'tax letter",
            "https://example.com/secret?name=Maria",
            "%APPDATA%/secret",
            "file:///C:/Users/Maria/letter.html:3:4",
            "at open (C:\\secret\\app.js:1:2)",
            "at letter.docx",
            "at open (letter.docx:1)",
        ] {
            let cleaned = clean(text, &NAMES).to_lowercase();
            assert!(!secret.iter().any(|s| cleaned.contains(s)), "{text} -> {cleaned}");
        }
    }

    #[test]
    fn what_helps_stays() {
        for (text, wanted) in [
            (r"could not open C:\Users\Maria\a b.txt: Access is denied. (os error 5)", "could not open [path] (os error 5)"),
            ("TypeError: Cannot read properties of undefined (reading 'size')", "TypeError: Cannot read properties of undefined (reading 'size')"),
            ("at draw (http://tauri.localhost/app.js:12:3)", "at draw (app.js:12:3)"),
            ("at async Object.quickClean (http://tauri.localhost/checking.js:80:9)", "at async Object.quickClean (checking.js:80:9)"),
            ("Crash: index out of bounds: the len is 3 but the index is 5\nat main.rs:40", "Crash: index out of bounds: the len is 3 but the index is 5\nat main.rs:40"),
            ("called `Option::unwrap()` on a `None` value", "called `Option::unwrap()` on a `None` value"),
            ("Windows doesn't answer version 0.2.0", "Windows doesn't answer version 0.2.0"),
        ] {
            assert_eq!(clean(text, &NAMES), wanted);
        }
    }

    #[test]
    fn a_crash_is_written_down_and_mentioned_once() {
        let folder = std::env::temp_dir().join(format!("meltem-crash-{}", std::process::id()));
        set_up(folder.clone(), "Meltem 0.0.0".into());
        never_write(vec!["Old Farm Game".into()]);
        doing("full check");
        let crash = |thread: &str| std::thread::Builder::new().name(thread.into()).spawn(|| panic!("Old Farm Game is odd")).unwrap().join();
        assert!(crash("worker").is_err());
        assert!(!crashed_last_time(), "that didn't end the app");
        assert!(crash("main").is_err());
        drop(std::panic::take_hook());
        assert!(crashed_last_time());
        assert!(!crashed_last_time());
        let text = read();
        assert!(text.contains("UTC\nMeltem 0.0.0\nWhile: full check\nCrash: [name] is odd\nat errors.rs:"), "{text}");
        assert_eq!(text.matches("Crash").count(), 1, "the same crash twice is written down once");
        delete().unwrap();
        delete().unwrap();
        assert_eq!(read(), "");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn dates_are_right() {
        assert_eq!(date(0), "1970-01-01 00:00 UTC");
        assert_eq!(date(951_782_400), "2000-02-29 00:00 UTC");
        assert_eq!(date(1_798_357_500), "2026-12-27 07:45 UTC");
    }

    #[test]
    fn the_file_stays_small_and_does_not_repeat_itself() {
        let folder = std::env::temp_dir().join(format!("meltem-errors-{}", std::process::id()));
        let file = folder.join("errors.txt");
        for _ in 0..3 {
            add(&file, "About\nWhile: checking\nthe same", 60).unwrap();
        }
        assert_eq!(fs::read_to_string(&file).unwrap(), "1970-01-01 00:01 UTC\nAbout\nWhile: checking\nthe same\n\n");
        for n in 0..60 {
            add(&file, &format!("About\nWhile: checking\n{n} {}", "έ".repeat(20_000)), n).unwrap();
            assert!(fs::metadata(&file).unwrap().len() <= MOST_BYTES as u64);
        }
        let text = fs::read_to_string(&file).unwrap();
        assert!(text.starts_with("1970-") && text.contains("\n59 έ") && !text.contains("the same"));
        fs::remove_dir_all(folder).unwrap();
    }
}
