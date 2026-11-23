//! Commands of the Remote (#405) with logic of their own, written by hand: „Mit Remote
//! verbinden“, Fetch, Push, Pull (#406), „Branch aktualisieren“ (#459) and „Von GitHub öffnen“
//! (#407) talk to the Remote outside the orchestrator's lock ([`connect_remote`],
//! [`fetch_remote`], [`push_remote`], [`pull_remote`], [`update_branch`], [`clone_project`],
//! ADR 0008), on a thread of their own, so the other commands go on meanwhile. Like
//! [`crate::commands`], they hold no logic worth testing: that lies at the orchestrator's seam
//! (ADR 0001, Seam B).

use std::path::PathBuf;
use std::sync::Mutex;
use std::thread;

use application_orchestrator::{
    ErrorMessage, MergeState, ModelBranch, Orchestrator, OrchestratorError, ProjectState,
    PullOutcome, SwitchChoice,
};
use tauri::{AppHandle, Manager};

use crate::Build;

/// Whether this is a debug build (`cargo build`, the tests, the end-to-end test), not the app
/// users get: only then does the panel „Git“ offer „Mit Remote verbinden“ with a free address
/// (a bare repository for the tests); a release build connects only with GitHub.
#[tauri::command]
#[specta::specta]
pub fn debug_build() -> bool {
    Build::CURRENT == Build::Debug
}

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

/// „Von GitHub öffnen“ (#407): clones the repository at `address` (a GitHub address or the
/// path of a bare repository) into `folder`, which does not exist yet or is empty, and opens
/// the project in it on the standard branch, as „Projekt öffnen“ does. An error, with nothing
/// left in `folder`, for a repository without a Formwerk project, a folder that is not empty
/// or a Remote that cannot be reached („Keine Verbindung zu GitHub“).
#[tauri::command]
#[specta::specta]
pub async fn clone_project(
    app: AppHandle,
    address: String,
    folder: PathBuf,
) -> Result<ProjectState, ErrorMessage> {
    off_the_lock(app, move |orchestrator| {
        application_orchestrator::clone_project(orchestrator, &address, &folder)
    })
    .await
}

/// Pull (#406): fetches the commits of the Remote and brings those of the Upstream into the
/// current branch: `upToDate` without new ones, `fastForwarded` with the project loaded anew
/// as after a switch of branch (no commits of its own), otherwise `merging` with the merge of
/// the Upstream (e.g. `origin/main`) into the branch, which finishes with the merge commit
/// „Pull von origin/main“. Working Changes block it as they block a merge, unless `choice`
/// says what to do with them first, as on a switch of branch.
#[tauri::command]
#[specta::specta]
pub async fn pull_remote(
    app: AppHandle,
    choice: Option<SwitchChoice>,
) -> Result<PullOutcome, ErrorMessage> {
    off_the_lock(app, move |orchestrator| {
        application_orchestrator::pull_remote(orchestrator, choice)
    })
    .await
}

/// „Branch aktualisieren“ (#459): starts the merge of `main` into the current branch, with a
/// Remote of `origin/main` after a Fetch, and answers with its two steps; an object that
/// arrived in `main` since is recognised by its `branchId`. Refused on `main`, while a merge
/// runs and with Working Changes, as a merge is.
#[tauri::command]
#[specta::specta]
pub async fn update_branch(app: AppHandle) -> Result<MergeState, ErrorMessage> {
    off_the_lock(app, application_orchestrator::update_branch).await
}

/// Runs `operation` on a thread of its own, outside the async runtime (the blocking HTTP
/// client of the GitHub adapter must not run in it), so the main thread does not wait for the
/// network; it locks the orchestrator only for its own steps. Shared with the commands of
/// GitHub ([`crate::github_commands`]).
pub(crate) async fn off_the_lock<T: Send + 'static>(
    app: AppHandle,
    operation: impl FnOnce(&Mutex<Orchestrator>) -> Result<T, OrchestratorError> + Send + 'static,
) -> Result<T, ErrorMessage> {
    tauri::async_runtime::spawn_blocking(move || {
        thread::spawn(move || {
            operation(&app.state::<Mutex<Orchestrator>>()).map_err(ErrorMessage::from)
        })
        .join()
    })
    .await
    .unwrap_or_else(|_| Ok(Err(stopped())))
    .unwrap_or_else(|_| Err(stopped()))
}

fn stopped() -> ErrorMessage {
    ErrorMessage {
        message: "Der Austausch mit GitHub ist abgebrochen.".to_string(),
    }
}
