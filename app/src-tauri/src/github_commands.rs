//! Commands of the GitHub account (#409) with logic of their own, written by hand: reading
//! the account, starting the sign-in and asking for its status talk to GitHub outside the
//! orchestrator's lock ([`github_account`], [`start_github_sign_in`],
//! [`github_sign_in_status`], ADR 0008), as do listing the repositories of the account and
//! connecting the project with a new one (#410, [`github_repositories`],
//! [`connect_new_github_repository`]) and reading the issues of the project's repository and
//! their comments (#411, [`github_issues`], [`github_issue_comments`]); opening a page of
//! GitHub hands it to the browser of the operating system. Like [`crate::commands`], they
//! hold no logic worth testing: that
//! lies at the orchestrator's seam (ADR 0001, Seam B).

use std::process::Command;
use std::sync::Mutex;
use std::thread;

use application_orchestrator::{
    ChangeResult, ErrorMessage, GithubAccount, GithubIssue, GithubIssueComment, GithubRepository,
    GithubSignIn, GithubSignInStatus, ModelBranch, Orchestrator, OrchestratorError,
};
use tauri::{AppHandle, Manager};

/// The pages a command may open in the browser: GitHub's, nothing else.
const GITHUB_PAGES: &str = "https://github.com/";

/// *Konten*: the account at GitHub the token in the keychain belongs to (`login`, `name`);
/// `null` while signed out. An error if the token expired („Dein Zugang zu GitHub ist
/// abgelaufen. Melde dich neu an.“) or GitHub cannot be reached.
#[tauri::command]
#[specta::specta]
pub async fn github_account(app: AppHandle) -> Result<Option<GithubAccount>, ErrorMessage> {
    off_the_lock(app, application_orchestrator::github_account).await
}

/// *Anmelden*: asks GitHub for the code the user types in on `verificationUri`
/// (`userCode`); ask for [`github_sign_in_status`] after `interval` seconds. An error if
/// GitHub cannot be reached or this build has no Client-ID.
#[tauri::command]
#[specta::specta]
pub async fn start_github_sign_in(app: AppHandle) -> Result<GithubSignIn, ErrorMessage> {
    off_the_lock(app, application_orchestrator::start_github_sign_in).await
}

/// Asks GitHub once whether the user has confirmed the sign-in: `waiting` (ask again after
/// `interval` seconds, longer after `slow_down`), `signedIn` with the `account` (the token
/// lies in the keychain), or `failed` with a `message` (refused, expired, cancelled).
#[tauri::command]
#[specta::specta]
pub async fn github_sign_in_status(app: AppHandle) -> GithubSignInStatus {
    off_the_lock(app, |orchestrator| {
        Ok(application_orchestrator::github_sign_in_status(
            orchestrator,
        ))
    })
    .await
    .unwrap_or_else(|error| GithubSignInStatus::Failed {
        message: error.message,
    })
}

/// *Neu laden* in the tab *Issues* (#411): reads the issues of the project's repository on
/// GitHub, open and closed, newest first, each with its `title` and `body` cut into text and
/// references (`component` with the `current` ID in the model, `null` if it is not in it;
/// `issue` with its `number`), and keeps them in memory, without their comments
/// (`comments: null`). An error without a Remote on GitHub, signed out, or if GitHub cannot be
/// reached.
#[tauri::command]
#[specta::specta]
pub async fn github_issues(app: AppHandle) -> Result<Vec<GithubIssue>, ErrorMessage> {
    off_the_lock(app, application_orchestrator::github_issues).await
}

/// Reads the comments of the issue `number`, oldest first, cut like its text, and keeps them
/// with the issues in memory (#411).
#[tauri::command]
#[specta::specta]
pub async fn github_issue_comments(
    app: AppHandle,
    number: u32,
) -> Result<Vec<GithubIssueComment>, ErrorMessage> {
    off_the_lock(app, move |orchestrator| {
        application_orchestrator::github_issue_comments(orchestrator, number)
    })
    .await
}

