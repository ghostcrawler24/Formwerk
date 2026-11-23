//! The tab *Issues* (#411), at Seam B (ADR 0001): the issues of the project's repository on
//! GitHub and their comments, read from the fake of `remote-host` with the token from a
//! `MemorySecretStore`, cut into text and references: `#wall-001` is a component of the
//! open model (or one that is not in it), `#12` an issue. The calls run as free functions
//! over the orchestrator's mutex and ask the host outside its lock (ADR 0008). The list
//! stays in the orchestrator's memory, nothing of it in the project.
//!
//! At a component (#413) stand the issues that mention it, also under the Branch ID it had
//! before it arrived in `main` (ADR 0019) or, from M8, under an ID a merge has renumbered
//! since they were written, if the open model lacks that ID: the Provenance file of the merge
//! tells it.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use ai_provider::{ApiKey, MemorySecretStore, SecretStore};
use application_orchestrator::{
    ComponentIssue, GithubIssue, GithubIssueComment, IssueTextPart, Orchestrator,
    create_github_issue, github_account, github_issue_comments, github_issues,
};
use git2::Repository;
use remote_host::{FakeRemoteHost, HostAccount, HostComment, HostIssue};

mod support;
use support::{
    ProjectFixture, UserDataFolder, assert_accepted, hide_machine_git_configuration,
    set_test_author, wall_from,
};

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
        Err("Melde dich zuerst bei GitHub an.".to_string())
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

#[test]
fn an_issue_stands_at_each_component_its_text_or_a_comment_mentions_open_ones_first() {
    let user_data = UserDataFolder::new();
    let moved = HostIssue {
        number: 15,
        title: "Fenster an #wall-001 versetzt".to_string(),
        open: false,
        created_at: "2026-11-20T10:00:00Z".to_string(),
        ..wall_too_thin()
    };
    let host = FakeRemoteHost::new()
        .with_issues(REPOSITORY, [moved, wall_too_thin(), roof()])
        .with_comments(
            REPOSITORY,
            12,
            [HostComment {
                author: "octocat".to_string(),
                body: "Auch über #wall-001.".to_string(),
                created_at: "2026-11-03T09:00:00Z".to_string(),
            }],
        );
    let orchestrator = signed_in(&user_data, host);
    let folder = ProjectFixture::empty_folder("Musterhaus");
    project_with_a_wall(&orchestrator, &folder, REPOSITORY);
    let before = orchestrator.lock().unwrap().component_issues("wall-001");

    github_issues(&orchestrator).unwrap();
    let read = orchestrator.lock().unwrap().component_issues("wall-001");
    github_issue_comments(&orchestrator, 12).unwrap();
    let with_comments = orchestrator.lock().unwrap().component_issues("wall-001");

    assert_eq!(before, Ok(Vec::new()));
    assert_eq!(
        read,
        Ok(vec![
            component_issue(13, "#wall-001 zu dünn", true),
            component_issue(15, "Fenster an #wall-001 versetzt", false),
        ])
    );
    assert_eq!(
        with_comments,
        Ok(vec![
            component_issue(13, "#wall-001 zu dünn", true),
            component_issue(15, "Fenster an #wall-001 versetzt", false),
            component_issue(12, "Dach dämmen", false),
        ])
    );
    assert_eq!(
        orchestrator.lock().unwrap().component_issues("wall-009"),
        Ok(Vec::new())
    );
}

#[test]
fn an_id_the_model_still_has_names_that_component_even_after_a_merge_renumbered_it() {
    let user_data = UserDataFolder::new();
    let host = FakeRemoteHost::new()
        .with_issues(REPOSITORY, [garden_wall(), older_wall_issue()])
        .with_comments(REPOSITORY, 20, [done_with_wall_003()]);
    let orchestrator = signed_in(&user_data, host);
    let folder = ProjectFixture::empty_folder("Musterhaus");
    project_with_a_wall(&orchestrator, &folder, REPOSITORY);
    renumbering_merge(&orchestrator);

    let issues = github_issues(&orchestrator).unwrap();
    let comments = github_issue_comments(&orchestrator, 20).unwrap();

    // The open model comes first: it has a wall-003, so every #wall-003 names it.
    assert_eq!(
        issues
            .iter()
            .map(|issue| &issue.title[0])
            .collect::<Vec<_>>(),
        [
            &renamed("wall-003", "wall-003"),
            &renamed("wall-003", "wall-003"),
        ]
    );
    assert_eq!(comments[0].body[1], renamed("wall-003", "wall-003"));
    let locked = orchestrator.lock().unwrap();
    assert_eq!(locked.component_issues("wall-004"), Ok(Vec::new()));
    assert_eq!(
        locked.component_issues("wall-003"),
        Ok(vec![
            component_issue(21, "#wall-003 im Garten", true),
            component_issue(20, "#wall-003 zu dünn", true),
        ])
    );
}

