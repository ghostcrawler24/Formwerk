//! „Saved View anlegen“ (#580) at Seam B (ADR 0001): with a temporary project folder, the real
//! Project Kernel and real libgit2. Like `notes.rs`, this test program hides the machine's Git
//! configuration and sets the author in each repository.

use std::path::Path;

use application_orchestrator::{
    ChangeOperation, ChangedEntityKind, NewSavedView, Orchestrator, OrchestratorError,
    ProjectSavedView,
};
use git2::{Repository, StatusOptions};

mod support;
use support::{
    ProjectFixture, UserDataFolder, assert_accepted, hide_machine_git_configuration,
    set_test_author,
};

#[test]
fn a_created_saved_view_has_the_same_values_after_the_project_is_opened_again() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = new_project(&user_data, &folder);
    orchestrator.model_commit("Leer", "").unwrap();
    assert_eq!(changed_files(folder.path()), NONE);

    let created = orchestrator
        .create_saved_view(&saved_view("view-001", "Umbau 1:50", 50.0))
        .unwrap();

    assert_accepted(&created);
    assert_eq!(created.state.undo.as_deref(), Some("Saved View anlegen"));
    let expected = [ProjectSavedView {
        id: "saved-view-001".to_string(),
        name: "Umbau 1:50".to_string(),
        view_id: Some("view-001".to_string()),
        scale: 50.0,
    }];
    assert_eq!(created.state.saved_views, expected);
    // In the folder only the file of the Saved View is new and the counter of its ID moved on.
    assert_eq!(
        changed_files(folder.path()),
        ["id-counters.json", "saved-views/saved-view-001.json"]
    );
    let changes = orchestrator.working_changes().unwrap();
    let [change] = changes.entries.as_slice() else {
        panic!("one Working Change expected: {changes:?}");
    };
    assert_eq!(
        (
            change.entity_id.as_str(),
            change.entity_kind,
            change.operation
        ),
        (
            "saved-view-001",
            ChangedEntityKind::SavedView,
            ChangeOperation::Created
        )
    );
    drop(orchestrator);

    let mut again = support::orchestrator(&user_data);
    let state = again.open_project(folder.path()).unwrap();

    assert_eq!(state.saved_views, expected);
}

#[test]
fn undo_takes_the_saved_view_back_and_redo_brings_it_again() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = new_project(&user_data, &folder);
    let created = orchestrator
        .create_saved_view(&saved_view("view-001", "Umbau 1:50", 50.0))
        .unwrap();

    let undone = orchestrator.undo().unwrap();
    assert_accepted(&undone);
    assert_eq!(undone.state.saved_views, []);

    let redone = orchestrator.redo().unwrap();
    assert_accepted(&redone);
    assert_eq!(redone.state.saved_views, created.state.saved_views);
}

#[test]
fn a_saved_view_without_a_name_or_of_an_unknown_view_is_an_error_and_writes_nothing() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    assert!(matches!(
        support::orchestrator(&user_data).create_saved_view(&saved_view("view-001", "Umbau", 50.0)),
        Err(OrchestratorError::NoOpenProject)
    ));
    let mut orchestrator = new_project(&user_data, &folder);
    orchestrator.model_commit("Leer", "").unwrap();

    for (input, message) in [
        (
            saved_view("view-001", " ", 50.0),
            "invalid change: a Saved View needs a name",
        ),
        (
            saved_view("view-009", "Umbau", 50.0),
            "invalid change: view-009 is no View",
        ),
    ] {
        let error = orchestrator.create_saved_view(&input).unwrap_err();
        assert_eq!(error.to_string(), message);
    }
    assert_eq!(changed_files(folder.path()), NONE);
}

const NONE: [&str; 0] = [];

/// The files of the project folder `folder` that differ from the last Model Commit, sorted.
fn changed_files(folder: &Path) -> Vec<String> {
    let repository = Repository::open(folder).unwrap();
    let mut options = StatusOptions::new();
    options.include_untracked(true).recurse_untracked_dirs(true);
    let mut files = repository
        .statuses(Some(&mut options))
        .unwrap()
        .iter()
        .filter_map(|entry| entry.path().map(str::to_string))
        .collect::<Vec<_>>();
    files.sort();
    files
}

fn saved_view(view_id: &str, name: &str, scale: f64) -> NewSavedView {
    NewSavedView {
        view_id: view_id.to_string(),
        name: name.to_string(),
        scale,
    }
}

fn new_project(user_data: &UserDataFolder, folder: &ProjectFixture) -> Orchestrator {
    hide_machine_git_configuration();
    let mut orchestrator = support::orchestrator(user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    orchestrator
}
