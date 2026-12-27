//! The icons of games and programs, read out of their own files.
//!
//! Those files come from anywhere, so nothing in them is believed: every place and size is checked,
//! and nothing is ever run. The screens get one picture of an icon, in the way .ico files keep it.

use crate::apps::{entry_of, Installed};
use crate::clear::reaches_too_far;
use crate::games::{is_inside, same_path, App, Game};
use crate::known::browser_program;
use crate::pc::Pc;
use crate::places::{as_on_drive, program};
use crate::rules::{Finding, Kind};
use crate::scan::{only_in_cloud, same_name};
use crate::Report;
use std::cmp::Reverse;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// The screens draw icons at 32, and larger on sharp screens or with large text.
const WANTED: u32 = 48;
const MOST_BYTES: usize = 512 * 1024;
const MOST_ENTRIES: usize = 4096;
/// Unreal games keep their real program this deep.
const DEEPEST: usize = 4;
const MOST_FOLDERS: usize = 300;

/// Pictures by the number of their game, finding or app in the report.
#[derive(Default)]
pub struct Icons {
    pub games: Vec<(usize, Vec<u8>)>,
    pub findings: Vec<(usize, Vec<u8>)>,
    pub apps: Vec<(usize, Vec<u8>)>,
}

/// Reads what it can find. Whatever has no icon is left out.
pub fn find_icons(pc: &Pc, report: &Report) -> Icons {
    Icons {
        games: report.games.iter().filter_map(|g| Some((g.id, of_game(pc, g)?))).collect(),
        findings: report.findings.iter().filter_map(|f| Some((f.id, of_finding(pc, f)?))).collect(),
        apps: report.apps.iter().filter_map(|a| Some((a.id, of_app(pc, a)?))).collect(),
    }
}

fn of_game(pc: &Pc, game: &Game) -> Option<Vec<u8>> {
    let steam = game.steam_id.map(|id| format!("Steam App {id}"));
    let mut listed = pc.apps.iter().filter(|a| {
        steam.as_ref().is_some_and(|key| a.key == *key) || a.folder.as_ref().is_some_and(|f| same_path(f, &game.path))
    });
    listed.find_map(|a| shown_by_windows(pc, a)).or_else(|| in_folder(pc, &game.path, &game.name))
}

fn of_app(pc: &Pc, app: &Installed) -> Option<Vec<u8>> {
    entry_of(pc, app).and_then(|entry| shown_by_windows(pc, entry)).or_else(|| in_folder(pc, &app.path, &app.name))
}

fn of_finding(pc: &Pc, finding: &Finding) -> Option<Vec<u8>> {
    let name = match finding.name.as_str() {
        "spotifyCache" | "spotifyDownloads" => "Spotify",
        "Google Chrome (AI)" => "Google Chrome",
        name => name,
    };
    match finding.kind {
        Kind::Installer => read(pc, finding.paths.first()?, 0),
        Kind::BrowserCache | Kind::AppCache | Kind::AppStorage => {
            let browser = browser_program(name).and_then(program).and_then(|p| read(pc, &p, 0));
            browser.or_else(|| {
                let app = pc.apps.iter().find(|a| same_name(&a.name, name))?;
                shown_by_windows(pc, app).or_else(|| in_folder(pc, app.folder.as_ref()?, name))
            })
        }
        _ => None,
    }
}

/// The icon in Windows' list of apps.
fn shown_by_windows(pc: &Pc, app: &App) -> Option<Vec<u8>> {
    let (path, which) = place_of(&app.icon)?;
    read(pc, &path, which)
}

/// Takes apart something like `"C:\Tool\tool.exe",0`.
fn place_of(icon: &str) -> Option<(PathBuf, i32)> {
    let numbered = icon.rsplit_once(',').and_then(|(path, n)| Some((path, n.trim().parse().ok()?)));
    let (path, which) = numbered.unwrap_or((icon, 0));
    let path = path.trim().trim_matches('"');
    (!path.is_empty()).then(|| (path.into(), which))
}

