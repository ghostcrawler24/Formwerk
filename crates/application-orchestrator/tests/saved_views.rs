//! „Saved View anlegen“ (#580), „Ändern heißt speichern“ (#581), renaming, duplicating and
//! deleting a Saved View (#582) and the region (#584) at Seam B (ADR 0001): with a temporary
//! project folder, the real Project Kernel and real libgit2. Like `notes.rs`, this test program
//! hides the machine's Git configuration and sets the author in each repository.

use std::path::Path;

use application_orchestrator::{
    ChangeOperation, ChangedEntityKind, DiagnosticSeverity, NewSavedView, Orchestrator,
    OrchestratorError, ProjectSavedView, ProjectState, SavedViewSetting, SavedViewSettings,
    SwitchChoice, ViewRegion,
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
        saved: as_saved(50.0),
        shown: as_saved(50.0),
        unsaved: false,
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

#[test]
fn a_changed_setting_is_shown_but_writes_nothing_until_it_is_saved_as_one_undo_step() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = with_saved_view(&user_data, &folder);
    let undo_steps = orchestrator.project_state().unwrap().undo_steps;

    let changed = orchestrator
        .change_saved_view("saved-view-001", &[scale(20.0)])
        .unwrap();

    assert_eq!(settings(&changed), (50.0, 20.0, true));
    assert_eq!(changed.undo_steps, undo_steps);
    assert_eq!(changed_files(folder.path()), NONE);
    assert_eq!(orchestrator.working_changes().unwrap().entries, []);

    let saved = orchestrator.save_saved_view("saved-view-001").unwrap();

    assert_accepted(&saved);
    assert_eq!(settings(&saved.state), (20.0, 20.0, false));
    assert_eq!(saved.state.undo.as_deref(), Some("Saved View speichern"));
    assert_eq!(saved.state.undo_steps.len(), undo_steps.len() + 1);
    assert_eq!(
        changed_files(folder.path()),
        ["saved-views/saved-view-001.json"]
    );
    assert_eq!(orchestrator.working_changes().unwrap().entries.len(), 1);

    let undone = orchestrator.undo().unwrap();

    assert_accepted(&undone);
    assert_eq!(settings(&undone.state), (50.0, 50.0, false));
    assert_eq!(changed_files(folder.path()), NONE);
    let redone = orchestrator.redo().unwrap();
    assert_eq!(settings(&redone.state), (20.0, 20.0, false));
}

#[test]
fn resetting_shows_the_saved_settings_again_and_so_does_choosing_them() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = with_saved_view(&user_data, &folder);
    let mut change = |value| {
        let state = orchestrator
            .change_saved_view("saved-view-001", &[scale(value)])
            .unwrap();
        settings(&state)
    };
    assert_eq!(change(20.0), (50.0, 20.0, true));
    assert_eq!(change(50.0), (50.0, 50.0, false));
    assert_eq!(change(10.0), (50.0, 10.0, true));

    let reset = orchestrator.reset_saved_view("saved-view-001").unwrap();

    assert_eq!(settings(&reset), (50.0, 50.0, false));
    assert_eq!(changed_files(folder.path()), NONE);
    // The tab of a Saved View that is gone is closed too.
    orchestrator.reset_saved_view("saved-view-009").unwrap();
}

