//! The Compare Mode of a floor plan (#386), at Seam B (ADR 0001): with a temporary project
//! folder, the real Project Kernel and real libgit2. The orchestrator compares the open
//! project with the last commit of the current branch: the Change Summary per component and
//! parameter, and the mark of every component on the Storey (added, deleted, changed), what
//! was deleted and the old state of what was changed drawn from the commit. Like `merge.rs`,
//! this test program hides the machine's Git configuration and sets the author in each
//! repository.

use application_orchestrator::{
    ChangeOperation, CompareMark, CompareMarkChange, CompareModelScene, CompareScene, NewWindow,
    OpeningAnchor, Orchestrator, ParameterSetting, ParameterValue, RenovationFilter, WallSide,
};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, hide_machine_git_configuration,
    set_test_author, wall_from,
};

#[test]
fn the_compare_mode_marks_the_working_changes_against_the_last_commit_and_follows_each_change() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let (mut orchestrator, commit) = committed_walls(&user_data, &folder);
    // wall-001 higher, wall-002 deleted with its window, wall-004 new.
    assert_accepted(
        &orchestrator
            .change_object_parameters(
                &["wall-001".to_string()],
                &[ParameterSetting::number("height", 3.0)],
            )
            .unwrap(),
    );
    assert_accepted(
        &orchestrator
            .delete_objects(&["wall-002".to_string()])
            .unwrap(),
    );
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 9.0], [4.0, 9.0]))
            .unwrap(),
    );

    let compared = orchestrator.compare_scene("storey-ground").unwrap();

    assert_eq!(compared.base_commit_id.as_deref(), Some(commit.as_str()));
    assert_eq!(
        changes(&compared),
        [
            ("wall-001", ChangeOperation::Updated),
            ("wall-004", ChangeOperation::Created),
            ("wall-002", ChangeOperation::Deleted),
        ]
    );
    assert_eq!(
        marks(&compared),
        [
            mark("wall-001", CompareMarkChange::Changed),
            mark("wall-004", CompareMarkChange::Added),
            mark("wall-002", CompareMarkChange::Deleted),
            mark("window-001", CompareMarkChange::Deleted),
        ]
    );
    // From the commit: the old state of wall-001 and what was deleted; wall-003 is unchanged.
    assert_eq!(from_base(&compared), ["wall-001", "wall-002", "window-001"]);
    assert_eq!(
        outlined_from_base(&compared),
        ["wall-001", "wall-002", "window-001"]
    );

    // Drawing on, the next comparison has the new change too.
    assert_accepted(
        &orchestrator
            .delete_objects(&["wall-003".to_string()])
            .unwrap(),
    );
    let compared = orchestrator.compare_scene("storey-ground").unwrap();
    assert_eq!(
        marks(&compared),
        [
            mark("wall-001", CompareMarkChange::Changed),
            mark("wall-004", CompareMarkChange::Added),
            mark("wall-002", CompareMarkChange::Deleted),
            mark("window-001", CompareMarkChange::Deleted),
            mark("wall-003", CompareMarkChange::Deleted),
        ]
    );
    assert_eq!(
        from_base(&compared),
        ["wall-001", "wall-002", "wall-003", "window-001"]
    );
}

#[test]
fn what_the_umbau_filter_of_the_session_hides_is_hidden_in_the_commit_too() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let (mut orchestrator, _) = committed_walls(&user_data, &folder);
    // wall-001 exists, wall-002 is new; both are deleted.
    assert_accepted(
        &orchestrator
            .change_object_parameters(
                &["wall-001".to_string()],
                &[ParameterSetting {
                    key: "renovationStatus".to_string(),
                    value: Some(ParameterValue::Text("existing".to_string())),
                }],
            )
            .unwrap(),
    );
    orchestrator.model_commit("Bestand", "").unwrap();
    assert_accepted(
        &orchestrator
            .delete_objects(&["wall-001".to_string(), "wall-002".to_string()])
            .unwrap(),
    );
    orchestrator
        .choose_renovation_filter(RenovationFilter::DemolitionAndExisting)
        .unwrap();

    let compared = orchestrator.compare_scene("storey-ground").unwrap();

    // The list has every change; the floor plan only what the filter shows.
    assert_eq!(
        changes(&compared),
        [
            ("wall-001", ChangeOperation::Deleted),
            ("wall-002", ChangeOperation::Deleted),
        ]
    );
    assert_eq!(
        marks(&compared),
        [mark("wall-001", CompareMarkChange::Deleted)]
    );
    assert_eq!(from_base(&compared), ["wall-001"]);
}

#[test]
fn before_the_first_commit_everything_is_added() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = support::orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
            .unwrap(),
    );

    let compared = orchestrator.compare_scene("storey-ground").unwrap();

    assert_eq!(compared.base_commit_id, None);
    assert_eq!(
        marks(&compared),
        [mark("wall-001", CompareMarkChange::Added)]
    );
    assert!(from_base(&compared).is_empty());
}

