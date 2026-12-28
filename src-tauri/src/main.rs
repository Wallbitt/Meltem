#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod errors;
mod place;
mod update;

use base64::{engine::general_purpose::STANDARD, Engine};
use cleanup_core::clear::{Cleared, OldAfter, Refused, Trouble};
use cleanup_core::games::{Game, Launcher};
use cleanup_core::icons::find_icons;
use cleanup_core::known::browser_program;
use cleanup_core::map::{Map, Place, Search};
use cleanup_core::moving::{self, Leftover, Moved};
use cleanup_core::pc::{Drive, Pc};
use cleanup_core::places::program;
use cleanup_core::rules::Kind;
use cleanup_core::shrink::{self, Look, Resized};
use cleanup_core::{scan::Progress, Chosen, Report};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt::Display;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use tauri::{AppHandle, Manager, State, Window, WindowEvent};
use tauri_plugin_updater::Update;

#[derive(Default)]
struct App {
    /// The check or clearing that's running. Only one at a time.
    job: Mutex<Option<Arc<Progress>>>,
    /// The latest report. The screens can only act on what's in here.
    report: Mutex<Option<Report>>,
    /// Every big folder the latest full check saw.
    map: Arc<Mutex<Option<Map>>>,
    /// The newer version that was found, if any.
    update: Mutex<Option<Update>>,
}

#[derive(Serialize)]
struct Counts {
    files: u64,
    bytes: u64,
    /// 0 when nobody knows how much there will be.
    total: u64,
    /// Whether it waits for somebody to close a game.
    waiting: bool,
}

#[derive(Serialize)]
struct Outcome {
    results: Vec<Cleared>,
    report: Report,
}

/// What looking at one thing again showed, and the report from then on.
#[derive(Serialize)]
struct Again {
    freed: u64,
    report: Report,
}

#[derive(Serialize)]
struct ResizeOutcome {
    result: Resized,
    report: Report,
}

#[derive(Serialize)]
struct MoveOutcome {
    result: Moved,
    report: Report,
}

/// What tidying up after a move did. There's no report before the first check.
#[derive(Serialize)]
struct Tidied {
    left: u64,
    report: Option<Report>,
}

/// Icons as text, by the number of their game, finding or app.
#[derive(Serialize)]
struct Icons {
    games: Vec<(usize, String)>,
    findings: Vec<(usize, String)>,
    apps: Vec<(usize, String)>,
}

/// What went wrong. The screens have the words for it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum Problem {
    Busy,
    Failed,
    NotListed,
    Gone,
    NoProgram,
    Offline,
    BadUpdate,
}

/// Writes down what went wrong, for the error report.
fn failed(error: impl Display) -> Problem {
    errors::note(&error.to_string());
    Problem::Failed
}

/// Parts of Windows the app can open.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Page {
    Cleanup,
    Apps,
    RecycleBin,
    Steam,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Reads the PC afresh, so programs installed since the last check count too.
fn this_pc() -> Result<Pc, Problem> {
    #[cfg(feature = "pretend")]
    return Ok(Pc::pretend(Path::new(&std::env::var_os("SPARE_ROOM_PRETEND").ok_or(Problem::Failed)?)));
    #[cfg(not(feature = "pretend"))]
    Pc::this().ok_or(Problem::Failed)
}

/// Lets a test steer the window. WebView2 has a setting of its own for this, but not every PC listens to it.
#[cfg(feature = "pretend")]
fn let_tests_in(context: &mut tauri::Context) {
    let Ok(port) = std::env::var("SPARE_ROOM_PORT") else { return };
    for window in &mut context.config_mut().app.windows {
        // Setting anything replaces what's there by default, so that's repeated.
        window.additional_browser_args =
            Some(format!("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --remote-debugging-port={port}"));
    }
}

