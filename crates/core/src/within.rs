//! Answers "is this in one of those folders?" quickly, however many folders there are.

use std::collections::HashSet;
use std::path::{is_separator, Path, PathBuf, MAIN_SEPARATOR};

/// Folders and files to ask about again and again.
#[derive(Default)]
pub struct Folders(HashSet<String>);

impl Folders {
    pub fn add(&mut self, path: &Path) {
        self.0.insert(plain(path));
    }

    /// Whether this is one of them or somewhere below one, ignoring letter case.
    pub fn hold(&self, path: &Path) -> bool {
        self.hold_plain(&plain(path))
    }

    /// The same for a path that went through `plain` already.
    pub fn hold_plain(&self, path: &str) -> bool {
        and_above(path).any(|p| self.0.contains(p))
    }
}

impl<P: AsRef<Path>> FromIterator<P> for Folders {
    fn from_iter<T: IntoIterator<Item = P>>(paths: T) -> Self {
        let mut all = Folders::default();
        paths.into_iter().for_each(|p| all.add(p.as_ref()));
        all
    }
}

/// A path the way it can be compared: Windows doesn't care about upper and lower case, or which slash it is.
pub fn plain(path: &Path) -> String {
    let tidy: PathBuf = path.components().collect();
    tidy.to_string_lossy().trim_end_matches(is_separator).to_lowercase()
}

/// A path that went through `plain`, and every folder it's in, the closest first.
pub fn and_above(path: &str) -> impl Iterator<Item = &str> {
    std::iter::successors(Some(path), |p| p.rfind(MAIN_SEPARATOR).map(|end| &p[..end]))
}

/// Whether one path is another or somewhere below it. Both went through `plain`.
pub fn is_in(path: &str, folder: &str) -> bool {
    path.strip_prefix(folder).is_some_and(|below| below.is_empty() || below.starts_with(MAIN_SEPARATOR))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::is_inside;

    #[test]
    fn agrees_with_comparing_one_by_one() {
        let root = if cfg!(windows) { "C:\\" } else { "/" };
        let paths = [
            "", "Games", "games/One", "Games/One/data", "Games/One2", "Games//one/", "Games/./One/Data", "Παιχνίδια/ΜΟΥΣΕΣ", "παιχνίδια/μουσες/α",
            "Παιχνίδια", "ÉTÉ/x", "été",
        ];
        let paths = paths.map(|p| PathBuf::from(format!("{root}{p}")));
        for folder in &paths {
            let one: Folders = [folder].into_iter().collect();
            for path in &paths {
                let expected = is_inside(path, folder);
                assert_eq!(one.hold(path), expected, "{path:?} in {folder:?}");
                assert_eq!(is_in(&plain(path), &plain(folder)), expected, "{path:?} in {folder:?}");
            }
        }
        assert!(!Folders::default().hold(&paths[1]));
    }

    #[cfg(windows)]
    #[test]
    fn knows_both_slashes_and_other_drives() {
        let games: Folders = [r"D:\Games"].into_iter().collect();
        assert!(games.hold(Path::new("d:/games/One")) && games.hold(Path::new(r"D:\GAMES\")));
        assert!(!games.hold(Path::new(r"C:\Games\One")) && !games.hold(Path::new(r"D:\")));
        let drive: Folders = [r"D:\"].into_iter().collect();
        assert!(drive.hold(Path::new(r"D:\Games")) && !drive.hold(Path::new(r"C:\Games")));
    }
}