#[test]
fn what_is_unsaved_stays_through_changes_from_elsewhere_and_goes_with_its_saved_view() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = with_saved_view(&user_data, &folder);
    orchestrator
        .change_saved_view("saved-view-001", &[scale(20.0)])
        .unwrap();
    orchestrator.save_saved_view("saved-view-001").unwrap();
    orchestrator
        .change_saved_view("saved-view-001", &[scale(10.0)])
        .unwrap();

    // Rückgängig changes what is saved below it; what was set still shows.
    let undone = orchestrator.undo().unwrap();
    assert_eq!(settings(&undone.state), (50.0, 10.0, true));

    // Another branch has the Saved View too.
    orchestrator.create_branch("variante", Some("VA")).unwrap();
    let switched = orchestrator.switch_branch("main", None).unwrap();
    assert_eq!(settings(&switched), (50.0, 10.0, true));

    // The saved value becomes the one set: nothing is unsaved any more, also after Rückgängig.
    orchestrator
        .change_saved_view("saved-view-001", &[scale(20.0)])
        .unwrap();
    orchestrator.save_saved_view("saved-view-001").unwrap();
    let undone = orchestrator.undo().unwrap();
    assert_eq!(settings(&undone.state), (50.0, 50.0, false));

    // Gone with its Saved View: brought back, it is as saved.
    orchestrator
        .create_saved_view(&saved_view("view-001", "Zweite", 100.0))
        .unwrap();
    orchestrator
        .change_saved_view("saved-view-002", &[scale(5.0)])
        .unwrap();
    assert_eq!(orchestrator.undo().unwrap().state.saved_views.len(), 1);
    let redone = orchestrator.redo().unwrap().state;
    let second = &redone.saved_views[1];
    assert_eq!((second.shown.scale, second.unsaved), (100.0, false));
}

#[test]
fn a_file_changed_by_a_checkout_keeps_the_unsaved_setting_and_a_closed_project_forgets_it() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = with_saved_view(&user_data, &folder);
    orchestrator.create_branch("variante", Some("VA")).unwrap();
    orchestrator
        .change_saved_view("saved-view-001", &[scale(20.0)])
        .unwrap();
    orchestrator.save_saved_view("saved-view-001").unwrap();
    orchestrator
        .change_saved_view("saved-view-001", &[scale(10.0)])
        .unwrap();

    let switched = orchestrator
        .switch_branch("main", Some(SwitchChoice::Discard))
        .unwrap();

    assert_eq!(settings(&switched), (50.0, 10.0, true));
    orchestrator.close_project();
    let reopened = orchestrator.open_project(folder.path()).unwrap();
    assert_eq!(settings(&reopened), (50.0, 50.0, false));
}

#[test]
fn an_unknown_saved_view_a_scale_of_0_and_nothing_to_save_are_errors_and_change_nothing() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut closed = support::orchestrator(&user_data);
    assert!(matches!(
        closed.change_saved_view("saved-view-001", &[scale(20.0)]),
        Err(OrchestratorError::NoOpenProject)
    ));
    assert!(matches!(
        closed.save_saved_view("saved-view-001"),
        Err(OrchestratorError::NoOpenProject)
    ));
    assert!(matches!(
        closed.reset_saved_view("saved-view-001"),
        Err(OrchestratorError::NoOpenProject)
    ));
    let mut orchestrator = with_saved_view(&user_data, &folder);

    let errors = [
        orchestrator
            .change_saved_view("saved-view-009", &[scale(20.0)])
            .unwrap_err(),
        orchestrator
            .change_saved_view("saved-view-001", &[scale(20.0), scale(0.0)])
            .unwrap_err(),
        orchestrator.save_saved_view("saved-view-001").unwrap_err(),
    ]
    .map(|error| error.to_string());

    assert_eq!(
        errors,
        [
            "invalid change: saved-view-009 is no Saved View",
            "invalid change: the scale of a Saved View must be a number above 0",
            "invalid change: nothing of saved-view-001 is unsaved",
        ]
    );
    let state = orchestrator.project_state().unwrap();
    assert_eq!(settings(&state), (50.0, 50.0, false));
    assert_eq!(changed_files(folder.path()), NONE);
}

