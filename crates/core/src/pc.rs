//! What Meltem needs to know about the PC before it starts.

use crate::clear::OldAfter;
use crate::games::{self, App};
use crate::launchers;
use crate::places::Places;
use serde::Serialize;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Drive {
    pub path: PathBuf,
    pub label: String,
    pub total: u64,
    pub free: u64,
    pub has_windows: bool,
}

pub struct Pc {
    pub places: Places,
    pub drives: Vec<Drive>,
    pub apps: Vec<App>,
    pub steam: Option<PathBuf>,
    pub gog: Vec<(String, PathBuf)>,
    /// How long temporary things have to be untouched before they can go.
    pub old_after: OldAfter,
    #[cfg(any(test, feature = "pretend"))]
    pub pretend: Option<PathBuf>,
}

impl Pc {
    /// `None` when Windows won't say where its own folders are.
    pub fn this() -> Option<Self> {
        let places = Places::detect()?;
        #[allow(unused_mut)]
        let mut apps = launchers::installed_apps();
        #[cfg(windows)]
        crate::msi::find_folders(&mut apps, &places.program_files);
        Some(Pc {
            drives: built_in_drives(&places),
            apps,
            steam: launchers::steam_folder(),
            gog: launchers::gog_games(),
            old_after: OldAfter::default(),
            places,
            #[cfg(any(test, feature = "pretend"))]
            pretend: None,
        })
    }

    /// The drives with their free space as it is now.
    pub fn drives_now(&self) -> Vec<Drive> {
        #[cfg(any(test, feature = "pretend"))]
        if let Some(root) = &self.pretend {
            return pretend_drives(root);
        }
        built_in_drives(&self.places)
    }

    /// A made-up PC with one folder per drive, so tests never touch the real one.
    #[cfg(any(test, feature = "pretend"))]
    pub fn pretend(root: &std::path::Path) -> Self {
        let root = &crate::places::straight(root).expect("the made-up PC's folder exists");
        let windows_drive = root.join("C");
        let steam = windows_drive.join("Program Files (x86)").join("Steam");
        Pc {
            places: Places::usual(&windows_drive, "Sam"),
            drives: pretend_drives(root),
            apps: pretend_apps(root),
            steam: steam.is_dir().then_some(steam),
            gog: Vec::new(),
            old_after: OldAfter::default(),
            pretend: Some(root.to_path_buf()),
        }
    }
}

/// Built-in drives, without USB sticks. Empty if Windows won't list them.
fn built_in_drives(places: &Places) -> Vec<Drive> {
    let Ok(disks) = sysinfo::Disks::new_with_refreshed_list() else { return Vec::new() };
    let mut out: Vec<Drive> = disks
        .iter()
        .filter(|d| !d.is_removable() && d.total_space() > 0)
        .map(|d| Drive {
            path: d.mount_point().to_path_buf(),
            label: d.name().to_string_lossy().into_owned(),
            total: d.total_space(),
            free: d.available_space(),
            has_windows: games::same_path(d.mount_point(), places.windows_drive()),
        })
        .collect();
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out
}

/// Windows' list of apps for a made-up PC: a file next to it, with a name, a maker and a folder on each line.
#[cfg(any(test, feature = "pretend"))]
fn pretend_apps(root: &std::path::Path) -> Vec<App> {
    let list = std::fs::read_to_string(root.with_extension("apps")).unwrap_or_default();
    let app = |line: &str| {
        let mut parts = line.split('|');
        Some(App::new(parts.next()?.into(), parts.next()?.into(), Some(root.join(parts.next()?))))
    };
    list.lines().filter_map(app).collect()
}

#[cfg(any(test, feature = "pretend"))]
fn pretend_drives(root: &std::path::Path) -> Vec<Drive> {
    let total = 10 << 30;
    let mut out: Vec<Drive> = std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| Drive {
            free: total - crate::scan::deep(|| crate::scan::measure(&e.path())).size.min(total),
            has_windows: e.file_name() == "C",
            path: e.path(),
            label: String::new(),
            total,
        })
        .collect();
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out
}
