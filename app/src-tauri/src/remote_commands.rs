//! Commands of the Remote (#405) with logic of their own, written by hand: „Mit Remote
//! verbinden“, Fetch, Push, Pull (#406), „Branch aktualisieren“ (#459), „Von GitHub öffnen“
//! (#407) and „In main mergen“ (#464) talk to the Remote outside the orchestrator's lock
//! ([`connect_remote`], [`fetch_remote`], [`push_remote`], [`pull_remote`], [`update_branch`],
//! [`clone_project`], [`merge_into_main_start`], [`merge_into_main_finish`], ADR 0008), on a
//! thread of their own beside the queue ([`off_the_lock`]), so the other commands go on
//! meanwhile; they take the lock only for what changes the project, such as the merge commit
//! of „In main mergen“ and putting `main` back after a refused Push. Like
//! [`crate::commands`], they hold no logic worth testing: that lies at the orchestrator's seam
//! (ADR 0001, Seam B).

use std::path::PathBuf;
use std::sync::Mutex;

use application_orchestrator::{
    BackendThread, ErrorMessage, MergeIntoMain, MergeState, ModelBranch, Orchestrator,
    OrchestratorError, ProjectState, PullOutcome, SwitchChoice,
};
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::answer::{Answer, Reply, reply_of_result};
use crate::{Build, OffTheLock};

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
pub fn connect_remote(
    app: AppHandle,
    address: String,
) -> Answer<Result<Vec<ModelBranch>, ErrorMessage>> {
    off_the_lock(app, move |orchestrator| {
        application_orchestrator::connect_remote(orchestrator, &address)
    })
}

/// Fetch: fetches the commits of the Remote; the project, its branches and Working Changes
/// stay. Answers with the Model Branches after it, each with its `upstream` (ahead, behind).
#[tauri::command]
#[specta::specta]
pub fn fetch_remote(app: AppHandle) -> Answer<Result<Vec<ModelBranch>, ErrorMessage>> {
    off_the_lock(app, application_orchestrator::fetch_remote)
}

/// Push: sends the Model Commits of the current branch to the Remote, never forced and
/// without the Working Changes; the first Push creates the branch there. An error, and
/// nothing sent, if the Remote has newer commits („Auf GitHub gibt es neuere Commits. Erst
/// Pull, dann Push.“). Answers with the Model Branches after it.
#[tauri::command]
#[specta::specta]
pub fn push_remote(app: AppHandle) -> Answer<Result<Vec<ModelBranch>, ErrorMessage>> {
    off_the_lock(app, application_orchestrator::push_remote)
}

/// „Von GitHub öffnen“ (#407): clones the repository at `address` (a GitHub address or the
/// path of a bare repository) into `folder`, which does not exist yet or is empty, and opens
/// the project in it on the standard branch, as „Projekt öffnen“ does. An error, with nothing
/// left in `folder`, for a repository without a Formwerk project, a folder that is not empty
/// or a Remote that cannot be reached („Keine Verbindung zu GitHub“).
#[tauri::command]
#[specta::specta]
pub fn clone_project(
    app: AppHandle,
    address: String,
    folder: PathBuf,
) -> Answer<Result<ProjectState, ErrorMessage>> {
    off_the_lock(app, move |orchestrator| {
        application_orchestrator::clone_project(orchestrator, &address, &folder)
    })
}

/// Pull (#406): fetches the commits of the Remote and brings those of the Upstream into the
/// current branch: `upToDate` without new ones, `fastForwarded` with the project loaded anew
/// as after a switch of branch (no commits of its own), otherwise `merging` with the merge of
/// the Upstream (e.g. `origin/main`) into the branch, which finishes with the merge commit
/// „Pull von origin/main“. Working Changes block it as they block a merge, unless `choice`
/// says what to do with them first, as on a switch of branch.
#[tauri::command]
#[specta::specta]
pub fn pull_remote(
    app: AppHandle,
    choice: Option<SwitchChoice>,
) -> Answer<Result<PullOutcome, ErrorMessage>> {
    off_the_lock(app, move |orchestrator| {
        application_orchestrator::pull_remote(orchestrator, choice)
    })
}