/// The app's own folder. The test version keeps its things next to the made-up PC.
fn own_folder() -> Option<PathBuf> {
    #[cfg(feature = "pretend")]
    return std::env::var_os("SPARE_ROOM_PRETEND").map(|mut pc| {
        pc.push("-data");
        pc.into()
    });
    #[cfg(not(feature = "pretend"))]
    cleanup_core::places::Places::detect().map(|p| p.local.join("app.spareroom.desktop"))
}

/// A check, clearing or update that's running. Nothing else can start until it's dropped.
struct Job<'a> {
    progress: Arc<Progress>,
    app: &'a App,
}

impl Job<'_> {
    async fn run<T: Send + 'static>(&self, work: impl FnOnce(&Progress) -> Result<T, Problem> + Send + 'static) -> Result<T, Problem> {
        let progress = self.progress.clone();
        // If it breaks off, that has been written down already.
        tauri::async_runtime::spawn_blocking(move || work(&progress)).await.unwrap_or(Err(Problem::Failed))
    }
}

impl Drop for Job<'_> {
    fn drop(&mut self) {
        *lock(&self.app.job) = None;
        errors::doing("nothing");
    }
}

/// `what` ends up in the error report if it goes wrong.
fn start<'a>(app: &'a App, what: &'static str) -> Result<Job<'a>, Problem> {
    let progress = Arc::new(Progress::default());
    {
        let mut job = lock(&app.job);
        if job.is_some() {
            return Err(Problem::Busy);
        }
        *job = Some(progress.clone());
    }
    errors::doing(what);
    Ok(Job { progress, app })
}

/// Runs slow work in the background, one job at a time.
async fn run<T: Send + 'static>(
    app: &App,
    what: &'static str,
    work: impl FnOnce(&Progress) -> Result<T, Problem> + Send + 'static,
) -> Result<T, Problem> {
    start(app, what)?.run(work).await
}

/// The same for work that changes the report that was finished at `finished_at`. The new report is kept before
/// anything else can start, so an older one never comes back.
async fn change<T: Send + 'static>(
    app: &App,
    what: &'static str,
    finished_at: i64,
    work: impl FnOnce(&Progress, &mut Report) -> Result<T, Problem> + Send + 'static,
) -> Result<(T, Report), Problem> {
    let job = start(app, what)?;
    let mut report = listed(app, finished_at)?;
    let done = job.run(move |progress| work(progress, &mut report).map(|result| (result, report))).await?;
    *lock(&app.report) = Some(done.1.clone());
    Ok(done)
}

/// The latest report, if that's still the one the screens show.
fn listed(app: &App, finished_at: i64) -> Result<Report, Problem> {
    lock(&app.report).clone().filter(|r| r.finished_at == finished_at).ok_or(Problem::NotListed)
}

#[tauri::command(async)]
fn drives() -> Result<Vec<Drive>, Problem> {
    Ok(this_pc()?.drives)
}

/// A full check leaves out the drives in `skip`. It only looks, so leaving some out is harmless.
/// Temporary things count as old after `temp_days`, and never before a week.
#[tauri::command]
async fn check(quick: bool, skip: Vec<PathBuf>, temp_days: u32, app: State<'_, App>) -> Result<Option<Report>, Problem> {
    let job = start(&app, if quick { "quick check" } else { "full check" })?;
    let done = job.run(move |progress| {
        let mut pc = this_pc()?;
        pc.old_after = OldAfter::days(temp_days);
        if !quick {
            leave_out(&mut pc.drives, &skip);
        }
        Ok(if quick {
            cleanup_core::quick_check(&pc, progress).map(|report| (report, None))
        } else {
            cleanup_core::check_and_map(&pc, progress).map(|(report, map)| (report, Some(map)))
        })
    })
    .await?;
    Ok(done.map(|(report, map)| {
        errors::never_write(names_in(&report));
        *lock(&app.report) = Some(report.clone());
        *lock(&app.map) = map;
        report
    }))
}

/// Not if nothing would be left: a check of no drives would say all is well.
fn leave_out(drives: &mut Vec<Drive>, skip: &[PathBuf]) {
    if !drives.iter().all(|d| skip.contains(&d.path)) {
        drives.retain(|d| !skip.contains(&d.path));
    }
}

