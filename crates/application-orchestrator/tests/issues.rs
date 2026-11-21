//! The tab *Issues* (#411), at Seam B (ADR 0001): the issues of the project's repository on
//! GitHub and their comments, read from the fake of `remote-host` with the token from a
//! `MemorySecretStore`, cut into text and references: `#wall-001` is a component of the
//! open model (or one that is not in it), `#12` an issue. The calls run as free functions
//! over the orchestrator's mutex and ask the host outside its lock (ADR 0008). The list
//! stays in the orchestrator's memory, nothing of it in the project.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use ai_provider::{ApiKey, MemorySecretStore, SecretStore};
use application_orchestrator::{
    GithubIssue, GithubIssueComment, IssueTextPart, Orchestrator, github_issue_comments,
    github_issues,
};
use git2::Repository;
use remote_host::{FakeRemoteHost, HostAccount, HostComment, HostIssue};

mod support;
use support::{ProjectFixture, UserDataFolder, assert_accepted, set_test_author, wall_from};

/// The token GitHub hands out in these tests.
const TOKEN: &str = "gho_test-token";

/// Where the fake serves repositories, and the repository of the project.
const GITHUB: &str = "https://github.com/";
const REPOSITORY: &str = "https://github.com/octocat/musterhaus.git";

#[test]
fn the_issues_of_the_repository_are_cut_into_text_and_references_to_components_and_issues() {
    let user_data = UserDataFolder::new();
    let host = FakeRemoteHost::new().with_issues(REPOSITORY, [wall_too_thin(), roof()]);
    let orchestrator = signed_in(&user_data, host);
    let folder = ProjectFixture::empty_folder("Musterhaus");
    project_with_a_wall(&orchestrator, &folder, REPOSITORY);

    let issues = github_issues(&orchestrator);

    assert_eq!(
        issues,
        Ok(vec![
            GithubIssue {
                number: 13,
                title: vec![component("wall-001", true), text(" zu dünn")],
                body: vec![
                    text("Die Wand "),
                    component("wall-001", true),
                    text(" trägt die Decke, siehe "),
                    issue(12),
                    text(". Auch "),
                    component("wall-009", false),
                    text("? Nicht #storey-ground, #wall-001x oder a#wall-001."),
                ],
                open: true,
                author: "octocat".to_string(),
                labels: vec!["Mangel".to_string()],
                url: "https://github.com/octocat/musterhaus/issues/13".to_string(),
                comments: None,
            },
            GithubIssue {
                number: 12,
                title: vec![text("Dach dämmen")],
                body: Vec::new(),
                open: false,
                author: "baumeister".to_string(),
                labels: Vec::new(),
                url: "https://github.com/octocat/musterhaus/issues/12".to_string(),
                comments: None,
            },
        ])
    );
}

#[test]
fn the_comments_of_an_issue_are_cut_the_same_way() {
    let user_data = UserDataFolder::new();
    let host = FakeRemoteHost::new()
        .with_issues(REPOSITORY, [wall_too_thin()])
        .with_comments(
            REPOSITORY,
            13,
            [HostComment {
                author: "baumeister".to_string(),
                body: "Besser 24 cm, wie #wall-001.height in #7.".to_string(),
                created_at: "2026-11-19T09:00:00Z".to_string(),
            }],
        );
    let orchestrator = signed_in(&user_data, host);
    let folder = ProjectFixture::empty_folder("Musterhaus");
    project_with_a_wall(&orchestrator, &folder, REPOSITORY);
    github_issues(&orchestrator).unwrap();

    let comments = github_issue_comments(&orchestrator, 13);

    let expected = vec![GithubIssueComment {
        author: "baumeister".to_string(),
        body: vec![
            text("Besser 24 cm, wie "),
            component("wall-001", true),
            text(".height in "),
            issue(7),
            text("."),
        ],
    }];
    assert_eq!(comments, Ok(expected.clone()));
    let known = orchestrator.lock().unwrap().known_github_issues().unwrap();
    assert_eq!(known[0].comments, Some(expected));
}

#[test]
fn the_list_stays_in_memory_follows_the_model_and_nothing_of_it_lands_in_the_project() {
    let user_data = UserDataFolder::new();
    let host = FakeRemoteHost::new().with_issues(REPOSITORY, [wall_too_thin()]);
    let orchestrator = signed_in(&user_data, host);
    let folder = ProjectFixture::empty_folder("Musterhaus");
    project_with_a_wall(&orchestrator, &folder, REPOSITORY);
    orchestrator
        .lock()
        .unwrap()
        .model_commit("Erste Wand", "")
        .unwrap();
    let files = files_of(folder.path());

    github_issues(&orchestrator).unwrap();
    let mut locked = orchestrator.lock().unwrap();
    // A host without issues from now on: what follows comes from memory.
    locked.set_remote_host(Arc::new(FakeRemoteHost::new()));
    let before = locked.known_github_issues().unwrap();
    assert_accepted(&locked.delete_objects(&["wall-001".to_string()]).unwrap());
    let after = locked.known_github_issues().unwrap();

    assert_eq!(before[0].title[0], component("wall-001", true));
    assert_eq!(after[0].title[0], component("wall-001", false));
    locked.undo().unwrap();
    assert!(locked.working_changes().unwrap().entries.is_empty());
    assert_eq!(files_of(folder.path()), files);
}