/// *Anlegen* in the dialog *Neues Issue* (#412): opens an issue with `title` and `body` in the
/// project's repository on GitHub and gives it back, cut like those of `githubIssues`; the
/// list in memory is read anew. `#wall-001` in the text is a reference to the component. An
/// error for an empty title, signed out, and with the message of GitHub if it refuses.
#[tauri::command]
#[specta::specta]
pub async fn create_github_issue(
    app: AppHandle,
    title: String,
    body: String,
) -> Result<GithubIssue, ErrorMessage> {
    off_the_lock(app, move |orchestrator| {
        application_orchestrator::create_github_issue(orchestrator, &title, &body)
    })
    .await
}

/// *Als Issue anlegen* (#414): a new issue in the project's repository on GitHub from the
/// Comment Thread `id` (title of its first entry, text with the entries and components), and
/// the thread is linked to it: Undo Step „Mit Issue verknüpfen“. An error as for
/// `createGithubIssue`.
#[tauri::command]
#[specta::specta]
pub async fn create_issue_from_comment(
    app: AppHandle,
    id: String,
) -> Result<ChangeResult, ErrorMessage> {
    off_the_lock(app, move |orchestrator| {
        application_orchestrator::create_issue_from_comment(orchestrator, &id)
    })
    .await
}

/// Opens `address`, a page of GitHub (e.g. `https://github.com/login/device`), in the browser
/// of the operating system. Any other address is refused.
#[tauri::command]
#[specta::specta]
pub fn open_github_page(address: String) -> Result<(), ErrorMessage> {
    if !address.starts_with(GITHUB_PAGES) || address.chars().any(char::is_whitespace) {
        return Err(ErrorMessage {
            message: format!("„{address}“ ist keine Seite von GitHub."),
        });
    }
    browser(&address)
        .spawn()
        .map(drop)
        .map_err(|error| ErrorMessage {
            message: format!("Der Browser ließ sich nicht öffnen: {error}"),
        })
}

/// The repositories of the account (#410), its own and those it works in: `name` with the
/// owner, the `address` to connect or clone, the `page` on GitHub, `private`. An error while
/// signed out („Melde dich zuerst bei GitHub an.“), if the token expired or GitHub cannot be
/// reached.
#[tauri::command]
#[specta::specta]
pub async fn github_repositories(app: AppHandle) -> Result<Vec<GithubRepository>, ErrorMessage> {
    off_the_lock(app, application_orchestrator::github_repositories).await
}

/// „Mit GitHub verbinden“ with a new repository (#410): creates the empty repository `name`
/// under the account, private if `privateRepository`, makes it the Remote of the open
/// project and pushes the current branch there. Answers with the Model Branches after it. An
/// error, and nothing created, if the account has a repository of that name already.
#[tauri::command]
#[specta::specta]
pub async fn connect_new_github_repository(
    app: AppHandle,
    name: String,
    private_repository: bool,
) -> Result<Vec<ModelBranch>, ErrorMessage> {
    off_the_lock(app, move |orchestrator| {
        application_orchestrator::connect_new_github_repository(
            orchestrator,
            &name,
            private_repository,
        )
    })
    .await
}

/// The command that opens `address` in the standard browser.
fn browser(address: &str) -> Command {
    if cfg!(target_os = "windows") {
        let mut command = Command::new("rundll32");
        command.args(["url.dll,FileProtocolHandler", address]);
        command
    } else if cfg!(target_os = "macos") {
        let mut command = Command::new("open");
        command.arg(address);
        command
    } else {
        let mut command = Command::new("xdg-open");
        command.arg(address);
        command
    }
}

/// Runs `operation` on a thread of its own, outside the async runtime (the blocking HTTP
/// client must not run in it), so the main thread does not wait for the network; it locks
/// the orchestrator only for its own steps.
async fn off_the_lock<T: Send + 'static>(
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
