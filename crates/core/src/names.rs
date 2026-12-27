//! Compares messy file and folder names.

/// Splits a name into lowercase words and numbers: "GTA6.Xbox" and "GTA VI"
/// both start with `gta`, `6`.
pub fn words(name: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut previous: Option<char> = None;
    for c in name.chars() {
        if !c.is_alphanumeric() {
            previous = None;
            continue;
        }
        let new_word = match previous {
            None => true,
            Some(p) => p.is_numeric() != c.is_numeric() || (p.is_lowercase() && c.is_uppercase()),
        };
        if new_word {
            out.push(String::new());
        }
        if let Some(word) = out.last_mut() {
            word.extend(c.to_lowercase());
        }
        previous = Some(c);
    }
    for word in &mut out {
        if let Some(number) = roman(word) {
            *word = number.to_string();
        }
    }
    out
}

/// Single letters are left out: "v" is nearly always "version".
fn roman(word: &str) -> Option<&'static str> {
    Some(match word {
        "ii" => "2",
        "iii" => "3",
        "iv" => "4",
        "vi" => "6",
        "vii" => "7",
        "viii" => "8",
        "ix" => "9",
        _ => return None,
    })
}

/// Whether a folder's name says it came out of this archive. Both are the `words` of a name,
/// and the folder's have to say enough.
pub fn is_from_archive(folder: &[String], archive: &[String]) -> bool {
    folder == archive || (folder.len() >= 2 && folder.iter().all(|w| archive.contains(w)))
}

/// Very short names fit too many things.
pub fn says_enough(words: &[String]) -> bool {
    words.iter().map(|w| w.chars().count()).sum::<usize>() >= 4
}

/// "New folder" and "New folder (3)", in the languages the app speaks.
pub fn is_unnamed_folder(name: &str) -> bool {
    let lower = name.to_lowercase();
    ["new folder", "νέος φάκελος", "nueva carpeta", "nuova cartella", "neuer ordner", "nouveau dossier"].iter().any(|base| {
        lower.strip_prefix(base).is_some_and(|rest| {
            let rest = rest.trim();
            rest.is_empty()
                || rest
                    .strip_prefix('(')
                    .and_then(|r| r.strip_suffix(')'))
                    .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
        })
    })
}

/// Folders people use as a pile, where each thing inside is judged by itself.
pub fn is_pile(name: &str) -> bool {
    ["temp", "tmp", "old", "misc", "stuff", "downloads"]
        .iter()
        .any(|n| name.eq_ignore_ascii_case(n))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder_from_archive(folder: &str, archive: &str) -> bool {
        let folder = words(folder);
        says_enough(&folder) && is_from_archive(&folder, &words(archive))
    }

    #[test]
    fn matches_archives_to_the_folder_they_became() {
        assert!(folder_from_archive("GTA VI", "GTA6.Xbox.v1.0.2.1"));
        assert!(folder_from_archive("TheNun_v0.2.4", "TheNun_v0.2.4"));
        assert!(folder_from_archive("Sons Of The Forest", "Sons.of.the.Forest.v1"));
    }

    #[test]
    fn does_not_match_loosely_related_names() {
        assert!(!folder_from_archive("GTA IV", "GTA6.Xbox.v1.0.2.1"));
        assert!(!folder_from_archive("Data", "Data pack 2"));
        assert!(!folder_from_archive("New folder", "photos 2024"));
        assert!(!folder_from_archive("", "photos"));
    }

    #[test]
    fn recognises_unnamed_folders() {
        assert!(is_unnamed_folder("New folder"));
        assert!(is_unnamed_folder("New folder (8)"));
        assert!(is_unnamed_folder("Νέος φάκελος (2)"));
        assert!(is_unnamed_folder("Neuer Ordner (2)"));
        assert!(is_unnamed_folder("Nouveau dossier"));
        assert!(!is_unnamed_folder("New folder for taxes"));
        assert!(!is_unnamed_folder("New folder ()"));
    }
}