/// The icon of the program a folder is about: the highest up, then the one with the folder's name, then the biggest.
fn in_folder(pc: &Pc, folder: &Path, name: &str) -> Option<Vec<u8>> {
    if pc.drives.iter().any(|d| same_path(&d.path, folder)) || reaches_too_far(folder, &pc.places) {
        return None;
    }
    let name = letters(name);
    let mut level = vec![folder.to_path_buf()];
    let mut left = MOST_FOLDERS;
    for _ in 0..=DEEPEST {
        let mut programs = Vec::new();
        let mut below = Vec::new();
        for folder in level.iter().take(left) {
            for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
                let (Ok(kind), path) = (entry.file_type(), entry.path()) else { continue };
                let called = letters(&path.file_stem().unwrap_or_default().to_string_lossy());
                if kind.is_dir() && !is_beside(&called) {
                    below.push(path);
                } else if kind.is_file() && path.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) && !is_beside(&called) {
                    let is_it = called.len() > 2 && (name.contains(&called) || called.contains(&name));
                    programs.push((!is_it, Reverse(entry.metadata().map_or(0, |m| m.len())), path));
                }
            }
        }
        programs.sort();
        if let Some(icon) = programs.iter().take(5).find_map(|(_, _, path)| read(pc, path, 0)) {
            return Some(icon);
        }
        left = left.saturating_sub(level.len());
        level = below;
    }
    None
}

