//! The folders Meltem recognises by where they are, and how each one is emptied.
//!
//! The list on screen and the clearing code both read this table, so nothing can be
//! cleared that isn't written down here.

use crate::games::{is_inside, same_path};
use crate::launchers::steam_libraries;
use crate::pc::Pc;
use crate::places::{as_on_drive, Places};
use crate::rules::{Finding, Kind};
use crate::running::Owner;
use crate::scan::{is_misread, same_name};
use serde::Serialize;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum How {
    /// Everything in the folder goes. The folder itself stays.
    Everything,
    /// Only things nobody has touched for a week or longer go.
    OldThings,
    /// It takes administrator rights, so that's left to Windows itself.
    Windows,
    /// Clearing it was refused: Windows or an antivirus lets only the program it belongs to touch it.
    InTheApp,
}

#[derive(Debug, Clone)]
pub struct Known {
    pub kind: Kind,
    pub name: String,
    pub paths: Vec<PathBuf>,
    /// `None` when only the owner can decide.
    pub how: Option<How>,
    pub owner: Owner,
    /// The people using a browser, each with their own part of `paths`. What they share has no name.
    pub profiles: Vec<(String, Vec<PathBuf>)>,
}

/// What browsers, and apps built like one, keep so pages load faster.
const WEB_CACHES: [&str; 7] =
    ["Cache", "Code Cache", "GPUCache", "DawnCache", "DawnGraphiteCache", "DawnWebGPUCache", "Media Cache"];

/// Companies that keep more than one program in their folder.
const SHARED_FOLDERS: [&str; 8] = [
    "Programs", "Packages", "Microsoft", "Electronic Arts", "NVIDIA Corporation", "Epic Games", "Opera Software", "Paradox Interactive",
];

/// Browsers built on Chromium: the name, where it keeps its things, and its program.
const CHROMIUM: [(&str, &str, &str); 4] = [
    ("Google Chrome", "Google/Chrome/User Data", "chrome.exe"),
    ("Microsoft Edge", "Microsoft/Edge/User Data", "msedge.exe"),
    ("Brave", "BraveSoftware/Brave-Browser/User Data", "brave.exe"),
    ("Vivaldi", "Vivaldi/User Data", "vivaldi.exe"),
];
const FIREFOX: (&str, &str) = ("Firefox", "firefox.exe");

/// The program of a browser, by the name its cache has in a report.
pub fn browser_program(name: &str) -> Option<&'static str> {
    let mut all = CHROMIUM.iter().map(|(name, _, program)| (*name, *program)).chain([FIREFOX]);
    all.find(|(known, _)| *known == name).map(|(_, program)| program)
}