#[test]
fn an_id_the_model_lacks_names_the_component_a_later_merge_renumbered() {
    let user_data = UserDataFolder::new();
    let host = FakeRemoteHost::new()
        .with_issues(REPOSITORY, [garden_wall(), older_wall_issue()])
        .with_comments(REPOSITORY, 20, [done_with_wall_003()]);
    let orchestrator = signed_in(&user_data, host);
    let folder = ProjectFixture::empty_folder("Musterhaus");
    project_with_a_wall(&orchestrator, &folder, REPOSITORY);
    renumbering_merge(&orchestrator);
    delete_wall_003(&orchestrator);

    let issues = github_issues(&orchestrator).unwrap();
    let comments = github_issue_comments(&orchestrator, 20).unwrap();

    // Written before the merge, #wall-003 is the wall of `variante`, wall-004 since; written
    // after it, there is none.
    assert_eq!(
        issues
            .iter()
            .map(|issue| &issue.title[0])
            .collect::<Vec<_>>(),
        [
            &component("wall-003", false),
            &renamed("wall-003", "wall-004"),
        ]
    );
    assert_eq!(comments[0].body[1], component("wall-003", false));
    let locked = orchestrator.lock().unwrap();
    assert_eq!(
        locked.component_issues("wall-004"),
        Ok(vec![component_issue(20, "#wall-003 zu dünn", true)])
    );
    assert_eq!(locked.component_issues("wall-003"), Ok(Vec::new()));
}

#[test]
fn a_branch_id_names_the_component_under_the_main_id_it_got_in_main() {
    let user_data = UserDataFolder::new();
    let host = FakeRemoteHost::new().with_issues(
        REPOSITORY,
        [HostIssue {
            number: 23,
            title: "#wall~VA-m23ynw zu dünn".to_string(),
            body: String::new(),
            created_at: "2999-01-01T00:00:00Z".to_string(),
            ..wall_too_thin()
        }],
    );
    let orchestrator = signed_in(&user_data, host);
    let folder = ProjectFixture::empty_folder("Musterhaus");
    project_with_a_wall(&orchestrator, &folder, REPOSITORY);
    merge_into_main(&orchestrator);

    let issues = github_issues(&orchestrator).unwrap();

    // Whenever it was written: the table of the Main IDs needs no branch and no time.
    assert_eq!(issues[0].title[0], renamed("wall~VA-m23ynw", "wall-002"));
    assert_eq!(
        orchestrator.lock().unwrap().component_issues("wall-002"),
        Ok(vec![component_issue(23, "#wall~VA-m23ynw zu dünn", true)])
    );
}

/// A branch not updated since the merge still has the Branch ID in its records: the Main ID in
/// a text names that wall, as does the Branch ID (#461).
#[test]
fn in_a_branch_not_updated_yet_both_forms_name_the_wall_it_still_has_under_the_branch_id() {
    let user_data = UserDataFolder::new();
    let host = FakeRemoteHost::new().with_issues(
        REPOSITORY,
        [HostIssue {
            number: 23,
            title: "#wall-002 und #wall~VA-m23ynw zu dünn".to_string(),
            body: String::new(),
            created_at: "2999-01-01T00:00:00Z".to_string(),
            ..wall_too_thin()
        }],
    );
    let orchestrator = signed_in(&user_data, host);
    let folder = ProjectFixture::empty_folder("Musterhaus");
    project_with_a_wall(&orchestrator, &folder, REPOSITORY);
    merge_into_main(&orchestrator);
    orchestrator
        .lock()
        .unwrap()
        .switch_branch("variante", None)
        .unwrap();

    let issues = github_issues(&orchestrator).unwrap();

    assert_eq!(issues[0].title[0], renamed("wall-002", "wall~VA-m23ynw"));
    assert_eq!(
        issues[0].title[2],
        renamed("wall~VA-m23ynw", "wall~VA-m23ynw")
    );
    assert_eq!(
        orchestrator
            .lock()
            .unwrap()
            .component_issues("wall~VA-m23ynw"),
        Ok(vec![component_issue(
            23,
            "#wall-002 und #wall~VA-m23ynw zu dünn",
            true
        )])
    );
}

