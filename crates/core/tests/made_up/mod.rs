//! What several tests need to make up a PC on Windows.

use cleanup_core::now;
use std::fs::{self, File, FileTimes, OpenOptions};
use std::os::windows::fs::{FileTimesExt, OpenOptionsExt};
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};
use windows_sys::Win32::Storage::FileSystem::{
    FileBasicInfo, SetFileInformationByHandle, FILE_BASIC_INFO, FILE_WRITE_ATTRIBUTES,
};

pub const DAY: u64 = 86400;

/// Makes a file or folder look `days` old, inside and out, as if it was put there back then.
pub fn age(path: &Path, days: u64) {
    age_but_moved_now(path, days);
    if path.is_dir() {
        fs::read_dir(path).unwrap().flatten().for_each(|e| age(&e.path(), days));
    }
    // Windows counts from 1601, in steps of 100 nanoseconds.
    let then = (now() - (days * DAY) as i64 + 11_644_473_600) * 10_000_000;
    let info = FILE_BASIC_INFO { ChangeTime: then, ..Default::default() };
    let size = size_of::<FILE_BASIC_INFO>() as u32;
    // SAFETY: the file is open and `info` has the size given.
    let worked = unsafe {
        SetFileInformationByHandle(open_to_change(path).as_raw_handle(), FileBasicInfo, (&raw const info).cast(), size)
    };
    assert!(worked != 0, "{}", std::io::Error::last_os_error());
}

/// Only sets the dates a file keeps when it's moved.
pub fn age_but_moved_now(path: &Path, days: u64) {
    if path.is_dir() {
        fs::read_dir(path).unwrap().flatten().for_each(|e| age_but_moved_now(&e.path(), days));
    }
    let then = SystemTime::now() - Duration::from_secs(days * DAY);
    open_to_change(path).set_times(FileTimes::new().set_modified(then).set_created(then)).unwrap();
}

fn open_to_change(path: &Path) -> File {
    const ALLOW_FOLDERS: u32 = 0x0200_0000;
    OpenOptions::new().access_mode(FILE_WRITE_ATTRIBUTES).custom_flags(ALLOW_FOLDERS).open(path).unwrap()
}

pub fn junction(link: &Path, target: &Path) {
    // mklink reads "/" as the start of an option.
    let [link, target] = [link, target].map(|p| p.components().collect::<PathBuf>());
    let made = Command::new("cmd").args(["/c", "mklink", "/J"]).arg(link).arg(target).output().unwrap();
    assert!(made.status.success(), "{made:?}");
}
