//! Finds where a program is when its installer didn't write that down.
//!
//! Windows' own installer (.msi) keeps a list of every part of a program and one file that belongs to it.
//! Many company versions of programs, such as Chrome's, only leave that.

#[cfg(windows)]
use std::collections::BTreeMap;
use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The program's own folder below Program Files, going by files that belong to it. `None` when they don't agree,
/// or when the folder isn't named after the program: then others may be in there too, as in "dotnet".
fn own_folder(name: &str, files: &[PathBuf], program_files: &[PathBuf]) -> Option<PathBuf> {
    let mut all: HashMap<(&PathBuf, OsString), Vec<&Path>> = HashMap::new();
    for file in files {
        let Some(root) = program_files.iter().find(|root| file.starts_with(root)) else { continue };
        let Some(folder) = file.parent().filter(|folder| folder != root) else { continue };
        let first = folder.strip_prefix(root).ok()?.components().next()?.as_os_str().to_ascii_lowercase();
        all.entry((root, first)).or_default().push(folder);
    }
    // Shared parts can be somewhere else, but most of it has to be in one place.
    let ((root, _), folders) = all.into_iter().max_by_key(|(_, folders)| folders.len())?;
    if folders.len() * 2 <= files.iter().filter(|f| program_files.iter().any(|root| f.starts_with(root))).count() {
        return None;
    }
    let shared = folders.iter().skip(1).fold(folders[0].to_path_buf(), |shared, folder| {
        shared.components().zip(folder.components()).take_while(|(a, b)| a.as_os_str().eq_ignore_ascii_case(b.as_os_str())).map(|(a, _)| a).collect()
    });
    let letters = |text: &str| text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    let name = letters(name);
    let below = shared.strip_prefix(root).ok()?;
    let is_called_so = below.iter().map(|part| letters(&part.to_string_lossy())).any(|part| part.len() >= 3 && name.contains(&part));
    is_called_so.then_some(shared)
}

/// How Windows' installer writes a number like `{7FC31B21-4F4E-39CB-ACE0-1E4E75460E5E}` in its own list.
fn packed(code: &str) -> Option<String> {
    let digits: Vec<char> = code.strip_prefix('{')?.strip_suffix('}')?.chars().filter(|c| *c != '-').collect();
    if digits.len() != 32 || !digits.iter().all(char::is_ascii_hexdigit) {
        return None;
    }
    let groups = [8, 4, 4, 2, 2, 2, 2, 2, 2, 2, 2];
    let mut rest = digits.as_slice();
    let mut out = String::new();
    for size in groups {
        let (group, after) = rest.split_at(size);
        out.extend(group.iter().rev().map(char::to_ascii_uppercase));
        rest = after;
    }
    Some(out)
}

/// The parts of a program, as they're listed one after the other in 20 letters each, in the form `packed` gives.
fn parts(list: &str) -> Vec<String> {
    const LETTERS: &str = "!$%&'()*+,-.0123456789=?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[]^_`abcdefghijklmnopqrstuvwxyz{}~";
    // What comes after this is the name of the part above.
    let list = list.split('\u{2}').next().unwrap_or_default();
    let part = |letters: &[u8]| {
        let mut bytes = Vec::new();
        for five in letters.chunks(5) {
            let number = five.iter().rev().try_fold(0u32, |sum, letter| {
                sum.checked_mul(85)?.checked_add(LETTERS.find(char::from(*letter))? as u32)
            })?;
            bytes.extend(number.to_le_bytes());
        }
        // Every byte is written with its two digits swapped. The first three numbers are stored back to front,
        // which is how `packed` has them already.
        Some(bytes.iter().map(|b| format!("{:X}{:X}", b & 15, b >> 4)).collect())
    };
    list.as_bytes().as_chunks::<20>().0.iter().filter_map(|letters| part(letters)).collect()
}