#[test]
fn the_comments_read_stay_over_neu_laden_and_a_new_issue() {
    let user_data = UserDataFolder::new();
    let host = FakeRemoteHost::new()
        .with_issues(REPOSITORY, [wall_too_thin(), roof()])
        .with_comments(
            REPOSITORY,
            12,
            [HostComment {
                author: "octocat".to_string(),
                body: "Auch über #wall-001.".to_string(),
                created_at: "2026-11-03T09:00:00Z".to_string(),
            }],
        );
    let orchestrator = signed_in(&user_data, host);
    let folder = ProjectFixture::empty_folder("Musterhaus");
    project_with_a_wall(&orchestrator, &folder, REPOSITORY);
    github_issues(&orchestrator).unwrap();
    github_issue_comments(&orchestrator, 12).unwrap();

    let reloaded = github_issues(&orchestrator).unwrap();
    let after_reload = orchestrator.lock().unwrap().component_issues("wall-001");
    create_github_issue(&orchestrator, "Fenster fehlt", "").unwrap();
    let after_create = orchestrator.lock().unwrap().component_issues("wall-001");

    let comments = |issues: &[GithubIssue]| {
        issues
            .iter()
            .find(|issue| issue.number == 12)
            .and_then(|issue| issue.comments.as_ref())
            .map(Vec::len)
    };
    let mentioning = Ok(vec![
        component_issue(13, "#wall-001 zu dünn", true),
        component_issue(12, "Dach dämmen", false),
    ]);
    assert_eq!(comments(&reloaded), Some(1));
    assert_eq!(after_reload, mentioning);
    assert_eq!(after_create, mentioning);
    let known = orchestrator.lock().unwrap().known_github_issues().unwrap();
    assert_eq!(comments(&known), Some(1));
}

#[test]
fn the_time_of_an_issue_counts_against_the_merge_whatever_its_notation() {
    let user_data = UserDataFolder::new();
    let orchestrator = signed_in(&user_data, FakeRemoteHost::new());
    let folder = ProjectFixture::empty_folder("Musterhaus");
    project_with_a_wall(&orchestrator, &folder, REPOSITORY);
    renumbering_merge(&orchestrator);
    delete_wall_003(&orchestrator);
    // Half a second after the merge, with a fraction and an offset: as text before its time
    // `…:SSZ`, as a time after it, so the merge does not rename it to wall-004.
    let merged = merge_time(folder.path());
    let after = merged.replace('Z', ".5+00:00");
    let host = FakeRemoteHost::new().with_issues(
        REPOSITORY,
        [HostIssue {
            number: 22,
            title: "#wall-003 im Garten".to_string(),
            body: String::new(),
            created_at: after,
            ..wall_too_thin()
        }],
    );
    orchestrator.lock().unwrap().set_remote_host(Arc::new(
        host.serving(GITHUB).with_account(TOKEN, octocat()),
    ));

    let issues = github_issues(&orchestrator).unwrap();

    assert_eq!(issues[0].title[0], component("wall-003", false));
}

#[test]
fn after_a_refused_token_the_account_is_forgotten_as_well() {
    let user_data = UserDataFolder::new();
    let host = FakeRemoteHost::new().with_issues(REPOSITORY, [wall_too_thin()]);
    let orchestrator = signed_in(&user_data, host);
    let folder = ProjectFixture::empty_folder("Musterhaus");
    project_with_a_wall(&orchestrator, &folder, REPOSITORY);
    let before = github_account(&orchestrator).map(|account| account.is_some());
    // GitHub has withdrawn the token meanwhile: it no longer knows its account.
    orchestrator.lock().unwrap().set_remote_host(Arc::new(
        FakeRemoteHost::new()
            .serving(GITHUB)
            .with_issues(REPOSITORY, [wall_too_thin()]),
    ));

    let read = github_issues(&orchestrator).map_err(|error| error.to_string());
    let after = github_account(&orchestrator).map_err(|error| error.to_string());

    let expired = "Dein Zugang zu GitHub ist abgelaufen. Melde dich neu an.".to_string();
    assert_eq!(before, Ok(true));
    assert_eq!(read.map(|issues| issues.len()), Err(expired.clone()));
    assert_eq!(after, Err(expired));
}

/// An orchestrator with the host `host` serving GitHub and a keychain in memory, which is
/// returned as well.
fn with_host(
    user_data: &UserDataFolder,
    host: FakeRemoteHost,
) -> (Mutex<Orchestrator>, Arc<MemorySecretStore>) {
    hide_machine_git_configuration();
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
    create_wall(&mut orchestrator, [0.0, 0.0], [4.0, 0.0]);
    Repository::open(folder.path())
        .unwrap()
        .remote("origin", address)
        .unwrap();
}