/// „Branch aktualisieren“ (#459): starts the merge of `main` into the current branch, with a
/// Remote of `origin/main` after a Fetch, and answers with its two steps; an object that
/// arrived in `main` since is recognised by its `branchId`. Refused on `main`, while a merge
/// runs and with Working Changes, as a merge is.
#[tauri::command]
#[specta::specta]
pub fn update_branch(app: AppHandle) -> Answer<Result<MergeState, ErrorMessage>> {
    off_the_lock(app, application_orchestrator::update_branch)
}

/// „In main mergen“ (#464): starts the merge of the branch `source` into the current one. On
/// `main` with a Remote it fetches first and brings `main` up to `origin/main` (a fast-forward,
/// or `pulling` with the Pull first when `main` has commits of its own); then `merging`, whose
/// finish pushes (`merge.pushes`). Without a Remote it is `merge_start`.
#[tauri::command]
#[specta::specta]
pub fn merge_into_main_start(
    app: AppHandle,
    source: String,
) -> Answer<Result<MergeIntoMain, ErrorMessage>> {
    off_the_lock(app, move |orchestrator| {
        application_orchestrator::merge_into_main_start(orchestrator, &source)
    })
}

/// „Merge abschließen“ of „In main mergen“ (#464): the merge commit with the Main IDs and at once
/// the Push of `main`; `finished` with the project loaded anew after it. A Push refused because
/// someone pushed `main` meanwhile runs the merge again on the new state with the old answers:
/// `merging` with `rejected` while new entries are open. After three refused Pushes, or when the
/// Remote cannot be reached, an error, and `main` as before the merge.
#[tauri::command]
#[specta::specta]
pub fn merge_into_main_finish(app: AppHandle) -> Answer<Result<MergeIntoMain, ErrorMessage>> {
    off_the_lock(app, application_orchestrator::merge_into_main_finish)
}

/// The answer of `operation`, which runs [`beside_the_queue`]. Shared with the commands of GitHub
/// ([`crate::github_commands`]).
pub(crate) fn off_the_lock<T: Serialize + 'static>(
    app: AppHandle,
    operation: impl FnOnce(&Mutex<Orchestrator>) -> Result<T, OrchestratorError> + Send + 'static,
) -> Answer<Result<T, ErrorMessage>> {
    beside_the_queue(
        app,
        move |orchestrator| operation(orchestrator).map_err(ErrorMessage::from),
        || Err(stopped()),
        reply_of_result,
    )
}

/// The answer of `operation`, which runs on a thread of its own, outside the async runtime (the
/// blocking HTTP client of the GitHub adapter must not run in it), so neither the main thread
/// nor the queue waits for the network; it locks the orchestrator only for its own steps. It
/// starts in its turn, after the commands the UI sent before it: a Push right after a Model
/// Commit sends that commit. Installing an update waits for it ([`OffTheLock`]). `stopped` and
/// `reply` as in [`Answer::beside`].
pub(crate) fn beside_the_queue<T: 'static>(
    app: AppHandle,
    operation: impl FnOnce(&Mutex<Orchestrator>) -> T + Send + 'static,
    stopped: impl FnOnce() -> T + Send + 'static,
    reply: fn(T) -> Reply,
) -> Answer<T> {
    let backend = app.state::<BackendThread>();
    let registered = app.state::<OffTheLock>().register();
    Answer::beside(
        &backend,
        move |orchestrator| {
            let _running = registered.begin();
            operation(orchestrator)
        },
        stopped,
        reply,
    )
}

/// What the user reads when an operation of these commands panicked, or came after the app began
/// to close.
pub(crate) fn stopped() -> ErrorMessage {
    ErrorMessage {
        message: "Der Austausch mit GitHub ist abgebrochen.".to_string(),
    }
}
