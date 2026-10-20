//! „Geschosse ändern“ on the open project, at Seam B (ADR 0001): through the Project Kernel,
//! with a fake geometry engine.

use application_orchestrator::{
    ChangeResult, ChangeStatus, ProjectState, ProjectStorey, StoreyEntry,
};

mod support;
use support::{FakeEngine, UserDataFolder, orchestrator_with};

/// An entry of the new list: an existing Storey with its ID, a new one with `None`.
fn storey(id: Option<&str>, name: &str, elevation: f64, height: f64) -> StoreyEntry {
    StoreyEntry {
        id: id.map(str::to_string),
        name: name.to_string(),
        elevation,
        height,
    }
}

/// The list of the fixture `valid-two-storeys` with „Neues Geschoss“ inserted above the
/// ground storey: the upper storey moves up by its storey height of 3 m and gets the free
/// height of the top Storey, 2.5 m.
fn inserted_above_ground() -> Vec<StoreyEntry> {
    vec![
        storey(Some("storey-ground"), "Ground Storey", 0.0, 3.0),
        storey(None, "Neues Geschoss", 3.0, 3.0),
        storey(Some("storey-upper"), "Upper Storey", 6.0, 2.5),
    ]
}

#[test]
fn the_state_holds_the_height_of_each_storey_derived_where_storeys_json_has_none() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("minimal-valid-project");
    // As in a project from before Storey heights, but for the top Storey.
    project.write(
        "storeys.json",
        r#"{
  "recordSchemaVersion": 1,
  "type": "storeyCollection",
  "storeys": [
    {"id": "storey-001", "name": "Untergeschoss", "elevation": -2.5},
    {"id": "storey-ground", "name": "Ground Storey", "elevation": 0.0},
    {"id": "storey-002", "name": "Obergeschoss", "elevation": 2.8, "height": 4.5}
  ]
}
"#,
    );
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);

    let state = orchestrator.open_project(project.path()).unwrap();

    assert_eq!(state.diagnostics, []);
    assert_eq!(
        state.storeys,
        [
            project_storey("storey-001", "Untergeschoss", -2.5, 2.5),
            project_storey("storey-ground", "Ground Storey", 0.0, 2.8),
            project_storey("storey-002", "Obergeschoss", 2.8, 4.5),
        ]
    );
}

#[test]
fn after_a_storey_change_the_state_holds_the_new_storeys_with_scenes_and_only_moved_walls_are_built_again()
 {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    let built_on_open = engine.built_walls().len();

    let result = orchestrator
        .change_storeys(&inserted_above_ground())
        .unwrap();

    assert_accepted(&result);
    assert_eq!(
        result.state.storeys,
        [
            project_storey("storey-ground", "Ground Storey", 0.0, 3.0),
            project_storey("storey-001", "Neues Geschoss", 3.0, 3.0),
            project_storey("storey-upper", "Upper Storey", 6.0, 2.5),
        ]
    );
    assert_eq!(
        scene_walls(&result.state),
        [
            ("storey-ground", vec!["wall-001", "wall-003"]),
            ("storey-001", vec![]),
            ("storey-upper", vec!["wall-002"]),
        ]
    );
    assert_eq!(
        engine.built_walls()[built_on_open..],
        ["wall-002"],
        "only wall-002 moved up with its storey"
    );
    assert_eq!(
        result.state.undo_steps.first().map(String::as_str),
        Some("Geschosse ändern")
    );
    assert_eq!(result.state.redo, None);
}

#[test]
fn a_storey_change_the_kernel_blocks_names_its_errors_and_is_no_undo_step() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();

    // storey-upper still holds wall-002.
    let result = orchestrator
        .change_storeys(&[storey(Some("storey-ground"), "Ground Storey", 0.0, 3.0)])
        .unwrap();

    assert_eq!(result.status, ChangeStatus::Blocked);
    assert_eq!(
        result.message.as_deref(),
        Some(
            "Die Geschosse wurden nicht geändert: baseStorey references missing Storey storey-upper."
        )
    );
    assert_eq!(result.state, opened);
}

#[test]
fn a_storey_change_without_a_difference_is_no_undo_step_and_keeps_wiederholen() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    // With the heights, which the kernel would otherwise write with the first change.
    project.write(
        "storeys.json",
        r#"{
  "recordSchemaVersion": 1,
  "type": "storeyCollection",
  "storeys": [
    {"id": "storey-ground", "name": "Ground Storey", "elevation": 0.0, "height": 3.0},
    {"id": "storey-upper", "name": "Upper Storey", "elevation": 3.0, "height": 3.0}
  ]
}
"#,
    );
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator
        .change_storeys(&inserted_above_ground())
        .unwrap();
    let undone = orchestrator.undo().unwrap();
    assert_accepted(&undone);
    assert_eq!(undone.state.redo.as_deref(), Some("Geschosse ändern"));

    let result = orchestrator
        .change_storeys(&[
            storey(Some("storey-ground"), "Ground Storey", 0.0, 3.0),
            storey(Some("storey-upper"), "Upper Storey", 3.0, 3.0),
        ])
        .unwrap();

    assert_accepted(&result);
    assert!(result.state.undo_steps.is_empty());
    assert_eq!(result.state.redo.as_deref(), Some("Geschosse ändern"));
}

fn assert_accepted(result: &ChangeResult) {
    assert_eq!(
        result.status,
        ChangeStatus::Accepted,
        "{:?}",
        result.message
    );
}

fn project_storey(id: &str, name: &str, elevation: f64, height: f64) -> ProjectStorey {
    ProjectStorey {
        id: id.to_string(),
        name: name.to_string(),
        elevation,
        height,
    }
}

/// The walls in the scene of each Storey, by the Storey's ID.
fn scene_walls(state: &ProjectState) -> Vec<(&str, Vec<&str>)> {
    state
        .scenes
        .iter()
        .map(|scene| {
            (
                scene.storey_id.as_str(),
                scene
                    .meshes
                    .iter()
                    .map(|mesh| mesh.entity_id.as_str())
                    .collect(),
            )
        })
        .collect()
}