/// The state after a merge from before the Main ID (M8, #367): both branches created a
/// wall-003, and the merge of `variante` into `main` gave the one of `variante` the ID
/// wall-004, as its Provenance file with `renumbered` records. Since ADR 0019 no merge
/// renumbers, so the walls and the file of that merge are written as M8 left them.
fn renumbering_merge(orchestrator: &Mutex<Orchestrator>) {
    let mut orchestrator = orchestrator.lock().unwrap();
    for y in [2.0, 8.0, 4.0] {
        create_wall(&mut orchestrator, [0.0, y], [4.0, y]);
    }
    let folder = orchestrator.project_state().unwrap().folder;
    fs::create_dir_all(folder.join("provenance/merge")).unwrap();
    fs::write(
        folder.join("provenance/merge/2026-11-19T10-12-00Z-1234567.json"),
        r#"{
  "time": "2026-11-19T10:12:00Z",
  "target": "main",
  "source": "variante",
  "baseCommit": "1111111111111111111111111111111111111111",
  "targetCommit": "2222222222222222222222222222222222222222",
  "sourceCommit": "3333333333333333333333333333333333333333",
  "renumbered": [{ "from": "wall-003", "to": "wall-004", "branch": "variante" }],
  "answers": { "step1": [], "step2": [], "fixes": [] }
}
"#,
    )
    .unwrap();
    orchestrator
        .model_commit("Merge variante in main", "")
        .unwrap();
}

/// A wall wall~VA-m23ynw drawn in `variante` (Branch Code `VA`) arrives in `main` by a merge
/// and gets the Main ID wall-002.
fn merge_into_main(orchestrator: &Mutex<Orchestrator>) {
    let mut orchestrator = orchestrator.lock().unwrap();
    orchestrator.model_commit("Erste Wand", "").unwrap();
    orchestrator.create_branch("variante", Some("VA")).unwrap();
    create_wall(&mut orchestrator, [0.0, 4.0], [4.0, 4.0]);
    orchestrator.model_commit("Nordwand", "").unwrap();
    orchestrator.switch_branch("main", None).unwrap();
    orchestrator.merge_start("variante").unwrap();
    orchestrator.merge_keep_all().unwrap();
    orchestrator.merge_take_all_without_conflict().unwrap();
    orchestrator.merge_finish().unwrap();
}

/// Deletes wall-003, the wall of `main` after [`renumbering_merge`], from the open model.
fn delete_wall_003(orchestrator: &Mutex<Orchestrator>) {
    assert_accepted(
        &orchestrator
            .lock()
            .unwrap()
            .delete_objects(&["wall-003".to_string()])
            .unwrap(),
    );
}

/// „#wall-003 zu dünn“, written long before [`renumbering_merge`].
fn older_wall_issue() -> HostIssue {
    HostIssue {
        number: 20,
        title: "#wall-003 zu dünn".to_string(),
        body: String::new(),
        created_at: "2000-01-01T00:00:00Z".to_string(),
        ..wall_too_thin()
    }
}

/// „#wall-003 im Garten“, written long after [`renumbering_merge`].
fn garden_wall() -> HostIssue {
    HostIssue {
        number: 21,
        title: "#wall-003 im Garten".to_string(),
        body: String::new(),
        created_at: "2999-01-01T00:00:00Z".to_string(),
        ..wall_too_thin()
    }
}

/// A comment of issue 20, written after [`renumbering_merge`].
fn done_with_wall_003() -> HostComment {
    HostComment {
        author: "baumeister".to_string(),
        body: "Erledigt mit #wall-003.".to_string(),
        created_at: "2999-01-02T00:00:00Z".to_string(),
    }
}

/// When the only merge of the project in `folder` finished, as its Provenance file under
/// `provenance/merge/` records it.
fn merge_time(folder: &Path) -> String {
    let entry = fs::read_dir(folder.join("provenance").join("merge"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap();
    let record: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(entry.path()).unwrap()).unwrap();
    record["time"].as_str().unwrap().to_string()
}

fn create_wall(orchestrator: &mut Orchestrator, start: [f64; 2], end: [f64; 2]) {
    assert_accepted(&orchestrator.create_wall(&wall_from(start, end)).unwrap());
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

/// A reference to the component `id` as written, `current` the ID it has in the open model.
fn renamed(id: &str, current: &str) -> IssueTextPart {
    IssueTextPart::Component {
        id: id.to_string(),
        current: Some(current.to_string()),
    }
}

fn component_issue(number: u32, title: &str, open: bool) -> ComponentIssue {
    ComponentIssue {
        number,
        title: title.to_string(),
        open,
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
