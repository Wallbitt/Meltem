//! Where Windows keeps things for this account.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Places {
    pub home: PathBuf,
    pub local: PathBuf,
    pub roaming: PathBuf,
    pub local_low: PathBuf,
    pub program_data: PathBuf,
    pub windows: PathBuf,
    pub program_files: Vec<PathBuf>,
    /// Folders people keep their own things in, with the name the screen looks up.
    pub personal: Vec<(&'static str, PathBuf)>,
    /// OneDrive folders. Deleting something there deletes it online too.
    pub cloud: Vec<PathBuf>,
}

impl Places {
    /// Asks Windows itself. Environment variables can be changed by anyone, and a
    /// wrong folder here could mean clearing the wrong place.
    #[cfg(windows)]
    pub fn detect() -> Option<Self> {
        use known_folders::{get_known_folder_path as find, KnownFolder as K};
        let personal = [
            ("desktop", K::Desktop),
            ("documents", K::Documents),
            ("downloads", K::Downloads),
            ("pictures", K::Pictures),
            ("videos", K::Videos),
            ("music", K::Music),
            ("oneDrive", K::OneDrive),
        ];
        Some(Places {
            home: find(K::Profile)?,
            local: find(K::LocalAppData)?,
            roaming: find(K::RoamingAppData)?,
            local_low: find(K::LocalAppDataLow)?,
            program_data: find(K::ProgramData)?,
            windows: find(K::Windows)?,
            program_files: [K::ProgramFiles, K::ProgramFilesX86].into_iter().filter_map(find).collect(),
            // Somebody may have moved one to another drive and left a link behind.
            personal: personal.into_iter().filter_map(|(name, k)| Some((name, as_on_drive(find(k)?)))).collect(),
            cloud: onedrive_folders(),
        })
    }

    #[cfg(not(windows))]
    pub fn detect() -> Option<Self> {
        None
    }

    /// The usual layout, for tests.
    #[cfg(any(test, feature = "pretend"))]
    pub fn usual(drive: &Path, user: &str) -> Self {
        let home = drive.join("Users").join(user);
        let app_data = home.join("AppData");
        let own = |name: &'static str, folder: &str| (name, home.join(folder));
        Places {
            local: app_data.join("Local"),
            roaming: app_data.join("Roaming"),
            local_low: app_data.join("LocalLow"),
            program_data: drive.join("ProgramData"),
            windows: drive.join("Windows"),
            program_files: vec![drive.join("Program Files"), drive.join("Program Files (x86)")],
            personal: vec![
                own("desktop", "Desktop"),
                own("documents", "Documents"),
                own("downloads", "Downloads"),
                own("pictures", "Pictures"),
                own("videos", "Videos"),
                own("music", "Music"),
            ],
            cloud: vec![home.join("OneDrive")],
            home,
        }
    }

    /// The drive Windows is on.
    pub fn windows_drive(&self) -> &Path {
        self.windows.parent().unwrap_or(&self.windows)
    }
}

/// One folder for each account signed in to OneDrive, such as a private one and a school one.
#[cfg(windows)]
fn onedrive_folders() -> Vec<PathBuf> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let Ok(accounts) = RegKey::predef(HKEY_CURRENT_USER).open_subkey("Software\\Microsoft\\OneDrive\\Accounts") else {
        return Vec::new();
    };
    let folder = |name| accounts.open_subkey(name).ok()?.get_value::<String, _>("UserFolder").ok();
    accounts.enum_keys().flatten().filter_map(folder).filter(|f| !f.is_empty()).map(|f| as_on_drive(f.into())).collect()
}

/// Where a program such as `firefox.exe` is, as its installer told Windows.
#[cfg(windows)]
pub fn program(name: &str) -> Option<PathBuf> {
    use winreg::{enums::*, RegKey};
    let entry = format!("Software\\Microsoft\\Windows\\CurrentVersion\\App Paths\\{name}");
    [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].into_iter().find_map(|hive| {
        let path: String = RegKey::predef(hive).open_subkey(&entry).ok()?.get_value("").ok()?;
        let path = PathBuf::from(path.trim().trim_matches('"'));
        let is_it = path.is_absolute() && path.file_name().is_some_and(|f| f.eq_ignore_ascii_case(name)) && path.is_file();
        is_it.then_some(path)
    })
}

#[cfg(not(windows))]
pub fn program(_name: &str) -> Option<PathBuf> {
    None
}

/// A folder from another program's records, spelled the way the drive has it. They can hold
/// short names, such as `C:\PROGRA~1`, and folders are only recognised by their full ones.
pub fn as_on_drive(path: PathBuf) -> PathBuf {
    // Without a drive it could be anywhere. Asking about another PC in the network can take very long.
    if !path.is_absolute() || path.to_string_lossy().starts_with(r"\\") {
        return path;
    }
    // If the end of it is gone, the part that's still there says where it was.
    let there = path.ancestors().find_map(|part| Some((part, straight(part)?)));
    let Some((part, real)) = there.filter(|(_, real)| !real.to_string_lossy().starts_with(r"\\")) else { return path };
    match path.strip_prefix(part) {
        Ok(gone) if gone != Path::new("") => real.join(gone),
        _ => real,
    }
}

/// Where a path really leads, with every link along the way resolved.
pub fn straight(path: &Path) -> Option<PathBuf> {
    let real = std::fs::canonicalize(path).ok()?;
    // Windows answers in its long form, which starts with \\?\.
    let short = real.to_str().and_then(|r| r.strip_prefix(r"\\?\")).map(PathBuf::from);
    Some(short.unwrap_or(real))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn a_folder_that_is_gone_is_still_known_by_where_it_was() {
        let t = tempfile::tempdir().unwrap();
        let root = straight(t.path()).unwrap();
        std::fs::create_dir(root.join("real")).unwrap();
        std::os::unix::fs::symlink(root.join("real"), root.join("other")).unwrap();
        assert_eq!(as_on_drive(root.join("other")), root.join("real"));
        assert_eq!(as_on_drive(root.join("other/tool/bin")), root.join("real/tool/bin"));
        assert_eq!(as_on_drive("no/such/place".into()), PathBuf::from("no/such/place"));
    }
}
