//! Commands of the Remote (#405) with logic of their own, written by hand: „Mit Remote
//! verbinden“, Fetch and Push talk to the Remote outside the orchestrator's lock
//! ([`connect_remote`], [`fetch_remote`], [`push_remote`], ADR 0008), on a thread of their
//! own, so the other commands go on meanwhile. Like [`crate::commands`], they hold no logic
//! worth testing: that lies at the orchestrator's seam (ADR 0001, Seam B).

use std::sync::Mutex;

use application_orchestrator::{ErrorMessage, ModelBranch, Orchestrator, OrchestratorError};
use tauri::{AppHandle, Manager};

/// „Mit Remote verbinden“: makes the empty repository at `address` (a GitHub address or the
/// path of a bare repository) the Remote `origin` of the open project and pushes the current
/// branch there with its Upstream. Answers with the Model Branches after it. An error, and
/// nothing set, for a repository that is not empty („Das Repository ist nicht leer. …“) or
/// cannot be reached („Keine Verbindung zu GitHub“).
#[tauri::command]
#[specta::specta]
pub async fn connect_remote(
    app: AppHandle,
    address: String,
) -> Result<Vec<ModelBranch>, ErrorMessage> {
    off_the_lock(app, move |orchestrator| {
        application_orchestrator::connect_remote(orchestrator, &address)
    })
    .await
}

/// Fetch: fetches the commits of the Remote; the project, its branches and Working Changes
/// stay. Answers with the Model Branches after it, each with its `upstream` (ahead, behind).
#[tauri::command]
#[specta::specta]
pub async fn fetch_remote(app: AppHandle) -> Result<Vec<ModelBranch>, ErrorMessage> {
    off_the_lock(app, application_orchestrator::fetch_remote).await
}

/// Push: sends the Model Commits of the current branch to the Remote, never forced and
/// without the Working Changes; the first Push creates the branch there. An error, and
/// nothing sent, if the Remote has newer commits („Auf GitHub gibt es neuere Commits. Erst
/// Pull, dann Push.“). Answers with the Model Branches after it.
#[tauri::command]
#[specta::specta]
pub async fn push_remote(app: AppHandle) -> Result<Vec<ModelBranch>, ErrorMessage> {
    off_the_lock(app, application_orchestrator::push_remote).await
}

/// Runs `operation` on a thread of its own, so the main thread does not wait for the
/// network; it locks the orchestrator only for its own steps.
async fn off_the_lock<T: Send + 'static>(
    app: AppHandle,
    operation: impl FnOnce(&Mutex<Orchestrator>) -> Result<T, OrchestratorError> + Send + 'static,
) -> Result<T, ErrorMessage> {
    tauri::async_runtime::spawn_blocking(move || {
        operation(&app.state::<Mutex<Orchestrator>>()).map_err(ErrorMessage::from)
    })
    .await
    .unwrap_or_else(|_| {
        Err(ErrorMessage {
            message: "Der Austausch mit dem Remote ist abgebrochen.".to_string(),
        })
    })
}