fn letters(name: &str) -> String {
    name.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Programs and folders that come along with a game and have icons of their own.
fn is_beside(called: &str) -> bool {
    const BESIDE: [&str; 13] = [
        "unins", "setup", "install", "redist", "crash", "report", "helper", "update", "directx", "prereq", "anticheat", "battleye", "dotnet",
    ];
    BESIDE.iter().any(|b| called.contains(b))
}

/// Only from the PC's own drives: asking another PC can take long, and tells it who's asking.
fn read(pc: &Pc, path: &Path, which: i32) -> Option<Vec<u8>> {
    let path = as_on_drive(path.to_path_buf());
    pc.drives.iter().any(|d| is_inside(&path, &d.path)).then(|| icon_in(&path, which)).flatten()
}

/// The icon in a program or .ico file. `which` counts from 0, or is the icon's own number if it's below that.
fn icon_in(path: &Path, which: i32) -> Option<Vec<u8>> {
    let meta = fs::metadata(path).ok()?;
    // Reading one of those would download it.
    if !meta.is_file() || only_in_cloud(&meta) {
        return None;
    }
    let mut file = Bytes(File::open(path).ok()?);
    match file.at(0, 4)?[..] {
        [0, 0, 1, 0] => {
            let count = u16_at(&file.at(4, 2)?, 0)? as usize;
            let list = file.at(6, count.min(MOST_ENTRIES) * 16)?;
            let picture = list.chunks(16).min_by_key(|e| how_good(e))?;
            let data = file.at(u32_at(picture, 12)?.into(), u32_at(picture, 8)? as usize)?;
            alone(picture, &data)
        }
        [b'M', b'Z', ..] => Program::open(file)?.icon(which),
        _ => None,
    }
}

/// Sorts the pictures of an icon, best first: large enough but no larger, and with the most colours.
/// Both kinds of file describe a picture with the same first 12 bytes.
fn how_good(picture: &[u8]) -> (bool, u32, Reverse<u16>) {
    let width = match picture.first() {
        None | Some(0) => 256,
        Some(width) => u32::from(*width),
    };
    let is_small = width < WANTED;
    (is_small, if is_small { WANTED - width } else { width }, Reverse(u16_at(picture, 6).unwrap_or(0)))
}

/// An .ico file with only this picture.
fn alone(picture: &[u8], data: &[u8]) -> Option<Vec<u8>> {
    const HEAD: u32 = 6 + 16;
    if !data.starts_with(b"\x89PNG") && !data.starts_with(&40u32.to_le_bytes()) {
        return None;
    }
    let size = u32::try_from(data.len()).ok()?.to_le_bytes();
    Some([&[0, 0, 1, 0, 1, 0], picture.get(..8)?, &size, &HEAD.to_le_bytes(), data].concat())
}

struct Bytes(File);

impl Bytes {
    fn at(&mut self, place: u64, len: usize) -> Option<Vec<u8>> {
        if len > MOST_BYTES {
            return None;
        }
        self.0.seek(SeekFrom::Start(place)).ok()?;
        let mut bytes = vec![0; len];
        self.0.read_exact(&mut bytes).ok()?;
        Some(bytes)
    }
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

/// A Windows program, as far as it takes to find its icons.
struct Program {
    file: Bytes,
    /// Where each part is once it's loaded, how long it is, and where it is in the file.
    parts: Vec<(u32, u32, u32)>,
    /// Where its pictures and texts are, once it's loaded.
    resources: u32,
}

impl Program {
    const ICON: u32 = 3;
    const ICON_LIST: u32 = 14;

    fn open(mut file: Bytes) -> Option<Self> {
        let start = u64::from(u32_at(&file.at(0x3c, 4)?, 0)?);
        let head = file.at(start, 24)?;
        if !head.starts_with(b"PE\0\0") {
            return None;
        }
        let count = u16_at(&head, 6)? as usize;
        let more = file.at(start + 24, u16_at(&head, 20)? as usize)?;
        // 32-bit and 64-bit programs. The resources are third in the list that follows.
        let list = if u16_at(&more, 0)? == 0x20b { 112 } else { 96 };
        let resources = u32_at(&more, list + 2 * 8).filter(|at| *at > 0)?;
        let table = file.at(start + 24 + more.len() as u64, count.min(MOST_ENTRIES) * 40)?;
        let parts = table.chunks(40).filter_map(|p| Some((u32_at(p, 12)?, u32_at(p, 16)?, u32_at(p, 20)?))).collect();
        Some(Program { file, parts, resources })
    }

    fn icon(&mut self, which: i32) -> Option<Vec<u8>> {
        let lists = self.of_kind(Self::ICON_LIST)?;
        let (_, list) = match u32::try_from(which) {
            Ok(place) => lists.get(place as usize).or(lists.first()),
            Err(_) => lists.iter().find(|(id, _)| *id == which.unsigned_abs()),
        }?;
        let list = self.content(*list)?;
        let count = u16_at(&list, 4)? as usize;
        let picture = list.get(6..)?.as_chunks::<14>().0.iter().take(count).min_by_key(|p| how_good(*p))?;
        let id = u32::from(u16_at(picture, 12)?);
        let (_, data) = self.of_kind(Self::ICON)?.into_iter().find(|(other, _)| *other == id)?;
        alone(picture, &self.content(data)?)
    }

    fn loaded(&mut self, place: u32, len: usize) -> Option<Vec<u8>> {
        let (start, _, in_file) = *self.parts.iter().find(|(start, long, _)| place.checked_sub(*start).is_some_and(|by| by < *long))?;
        self.file.at(u64::from(in_file) + u64::from(place - start), len)
    }

    /// The numbers in one folder of the resources, and what they lead to. It works like folders on a drive.
    fn folder(&mut self, at: u32) -> Option<Vec<(u32, u32)>> {
        let place = self.resources.checked_add(at)?;
        let head = self.loaded(place, 16)?;
        let count = u16_at(&head, 12)? as usize + u16_at(&head, 14)? as usize;
        let list = self.loaded(place.checked_add(16)?, count.min(MOST_ENTRIES) * 8)?;
        Some(list.as_chunks::<8>().0.iter().filter_map(|e| Some((u32_at(e, 0)?, u32_at(e, 4)?))).collect())
    }

    fn of_kind(&mut self, kind: u32) -> Option<Vec<(u32, u32)>> {
        let (_, at) = self.folder(0)?.into_iter().find(|(id, _)| *id == kind)?;
        self.folder(at.checked_sub(IS_FOLDER)?)
    }

    /// What's in there, in the first language there is.
    fn content(&mut self, mut at: u32) -> Option<Vec<u8>> {
        if at >= IS_FOLDER {
            at = self.folder(at - IS_FOLDER)?.first()?.1;
        }
        let about = self.loaded(self.resources.checked_add(at)?, 8)?;
        self.loaded(u32_at(&about, 0)?, u32_at(&about, 4)? as usize)
    }
}

/// Added to where something is if that's another folder.
const IS_FOLDER: u32 = 1 << 31;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::{record, Launcher};

    /// A picture that's only recognised by its size.
    fn picture(size: u8) -> Vec<u8> {
        [&b"\x89PNG"[..], &[size; 9]].concat()
    }

    fn about(size: u8, bits: u8, len: usize) -> Vec<u8> {
        [&[size, size, 0, 0, 1, 0, bits, 0][..], &(len as u32).to_le_bytes()].concat()
    }

    /// The smallest program with these icons, each with pictures of these sizes.
    fn a_program(icons: &[&[u8]]) -> Vec<u8> {
        const AT: u32 = 0x1000;
        const FILE_AT: usize = 0x200;
        let word = |n: usize| (n as u32).to_le_bytes();
        let folder = |entries: &[(usize, usize)]| {
            let head = [&[0; 12][..], &[0, 0], &(entries.len() as u16).to_le_bytes()].concat();
            entries.iter().fold(head, |all, (id, at)| [&all[..], &word(*id), &word(*at)].concat())
        };
        let deeper = IS_FOLDER as usize;
        let sizes: Vec<u8> = icons.concat();
        let mut next = 0;
        let lists: Vec<Vec<u8>> = icons.iter().map(|sizes| {
            let head = [0, 0, 1, 0, sizes.len() as u8, 0].to_vec();
            sizes.iter().fold(head, |all, size| {
                next += 1;
                [&all[..], &about(*size, 32, picture(*size).len()), &[next, 0]].concat()
            })
        }).collect();
        let contents: Vec<Vec<u8>> = sizes.iter().map(|s| picture(*s)).chain(lists).collect();

        // The top, a folder for each kind, one for each thing's languages, then where each thing is.
        let long = |entries: usize| 16 + entries * 8;
        let (pictures, all) = (sizes.len(), contents.len());
        let kinds = [long(2), long(2) + long(pictures)];
        let languages = kinds[1] + long(icons.len());
        let places = languages + all * long(1);
        let start = places + all * 16;
        let of = |from: usize, to: usize, first: usize| (from..to).map(|n| (n - from + first, deeper + languages + n * long(1))).collect::<Vec<_>>();
        let mut out = folder(&[(3, deeper + kinds[0]), (14, deeper + kinds[1])]);
        out.extend(folder(&of(0, pictures, 1)));
        out.extend(folder(&of(pictures, all, 100)));
        (0..all).for_each(|n| out.extend(folder(&[(1033, places + n * 16)])));
        let mut at = start;
        for content in &contents {
            out.extend([word(AT as usize + at), word(content.len()), [0; 4], [0; 4]].concat());
            at += content.len();
        }
        out.extend(contents.concat());

        let mut file = vec![0; FILE_AT];
        let mut set = |at: usize, bytes: &[u8]| file[at..at + bytes.len()].copy_from_slice(bytes);
        set(0, b"MZ");
        set(0x3c, &word(0x40));
        set(0x40, b"PE\0\0");
        set(0x46, &[1, 0]);
        set(0x54, &[240, 0]);
        set(0x58, &[0x0b, 0x02]);
        set(0x58 + 112 + 16, &AT.to_le_bytes());
        let part = 0x58 + 240;
        set(part + 12, &AT.to_le_bytes());
        set(part + 16, &word(out.len()));
        set(part + 20, &word(FILE_AT));
        file.extend(out);
        file
    }

    fn an_ico(sizes: &[(u8, u8)]) -> Vec<u8> {
        let mut at = 6 + 16 * sizes.len();
        let mut out = vec![0, 0, 1, 0, sizes.len() as u8, 0];
        for (size, bits) in sizes {
            let len = picture(*size).len();
            out.extend([about(*size, *bits, len), (at as u32).to_le_bytes().to_vec()].concat());
            at += len;
        }
        sizes.iter().for_each(|(size, _)| out.extend(picture(*size)));
        out
    }

    /// How big the picture in an answer is, after making sure that it's a whole .ico file.
    fn size_of(icon: Option<Vec<u8>>) -> Option<u8> {
        let icon = icon?;
        assert_eq!(icon[..6], [0, 0, 1, 0, 1, 0]);
        assert_eq!(u32_at(&icon, 18), Some(22));
        assert_eq!(icon[22..], picture(icon[6]));
        assert_eq!(u32_at(&icon, 14), Some(icon.len() as u32 - 22));
        Some(icon[6])
    }

    struct MadeUp(tempfile::TempDir);

    impl MadeUp {
        fn new() -> Self {
            let made = MadeUp(tempfile::tempdir().unwrap());
            made.put("C/Windows/x", b"");
            made
        }
        fn put(&self, path: &str, bytes: &[u8]) -> PathBuf {
            let full = self.0.path().join(path);
            fs::create_dir_all(full.parent().unwrap()).unwrap();
            fs::write(&full, bytes).unwrap();
            as_on_drive(full)
        }
        fn game(&self, name: &str, folder: &str) -> Option<u8> {
            let game = record(name.into(), Launcher::Folder, as_on_drive(self.0.path().join(folder)));
            size_of(of_game(&Pc::pretend(self.0.path()), &game))
        }
    }

    #[test]
    fn takes_the_picture_that_fits_best() {
        let made = MadeUp::new();
        let of = |sizes: &[(u8, u8)]| size_of(icon_in(&made.put("a.ico", &an_ico(sizes)), 0));
        assert_eq!(of(&[(16, 32), (32, 32), (64, 32), (48, 32), (0, 32)]), Some(48));
        assert_eq!(of(&[(16, 32), (0, 32)]), Some(0), "0 means 256");
        assert_eq!(of(&[(16, 32), (32, 32)]), Some(32));
        assert_eq!(of(&[]), None);
        let icon = icon_in(&made.put("b.ico", &an_ico(&[(48, 4), (48, 32), (48, 8)])), 0).unwrap();
        assert_eq!(icon[12], 32, "with the most colours");
    }

    #[test]
    fn finds_the_icons_in_a_program() {
        let made = MadeUp::new();
        let path = made.put("a.exe", &a_program(&[&[16, 48], &[32], &[64]]));
        let of = |which| size_of(icon_in(&path, which));
        assert_eq!([0, 1, 2, 9].map(of), [Some(48), Some(32), Some(64), Some(48)]);
        assert_eq!([-100, -102, -7, i32::MIN].map(of), [Some(48), Some(64), None, None]);
        assert_eq!(icon_in(&made.put("b.exe", &a_program(&[])), 0), None);
        assert_eq!(icon_in(&made.put("c.exe", b"nothing like it"), 0), None);
        assert_eq!(icon_in(&made.0.path().join("C"), 0), None);
    }

    #[test]
    fn broken_files_have_no_icon_and_do_no_harm() {
        let made = MadeUp::new();
        for whole in [a_program(&[&[16, 48], &[32]]), an_ico(&[(16, 32), (48, 32)])] {
            for len in 0..whole.len() {
                icon_in(&made.put("short", &whole[..len]), 0);
            }
            for at in 0..whole.len() {
                for wrong in [0, 0x7f, 0xff] {
                    let mut bytes = whole.clone();
                    bytes[at] = wrong;
                    if let Some(next) = bytes.get_mut(at + 1) {
                        *next = wrong;
                    }
                    icon_in(&made.put("wrong", &bytes), 0);
                }
            }
        }
    }

    #[test]
    fn a_games_icon_is_its_own_program() {
        let made = MadeUp::new();
        let program = |size| a_program(&[&[size]]);
        // The one with the game's name, and not what came along with it.
        made.put("D/Games/Space Truckers/SpaceTruckers.exe", &program(50));
        made.put("D/Games/Space Truckers/aaa.exe", &[program(51), vec![0; 999]].concat());
        assert_eq!(made.game("Space Truckers", "D/Games/Space Truckers"), Some(50));
        made.put("D/Games/Racer/unins000.exe", &program(51));
        made.put("D/Games/Racer/UnityCrashHandler64.exe", &program(51));
        made.put("D/Games/Racer/_CommonRedist/vc.exe", &program(51));
        made.put("D/Games/Racer/start.exe", &a_program(&[]));
        made.put("D/Games/Racer/Racer/Binaries/Win64/Racer-Win64-Shipping.exe", &program(52));
        assert_eq!(made.game("City Racer 5", "D/Games/Racer"), Some(52));
        assert_eq!(made.game("Nothing", "D/Games/Nothing"), None);
        assert_eq!(made.game("Everything", "D"), None, "not a whole drive");
        assert_eq!(made.game("Everything", "C/Users"), None);
    }

    #[test]
    fn windows_list_of_apps_goes_first() {
        let made = MadeUp::new();
        let outside = tempfile::tempdir().unwrap();
        let far = outside.path().join("far.ico");
        fs::write(&far, an_ico(&[(60, 32)])).unwrap();
        let ours = made.put("C/Steam/games/1.ico", &an_ico(&[(55, 32)]));
        let folder = made.put("D/Lib/Trucks/trucks.exe", &a_program(&[&[50]])).parent().unwrap().to_path_buf();
        let mut pc = Pc::pretend(made.0.path());
        let game = Game { steam_id: Some(7), ..record("Trucks".into(), Launcher::Steam, folder.clone()) };
        let mut with = |key: &str, folder: Option<&Path>, icon: String| {
            pc.apps = vec![App { key: key.into(), icon, ..App::new("Trucks".into(), String::new(), folder.map(Path::to_path_buf)) }];
            size_of(of_game(&pc, &game))
        };
        let quoted = format!("\"{}\",0", ours.display());
        assert_eq!(with("Steam App 7", None, quoted.clone()), Some(55));
        assert_eq!(with("other", Some(&folder), quoted.clone()), Some(55));
        assert_eq!(with("Steam App 77", None, quoted), Some(50));
        assert_eq!(with("Steam App 7", None, far.display().to_string()), Some(50), "not from anywhere else");
        assert_eq!(with("Steam App 7", None, r"\\other-pc\share\a.ico".into()), Some(50));
    }

    #[test]
    fn reads_how_windows_writes_an_icons_place() {
        let of = |text| place_of(text).map(|(path, which)| (path.to_string_lossy().into_owned(), which));
        assert_eq!(of("\"C:\\A, B\\a.exe\",-3"), Some(("C:\\A, B\\a.exe".into(), -3)));
        assert_eq!(of("C:\\A, B\\a.exe"), Some(("C:\\A, B\\a.exe".into(), 0)));
        assert_eq!((of(""), of(",0")), (None, None));
    }
}
