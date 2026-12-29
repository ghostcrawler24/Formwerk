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

use application_orchestrator::{
    ChangeResult, ErrorMessage, GithubAccount, GithubIssue, GithubIssueComment, GithubRepository,
    GithubSignIn, GithubSignInStatus, ModelBranch,
};
use tauri::AppHandle;

use crate::answer::{Answer, reply_of_value};
use crate::remote_commands::{beside_the_queue, off_the_lock, stopped};

/// The pages a command may open in the browser: GitHub's, nothing else.
const GITHUB_PAGES: &str = "https://github.com/";

/// *Konten*: the account at GitHub the token in the keychain belongs to (`login`, `name`);
/// `null` while signed out. An error if the token expired („Dein Zugang zu GitHub ist
/// abgelaufen. Melde dich neu an.“) or GitHub cannot be reached.
#[tauri::command]
#[specta::specta]
pub fn github_account(app: AppHandle) -> Answer<Result<Option<GithubAccount>, ErrorMessage>> {
    off_the_lock(app, application_orchestrator::github_account)
}

/// *Mit GitHub anmelden* (#419): starts the sign-in in the browser; the UI opens GitHub's
/// page `url` there and asks for [`github_sign_in_status`] after `interval` seconds. An error
/// if this build has no Client-ID or Client Secret.
#[tauri::command]
#[specta::specta]
pub fn start_github_sign_in(app: AppHandle) -> Answer<Result<GithubSignIn, ErrorMessage>> {
    off_the_lock(app, application_orchestrator::start_github_sign_in)
}

/// Asks once whether the browser came back from GitHub's page: `waiting` (ask again after
/// `interval` seconds), `signedIn` with the `account` (the token lies in the keychain), or
/// `failed` with a `message` (refused, expired, cancelled).
#[tauri::command]
#[specta::specta]
pub fn github_sign_in_status(app: AppHandle) -> Answer<GithubSignInStatus> {
    // Behind the gate too: the last answer writes the token to the keychain.
    beside_the_queue(
        app,
        application_orchestrator::github_sign_in_status,
        || GithubSignInStatus::Failed {
            message: stopped().message,
        },
        reply_of_value,
    )
}

/// *Neu laden* in the tab *Issues* (#411): reads the issues of the project's repository on
/// GitHub, open and closed, newest first, each with its `title` and `body` cut into text and
/// references (`component` with the `current` ID in the model, `null` if it is not in it;
/// `issue` with its `number`), and keeps them in memory with the comments read before
/// (`comments: null` for an issue whose comments were not read yet). An error without a Remote on GitHub, signed out, or if GitHub cannot be
/// reached.
#[tauri::command]
#[specta::specta]
pub fn github_issues(app: AppHandle) -> Answer<Result<Vec<GithubIssue>, ErrorMessage>> {
    off_the_lock(app, application_orchestrator::github_issues)
}

/// Reads the comments of the issue `number`, oldest first, cut like its text, and keeps them
/// with the issues in memory (#411).
#[tauri::command]
#[specta::specta]
pub fn github_issue_comments(
    app: AppHandle,
    number: u32,
) -> Answer<Result<Vec<GithubIssueComment>, ErrorMessage>> {
    off_the_lock(app, move |orchestrator| {
        application_orchestrator::github_issue_comments(orchestrator, number)
    })
}

/// *Anlegen* in the dialog *Neues Issue* (#412): opens an issue with `title` and `body` in the
/// project's repository on GitHub and gives it back, cut like those of `githubIssues`; the
/// list in memory is read anew. `#wall-001` in the text is a reference to the component. An
/// error for an empty title, signed out, and with the message of GitHub if it refuses.
#[tauri::command]
#[specta::specta]
pub fn create_github_issue(
    app: AppHandle,
    title: String,
    body: String,
) -> Answer<Result<GithubIssue, ErrorMessage>> {
    off_the_lock(app, move |orchestrator| {
        application_orchestrator::create_github_issue(orchestrator, &title, &body)
    })
}

/// *Als Issue anlegen* (#414): a new issue in the project's repository on GitHub from the
/// Comment Thread `id` (title of its first entry, text with the entries and components), and
/// the thread is linked to it: Undo Step „Mit Issue verknüpfen“. An error as for
/// `createGithubIssue`.
#[tauri::command]
#[specta::specta]
pub fn create_issue_from_comment(
    app: AppHandle,
    id: String,
) -> Answer<Result<ChangeResult, ErrorMessage>> {
    off_the_lock(app, move |orchestrator| {
        application_orchestrator::create_issue_from_comment(orchestrator, &id)
    })
}

/// Opens `address`, a page of GitHub (e.g. the page of the sign-in), in the browser of the
/// operating system. Any other address is refused.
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
pub fn github_repositories(app: AppHandle) -> Answer<Result<Vec<GithubRepository>, ErrorMessage>> {
    off_the_lock(app, application_orchestrator::github_repositories)
}

/// „Mit GitHub verbinden“ with a new repository (#410): creates the empty repository `name`
/// under the account, private if `privateRepository`, makes it the Remote of the open
/// project and pushes the current branch there. Answers with the Model Branches after it. An
/// error, and nothing created, if the account has a repository of that name already.
#[tauri::command]
#[specta::specta]
pub fn connect_new_github_repository(
    app: AppHandle,
    name: String,
    private_repository: bool,
) -> Answer<Result<Vec<ModelBranch>, ErrorMessage>> {
    off_the_lock(app, move |orchestrator| {
        application_orchestrator::connect_new_github_repository(
            orchestrator,
            &name,
            private_repository,
        )
    })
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
