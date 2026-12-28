//! Tells whether the program that owns a cache is open right now.

use crate::games::is_inside;
use std::collections::HashSet;
use std::fs::OpenOptions;
use std::io;
use std::path::{Path, PathBuf};
use sysinfo::{ProcessRefreshKind, RefreshKind, System, UpdateKind};

#[derive(Debug, Clone, Default)]
pub struct Owner {
    /// File names of the programs, in lowercase, such as `cargo.exe`.
    pub programs: &'static [&'static str],
    /// Files the program keeps open for as long as it runs.
    pub files: Vec<PathBuf>,
}

/// The names of the programs that are running, or `None` if Windows wouldn't say.
pub struct Running(Option<HashSet<String>>);

impl Running {
    pub fn now() -> Self {
        let wanted = RefreshKind::nothing().with_processes(ProcessRefreshKind::nothing());
        Running(System::new_with_specifics(wanted).ok().map(|system| {
            system.processes().values().map(|p| p.name().to_string_lossy().to_lowercase()).collect()
        }))
    }

    /// Says yes when it can't tell, so nothing gets cleared by mistake.
    pub fn includes(&self, owner: &Owner) -> bool {
        let named = |name: &&str| self.0.as_ref().is_none_or(|names| names.contains(*name));
        owner.programs.iter().any(named) || owner.files.iter().any(|f| is_open(f))
    }
}

/// Whether a program from one of these folders is running. Says yes when it can't tell.
/// `names` are the programs in there, in lowercase: Windows doesn't always say where one is from.
pub(crate) fn is_program_in(folders: &[&Path], names: &HashSet<String>) -> bool {
    let wanted = RefreshKind::nothing().with_processes(ProcessRefreshKind::nothing().with_exe(UpdateKind::Always));
    System::new_with_specifics(wanted).map_or(true, |system| {
        system.processes().values().any(|p| match p.exe() {
            Some(program) => folders.iter().any(|folder| is_inside(program, folder)),
            None => names.contains(&p.name().to_string_lossy().to_lowercase()),
        })
    })
}

/// Whether any program has this file open. Not being allowed to look counts as yes.
fn is_open(path: &Path) -> bool {
    alone(OpenOptions::new().read(true)).open(path).is_err_and(|e| e.kind() != io::ErrorKind::NotFound)
}

/// Windows' own codes for "another program is using this file".
pub(crate) fn is_in_use(error: &io::Error) -> bool {
    const SHARING_VIOLATION: i32 = 32;
    const LOCK_VIOLATION: i32 = 33;
    matches!(error.raw_os_error(), Some(SHARING_VIOLATION | LOCK_VIOLATION))
}

/// Makes opening a file fail if anything else has it open.
#[cfg(windows)]
pub(crate) fn alone(options: &mut OpenOptions) -> &mut OpenOptions {
    use std::os::windows::fs::OpenOptionsExt;
    options.share_mode(0)
}

#[cfg(not(windows))]
pub(crate) fn alone(options: &mut OpenOptions) -> &mut OpenOptions {
    options
}

/// The build number of this Windows, such as 19045 for Windows 10 or 26100 for Windows 11.
pub fn windows_build() -> Option<u32> {
    System::kernel_version().ok()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;

    #[test]
    fn a_file_somebody_has_open_means_running() {
        let t = tempfile::tempdir().unwrap();
        let lock = t.path().join("lockfile");
        let owner = Owner { programs: &[], files: vec![lock.clone()] };
        assert!(!Running::now().includes(&owner), "no file");

        let held = File::create(&lock).unwrap();
        assert!(Running::now().includes(&owner), "held");

        drop(held);
        assert!(!Running::now().includes(&owner), "left behind after a crash");

        let folder = Owner { programs: &[], files: vec![t.path().into()] };
        assert!(Running::now().includes(&folder), "something that can't be opened as a file");
    }

    #[test]
    fn a_running_program_is_found_by_name() {
        let me = std::env::current_exe().unwrap().file_name().unwrap().to_string_lossy().to_lowercase();
        let owner = |name: String| Owner { programs: Vec::leak(vec![&*name.leak()]), files: Vec::new() };
        assert!(Running::now().includes(&owner(me)));
        assert!(!Running::now().includes(&owner("no-such-program.exe".into())));
    }

    #[test]
    fn not_knowing_counts_as_running() {
        assert!(Running(None).includes(&Owner { programs: &["chrome.exe"], files: Vec::new() }));
        assert!(!Running(None).includes(&Owner::default()));
    }
}
