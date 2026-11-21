//! A new issue (#412), at Seam B (ADR 0001): `create_github_issue` sends title and text to
//! the fake of `remote-host` outside the orchestrator's lock (ADR 0008), gives the new issue
//! back cut into text and references, and the list in memory has it in front afterwards.

use std::sync::{Arc, Mutex};

use ai_provider::{ApiKey, MemorySecretStore, SecretStore};
use application_orchestrator::{
    GithubIssue, IssueTextPart, Orchestrator, create_github_issue, github_issues,
};
use git2::Repository;
use remote_host::{FakeRemoteHost, HostAccount, HostError, HostIssue};

mod support;
use support::{ProjectFixture, UserDataFolder, assert_accepted, set_test_author, wall_from};

const TOKEN: &str = "gho_test-token";
const GITHUB: &str = "https://github.com/";
const REPOSITORY: &str = "https://github.com/octocat/musterhaus.git";

#[test]
fn a_new_issue_is_sent_to_github_and_stands_first_in_the_list_with_its_references() {
    let user_data = UserDataFolder::new();
    let host = FakeRemoteHost::new().with_issues(REPOSITORY, [roof()]);
    let (orchestrator, _) = with_host(&user_data, host, true);
    let folder = ProjectFixture::empty_folder("Musterhaus");
    project_with_a_wall(&orchestrator, &folder, REPOSITORY);
    github_issues(&orchestrator).unwrap();

    let created = create_github_issue(&orchestrator, " Wand zu dünn ", "Siehe #wall-001 und #12.");

    let created = created.unwrap();
    assert_eq!(created.number, 13);
    assert_eq!(created.title, vec![text("Wand zu dünn")]);
    assert_eq!(
        created.body,
        vec![
            text("Siehe "),
            IssueTextPart::Component {
                id: "wall-001".to_string(),
                current: Some("wall-001".to_string())
            },
            text(" und "),
            IssueTextPart::Issue { number: 12 },
            text("."),
        ]
    );
    assert_eq!(created.author, "octocat");
    assert!(created.open);
    assert_eq!(
        created.url,
        "https://github.com/octocat/musterhaus/issues/13"
    );
    let known = orchestrator.lock().unwrap().known_github_issues().unwrap();
    assert_eq!(
        known.iter().map(|issue| issue.number).collect::<Vec<_>>(),
        vec![13, 12]
    );
    // GitHub has it too.
    let read = github_issues(&orchestrator).unwrap();
    assert_eq!(numbers(&read), vec![13, 12]);
}

#[test]
fn an_empty_title_is_refused_before_github_is_asked() {
    let user_data = UserDataFolder::new();
    let host = FakeRemoteHost::new().with_issues(REPOSITORY, [roof()]);
    let (orchestrator, _) = with_host(&user_data, host, true);
    let folder = ProjectFixture::empty_folder("Musterhaus");
    project_with_a_wall(&orchestrator, &folder, REPOSITORY);

    let refused = create_github_issue(&orchestrator, "  ", "Text");

    assert_eq!(
        refused.map_err(|error| error.to_string()),
        Err("Gib dem Issue einen Titel.".to_string())
    );
    assert_eq!(numbers(&github_issues(&orchestrator).unwrap()), vec![12]);
}

#[test]
fn what_github_refuses_comes_back_as_its_message_and_signed_out_there_is_no_issue() {
    let user_data = UserDataFolder::new();
    let host = FakeRemoteHost::new().with_issues(REPOSITORY, [roof()]);
    let (orchestrator, store) = with_host(&user_data, host, false);
    let folder = ProjectFixture::empty_folder("Musterhaus");
    project_with_a_wall(&orchestrator, &folder, REPOSITORY);

    let signed_out = create_github_issue(&orchestrator, "Titel", "").map_err(|e| e.to_string());
    store.write("github", &ApiKey::new(TOKEN)).unwrap();
    orchestrator.lock().unwrap().set_remote_host(Arc::new(
        FakeRemoteHost::new()
            .serving(GITHUB)
            .with_account(TOKEN, octocat())
            .failing(HostError::Rejected {
                message: "Validation Failed".to_string(),
            }),
    ));
    let refused = create_github_issue(&orchestrator, "Titel", "").map_err(|e| e.to_string());

    assert_eq!(
        signed_out,
        Err("Melde dich bei GitHub an, um die Issues zu sehen.".to_string())
    );
    assert_eq!(
        refused,
        Err("GitHub hat die Anfrage abgelehnt: Validation Failed".to_string())
    );
}

fn numbers(issues: &[GithubIssue]) -> Vec<u32> {
    issues.iter().map(|issue| issue.number).collect()
}

/// An orchestrator with `host` serving GitHub and a keychain in memory (with the token if
/// `signed_in`), which is returned as well.
fn with_host(
    user_data: &UserDataFolder,
    host: FakeRemoteHost,
    signed_in: bool,
) -> (Mutex<Orchestrator>, Arc<MemorySecretStore>) {
    let store = Arc::new(MemorySecretStore::new());
    if signed_in {
        store.write("github", &ApiKey::new(TOKEN)).unwrap();
    }
    let mut orchestrator = support::orchestrator(user_data);
    orchestrator.set_secret_store(store.clone());
    orchestrator.set_remote_host(Arc::new(
        host.serving(GITHUB).with_account(TOKEN, octocat()),
    ));
    (Mutex::new(orchestrator), store)
}

/// A new project in `folder` with the wall `wall-001`, connected with the Remote at `address`.
fn project_with_a_wall(orchestrator: &Mutex<Orchestrator>, folder: &ProjectFixture, address: &str) {
    let mut orchestrator = orchestrator.lock().unwrap();
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
            .unwrap(),
    );
    Repository::open(folder.path())
        .unwrap()
        .remote("origin", address)
        .unwrap();
}

fn roof() -> HostIssue {
    HostIssue {
        number: 12,
        title: "Dach dämmen".to_string(),
        body: String::new(),
        open: false,
        author: "baumeister".to_string(),
        labels: Vec::new(),
        url: "https://github.com/octocat/musterhaus/issues/12".to_string(),
        created_at: "2026-11-02T14:00:00Z".to_string(),
    }
}

fn octocat() -> HostAccount {
    HostAccount {
        login: "octocat".to_string(),
        name: None,
    }
}

fn text(text: &str) -> IssueTextPart {
    IssueTextPart::Text {
        text: text.to_string(),
    }
}