#[test]
fn the_3d_view_marks_every_component_of_all_storeys_like_the_floor_plan() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let (mut orchestrator, commit) = committed_walls(&user_data, &folder);
    assert_accepted(
        &orchestrator
            .change_object_parameters(
                &["wall-001".to_string()],
                &[ParameterSetting::number("height", 3.0)],
            )
            .unwrap(),
    );
    assert_accepted(
        &orchestrator
            .delete_objects(&["wall-002".to_string()])
            .unwrap(),
    );
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 9.0], [4.0, 9.0]))
            .unwrap(),
    );

    let model = orchestrator.compare_model_scene().unwrap();
    let plan = orchestrator.compare_scene("storey-ground").unwrap();

    assert_eq!(model.base_commit_id.as_deref(), Some(commit.as_str()));
    // The same Change Summary and marks as the floor plan of the only Storey.
    assert_eq!(model.changes, plan.changes);
    assert_eq!(model.marks, plan.marks);
    // From the commit: the old state of wall-001 and what was deleted, in 3D too.
    assert_eq!(
        model_from_base(&model),
        ["wall-001", "wall-002", "window-001"]
    );

    // A change not committed is in the next one.
    assert_accepted(
        &orchestrator
            .delete_objects(&["wall-003".to_string()])
            .unwrap(),
    );
    let model = orchestrator.compare_model_scene().unwrap();
    assert!(
        model
            .marks
            .contains(&mark("wall-003", CompareMarkChange::Deleted))
    );
    assert_eq!(
        model_from_base(&model),
        ["wall-001", "wall-002", "wall-003", "window-001"]
    );
}

#[test]
fn before_the_first_commit_the_3d_view_adds_everything() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = support::orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
            .unwrap(),
    );

    let model = orchestrator.compare_model_scene().unwrap();

    assert_eq!(model.base_commit_id, None);
    assert_eq!(model.marks, [mark("wall-001", CompareMarkChange::Added)]);
    assert!(model.base_meshes.is_empty());
}

#[test]
fn the_compare_mode_needs_a_storey_of_the_open_project() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let (mut orchestrator, _) = committed_walls(&user_data, &folder);

    assert_eq!(
        orchestrator
            .compare_scene("storey-x")
            .unwrap_err()
            .to_string(),
        "Einen Storey „storey-x“ gibt es nicht."
    );
}

/// A new project with the walls wall-001 from (0, 0) to (4, 0), wall-002 from (0, 3) to
/// (4, 3) with the window window-001 and wall-003 from (0, 6) to (4, 6), in its first Model
/// Commit, whose ID it returns.
fn committed_walls(user_data: &UserDataFolder, folder: &ProjectFixture) -> (Orchestrator, String) {
    hide_machine_git_configuration();
    let mut orchestrator = support::orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    for (start, end) in [
        ([0.0, 0.0], [4.0, 0.0]),
        ([0.0, 3.0], [4.0, 3.0]),
        ([0.0, 6.0], [4.0, 6.0]),
    ] {
        assert_accepted(&orchestrator.create_wall(&wall_from(start, end)).unwrap());
    }
    assert_accepted(
        &orchestrator
            .create_window(&NewWindow {
                host_ref: "wall-002".to_string(),
                distance: 2.0,
                anchor: OpeningAnchor::Center,
                exterior_side: WallSide::Left,
                parameters: vec![ParameterSetting::number("width", 1.0)],
            })
            .unwrap(),
    );
    let commit = orchestrator
        .model_commit("Drei Wände", "")
        .unwrap()
        .commit_id;
    (orchestrator, commit)
}

fn mark(entity_id: &str, change: CompareMarkChange) -> CompareMark {
    CompareMark {
        entity_id: entity_id.to_string(),
        change,
    }
}

fn marks(compared: &CompareScene) -> Vec<CompareMark> {
    compared.marks.clone()
}

/// The entries of the Change Summary: ID and operation, in its order.
fn changes(compared: &CompareScene) -> Vec<(&str, ChangeOperation)> {
    compared
        .changes
        .iter()
        .map(|change| (change.entity_id.as_str(), change.operation))
        .collect()
}

/// The IDs of the components drawn from the commit, each once, in their order.
fn from_base(compared: &CompareScene) -> Vec<&str> {
    let mut ids: Vec<&str> = compared
        .base_meshes
        .iter()
        .map(|mesh| mesh.entity_id.as_str())
        .collect();
    ids.dedup();
    ids
}

/// The IDs of the components whose outlines in the floor plan come from the commit, each
/// once, in their order.
fn outlined_from_base(compared: &CompareScene) -> Vec<&str> {
    let mut ids: Vec<&str> = compared
        .base_outlines
        .iter()
        .map(|outline| outline.entity_id.as_str())
        .collect();
    ids.dedup();
    ids
}

/// The IDs of the components the 3D view draws from the commit, each once, in their order.
fn model_from_base(model: &CompareModelScene) -> Vec<&str> {
    let mut ids: Vec<&str> = model
        .base_meshes
        .iter()
        .map(|mesh| mesh.entity_id.as_str())
        .collect();
    ids.dedup();
    ids
}
