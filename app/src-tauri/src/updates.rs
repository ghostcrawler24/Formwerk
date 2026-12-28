//! The check for a new version of Formwerk (#529): a thin adapter on Tauri's updater plugin,
//! without the orchestrator and its lock. Besides the adapter crates it is the only place of
//! Formwerk with network (ADR 0008, addendum). It asks for the `latest.json` of the newest
//! release, whose address stands in `tauri.conf.json` (`plugins.updater`); the public key
//! there stays empty until the releases are signed (#534), the check does not need it.

use std::time::Duration;

use application_orchestrator::ErrorMessage;
use serde::Serialize;
use tauri::{AppHandle, Runtime, Url};
use tauri_plugin_updater::{Error as PluginError, UpdaterExt};

use crate::{Build, TestOverrides};

/// How long the update server may take to answer.
const TIMEOUT: Duration = Duration::from_secs(30);

/// A newer version of Formwerk than the one that runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct AvailableUpdate {
    /// Its number, e.g. „0.1.1“.
    pub version: String,
    /// What the release says about it; `null` without.
    pub notes: Option<String>,
}

/// Why the check has no answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateError {
    /// The update server could not be reached.
    NoConnection,
    /// The server answered, but not with update information the app can read.
    InvalidUpdateInfo,
}

impl std::fmt::Display for UpdateError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::NoConnection => "Keine Verbindung zum Update-Server.",
            Self::InvalidUpdateInfo => {
                "Die Update-Informationen sind ungültig und wurden nicht verwendet."
            }
        })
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

/// The newer version `source` names, or `None` if it names none or the app never asks.
pub async fn check_for_update<R: Runtime>(
    app: &AppHandle<R>,
    source: &UpdateSource,
) -> Result<Option<AvailableUpdate>, UpdateError> {
    let mut builder = app.updater_builder().timeout(TIMEOUT);
    match source {
        UpdateSource::Never => return Ok(None),
        UpdateSource::Configured => {}
        UpdateSource::At(address) => {
            let url = Url::parse(address).map_err(|_| UpdateError::InvalidUpdateInfo)?;
            builder = builder.endpoints(vec![url])?;
        }
    }
    let update = builder.build()?.check().await?;
    Ok(update.map(|update| AvailableUpdate {
        version: update.version,
        notes: update.body,
    }))
}