#[test]
fn only_a_remote_on_github_has_issues_and_only_signed_in_they_are_read() {
    let user_data = UserDataFolder::new();
    let host = FakeRemoteHost::new().with_issues(REPOSITORY, [wall_too_thin()]);
    let (orchestrator, store) = with_host(&user_data, host);
    let folder = ProjectFixture::empty_folder("Musterhaus");
    project_with_a_wall(&orchestrator, &folder, "C:/Projekte/musterhaus.git");

    let on_github = orchestrator.lock().unwrap().remote_on_github();
    let elsewhere = github_issues(&orchestrator).map_err(|error| error.to_string());
    Repository::open(folder.path())
        .unwrap()
        .remote_set_url("origin", REPOSITORY)
        .unwrap();
    let signed_out = github_issues(&orchestrator).map_err(|error| error.to_string());
    store.write("github", &ApiKey::new(TOKEN)).unwrap();

    assert_eq!(on_github, Ok(false));
    assert_eq!(orchestrator.lock().unwrap().remote_on_github(), Ok(true));
    assert_eq!(
        elsewhere,
        Err("Das Projekt ist mit keinem Repository auf GitHub verbunden.".to_string())
    );
    assert_eq!(
        signed_out,
        Err("Melde dich bei GitHub an, um die Issues zu sehen.".to_string())
    );
    assert_eq!(
        orchestrator.lock().unwrap().known_github_issues(),
        Ok(Vec::new())
    );
    assert_eq!(
        github_issues(&orchestrator).map(|issues| issues.len()),
        Ok(1)
    );
}

/// An orchestrator with the host `host` serving GitHub and a keychain in memory, which is
/// returned as well.
fn with_host(
    user_data: &UserDataFolder,
    host: FakeRemoteHost,
) -> (Mutex<Orchestrator>, Arc<MemorySecretStore>) {
    let store = Arc::new(MemorySecretStore::new());
    let mut orchestrator = support::orchestrator(user_data);
    orchestrator.set_secret_store(store.clone());
    orchestrator.set_remote_host(Arc::new(
        host.serving(GITHUB).with_account(TOKEN, octocat()),
    ));
    (Mutex::new(orchestrator), store)
}

/// [`with_host`] with the token of the account in the keychain.
fn signed_in(user_data: &UserDataFolder, host: FakeRemoteHost) -> Mutex<Orchestrator> {
    let (orchestrator, store) = with_host(user_data, host);
    store.write("github", &ApiKey::new(TOKEN)).unwrap();
    orchestrator
}

/// A new project in `folder` with the wall `wall-001`, connected with the Remote at
/// `address` without asking it.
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

/// The issue „#wall-001 zu dünn“, with references of every kind in its text.
fn wall_too_thin() -> HostIssue {
    HostIssue {
        number: 13,
        title: "#wall-001 zu dünn".to_string(),
        body: "Die Wand #wall-001 trägt die Decke, siehe #12. Auch #wall-009? \
               Nicht #storey-ground, #wall-001x oder a#wall-001."
            .to_string(),
        open: true,
        author: "octocat".to_string(),
        labels: vec!["Mangel".to_string()],
        url: "https://github.com/octocat/musterhaus/issues/13".to_string(),
        created_at: "2026-11-19T08:30:00Z".to_string(),
    }
}

/// A closed issue without text.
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
        name: Some("The Octocat".to_string()),
    }
}

fn text(text: &str) -> IssueTextPart {
    IssueTextPart::Text {
        text: text.to_string(),
    }
}

/// A reference to the component `id`; `in_model` if the open model has it.
fn component(id: &str, in_model: bool) -> IssueTextPart {
    IssueTextPart::Component {
        id: id.to_string(),
        current: in_model.then(|| id.to_string()),
    }
}

fn issue(number: u32) -> IssueTextPart {
    IssueTextPart::Issue { number }
}

/// Every file under `folder` but those of Git and of the cache Formwerk keeps there (not part
/// of the project, ignored by Git), sorted.
fn files_of(folder: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut folders = vec![folder.to_path_buf()];
    while let Some(next) = folders.pop() {
        for entry in fs::read_dir(&next).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                if path
                    .file_name()
                    .is_some_and(|name| name != ".git" && name != ".cache")
                {
                    folders.push(path);
                }
            } else {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}