/// Clears findings, or pieces of them, by their number in the report that was finished at `finished_at`.
#[tauri::command]
async fn clear(chosen: Vec<Chosen>, finished_at: i64, app: State<'_, App>) -> Result<Outcome, Problem> {
    let map = app.map.clone();
    let (results, report) = change(&app, "clearing", finished_at, move |progress, report| {
        let mut pc = this_pc()?;
        pc.old_after = OldAfter::days(report.temp_days);
        let places = places_of(report, |id| chosen.iter().any(|c| c.id == id));
        let results = report.clear(&pc, &chosen, progress);
        for result in &results {
            write_down(result);
        }
        look_again_at(&map, &places);
        Ok(results)
    })
    .await?;
    Ok(Outcome { results, report })
}

/// The icons of the games and programs in the report. It only reads, so other work can go on meanwhile.
#[tauri::command]
async fn icons(finished_at: i64, app: State<'_, App>) -> Result<Icons, Problem> {
    let report = listed(&app, finished_at)?;
    let read = move || {
        let found = find_icons(&this_pc()?, &report);
        let as_text = |all: Vec<(usize, Vec<u8>)>| all.into_iter().map(|(id, icon)| (id, STANDARD.encode(icon))).collect();
        Ok(Icons { games: as_text(found.games), findings: as_text(found.findings), apps: as_text(found.apps) })
    };
    tauri::async_runtime::spawn_blocking(read).await.unwrap_or(Err(Problem::Failed))
}

/// Puts what went wrong while clearing in the error report, without saying where.
fn write_down(result: &Cleared) {
    if result.refused == Some(Refused::Protected) {
        errors::note("Clearing: Windows or an antivirus keeps this app away from the files");
    }
    write_troubles("Clearing", &result.troubles);
}

fn write_troubles(work: &str, troubles: &BTreeMap<Trouble, u64>) {
    for (Trouble { step, code }, times) in troubles {
        let code = code.map_or("unknown".to_owned(), |c| c.to_string());
        errors::note(&format!("{work}: {step} went wrong {times} times, Windows error {code}"));
    }
}

/// Looks how much smaller a game could get. `game` is its number in the report. Only reads.
#[tauri::command]
async fn look_at_game(game: usize, finished_at: i64, app: State<'_, App>) -> Result<Look, Problem> {
    let report = listed(&app, finished_at)?;
    let game = report.games.into_iter().find(|g| g.id == game).ok_or(Problem::NotListed)?;
    run(&app, "looking at a game", move |progress| Ok(shrink::look(&this_pc()?, &game, progress))).await
}

/// Makes a game smaller without deleting anything, or big again. With `others` it waits while this game or
/// one of those is open. Without, it stops.
#[tauri::command]
async fn resize_game(game: usize, smaller: bool, others: Option<Vec<usize>>, finished_at: i64, app: State<'_, App>) -> Result<ResizeOutcome, Problem> {
    let what = if smaller { "making a game smaller" } else { "making a game big again" };
    let (result, report) = change(&app, what, finished_at, move |progress, report| {
        let result = report.resize(&this_pc()?, game, smaller, others.as_deref(), progress).ok_or(Problem::NotListed)?;
        write_troubles("Games", &result.troubles);
        Ok(result)
    })
    .await?;
    Ok(ResizeOutcome { result, report })
}

/// Where a move that's going on is written down, in case it's cut off.
fn moving_note() -> Result<PathBuf, Problem> {
    Ok(own_folder().ok_or(Problem::Failed)?.join("moving.json"))
}