/// Adds the folders of programs that came without one.
#[cfg(windows)]
pub fn find_folders(apps: &mut [crate::games::App], program_files: &[PathBuf]) {
    use crate::known::browser_program;
    use crate::places::program;
    use std::sync::{Mutex, PoisonError};
    use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};
    /// Enough to see where a program is. Big ones have thousands of parts.
    const ENOUGH: usize = 400;
    const LIST: &str = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Installer\\UserData";

    // Looking takes a moment, and a program with this number doesn't move.
    static KNOWN: Mutex<BTreeMap<String, Option<PathBuf>>> = Mutex::new(BTreeMap::new());

    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    let Ok(list) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(LIST) else { return };
    // One for everybody on the PC, and one for each person.
    let owners: Vec<RegKey> = list.enum_keys().flatten().filter_map(|owner| list.open_subkey(owner).ok()).collect();
    for app in apps.iter_mut().filter(|a| a.folder.as_ref().is_none_or(|f| f.as_os_str().is_empty()) && !a.is_part) {
        let Some(code) = packed(&app.key) else { continue };
        if let Some(folder) = known.get(&code) {
            app.folder.clone_from(folder);
            continue;
        }
        let by_files = owners.iter().find_map(|owner| {
            let features = owner.open_subkey(format!("Products\\{code}\\Features")).ok()?;
            let all = features.enum_values().flatten().filter_map(|(name, _)| features.get_value::<String, _>(name).ok());
            let files = all.flat_map(|list| parts(&list)).take(ENOUGH).filter_map(|part| {
                let file: String = owner.open_subkey(format!("Components\\{part}")).ok()?.get_value(&code).ok()?;
                // "C?\" means others use the file too, and "02:\" is no file but a place in Windows' settings.
                let is_file = file.get(1..3) == Some(":\\") && file.starts_with(|c: char| c.is_ascii_alphabetic());
                is_file.then(|| file.into())
            });
            own_folder(&app.name, &files.collect::<Vec<PathBuf>>(), program_files)
        });
        // Chrome and Edge bring no files of their own to that list, but Windows knows how to start them.
        let by_program = || Some(program(browser_program(&app.name)?)?.parent()?.to_path_buf());
        app.folder = by_files.or_else(by_program);
        known.insert(code, app.folder.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_written_the_way_windows_does() {
        // Office 2007, which many lists on the internet have in both forms.
        assert_eq!(packed("{90120000-0030-0000-0000-0000000FF1CE}").unwrap(), "00002109030000000000000000F01FEC");
        assert_eq!(packed("Steam App 42"), None);
        assert_eq!(packed("{7FC31B21-4F4E-39CB-ACE0}"), None);
    }

    #[test]
    fn a_list_of_parts_can_be_read() {
        // All zeros and all ones, the two numbers whose letters are easy to work out.
        assert_eq!(parts("!!!!!!!!!!!!!!!!!!!!"), ["0".repeat(32)]);
        let ones = u32::MAX;
        let letters = "!$%&'()*+,-.0123456789=?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[]^_`abcdefghijklmnopqrstuvwxyz{}~".as_bytes();
        let five: String = (0..5).map(|i| char::from(letters[(ones / 85u32.pow(i) % 85) as usize])).collect();
        assert_eq!(parts(&format!("{}!!!!!!!!!!!!!!!!!!!!\u{2}Above", five.repeat(4))), ["F".repeat(32), "0".repeat(32)]);
        // Not letters it could have.
        assert_eq!(parts("####################"), [] as [String; 0]);
        assert_eq!(parts("~~~~~~~~~~~~~~~~~~~~"), [] as [String; 0], "too big a number");
        assert_eq!(parts("short"), [] as [String; 0]);
    }

    #[test]
    fn a_program_is_where_most_of_it_is() {
        let root = PathBuf::from(if cfg!(windows) { "C:\\" } else { "/" });
        let programs = [root.join("Program Files"), root.join("Program Files (x86)")];
        let find = |name: &str, files: &[&str]| {
            let files: Vec<PathBuf> = files.iter().map(|f| root.join(f).components().collect()).collect();
            own_folder(name, &files, &programs)
        };
        let chrome = "Program Files/Google/Chrome/Application/chrome.exe";
        assert_eq!(find("Google Chrome", &[chrome, "ProgramData/x/y.lnk"]), Some(programs[0].join("Google/Chrome/Application")));
        let two = ["Program Files/nodejs/node.exe", "Program Files/NodeJS/lib/a.js", "Program Files/Common Files/x.dll"];
        assert_eq!(find("Node.js", &two), Some(programs[0].join("nodejs")));
        assert_eq!(find("Microsoft .NET SDK 11", &["Program Files/dotnet/sdk/11/a.dll", "Program Files/dotnet/host/b.dll"]), None, "others are in there");
        assert_eq!(find("Tool", &["Program Files/Tool/a.exe", "Program Files/Other/b.exe"]), None, "in two places");
        assert_eq!(find("Tool", &["Program Files/tool.exe", "Windows/tool.dll"]), None);
        assert_eq!(find("Tool", &[]), None);
    }
}