#[test]
fn renaming_a_saved_view_is_one_undo_step_and_keeps_what_is_unsaved() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = with_saved_view(&user_data, &folder);
    orchestrator
        .change_saved_view("saved-view-001", &[scale(20.0)])
        .unwrap();

    let renamed = orchestrator
        .rename_saved_view("saved-view-001", "Bad")
        .unwrap();

    assert_accepted(&renamed);
    assert_eq!(names(&renamed.state), ["saved-view-001 Bad"]);
    assert_eq!(settings(&renamed.state), (50.0, 20.0, true));
    assert_eq!(renamed.state.undo.as_deref(), Some("Saved View umbenennen"));
    assert_eq!(
        changed_files(folder.path()),
        ["saved-views/saved-view-001.json"]
    );
    let changes = orchestrator.working_changes().unwrap();
    assert_eq!(changes.entries.len(), 1);
    assert_eq!(changes.entries[0].name, "Saved View Bad");
    assert_eq!(changes.entries[0].operation, ChangeOperation::Updated);

    let undone = orchestrator.undo().unwrap();

    assert_accepted(&undone);
    assert_eq!(names(&undone.state), ["saved-view-001 Umbau"]);
    assert_eq!(settings(&undone.state), (50.0, 20.0, true));
    assert_eq!(changed_files(folder.path()), NONE);
}

#[test]
fn a_duplicate_has_its_own_id_and_name_and_the_saved_settings_and_undo_takes_it_back() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = with_saved_view(&user_data, &folder);
    orchestrator
        .change_saved_view("saved-view-001", &[scale(20.0)])
        .unwrap();

    let duplicated = orchestrator.duplicate_saved_view("saved-view-001").unwrap();

    assert_accepted(&duplicated);
    assert_eq!(
        names(&duplicated.state),
        ["saved-view-001 Umbau", "saved-view-002 Umbau Kopie"]
    );
    let copy = &duplicated.state.saved_views[1];
    assert_eq!(copy.view_id.as_deref(), Some("view-001"));
    assert_eq!((copy.saved.scale, copy.unsaved), (50.0, false));
    assert_eq!(settings(&duplicated.state), (50.0, 20.0, true));
    assert_eq!(
        duplicated.state.undo.as_deref(),
        Some("Saved View duplizieren")
    );
    let [created] = duplicated.entries.as_slice() else {
        panic!("one Change Entry expected: {:?}", duplicated.entries);
    };
    assert_eq!(
        (created.entity_id.as_str(), created.operation),
        ("saved-view-002", ChangeOperation::Created)
    );

    let undone = orchestrator.undo().unwrap();

    assert_accepted(&undone);
    assert_eq!(names(&undone.state), ["saved-view-001 Umbau"]);
}

#[test]
fn deleting_a_saved_view_forgets_what_is_unsaved_and_undo_brings_it_back_as_saved() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = with_saved_view(&user_data, &folder);
    orchestrator
        .change_saved_view("saved-view-001", &[scale(20.0)])
        .unwrap();

    let deleted = orchestrator.delete_saved_view("saved-view-001").unwrap();

    assert_accepted(&deleted);
    assert_eq!(deleted.state.saved_views, []);
    assert_eq!(deleted.state.undo.as_deref(), Some("Saved View löschen"));
    assert_eq!(
        changed_files(folder.path()),
        ["saved-views/saved-view-001.json"]
    );
    let changes = orchestrator.working_changes().unwrap();
    assert_eq!(changes.entries.len(), 1);
    assert_eq!(changes.entries[0].operation, ChangeOperation::Deleted);

    let undone = orchestrator.undo().unwrap();

    assert_accepted(&undone);
    assert_eq!(settings(&undone.state), (50.0, 50.0, false));
    assert_eq!(changed_files(folder.path()), NONE);
    let redone = orchestrator.redo().unwrap();
    assert_eq!(redone.state.saved_views, []);
}

#[test]
fn deleted_on_a_branch_a_saved_view_stays_on_the_other() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = with_saved_view(&user_data, &folder);
    orchestrator.create_branch("variante", Some("VA")).unwrap();
    orchestrator.duplicate_saved_view("saved-view-001").unwrap();
    let deleted = orchestrator.delete_saved_view("saved-view-001").unwrap();
    let [copy] = deleted.state.saved_views.as_slice() else {
        panic!("the copy expected: {:?}", deleted.state.saved_views);
    };
    assert!(copy.id.starts_with("saved-view~"), "{}", copy.id);
    orchestrator.model_commit("Variante", "").unwrap();

    let switched = orchestrator.switch_branch("main", None).unwrap();

    assert_eq!(names(&switched), ["saved-view-001 Umbau"]);
}

