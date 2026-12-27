#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use cleanup_core::clear::{Cleared, OldAfter};
use cleanup_core::games::Launcher;
use cleanup_core::pc::{Drive, Pc};
use cleanup_core::{scan::Progress, Chosen, Report};
use serde::{Deserialize, Serialize};
#[cfg(feature = "pretend")]
use std::path::Path;
use std::path::PathBuf;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use tauri::{State, Window};

#[derive(Default)]
struct App {
    /// The check or clearing that's running. Only one at a time.
    job: Mutex<Option<Arc<Progress>>>,
    /// The latest report. The screens can only act on what's in here.
    report: Mutex<Option<Report>>,
}

#[derive(Serialize)]
struct Counts {
    files: u64,
    bytes: u64,
}

#[derive(Serialize)]
struct Outcome {
    results: Vec<Cleared>,
    report: Report,
}

/// What went wrong. The screens have the words for it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum Problem {
    Busy,
    Failed,
    NotListed,
    Gone,
}

/// Parts of Windows the app can open.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Page {
    Cleanup,
    Apps,
    RecycleBin,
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

/// Runs slow work in the background, one job at a time.
async fn run<T: Send + 'static>(
    app: &App,
    work: impl FnOnce(&Progress) -> Result<T, Problem> + Send + 'static,
) -> Result<T, Problem> {
    let progress = Arc::new(Progress::default());
    {
        let mut job = lock(&app.job);
        if job.is_some() {
            return Err(Problem::Busy);
        }
        *job = Some(progress.clone());
    }
    let result = tauri::async_runtime::spawn_blocking(move || work(&progress)).await;
    *lock(&app.job) = None;
    result.unwrap_or(Err(Problem::Failed))
}

#[tauri::command(async)]
fn drives() -> Result<Vec<Drive>, Problem> {
    Ok(this_pc()?.drives)
}

/// A full check leaves out the drives in `skip`. It only looks, so leaving some out is harmless.
/// Temporary things count as old after `temp_days`, and never before a week.
#[tauri::command]
async fn check(quick: bool, skip: Vec<PathBuf>, temp_days: u32, app: State<'_, App>) -> Result<Option<Report>, Problem> {
    let report = run(&app, move |progress| {
        let mut pc = this_pc()?;
        pc.old_after = OldAfter::days(temp_days);
        if !quick {
            pc.drives.retain(|d| !skip.contains(&d.path));
        }
        Ok(if quick { cleanup_core::quick_check(&pc, progress) } else { cleanup_core::check(&pc, progress) })
    })
    .await?;
    if report.is_some() {
        lock(&app.report).clone_from(&report);
    }
    Ok(report)
}

/// Clears findings, or pieces of them, by their number in the report that was finished at `finished_at`.
#[tauri::command]
async fn clear(chosen: Vec<Chosen>, finished_at: i64, app: State<'_, App>) -> Result<Outcome, Problem> {
    let mut report = lock(&app.report).clone().filter(|r| r.finished_at == finished_at).ok_or(Problem::NotListed)?;
    let outcome = run(&app, move |progress| {
        let mut pc = this_pc()?;
        pc.old_after = OldAfter::days(report.temp_days);
        let results = report.clear(&pc, &chosen, progress);
        Ok(Outcome { results, report })
    })
    .await?;
    *lock(&app.report) = Some(outcome.report.clone());
    Ok(outcome)
}

#[tauri::command]
fn progress(app: State<'_, App>) -> Option<Counts> {
    lock(&app.job).as_ref().map(|p| Counts { files: p.files.load(Relaxed), bytes: p.bytes.load(Relaxed) })
}

#[tauri::command]
fn cancel(app: State<'_, App>) {
    if let Some(progress) = lock(&app.job).as_ref() {
        progress.cancel();
    }
}

/// Opens the folder something is in, with it selected. It never opens the thing itself.
#[tauri::command]
fn show(path: PathBuf, app: State<'_, App>) -> Result<(), Problem> {
    let listed = lock(&app.report).as_ref().is_some_and(|r| {
        r.findings.iter().any(|f| f.paths.contains(&path)) || r.games.iter().any(|g| g.path == path)
    });
    if !listed {
        return Err(Problem::NotListed);
    }
    if !path.exists() {
        return Err(Problem::Gone);
    }
    // Windows paths can't contain quotes, so this stays one argument.
    explorer(&format!("/select,\"{}\"", path.display()))
}

#[tauri::command]
fn open(page: Page) -> Result<(), Problem> {
    explorer(match page {
        Page::Cleanup => cleanup_page(cleanup_core::running::windows_build()),
        Page::Apps => "ms-settings:appsfeatures",
        Page::RecycleBin => "shell:RecycleBinFolder",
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

/// Hands uninstalling a game to Steam, or to Windows for everything else.
#[tauri::command]
fn uninstall(path: PathBuf, app: State<'_, App>) -> Result<(), Problem> {
    let game = lock(&app.report).as_ref().and_then(|r| r.games.iter().find(|g| g.path == path).cloned());
    match game.ok_or(Problem::NotListed)? {
        game if game.launcher == Launcher::Steam && game.steam_id.is_some() => {
            explorer(&format!("steam://uninstall/{}", game.steam_id.unwrap_or_default()))
        }
        _ => open(Page::Apps),
    }
}

#[cfg(all(windows, not(feature = "pretend")))]
fn explorer(what: &str) -> Result<(), Problem> {
    use std::os::windows::process::CommandExt;
    // Explorer reads its own command line, so it gets this exactly as written.
    let started = std::process::Command::new("explorer.exe").raw_arg(what).spawn();
    started.map(drop).map_err(|_| Problem::Failed)
}

#[cfg(any(not(windows), feature = "pretend"))]
fn explorer(what: &str) -> Result<(), Problem> {
    println!("open: {what}");
    Ok(())
}

// The window draws its own top, so it also has to do what the buttons there say.

#[tauri::command]
fn minimise(window: Window) -> Result<(), Problem> {
    window.minimize().map_err(|_| Problem::Failed)
}

#[tauri::command]
fn toggle_maximise(window: Window) -> Result<(), Problem> {
    let done = if is_maximised(window.clone())? { window.unmaximize() } else { window.maximize() };
    done.map_err(|_| Problem::Failed)
}

#[tauri::command]
fn is_maximised(window: Window) -> Result<bool, Problem> {
    window.is_maximized().map_err(|_| Problem::Failed)
}

#[tauri::command]
fn close_window(window: Window) -> Result<(), Problem> {
    window.close().map_err(|_| Problem::Failed)
}

#[tauri::command]
fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

fn main() {
    tauri::Builder::default()
        .manage(App::default())
        .invoke_handler(tauri::generate_handler![
            drives,
            check,
            clear,
            progress,
            cancel,
            show,
            open,
            uninstall,
            minimise,
            toggle_maximise,
            is_maximised,
            close_window,
            version
        ])
        .run(tauri::generate_context!())
        .expect("could not start Meltem");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_windows_version_gets_a_cleanup_page_it_has() {
        assert_eq!(cleanup_page(Some(19045)), "ms-settings:storagesense");
        assert_eq!(cleanup_page(Some(22000)), "ms-settings:storagerecommendations");
        assert_eq!(cleanup_page(None), "ms-settings:storagerecommendations");
    }
}