/// Moves a game to another drive, by their numbers in the report. Its old copy goes once the new one is the same.
#[tauri::command]
async fn move_game(game: usize, drive: usize, finished_at: i64, app: State<'_, App>) -> Result<MoveOutcome, Problem> {
    let map = app.map.clone();
    let (result, report) = change(&app, "moving a game", finished_at, move |progress, report| {
        let from = report.games.iter().find(|g| g.id == game).ok_or(Problem::NotListed)?.path.clone();
        let result = report.move_game(&this_pc()?, game, drive, &moving_note()?, progress).ok_or(Problem::NotListed)?;
        write_troubles("Moving", &result.troubles);
        if result.to.is_some() {
            look_again_at(&map, &[from]);
        }
        Ok(result)
    })
    .await?;
    Ok(MoveOutcome { result, report })
}

/// What a move left behind, if anything. Also puts the game back if that wasn't possible before.
#[tauri::command]
async fn left_by_move(app: State<'_, App>) -> Result<Option<Leftover>, Problem> {
    run(&app, "looking after a move", |_| mend_move()).await
}

/// Fails while another window is moving a game, too.
fn mend_move() -> Result<Option<Leftover>, Problem> {
    let note = moving_note()?;
    if note.exists() { moving::mend(&this_pc()?, &note).map_err(|_| Problem::Busy) } else { Ok(None) }
}

/// Removes what a move left behind. The game itself stays.
#[tauri::command]
async fn tidy_move(app: State<'_, App>) -> Result<Tidied, Problem> {
    let job = start(&app, "tidying up after a move")?;
    let mut report = lock(&app.report).clone();
    let done = job
        .run(move |_| {
            let pc = this_pc()?;
            let left = moving::tidy_up(&pc, &moving_note()?).map_err(failed)?;
            if let Some(report) = &mut report {
                report.refresh_drives(&pc);
            }
            Ok(Tidied { left, report })
        })
        .await?;
    lock(&app.report).clone_from(&done.report);
    Ok(done)
}

/// What the files, folders, games and drives in a report are called.
fn names_in(report: &Report) -> Vec<String> {
    let findings = report.findings.iter().flat_map(|f| {
        let inside = f.inside.iter().map(|p| &p.name).chain(f.pieces.iter().map(|p| &p.name));
        std::iter::once(&f.name).chain(inside)
    });
    let names = findings.chain(report.games.iter().map(|g| &g.name)).chain(report.apps.iter().map(|a| &a.name)).chain(report.drives.iter().map(|d| &d.label));
    names.filter(|n| !n.eq_ignore_ascii_case("windows")).cloned().collect()
}

#[tauri::command]
fn progress(app: State<'_, App>) -> Option<Counts> {
    lock(&app.job).as_ref().map(|p| Counts {
        files: p.files.load(Relaxed),
        bytes: p.bytes.load(Relaxed),
        total: p.total.load(Relaxed),
        waiting: p.waiting.load(Relaxed),
    })
}

#[tauri::command]
fn cancel(app: State<'_, App>) {
    if let Some(progress) = lock(&app.job).as_ref() {
        progress.cancel();
    }
}

/// Pauses making a game smaller between two files, or goes on with it.
#[tauri::command]
fn pause(on: bool, app: State<'_, App>) {
    if let Some(progress) = lock(&app.job).as_ref() {
        progress.pause(on);
    }
}

/// Opens the folder something is in, with it selected. It never opens the thing itself.
#[tauri::command]
fn show(path: PathBuf, app: State<'_, App>) -> Result<(), Problem> {
    let listed = lock(&app.report).as_ref().is_some_and(|r| {
        r.findings.iter().any(|f| f.paths.contains(&path)) || r.games.iter().any(|g| g.path == path) || r.apps.iter().any(|a| a.path == path)
    });
    if !listed {
        return Err(Problem::NotListed);
    }
    select(&path)
}

/// Looks into a drive or folder on the map. `steps` are places in the lists the screens got before.
#[tauri::command(async)]
fn look_inside(steps: Vec<usize>, finished_at: i64, app: State<'_, App>) -> Result<Place, Problem> {
    on_map(&app, finished_at, |map, report| map.place(report, &steps))
}

