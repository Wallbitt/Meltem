//! Finds files that look like copies of each other.

use rayon::prelude::*;
use std::collections::BTreeMap;
use std::fs::File;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{Read, Result, Seek, SeekFrom};
use std::path::Path;

const SAMPLE: u64 = 64 * 1024;

/// Groups files that have the same size and match at the start, middle and end. Returns
/// their positions in `files`. Reading only samples keeps it quick, even with big films.
pub fn groups(files: &[(&Path, u64)]) -> Vec<Vec<usize>> {
    let mut by_size: BTreeMap<u64, Vec<usize>> = BTreeMap::new();
    for (i, (_, size)) in files.iter().enumerate() {
        by_size.entry(*size).or_default().push(i);
    }
    let same_size: Vec<usize> = by_size.into_values().filter(|same| same.len() > 1).flatten().collect();
    let samples: Vec<(u64, u64, usize)> = same_size
        .into_par_iter()
        .filter_map(|i| sample(files[i].0, files[i].1).ok().map(|s| (files[i].1, s, i)))
        .collect();

    let mut alike: BTreeMap<(u64, u64), Vec<usize>> = BTreeMap::new();
    for (size, sample, i) in samples {
        alike.entry((size, sample)).or_default().push(i);
    }
    alike.into_values().filter(|same| same.len() > 1).collect()
}

fn sample(path: &Path, size: u64) -> Result<u64> {
    let mut file = File::open(path)?;
    let mut hash = DefaultHasher::new();
    let last = size.saturating_sub(SAMPLE);
    for start in [0, last / 2, last] {
        let mut bytes = Vec::with_capacity(SAMPLE as usize);
        file.seek(SeekFrom::Start(start))?;
        file.by_ref().take(SAMPLE).read_to_end(&mut bytes)?;
        bytes.hash(&mut hash);
    }
    Ok(hash.finish())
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
}