pub fn table(pc: &Pc) -> Vec<Known> {
    use Kind::*;
    let p = &pc.places;
    let mut out = Vec::new();
    let mut add = |kind, name: &str, how, programs, paths: &[PathBuf]| {
        let owner = Owner { programs, files: Vec::new() };
        out.push(Known { kind, name: name.into(), paths: paths.into(), how, owner, profiles: Vec::new() });
    };
    let clear = Some(How::Everything);
    let windows = Some(How::Windows);

    // Drivers and Windows keep the caches of open games to themselves, so those get skipped.
    add(ShaderCache, "NVIDIA", clear, &[], &[
        p.local.join("NVIDIA/DXCache"),
        p.local.join("NVIDIA/GLCache"),
        p.local_low.join("NVIDIA/DXCache"),
        p.local_low.join("NVIDIA/PerDriverVersion/DXCache"),
        p.local_low.join("NVIDIA/PerDriverVersion/GLCache"),
    ]);
    add(ShaderCache, "AMD", clear, &[], &["DxCache", "DxcCache", "VkCache", "GLCache"].map(|c| p.local.join("AMD").join(c)));
    add(ShaderCache, "Intel", clear, &[], &[p.local_low.join("Intel/ShaderCache")]);
    add(ShaderCache, "Windows", clear, &[], &[p.local.join("D3DSCache")]);
    for library in pc.steam.iter().flat_map(|s| steam_libraries(s)) {
        add(ShaderCache, "Steam", clear, &["steam.exe"], &[library.join("steamapps/shadercache")]);
    }

    add(TempFiles, "you", Some(How::OldThings), &[], &[p.local.join("Temp")]);
    add(TempFiles, "windows", windows, &[], &[p.windows.join("Temp")]);
    add(CrashReports, "you", clear, &[], &[p.local.join("CrashDumps")]);
    add(CrashReports, "windows", windows, &[], &[
        p.program_data.join("Microsoft/Windows/WER"),
        p.windows.join("LiveKernelReports"),
        p.windows.join("Minidump"),
    ]);
    add(WindowsUpdate, "Windows Update", windows, &[], &[p.windows.join("SoftwareDistribution/Download")]);
    add(OldWindows, "Windows.old", windows, &[], &[p.windows_drive().join("Windows.old")]);

    add(PackageCache, "NuGet", clear, &["dotnet.exe", "msbuild.exe", "devenv.exe", "rider64.exe"], &[p.home.join(".nuget/packages")]);
    add(PackageCache, "npm", clear, &[], &[p.local.join("npm-cache/_cacache")]);
    add(PackageCache, "pip", clear, &[], &[p.local.join("pip/cache")]);
    add(PackageCache, "Cargo", clear, &["cargo.exe", "rustc.exe"], &["cache", "src"].map(|c| p.home.join(".cargo/registry").join(c)));

    add(PhoneBackup, "iPhone / iPad", None, &[], &[
        p.roaming.join("Apple Computer/MobileSync/Backup"),
        p.home.join("Apple/MobileSync/Backup"),
    ]);
    add(DriverFiles, "NVIDIA", None, &[], &[
        p.program_data.join("NVIDIA Corporation/NVIDIA App/UpdateFramework/ota-artifacts"),
        p.windows_drive().join("NVIDIA"),
    ]);
    // C:\AMD is left out on purpose: it can hold the uninstaller for AMD's own software.
    add(AppStorage, "WhatsApp", None, &[], &[p.local.join("Packages/5319275A.WhatsAppDesktop_cv1g1gvanyjgm")]);
    add(AppStorage, "Google Chrome (AI)", None, &[], &[p.local.join("Google/Chrome/User Data/OptGuideOnDeviceModel")]);
    add(AppStorage, "CapCut", None, &[], &[p.local.join("CapCut/Apps")]);
    // Everything Spotify saves could be a download, so it's only shown.
    let spotify = spotify_folders(p);
    add(AppStorage, "spotifyCache", None, &[], &spotify.iter().map(|(data, _)| data.join("Data")).collect::<Vec<_>>());
    add(AppStorage, "spotifyDownloads", None, &[], &spotify.iter().flat_map(|(data, settings)| song_stores(data, settings)).collect::<Vec<_>>());
    for drive in &pc.drives {
        add(RecycleBin, &drive_name(&drive.path), None, &[], &[drive.path.join("$Recycle.Bin")]);
    }

    for (name, data, _) in CHROMIUM {
        out.extend(browser(name, &p.local.join(data)));
    }
    let profiles: Vec<(String, Vec<PathBuf>)> = folders(&p.local.join("Mozilla/Firefox/Profiles"))
        .into_iter()
        // They're called something like "x1y2z3.default-release".
        .map(|f| (file_name(&f).split_once('.').map_or(file_name(&f), |(_, name)| name.into()), vec![f.join("cache2")]))
        .collect();
    out.push(Known {
        kind: BrowserCache,
        name: FIREFOX.0.into(),
        paths: profiles.iter().flat_map(|(_, paths)| paths.clone()).collect(),
        how: clear,
        owner: Owner { programs: &[FIREFOX.1], files: Vec::new() },
        profiles,
    });
    out
}

/// Where Spotify keeps its songs and its settings: the usual version, and the one from the Microsoft Store.
fn spotify_folders(p: &Places) -> [(PathBuf, PathBuf); 2] {
    let store = p.local.join("Packages/SpotifyAB.SpotifyMusic_zpdnekdrzrea0");
    [(p.local.join("Spotify"), p.roaming.join("Spotify/prefs")), (store.join("LocalCache/Spotify"), store.join("LocalState/Spotify/prefs"))]
}

/// Downloaded songs, also when somebody told Spotify to keep them somewhere else.
fn song_stores(data: &Path, settings: &Path) -> Vec<PathBuf> {
    let settings = fs::read_to_string(settings).unwrap_or_default();
    let chosen = settings.lines().find_map(|line| line.strip_prefix("storage.location="));
    let chosen = chosen.and_then(|text| serde_json::from_str::<PathBuf>(text.trim()).ok());
    let chosen = chosen.filter(|p| p.is_absolute()).map(as_on_drive);
    let mut out = vec![data.join("Storage")];
    out.extend(chosen.filter(|p| !same_path(p, &out[0])));
    // That could be any folder, so it only counts with nothing else in it.
    out.retain(|p| holds_only_songs(p));
    out
}

/// Spotify sorts songs into folders called 00 to ff.
fn holds_only_songs(folder: &Path) -> bool {
    let inside = folders(folder);
    !inside.is_empty() && inside.iter().all(|f| is_numbered(&file_name(f)))
}