/// Finds what's on the map by name. Some things go by other names on the screens, so those come as numbers.
#[tauri::command(async)]
fn find_on_map(words: String, findings: Vec<usize>, games: Vec<usize>, finished_at: i64, app: State<'_, App>) -> Result<Search, Problem> {
    on_map(&app, finished_at, |map, report| Some(map.find(report, &words, &findings, &games)))
}

/// Big things that turned up on the drives after `since` and aren't in the report by themselves.
#[tauri::command(async)]
fn new_since(since: i64, finished_at: i64, app: State<'_, App>) -> Result<Search, Problem> {
    on_map(&app, finished_at, |map, report| Some(map.new_since(report, since)))
}

/// Opens the folder something on the map is in, with it selected.
#[tauri::command(async)]
fn show_on_map(steps: Vec<usize>, finished_at: i64, app: State<'_, App>) -> Result<(), Problem> {
    select(&on_map(&app, finished_at, |map, report| map.path(report, &steps))?)
}

fn on_map<T>(app: &App, finished_at: i64, find: impl FnOnce(&Map, &Report) -> Option<T>) -> Result<T, Problem> {
    let report = listed(app, finished_at)?;
    lock(&app.map).as_ref().and_then(|map| find(map, &report)).ok_or(Problem::NotListed)
}

fn places_of(report: &Report, is_chosen: impl Fn(usize) -> bool) -> Vec<PathBuf> {
    report.findings.iter().filter(|f| is_chosen(f.id)).flat_map(|f| f.paths.clone()).collect()
}

fn look_again_at(map: &Mutex<Option<Map>>, places: &[PathBuf]) {
    if let Some(map) = lock(map).as_mut() {
        map.look_again(places);
    }
}

fn select(path: &Path) -> Result<(), Problem> {
    if !path.exists() {
        return Err(Problem::Gone);
    }
    // Windows paths can't contain quotes, so this stays one argument.
    explorer(&format!("/select,\"{}\"", path.display()))
}

/// Opens the browser a cache belongs to, so it can be cleared there.
#[tauri::command]
fn open_browser(id: usize, finished_at: i64, app: State<'_, App>) -> Result<(), Problem> {
    let report = lock(&app.report);
    let report = report.as_ref().filter(|r| r.finished_at == finished_at).ok_or(Problem::NotListed)?;
    let found = report.findings.iter().find(|f| f.id == id && f.kind == Kind::BrowserCache).ok_or(Problem::NotListed)?;
    let program = browser_program(&found.name).and_then(program).ok_or(Problem::NoProgram)?;
    launch(&program)
}

/// Looks how big something is now, after it was cleared in the program itself.
#[tauri::command]
async fn look_again(id: usize, finished_at: i64, app: State<'_, App>) -> Result<Again, Problem> {
    let map = app.map.clone();
    let (freed, report) = change(&app, "looking again", finished_at, move |_, report| {
        let places = places_of(report, |other| other == id);
        if places.is_empty() {
            return Err(Problem::NotListed);
        }
        let freed = report.look_again(&this_pc()?, id).ok_or(Problem::Failed)?;
        look_again_at(&map, &places);
        Ok(freed)
    })
    .await?;
    Ok(Again { freed, report })
}

/// Looks whether a game is gone, after it was uninstalled in Steam or Windows.
#[tauri::command]
async fn look_again_at_game(game: usize, finished_at: i64, app: State<'_, App>) -> Result<Again, Problem> {
    let map = app.map.clone();
    let (freed, report) = change(&app, "looking again at a game", finished_at, move |_, report| {
        let path = report.games.iter().find(|g| g.id == game).ok_or(Problem::NotListed)?.path.clone();
        let freed = report.look_again_at_game(&this_pc()?, game).ok_or(Problem::Failed)?;
        if freed > 0 {
            look_again_at(&map, &[path]);
        }
        Ok(freed)
    })
    .await?;
    Ok(Again { freed, report })
}