/// A Saved View of a branch gets its Main ID when `main` gets it, and the branch when it is updated
/// (#579): open, it stays open, and what is unsaved of it stays unsaved, there and back.
#[test]
fn a_saved_view_with_another_id_after_a_merge_stays_open_with_what_is_unsaved_of_it() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = with_saved_view(&user_data, &folder);
    let branch_id = saved_view_on_a_branch(&mut orchestrator);
    orchestrator.switch_branch("main", None).unwrap();
    merge_all(&mut orchestrator, "variante");
    let on_branch = orchestrator.switch_branch("variante", None).unwrap();
    assert_eq!(on_branch.saved_views[1].id, branch_id, "not updated yet");
    orchestrator.open_saved_view(&branch_id).unwrap();
    orchestrator
        .change_saved_view(&branch_id, &[scale(10.0)])
        .unwrap();
    orchestrator.remember_view_branch(&branch_id, "main");

    let on_branches = |orchestrator: &Orchestrator| -> Vec<String> {
        orchestrator.view_branches().into_keys().collect()
    };
    let shown = |state: &ProjectState| {
        let open: Vec<_> = state
            .view_scenes
            .iter()
            .map(|s| s.view_id.clone())
            .collect();
        let unsaved = state.saved_views.iter().filter(|view| view.unsaved);
        let unsaved: Vec<_> = unsaved.map(|v| (v.id.clone(), v.shown.scale)).collect();
        (open, unsaved)
    };
    let as_open = |id: &str| (vec![id.to_string()], vec![(id.to_string(), 10.0)]);
    let on_main = orchestrator.switch_branch("main", None).unwrap();
    assert_eq!(shown(&on_main), as_open("saved-view-002"));
    assert_eq!(on_branches(&orchestrator), ["saved-view-002"]);
    let back = orchestrator.switch_branch("variante", None).unwrap();
    assert_eq!(shown(&back), as_open(&branch_id));
    assert_eq!(on_branches(&orchestrator), std::slice::from_ref(&branch_id));

    merge_all(&mut orchestrator, "main");

    let updated = orchestrator.project_state().unwrap();
    assert_eq!(shown(&updated), as_open("saved-view-002"));
    assert_eq!(on_branches(&orchestrator), ["saved-view-002"]);
    assert_eq!(updated.moved_ids, [], "an alias tells it");
}

/// Before a switch (#579): only a Saved View with something unsaved counts, and only if the other
/// state does not have it under another ID either.
#[test]
fn what_a_switch_would_lose_is_unsaved_in_a_saved_view_the_other_state_lacks() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = with_saved_view(&user_data, &folder);
    let branch_id = saved_view_on_a_branch(&mut orchestrator);
    let lost_on_main = |orchestrator: &mut Orchestrator| {
        let branches = orchestrator.branches().unwrap();
        let main = branches.iter().find(|branch| branch.name == "main");
        let commit_id = main.unwrap().commit_id.clone().unwrap();
        orchestrator.unsaved_lost_at_commit(&commit_id).unwrap()
    };
    orchestrator
        .change_saved_view("saved-view-001", &[scale(20.0)])
        .unwrap();
    assert_eq!(lost_on_main(&mut orchestrator), NONE);
    orchestrator
        .change_saved_view(&branch_id, &[scale(10.0)])
        .unwrap();
    assert_eq!(
        lost_on_main(&mut orchestrator),
        std::slice::from_ref(&branch_id)
    );

    let on_main = orchestrator.switch_branch("main", None).unwrap();
    assert_eq!(settings(&on_main), (50.0, 20.0, true));
    merge_all(&mut orchestrator, "variante");
    orchestrator.switch_branch("variante", None).unwrap();
    orchestrator
        .change_saved_view(&branch_id, &[scale(10.0)])
        .unwrap();

    assert_eq!(
        lost_on_main(&mut orchestrator),
        NONE,
        "there it has its Main ID"
    );
}