/// Whether a name is only a number from 00 to ff, which says nothing about what's in there.
pub fn is_numbered(name: &str) -> bool {
    name.len() == 2 && name.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Browsers keep one cache for each person using them, shown together.
fn browser(name: &str, data: &Path) -> Option<Known> {
    let shared: Vec<PathBuf> = ["ShaderCache", "GrShaderCache", "GraphiteDawnCache"].map(|c| data.join(c)).into();
    let mut profiles = vec![(String::new(), shared)];
    let mut files = vec![data.join("lockfile")];
    let people = profile_names(data);
    for profile in folders(data).iter().filter(|f| has_web_cache(f)) {
        let folder = file_name(profile);
        let name = people.get(&folder).cloned().unwrap_or_else(|| folder.clone());
        let is_taken = profiles.iter().any(|(other, _)| *other == name);
        let name = if is_taken { format!("{name} ({folder})") } else { name };
        profiles.push((name, WEB_CACHES.map(|c| profile.join(c)).into()));
        files.push(cache_index(profile));
    }
    (files.len() > 1).then(|| Known {
        kind: Kind::BrowserCache,
        name: name.into(),
        paths: profiles.iter().flat_map(|(_, paths)| paths.clone()).collect(),
        how: Some(How::Everything),
        owner: Owner { programs: &[], files },
        profiles,
    })
}

/// What people called their profiles, by folder. Empty if the browser doesn't say.
fn profile_names(data: &Path) -> HashMap<String, String> {
    let state: Option<serde_json::Value> = fs::read(data.join("Local State")).ok().and_then(|s| serde_json::from_slice(&s).ok());
    let known = state.as_ref().and_then(|s| s["profile"]["info_cache"].as_object());
    let named = known.into_iter().flatten().filter_map(|(folder, about)| Some((folder.clone(), about["name"].as_str()?.trim().to_owned())));
    named.filter(|(_, name)| !name.is_empty()).collect()
}

/// Many apps are built like a browser and keep the same kind of cache.
/// `folder` is where the app keeps it.
pub fn web_cache(pc: &Pc, folder: &Path) -> Option<Known> {
    let base = [&pc.places.local, &pc.places.roaming].into_iter().find(|b| is_inside(folder, b))?;
    if !has_web_cache(folder) {
        return None;
    }
    let mut parts = folder.components().skip(base.components().count()).map(|c| c.as_os_str().to_string_lossy());
    let first = parts.next()?;
    let is_store_app = same_name(&first, "Packages");
    let name = if SHARED_FOLDERS.iter().any(|s| same_name(s, &first)) { parts.next()? } else { first };
    let name = if is_store_app { store_app_name(&name) } else { &name };
    let spelled = pc.apps.iter().map(|a| &a.name).find(|n| same_name(n, name));

    let mut files = vec![folder.join("lockfile"), cache_index(folder)];
    files.extend(folder.parent().map(|above| above.join("lockfile")));
    Some(Known {
        kind: Kind::AppCache,
        name: spelled.cloned().unwrap_or(name.to_owned()),
        paths: WEB_CACHES.map(|c| folder.join(c)).into(),
        how: Some(How::Everything),
        owner: Owner { programs: &[], files },
        profiles: Vec::new(),
    })
}

/// The readable part of a name like "Microsoft.Todos_8wekyb3d8bbwe".
fn store_app_name(package: &str) -> &str {
    let name = package.split('_').next().unwrap_or(package);
    if name.starts_with("MicrosoftWindows.") {
        return "Windows";
    }
    name.split_once('.').map_or(name, |(_, app)| app)
}

/// Looks up where a finding came from, starting over from the PC as it is now.
/// `None` unless every one of its folders is known.
pub fn recall(pc: &Pc, finding: &Finding) -> Option<Known> {
    let known = if finding.kind == Kind::AppCache {
        let mut apps: Vec<&Path> = finding.paths.iter().filter_map(|p| p.parent()).collect();
        apps.dedup();
        let mut found = apps.into_iter().map(|app| web_cache(pc, app)).collect::<Option<Vec<_>>>()?.into_iter();
        let mut all = found.next()?;
        for more in found {
            all.paths.extend(more.paths);
            all.owner.files.extend(more.owner.files);
        }
        all
    } else {
        table(pc)
            .into_iter()
            .filter(|k| k.kind == finding.kind && k.name == finding.name)
            .find(|k| k.paths.iter().any(|p| finding.paths.first().is_some_and(|f| same_path(p, f))))?
    };
    let is_known = |path: &PathBuf| known.paths.iter().any(|k| same_path(k, path));
    (known.name == finding.name && !finding.paths.is_empty() && finding.paths.iter().all(is_known)).then_some(known)
}

/// The first of the files Chromium always keeps in a cache. It's open while the app runs.
fn cache_index(folder: &Path) -> PathBuf {
    folder.join("Cache/Cache_Data/index")
}

fn has_web_cache(folder: &Path) -> bool {
    let data = folder.join("Cache/Cache_Data");
    ["index", "data_0", "data_1", "data_2", "data_3"].iter().all(|f| data.join(f).is_file())
}

fn folders(path: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(path).into_iter().flatten().flatten();
    entries.filter(|e| e.file_type().is_ok_and(|t| t.is_dir()) && !is_misread(&e.file_name())).map(|e| e.path()).collect()
}

fn file_name(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn drive_name(root: &Path) -> String {
    root.to_string_lossy().trim_end_matches(['\\', '/']).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn store_apps_get_a_readable_name() {
        assert_eq!(store_app_name("Microsoft.Todos_8wekyb3d8bbwe"), "Todos");
        assert_eq!(store_app_name("MicrosoftWindows.Client.CBS_cw5n1h2txyewy"), "Windows");
        assert_eq!(store_app_name("MSTeams_8wekyb3d8bbwe"), "MSTeams");
    }
}