/// The same for an app that isn't a game.
#[tauri::command]
async fn look_again_at_app(id: usize, finished_at: i64, app: State<'_, App>) -> Result<Again, Problem> {
    let map = app.map.clone();
    let (freed, report) = change(&app, "looking again at an app", finished_at, move |_, report| {
        let path = report.apps.iter().find(|a| a.id == id).ok_or(Problem::NotListed)?.path.clone();
        let freed = report.look_again_at_app(&this_pc()?, id).ok_or(Problem::Failed)?;
        if freed > 0 {
            look_again_at(&map, &[path]);
        }
        Ok(freed)
    })
    .await?;
    Ok(Again { freed, report })
}

#[tauri::command]
fn open(page: Page) -> Result<(), Problem> {
    explorer(match page {
        Page::Cleanup => cleanup_page(cleanup_core::running::windows_build()),
        Page::Apps => "ms-settings:appsfeatures",
        Page::RecycleBin => "shell:RecycleBinFolder",
        Page::Steam => "steam://open/settings",
    })
}

/// Windows 10 doesn't have the page with cleanup recommendations.
fn cleanup_page(build: Option<u32>) -> &'static str {
    const WINDOWS_11: u32 = 22000;
    match build {
        Some(build) if build < WINDOWS_11 => "ms-settings:storagesense",
        _ => "ms-settings:storagerecommendations",
    }
}

/// Hands uninstalling a game to its launcher if Windows may not have it in its list of apps, and
/// everything else to Windows.
#[tauri::command]
fn uninstall(path: PathBuf, app: State<'_, App>) -> Result<(), Problem> {
    let report = lock(&app.report);
    let report = report.as_ref().ok_or(Problem::NotListed)?;
    if report.apps.iter().any(|a| a.path == path) {
        return open(Page::Apps);
    }
    let game = report.games.iter().find(|g| g.path == path).cloned();
    match game.ok_or(Problem::NotListed)? {
        Game { launcher: Launcher::Steam, steam_id: Some(id), .. } => explorer(&format!("steam://uninstall/{id}")),
        Game { launcher: Launcher::Epic, .. } => explorer("com.epicgames.launcher://store/library"),
        Game { launcher: Launcher::Itch, .. } => explorer("itch://library/installed"),
        _ => open(Page::Apps),
    }
}

#[cfg(not(feature = "pretend"))]
fn launch(program: &Path) -> Result<(), Problem> {
    let mut start = std::process::Command::new(program);
    // From its own folder, or this app's folder would stay in use for as long as it's open.
    program.parent().map(|folder| start.current_dir(folder));
    start.spawn().map(drop).map_err(failed)
}

#[cfg(feature = "pretend")]
fn launch(program: &Path) -> Result<(), Problem> {
    println!("launch: {}", program.display());
    Ok(())
}

#[cfg(all(windows, not(feature = "pretend")))]
fn explorer(what: &str) -> Result<(), Problem> {
    use std::os::windows::process::CommandExt;
    // Explorer reads its own command line, so it gets this exactly as written.
    let started = std::process::Command::new("explorer.exe").raw_arg(what).spawn();
    started.map(drop).map_err(failed)
}

#[cfg(any(not(windows), feature = "pretend"))]
fn explorer(what: &str) -> Result<(), Problem> {
    println!("open: {what}");
    Ok(())
}

// The window draws its own top, so it also has to do what the buttons there say.

#[tauri::command]
fn minimise(window: Window) -> Result<(), Problem> {
    window.minimize().map_err(failed)
}

#[tauri::command]
fn toggle_maximise(window: Window) -> Result<(), Problem> {
    let done = if is_maximised(window.clone())? { window.unmaximize() } else { window.maximize() };
    done.map_err(failed)
}

#[tauri::command]
fn is_maximised(window: Window) -> Result<bool, Problem> {
    window.is_maximized().map_err(failed)
}

#[tauri::command]
fn close_window(window: Window) -> Result<(), Problem> {
    window.close().map_err(failed)
}

#[tauri::command]
fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

// What went wrong, for the person to read and copy. Nothing sends it anywhere.