/// The branch `variante` of the open project with a Saved View „Variante“ of its own in its last
/// commit; gives the ID of that.
fn saved_view_on_a_branch(orchestrator: &mut Orchestrator) -> String {
    orchestrator.create_branch("variante", Some("VA")).unwrap();
    let created = orchestrator
        .create_saved_view(&saved_view("view-001", "Variante", 100.0))
        .unwrap();
    assert_accepted(&created);
    orchestrator.model_commit("Variante", "").unwrap();
    let id = created.state.saved_views[1].id.clone();
    assert!(id.starts_with("saved-view~VA-"), "{id}");
    id
}

/// Merges `source` into the current branch, every entry kept and taken.
fn merge_all(orchestrator: &mut Orchestrator, source: &str) {
    orchestrator.merge_start(source).unwrap();
    orchestrator.merge_keep_all().unwrap();
    orchestrator.merge_take_all_without_conflict().unwrap();
    orchestrator.merge_finish().unwrap();
}

#[test]
fn a_view_is_neither_renamed_nor_duplicated_nor_deleted_as_a_saved_view() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    assert!(matches!(
        support::orchestrator(&user_data).delete_saved_view("saved-view-001"),
        Err(OrchestratorError::NoOpenProject)
    ));
    let mut orchestrator = with_saved_view(&user_data, &folder);

    let errors = [
        orchestrator
            .rename_saved_view("view-001", "Bad")
            .unwrap_err(),
        orchestrator.duplicate_saved_view("view-001").unwrap_err(),
        orchestrator.delete_saved_view("view-001").unwrap_err(),
    ];

    for error in errors {
        assert_eq!(
            error.to_string(),
            "invalid change: view-001 is no Saved View"
        );
    }
    assert_eq!(changed_files(folder.path()), NONE);
}

/// ID and name of each Saved View of `state`.
fn names(state: &ProjectState) -> Vec<String> {
    state
        .saved_views
        .iter()
        .map(|saved_view| format!("{} {}", saved_view.id, saved_view.name))
        .collect()
}

#[test]
fn a_region_is_unsaved_until_it_is_saved_and_the_same_after_the_project_is_opened_again() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = with_saved_view(&user_data, &folder);
    let region = region_of(2.5, -1.25, 7.5);

    let taken = orchestrator
        .change_saved_view(
            "saved-view-001",
            &[SavedViewSetting::Region { value: region }],
        )
        .unwrap();

    assert_eq!(regions(&taken), (None, region, true));
    assert_eq!(changed_files(folder.path()), NONE);

    let saved = orchestrator.save_saved_view("saved-view-001").unwrap();

    assert_accepted(&saved);
    assert_eq!(regions(&saved.state), (region, region, false));
    assert_eq!(saved.state.undo.as_deref(), Some("Saved View speichern"));
    assert_eq!(
        changed_files(folder.path()),
        ["saved-views/saved-view-001.json"]
    );
    drop(orchestrator);
    let mut again = support::orchestrator(&user_data);
    let reopened = again.open_project(folder.path()).unwrap();
    assert_eq!(regions(&reopened), (region, region, false));

    // Another one taken and reset; then the whole View again, saved and undone.
    let set = |value| [SavedViewSetting::Region { value }];
    let other = region_of(0.0, 0.0, 3.0);
    let changed = again
        .change_saved_view("saved-view-001", &set(other))
        .unwrap();
    assert_eq!(regions(&changed), (region, other, true));
    let reset = again.reset_saved_view("saved-view-001").unwrap();
    assert_eq!(regions(&reset), (region, region, false));
    again
        .change_saved_view("saved-view-001", &set(None))
        .unwrap();
    let whole = again.save_saved_view("saved-view-001").unwrap();
    assert_eq!(regions(&whole.state), (None, None, false));
    let undone = again.undo().unwrap();
    assert_eq!(regions(&undone.state), (region, region, false));
}

