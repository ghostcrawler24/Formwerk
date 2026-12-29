//! The check for a new version of Formwerk (#529) and its installing (#530): a thin adapter
//! on Tauri's updater plugin, which of the orchestrator only knows whether it still works.
//! Besides the adapter crates it is the only place of Formwerk with network (ADR 0008,
//! addendum). It asks for the `latest.json` of the newest release, whose address stands in
//! `tauri.conf.json` (`plugins.updater`); only a package signed for the public key there is
//! installed. Its private half signs the releases in the release workflow (#534).

use std::sync::mpsc;
use std::time::Duration;

use application_orchestrator::{BackendThread, ErrorMessage};
use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime, Url};
use tauri_plugin_updater::{Error as PluginError, Update, UpdaterExt};

use crate::{Build, OffTheLock, TestOverrides};

/// How long the update server may take to answer the check. The download of the package has
/// no limit: the plugin does not carry this one over to it.
const TIMEOUT: Duration = Duration::from_secs(30);

/// A newer version of Formwerk than the one that runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct AvailableUpdate {
    /// Its number, e.g. „0.1.1“.
    pub version: String,
    /// What the release says about it; `null` without.
    pub notes: Option<String>,
}

/// Why the check has no answer, or a new version was not installed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateError {
    /// The update server could not be reached.
    NoConnection,
    /// The server answered, but not with update information the app can read.
    InvalidUpdateInfo,
    /// The package has no signature, or not one for the public key in the configuration.
    WrongSignature,
    /// The signed package could not be loaded or installed, with the reason.
    InstallFailed(String),
    /// This build has no source it asks, see [`UpdateSource::Never`].
    NeverAsks,
}

impl std::fmt::Display for UpdateError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoConnection => formatter.write_str("Keine Verbindung zum Update-Server."),
            Self::InvalidUpdateInfo => formatter
                .write_str("Die Update-Informationen sind ungültig und wurden nicht verwendet."),
            Self::WrongSignature => formatter.write_str(
                "Das Update ist nicht von Formwerk signiert und wurde nicht installiert.",
            ),
            Self::InstallFailed(reason) => write!(
                formatter,
                "Das Update konnte nicht installiert werden: {reason}"
            ),
            Self::NeverAsks => {
                formatter.write_str("Diese Version von Formwerk sucht nicht nach Updates.")
            }
        }
    }
}

impl std::error::Error for UpdateError {}

impl From<UpdateError> for ErrorMessage {
    fn from(error: UpdateError) -> Self {
        Self {
            message: error.to_string(),
        }
    }
}

impl From<PluginError> for UpdateError {
    fn from(error: PluginError) -> Self {
        match error {
            // An answer that is no JSON comes from reqwest too.
            PluginError::Reqwest(error) if !error.is_decode() => Self::NoConnection,
            _ => Self::InvalidUpdateInfo,
        }
    }
}

/// Where this run of the app asks for a new version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateSource {
    /// Nowhere: a debug build without the test variable.
    Never,
    /// The address in the configuration: a release build.
    Configured,
    /// The address of the test variable `FORMWERK_E2E_UPDATE_SOURCE`: a debug build.
    At(String),
}

impl UpdateSource {
    /// The source of a program of the kind `build` with the replacements `overrides`.
    pub fn of(build: Build, overrides: &TestOverrides) -> Self {
        match (build, &overrides.update_source) {
            (Build::Release, _) => Self::Configured,
            (Build::Debug, Some(address)) => Self::At(address.clone()),
            (Build::Debug, None) => Self::Never,
        }
    }
}

/// The newer version `source` names, or `None` if it names none. A build that never asks
/// answers with an error, so that nobody reads it as „up to date“ (#531).
pub async fn check_for_update<R: Runtime>(
    app: &AppHandle<R>,
    source: &UpdateSource,
) -> Result<Option<AvailableUpdate>, UpdateError> {
    if *source == UpdateSource::Never {
        return Err(UpdateError::NeverAsks);
    }
    let update = newer_version(app, source).await?;
    Ok(update.map(|update| AvailableUpdate {
        version: update.version,
        notes: update.body,
    }))
}