/// Writes down an error in the screens.
#[tauri::command(async)]
fn note_error(text: String) {
    errors::note(&format!("Screen: {text}"));
}

#[tauri::command(async)]
fn error_report() -> String {
    errors::read()
}

#[tauri::command(async)]
fn delete_error_report() -> Result<(), Problem> {
    errors::delete().map_err(|_| Problem::Failed)
}

/// Whether it crashed last time. Says so only once.
#[tauri::command(async)]
fn crashed() -> bool {
    errors::crashed_last_time()
}

/// The versions someone who's helping needs to know.
fn about_this_pc() -> String {
    let windows = match cleanup_core::running::windows_build() {
        Some(build) => format!("Windows {} ({build})", if build < 22000 { 10 } else { 11 }),
        None => "Windows".into(),
    };
    let webview = tauri::webview_version().unwrap_or_else(|_| "not found".into());
    format!("Meltem {}, {windows}, WebView2 {webview}", version())
}

fn remember_window(app: &AppHandle) {
    if let Some((window, folder)) = app.get_webview_window("main").zip(own_folder()) {
        place::save(&window, &folder.join("window.json"));
    }
}

fn main() {
    if let Some(folder) = own_folder() {
        errors::set_up(folder, about_this_pc());
    }
    #[cfg_attr(not(feature = "pretend"), allow(unused_mut))]
    let mut context = tauri::generate_context!();
    #[cfg(feature = "pretend")]
    let_tests_in(&mut context);
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            // It starts hidden, so nobody sees it jump to its place.
            if let Some(window) = app.get_webview_window("main") {
                place::restore(&window, &own_folder().unwrap_or_default().join("window.json"));
            }
            // A game that was being moved when the PC went off is back in its place before anything looks for it.
            let _ = mend_move();
            errors::doing("nothing");
            Ok(())
        })
        .on_window_event(|window, event| {
            // Also when it's only left for another window: shutting down Windows gives no other sign.
            if matches!(event, WindowEvent::CloseRequested { .. } | WindowEvent::Focused(false)) {
                remember_window(window.app_handle());
            }
        })
        .manage(App::default())
        .invoke_handler(tauri::generate_handler![
            drives,
            check,
            clear,
            icons,
            progress,
            cancel,
            pause,
            show,
            look_inside,
            show_on_map,
            find_on_map,
            new_since,
            open,
            open_browser,
            look_again,
            look_at_game,
            look_again_at_game,
            look_again_at_app,
            resize_game,
            move_game,
            left_by_move,
            tidy_move,
            uninstall,
            minimise,
            toggle_maximise,
            is_maximised,
            close_window,
            version,
            note_error,
            error_report,
            delete_error_report,
            crashed,
            update::updates_from,
            update::look_for_update,
            update::install_update
        ])
        .run(context)
        .expect("could not start Meltem");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_check_never_leaves_out_every_drive() {
        let drive = |path: &str| Drive { path: path.into(), label: String::new(), total: 1, free: 0, has_windows: false };
        let left = |skip: &[&str]| {
            let mut drives = vec![drive("C:\\"), drive("D:\\")];
            leave_out(&mut drives, &skip.iter().map(PathBuf::from).collect::<Vec<_>>());
            drives.into_iter().map(|d| d.path.display().to_string()).collect::<Vec<_>>()
        };
        assert_eq!(left(&[]), ["C:\\", "D:\\"]);
        assert_eq!(left(&["D:\\"]), ["C:\\"]);
        // Such as when the only other drive was unplugged.
        assert_eq!(left(&["C:\\", "D:\\", "E:\\"]), ["C:\\", "D:\\"]);
    }

    #[test]
    fn each_windows_version_gets_a_cleanup_page_it_has() {
        assert_eq!(cleanup_page(Some(19045)), "ms-settings:storagesense");
        assert_eq!(cleanup_page(Some(22000)), "ms-settings:storagerecommendations");
        assert_eq!(cleanup_page(None), "ms-settings:storagerecommendations");
    }
}