#[test]
fn a_new_saved_view_keeps_the_region_of_the_plan_shown() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = new_project(&user_data, &folder);
    let region = region_of(4.0, 3.0, 12.0);

    let created = orchestrator
        .create_saved_view(&NewSavedView {
            region,
            ..saved_view("view-001", "Bad", 20.0)
        })
        .unwrap();

    assert_accepted(&created);
    assert_eq!(regions(&created.state), (region, region, false));
}

#[test]
fn a_width_of_0_is_refused_a_validation_error_in_a_file_and_a_floor_plan_view_has_no_region() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = with_saved_view(&user_data, &folder);
    let set = |width| {
        [SavedViewSetting::Region {
            value: region_of(0.0, 0.0, width),
        }]
    };

    let errors = [
        orchestrator
            .change_saved_view("saved-view-001", &set(0.0))
            .unwrap_err(),
        orchestrator
            .change_saved_view("view-001", &set(4.0))
            .unwrap_err(),
    ]
    .map(|error| error.to_string());

    assert_eq!(
        errors,
        [
            "invalid change: the region of a Saved View must have a center and a width above 0",
            "invalid change: view-001 is no Saved View",
        ]
    );
    assert_eq!(
        regions(&orchestrator.project_state().unwrap()),
        (None, None, false)
    );
    drop(orchestrator);
    for width in ["0", "-3"] {
        folder.write(
            "saved-views/saved-view-001.json",
            format!(
                r#"{{"id":"saved-view-001","recordSchemaVersion":1,"type":"savedView","name":"Umbau","viewRef":"view-001","scale":50,"region":{{"center":[0,0],"width":{width}}}}}"#
            ),
        );
        let state = support::orchestrator(&user_data)
            .open_project(folder.path())
            .unwrap();
        let errors = state
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.severity == DiagnosticSeverity::Error)
            .map(|diagnostic| diagnostic.message.as_str())
            .collect::<Vec<_>>();
        assert_eq!(
            errors,
            ["Saved View saved-view-001 region must have a center [x, y] and a width above 0"]
        );
    }
}

fn region_of(x: f64, y: f64, width: f64) -> Option<ViewRegion> {
    Some(ViewRegion {
        center: [x, y],
        width,
    })
}

/// The region saved and shown of the first Saved View of `state`, and whether it is unsaved.
fn regions(state: &ProjectState) -> (Option<ViewRegion>, Option<ViewRegion>, bool) {
    let saved_view = &state.saved_views[0];
    (
        saved_view.saved.region,
        saved_view.shown.region,
        saved_view.unsaved,
    )
}

/// The scale saved and shown of the first Saved View of `state`, and whether it is unsaved.
fn settings(state: &ProjectState) -> (f64, f64, bool) {
    let saved_view = &state.saved_views[0];
    (
        saved_view.saved.scale,
        saved_view.shown.scale,
        saved_view.unsaved,
    )
}

/// The settings of a Saved View with a scale and otherwise the standards.
fn as_saved(scale: f64) -> SavedViewSettings {
    SavedViewSettings {
        scale,
        region: None,
        combinations: Vec::new(),
        override_rules: Vec::new(),
        own: Vec::new(),
        display_style: Default::default(),
    }
}

fn scale(value: f64) -> SavedViewSetting {
    SavedViewSetting::Scale { value }
}

/// Musterhaus with the Saved View „Umbau“ at 1:50 in its last Model Commit.
fn with_saved_view(user_data: &UserDataFolder, folder: &ProjectFixture) -> Orchestrator {
    let mut orchestrator = new_project(user_data, folder);
    orchestrator
        .create_saved_view(&saved_view("view-001", "Umbau", 50.0))
        .unwrap();
    orchestrator.model_commit("Start", "").unwrap();
    orchestrator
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
        region: None,
        combinations: Vec::new(),
        override_rules: Vec::new(),
        own_of: None,
        display_style: Default::default(),
    }
}

fn new_project(user_data: &UserDataFolder, folder: &ProjectFixture) -> Orchestrator {
    hide_machine_git_configuration();
    let mut orchestrator = support::orchestrator(user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    orchestrator
}