/// Loads the newer version `source` names, checks its signature and only then hands it with
/// its bytes to `install`, which replaces the app. The download holds nothing up; `install`
/// runs once nothing writes any more and nothing can begin: no operation of [`OffTheLock`]
/// runs, and the queue of the [`BackendThread`] has ended with everything done that was sent
/// to it, both managed by `app`.
///
/// `install` runs on the main thread: under macOS the plugin asks for administrator rights
/// there and waits for the answer (#542). The main thread takes the commands of the UI, so
/// none comes meanwhile. Under Windows the plugin ends the process inside `install`. After a
/// success both stay closed, as the app restarts, but the orchestrator is free for
/// [`BackendThread::finish`] at the end of the app; after an error everything goes on.
pub async fn install_update<R: Runtime>(
    app: &AppHandle<R>,
    source: &UpdateSource,
    install: impl FnOnce(&Update, &[u8]) -> Result<(), PluginError> + Send + 'static,
) -> Result<(), UpdateError> {
    let (update, package) = download(app, source).await?;
    let app = app.clone();
    // Waiting for what writes blocks, so not on a thread of the async runtime.
    tauri::async_runtime::spawn_blocking(move || {
        let backend = app.state::<BackendThread>().inner().clone();
        // First the queue, without a limit: what was sent to run beside it can begin then, and
        // is waited for next.
        wait_for_the_queue(&backend)?;
        let off_the_lock = app.state::<OffTheLock>();
        let closed = off_the_lock.close().ok_or_else(|| {
            UpdateError::InstallFailed(
                "Ein Austausch mit GitHub oder ein Auftrag an die KI läuft noch. Versuche es \
                 noch einmal, wenn er beendet ist."
                    .to_string(),
            )
        })?;
        // Again, for what was sent meanwhile, so that the main thread hardly waits below.
        wait_for_the_queue(&backend)?;
        let (answer, answered) = mpsc::channel();
        app.run_on_main_thread(move || {
            let orchestrator = backend.finish();
            let installed = install(&update, &package);
            drop(orchestrator);
            if installed.is_err() {
                backend.resume();
            }
            // Fails only if nobody waits any more.
            let _ = answer.send(installed);
        })
        .map_err(|error| UpdateError::InstallFailed(error.to_string()))?;
        answered
            .recv()
            .map_err(|error| UpdateError::InstallFailed(error.to_string()))?
            .map_err(|error| UpdateError::InstallFailed(error.to_string()))?;
        std::mem::forget(closed);
        Ok(())
    })
    .await
    .unwrap_or_else(|error| Err(UpdateError::InstallFailed(error.to_string())))
}

/// Waits until everything sent to `backend` so far is done. An error if it takes nothing any
/// more, because the app closes.
fn wait_for_the_queue(backend: &BackendThread) -> Result<(), UpdateError> {
    let (answer, answered) = mpsc::channel();
    backend.run(
        |_| (),
        move |done| {
            let _ = answer.send(done);
        },
    );
    match answered.recv() {
        Ok(Ok(())) => Ok(()),
        _ => Err(UpdateError::InstallFailed(
            "Formwerk wird gerade beendet.".to_string(),
        )),
    }
}

/// The newer version `source` names and its package, whose signature was checked.
async fn download<R: Runtime>(
    app: &AppHandle<R>,
    source: &UpdateSource,
) -> Result<(Update, Vec<u8>), UpdateError> {
    // The answer of the check holds no `Update`, so the source is asked again.
    let update = newer_version(app, source)
        .await
        .map_err(|error| match error {
            // A `latest.json` without the signature of the package; only the message of the
            // plugin says which field it misses.
            PluginError::Serialization(error) if error.to_string().contains("`signature`") => {
                UpdateError::WrongSignature
            }
            error => error.into(),
        })?
        .ok_or_else(|| {
            UpdateError::InstallFailed("Es gibt keine neue Version mehr.".to_string())
        })?;
    // Loads the whole package and checks its signature.
    let package = update
        .download(|_, _| {}, || {})
        .await
        .map_err(|error| match error {
            PluginError::Minisign(_)
            | PluginError::Base64(_)
            | PluginError::SignatureUtf8(_)
            | PluginError::SignedVersionMismatch { .. }
            | PluginError::MissingSignedVersion => UpdateError::WrongSignature,
            PluginError::Reqwest(_) => UpdateError::NoConnection,
            error => UpdateError::InstallFailed(error.to_string()),
        })?;
    Ok((update, package))
}

/// The newer version as the plugin knows it.
async fn newer_version<R: Runtime>(
    app: &AppHandle<R>,
    source: &UpdateSource,
) -> Result<Option<Update>, PluginError> {
    let mut builder = app.updater_builder().timeout(TIMEOUT);
    match source {
        UpdateSource::Never => return Ok(None),
        UpdateSource::Configured => {}
        UpdateSource::At(address) => {
            let url = Url::parse(address)?;
            builder = builder.endpoints(vec![url])?;
        }
    }
    builder.build()?.check().await
}
