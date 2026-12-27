//! Finds files that look like copies of each other.

use rayon::prelude::*;
use std::collections::{BTreeMap, HashSet};
use std::fs::File;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{Read, Result, Seek, SeekFrom};
use std::path::Path;

const SAMPLE: u64 = 64 * 1024;

/// Groups files that have the same size and match at the start, middle and end. Returns
/// their positions in `files`. Reading only samples keeps it quick, even with big films.
/// Two names for one and the same file aren't copies: without one of them nothing gets smaller.
pub fn groups(files: &[(&Path, u64)]) -> Vec<Vec<usize>> {
    let mut by_size: BTreeMap<u64, Vec<usize>> = BTreeMap::new();
    for (i, (_, size)) in files.iter().enumerate() {
        by_size.entry(*size).or_default().push(i);
    }
    let same_size: Vec<usize> = by_size.into_values().filter(|same| same.len() > 1).flatten().collect();
    let samples: Vec<(u64, Sample, usize)> = same_size
        .into_par_iter()
        .filter_map(|i| sample(files[i].0, files[i].1).ok().map(|s| (files[i].1, s, i)))
        .collect();

    let mut alike: BTreeMap<(u64, u64), Vec<usize>> = BTreeMap::new();
    let mut seen = HashSet::new();
    for (size, sample, i) in samples {
        if sample.file.is_none_or(|file| seen.insert(file)) {
            alike.entry((size, sample.hash)).or_default().push(i);
        }
    }
    alike.into_values().filter(|same| same.len() > 1).collect()
}

struct Sample {
    hash: u64,
    /// Which file on which drive this is, if it has more names than one.
    file: Option<(u64, u64)>,
}

fn sample(path: &Path, size: u64) -> Result<Sample> {
    let mut file = File::open(path)?;
    let mut hash = DefaultHasher::new();
    let last = size.saturating_sub(SAMPLE);
    for start in [0, last / 2, last] {
        let mut bytes = Vec::with_capacity(SAMPLE as usize);
        file.seek(SeekFrom::Start(start))?;
        file.by_ref().take(SAMPLE).read_to_end(&mut bytes)?;
        bytes.hash(&mut hash);
    }
    Ok(Sample { hash: hash.finish(), file: if_shared(&file) })
}

#[cfg(windows)]
fn if_shared(file: &File) -> Option<(u64, u64)> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION};
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: the file is open, and `info` is what Windows fills in here.
    let worked = unsafe { GetFileInformationByHandle(file.as_raw_handle(), &raw mut info) };
    let number = u64::from(info.nFileIndexHigh) << 32 | u64::from(info.nFileIndexLow);
    (worked != 0 && info.nNumberOfLinks > 1).then_some((info.dwVolumeSerialNumber.into(), number))
}

#[cfg(not(windows))]
fn if_shared(file: &File) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    file.metadata().ok().filter(|m| m.nlink() > 1).map(|m| (m.dev(), m.ino()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn groups_only_files_with_the_same_content() {
        let t = tempfile::tempdir().unwrap();
        let big = vec![7u8; 300_000];
        let mut changed_middle = big.clone();
        changed_middle[150_000] = 8;
        let files = [("a", &big), ("b", &changed_middle), ("c", &big)].map(|(name, bytes)| {
            let path = t.path().join(name);
            fs::write(&path, bytes).unwrap();
            path
        });
        let short = t.path().join("short");
        fs::write(&short, b"7").unwrap();

        let mut list: Vec<(&Path, u64)> = files.iter().map(|p| (p.as_path(), 300_000)).collect();
        list.push((&short, 1));
        assert_eq!(groups(&list), [vec![0, 2]]);
    }

    #[test]
    fn two_names_for_one_file_are_not_copies() {
        let t = tempfile::tempdir().unwrap();
        let [film, second, copy] = ["film", "second", "copy"].map(|name| t.path().join(name));
        fs::write(&film, vec![7u8; 300_000]).unwrap();
        fs::hard_link(&film, &second).unwrap();
        assert!(groups(&[(&film, 300_000), (&second, 300_000)]).is_empty());

        fs::copy(&film, &copy).unwrap();
        assert_eq!(groups(&[(&film, 300_000), (&second, 300_000), (&copy, 300_000)]), [vec![0, 2]]);
    }
}
