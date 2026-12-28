//! Looks for a newer version, and installs it after a click. Only updates signed with the
//! owner's key are accepted, and only for the version the signature names.

use crate::{errors, start, App, Problem};
use serde::Serialize;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;
use tauri::{AppHandle, State, Url};
use tauri_plugin_updater::{Error, Update, UpdaterExt};

/// Where to look, and the public half of the key updates are signed with. The other half never goes in here.
/// `None` switches updates off. Changing the key cuts off everybody who has the app already.
#[cfg(not(feature = "pretend"))]
const SOURCE: Option<(&str, &str)> = Some((
    "https://github.com/Wallbitt/Meltem/releases/latest/download/latest.json",
    "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDRCMTUzNjc2RDk3RkE5OUIKUldTYnFYL1pkallWUzBiWjZ2SXEyb2FHcDhBenptTDRPS0U2OWpFN0RaM0tGK1JvbXh5WDEwbDEK",
));

/// Far more than an installer needs.
const MOST_BYTES: u64 = 200 << 20;

#[derive(Serialize)]
pub struct NewVersion {
    version: String,
    notes: Option<String>,
}

#[cfg(not(feature = "pretend"))]
fn source() -> Option<(String, String)> {
    SOURCE.map(|(page, key)| (page.into(), key.into()))
}

/// The test version only knows the page that the test made.
#[cfg(feature = "pretend")]
fn source() -> Option<(String, String)> {
    std::env::var("SPARE_ROOM_UPDATES").ok().zip(std::env::var("SPARE_ROOM_UPDATE_KEY").ok())
}

/// The site that's asked for updates, to show in the settings. `None` if there isn't one yet.
#[tauri::command]
pub fn updates_from() -> Option<String> {
    source()?.0.parse::<Url>().ok()?.host_str().map(str::to_owned)
}

#[tauri::command]
pub async fn look_for_update(handle: AppHandle, app: State<'_, App>) -> Result<Option<NewVersion>, Problem> {
    let (page, key) = source().ok_or(Problem::Failed)?;
    let page: Url = page.parse().map_err(|_| Problem::Failed)?;
    let updater = handle
        .updater_builder()
        .pubkey(key)
        // No limit on the whole download: that depends on the connection.
        .configure_client(|client| client.connect_timeout(Duration::from_secs(10)).read_timeout(Duration::from_secs(30)))
        .endpoints(vec![page])
        .and_then(|updater| updater.build())
        .map_err(problem)?;
    let update = updater.check().await.map_err(problem)?;
    let new = update.as_ref().map(|u| NewVersion { version: u.version.clone(), notes: u.body.clone() });
    *crate::lock(&app.update) = update;
    Ok(new)
}

/// Downloads and starts the installer, which closes the app and opens it again.
/// Returns `false` if it was stopped.
#[tauri::command]
pub async fn install_update(handle: AppHandle, app: State<'_, App>) -> Result<bool, Problem> {
    let update = crate::lock(&app.update).clone().ok_or(Problem::Failed)?;
    // Holds the place of a check or clearing, so neither can start until this is over.
    let job = start(&app, "updating")?;
    let stop = async {
        while !job.progress.cancelled() && job.progress.bytes.load(Relaxed) <= MOST_BYTES {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    };
    let count = |bytes: usize, _| {
        job.progress.bytes.fetch_add(bytes as u64, Relaxed);
    };
    let installer = tokio::select! {
        installer = update.download(count, || {}) => installer.map_err(problem)?,
        () = stop => return if job.progress.cancelled() { Ok(false) } else { Err(Problem::BadUpdate) },
    };
    if job.progress.cancelled() {
        return Ok(false);
    }
    crate::remember_window(&handle);
    install(&update, &installer).map_err(problem)?;
    Ok(true)
}

#[cfg(not(feature = "pretend"))]
fn install(update: &Update, installer: &[u8]) -> Result<(), Error> {
    update.install(installer)
}

#[cfg(feature = "pretend")]
fn install(update: &Update, installer: &[u8]) -> Result<(), Error> {
    update.verify(installer)?;
    println!("install: {} ({} bytes)", update.version, installer.len());
    Ok(())
}

fn problem(error: Error) -> Problem {
    match error {
        // No internet isn't a mistake, so it isn't written down.
        Error::Reqwest(_) | Error::Network(_) | Error::ReleaseNotFound => Problem::Offline,
        Error::Minisign(_)
        | Error::Base64(_)
        | Error::SignatureUtf8(_)
        | Error::SignedVersionMismatch { .. }
        | Error::MissingSignedVersion
        | Error::InvalidUpdaterFormat => {
            errors::note(&format!("Update refused: {error}"));
            Problem::BadUpdate
        }
        error => {
            errors::note(&format!("Update: {error}"));
            Problem::Failed
        }
    }
}
