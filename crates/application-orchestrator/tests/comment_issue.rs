//! A Comment Thread and an issue (#414), at Seam B (ADR 0001): *Als Issue anlegen* sends the
//! thread to the fake of `remote-host` and links the new issue, *Mit Issue verknüpfen* links
//! one of the list, *Verknüpfung lösen* takes it back. Each is an Undo Step and a Working
//! Change of the thread's record; nothing of the issue is kept in the project but its address.

use std::sync::{Arc, Mutex};

use ai_provider::{ApiKey, MemorySecretStore, SecretStore};
use application_orchestrator::{
    CommentIssue, IssueTextPart, Orchestrator, create_issue_from_comment, github_issues,
};
use git2::Repository;
use remote_host::{FakeRemoteHost, HostAccount, HostIssue};

mod support;
use support::{
    AUTHOR_NAME, ProjectFixture, UserDataFolder, assert_accepted, set_test_author, wall_from,
};

const TOKEN: &str = "gho_test-token";
const GITHUB: &str = "https://github.com/";
const REPOSITORY: &str = "https://github.com/octocat/musterhaus.git";

#[test]
fn a_thread_becomes_an_issue_with_its_entries_and_components_and_is_linked_to_it() {
    let user_data = UserDataFolder::new();
    let (orchestrator, folder) = project_with_a_thread(&user_data);

    let result = create_issue_from_comment(&orchestrator, "comment-001").unwrap();

    assert_accepted(&result);
    assert_eq!(result.state.undo.as_deref(), Some("Mit Issue verknüpfen"));
    let guard = orchestrator.lock().unwrap();
    let threads = guard.comment_threads().unwrap();
    assert_eq!(
        threads[0].issue,
        Some(CommentIssue {
            number: 13,
            url: "https://github.com/octocat/musterhaus/issues/13".to_string(),
            title: Some("Brüstung prüfen".to_string()),
        })
    );
    drop(guard);
    let record = std::fs::read_to_string(folder.path().join("comments/comment-001.json")).unwrap();
    assert!(
        record.contains(r#""issue": "https://github.com/octocat/musterhaus/issues/13""#),
        "{record}"
    );

    // On GitHub: the title of the first entry, the entries with their authors, the components.
    let issues = github_issues(&orchestrator).unwrap();
    let created = issues.iter().find(|issue| issue.number == 13).unwrap();
    let title: String = created.title.iter().map(part_text).collect();
    let body: String = created.body.iter().map(part_text).collect();
    assert_eq!(title, "Brüstung prüfen");
    assert!(
        body.contains(AUTHOR_NAME) && body.contains("Brüstung prüfen\n"),
        "{body}"
    );
    assert!(body.ends_with("Bauteile: #wall-001"), "{body}");
    assert!(created.body.iter().any(|part| matches!(
        part,
        IssueTextPart::Component { id, current: Some(_) } if id == "wall-001"
    )));
}

#[test]
fn the_link_is_a_working_change_and_one_undo_step_and_the_issue_stays() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _folder) = project_with_a_thread(&user_data);
    orchestrator
        .lock()
        .unwrap()
        .model_commit("Kommentar", "")
        .unwrap();

    create_issue_from_comment(&orchestrator, "comment-001").unwrap();

    let mut guard = orchestrator.lock().unwrap();
    let changes = guard.working_changes().unwrap();
    assert_eq!(
        changes
            .entries
            .iter()
            .map(|entry| entry.entity_id.as_str())
            .collect::<Vec<_>>(),
        ["comment-001"]
    );
    assert_accepted(&guard.undo().unwrap());
    assert_eq!(guard.comment_threads().unwrap()[0].issue, None);
    assert_eq!(guard.working_changes().unwrap().entries, []);
    drop(guard);
    assert!(
        github_issues(&orchestrator)
            .unwrap()
            .iter()
            .any(|issue| issue.number == 13),
        "taking the link back does not close the issue"
    );
}

#[test]
fn a_thread_is_linked_to_an_issue_of_the_list_and_unlinked_again() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _folder) = project_with_a_thread(&user_data);
    github_issues(&orchestrator).unwrap();
    let mut guard = orchestrator.lock().unwrap();

    let linked = guard.link_comment_to_issue("comment-001", 12).unwrap();

    assert_accepted(&linked);
    assert_eq!(linked.state.undo.as_deref(), Some("Mit Issue verknüpfen"));
    assert_eq!(
        guard.comment_threads().unwrap()[0].issue,
        Some(CommentIssue {
            number: 12,
            url: "https://github.com/octocat/musterhaus/issues/12".to_string(),
            title: Some("Dach dämmen".to_string()),
        })
    );

    let unlinked = guard.unlink_comment_from_issue("comment-001").unwrap();

    assert_accepted(&unlinked);
    assert_eq!(unlinked.state.undo.as_deref(), Some("Verknüpfung lösen"));
    assert_eq!(guard.comment_threads().unwrap()[0].issue, None);
    assert_accepted(&guard.undo().unwrap());
    let thread = &guard.comment_threads().unwrap()[0];
    assert_eq!(thread.issue.as_ref().map(|issue| issue.number), Some(12));
}

#[test]
fn an_issue_that_is_not_in_the_list_and_a_thread_that_is_none_are_refused() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _folder) = project_with_a_thread(&user_data);
    github_issues(&orchestrator).unwrap();
    let mut guard = orchestrator.lock().unwrap();

    let unknown_issue = guard.link_comment_to_issue("comment-001", 99);
    let unknown_thread = guard.link_comment_to_issue("comment-009", 12);

    assert_eq!(
        unknown_issue.map(|_| ()).map_err(|error| error.to_string()),
        Err("Das Issue #99 steht nicht in der Liste von GitHub. Lade die Liste neu.".to_string())
    );
    assert!(unknown_thread.is_err());
    assert_eq!(guard.comment_threads().unwrap()[0].issue, None);
}

fn part_text(part: &IssueTextPart) -> String {
    match part {
        IssueTextPart::Text { text } => text.clone(),
        IssueTextPart::Component { id, .. } => format!("#{id}"),
        IssueTextPart::Issue { number } => format!("#{number}"),
    }
}

/// A project connected to the repository on GitHub with the wall `wall-001` and the thread
/// `comment-001` „Brüstung prüfen“ on it; the repository has the closed issue 12.
fn project_with_a_thread(user_data: &UserDataFolder) -> (Mutex<Orchestrator>, ProjectFixture) {
    let store = Arc::new(MemorySecretStore::new());
    store.write("github", &ApiKey::new(TOKEN)).unwrap();
    let mut orchestrator = support::orchestrator(user_data);
    orchestrator.set_secret_store(store);
    orchestrator.set_remote_host(Arc::new(
        FakeRemoteHost::new()
            .with_issues(REPOSITORY, [roof()])
            .serving(GITHUB)
            .with_account(
                TOKEN,
                HostAccount {
                    login: "octocat".to_string(),
                    name: None,
                },
            ),
    ));
    let folder = ProjectFixture::empty_folder("Musterhaus");
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
            .unwrap(),
    );
    assert_accepted(
        &orchestrator
            .create_comment(&["wall-001".to_string()], "Brüstung prüfen")
            .unwrap(),
    );
    Repository::open(folder.path())
        .unwrap()
        .remote("origin", REPOSITORY)
        .unwrap();
    (Mutex::new(orchestrator), folder)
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
