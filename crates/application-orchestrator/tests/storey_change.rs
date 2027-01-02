//! „Geschosse ändern“ on the open project, at Seam B (ADR 0001): through the Project Kernel,
//! with a fake geometry engine.

use application_orchestrator::{
    ChangeResult, ChangeStatus, Orchestrator, ProjectState, ProjectStorey, ProjectView, StoreyEntry,
};

mod support;
use support::{FakeEngine, UserDataFolder, geometry_of, orchestrator_with, scene_walls};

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
    assert_eq!(result.state.undo.as_deref(), Some("Geschosse ändern"));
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
    assert_eq!(result.state.undo, None);
    assert_eq!(result.state.redo.as_deref(), Some("Geschosse ändern"));
}

#[test]
fn a_wall_bound_to_a_top_storey_grows_with_its_new_elevation_and_only_it_is_built_again() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    // wall-001 on the ground storey reaches up to 0.2 m below the upper storey.
    project.write(
        "objects/wall-001/object.json",
        r#"{
  "id": "wall-001",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "layerRef": "layer-001",
  "references": { "baseStorey": "storey-ground", "topStorey": "storey-upper" },
  "placement": { "coordinateFrame": "project", "axis": [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]] },
  "parameters": { "thickness": 0.24, "topOffset": -0.2 }
}
"#,
    );
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();
    assert_eq!(opened.diagnostics, []);
    assert_eq!(top_of(&orchestrator, &opened, "wall-001"), Some(2.8));
    let built_on_open = engine.built_walls().len();

    // Only the elevation of the upper storey changes; its walls follow it.
    let result = orchestrator
        .change_storeys(&[
            storey(Some("storey-ground"), "Ground Storey", 0.0, 3.5),
            storey(Some("storey-upper"), "Upper Storey", 3.5, 3.0),
        ])
        .unwrap();

    assert_accepted(&result);
    assert_eq!(top_of(&orchestrator, &result.state, "wall-001"), Some(3.3));
    let mut rebuilt = engine.built_walls()[built_on_open..].to_vec();
    rebuilt.sort();
    assert_eq!(
        rebuilt,
        ["wall-001", "wall-002"],
        "wall-003 on the ground storey without Top Storey stays"
    );
}

#[test]
fn a_storey_and_its_floor_plan_view_come_and_go_in_one_undo_step() {
    let user_data = UserDataFolder::new();
    let folder = support::ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let ground = || storey(Some("storey-ground"), "Erdgeschoss", 0.0, 3.0);
    let ground_view = floor_plan_view("view-001", "Erdgeschoss", "storey-ground");
    let upper_view = floor_plan_view("view-002", "Obergeschoss", "storey-001");
    let file = folder.path().join("views/view-002/view.json");

    let created = orchestrator.create_project(folder.path()).unwrap();
    assert_eq!(created.views, std::slice::from_ref(&ground_view));

    let added = orchestrator
        .change_storeys(&[ground(), storey(None, "Obergeschoss", 3.0, 3.0)])
        .unwrap();
    assert_accepted(&added);
    assert_eq!(added.state.views, [ground_view.clone(), upper_view.clone()]);
    assert_eq!(added.state.undo_steps, ["Geschosse ändern"]);
    let undone = undo(&mut orchestrator);
    assert_eq!(undone.views, std::slice::from_ref(&ground_view));
    assert_eq!(undone.storeys.len(), 1);
    assert!(!file.exists());
    orchestrator.redo().unwrap();

    // Its annotations go with the View and come back with it.
    let annotation = "views/view-002/annotations/annotation-001.json";
    let text = r#"{"id":"annotation-001","recordSchemaVersion":1,"type":"annotationObject","annotationType":"text","references":{"viewRef":"view-002"}}"#;
    folder.write(annotation, text);
    orchestrator.open_project(folder.path()).unwrap();
    let deleted = orchestrator.change_storeys(&[ground()]).unwrap();
    assert_accepted(&deleted);
    assert_eq!(deleted.state.views, std::slice::from_ref(&ground_view));
    assert_eq!(deleted.state.diagnostics, []);
    assert!(!folder.path().join("views/view-002").exists());
    assert_eq!(deleted.state.undo_steps, ["Geschosse ändern"]);

    let restored = undo(&mut orchestrator);
    assert_eq!(restored.views, [ground_view, upper_view]);
    assert_eq!(restored.storeys.len(), 2);
    assert_eq!(restored.diagnostics, []);
    assert!(file.is_file());
    assert_eq!(
        std::fs::read_to_string(folder.path().join(annotation)).unwrap(),
        text
    );
}

/// The state after Rückgängig.
fn undo(orchestrator: &mut Orchestrator) -> ProjectState {
    let result = orchestrator.undo().unwrap();
    assert_accepted(&result);
    result.state
}

fn floor_plan_view(id: &str, name: &str, storey_id: &str) -> ProjectView {
    ProjectView {
        id: id.to_string(),
        view_type: "floorPlan".to_string(),
        name: name.to_string(),
        storey_id: Some(storey_id.to_string()),
        shown: None,
    }
}

/// The highest z of the meshes of the wall `entity_id` in `state`, which `orchestrator`
/// answered, rounded to 1e-6 m.
fn top_of(orchestrator: &Orchestrator, state: &ProjectState, entity_id: &str) -> Option<f64> {
    let store = orchestrator.mesh_store();
    state
        .scenes
        .iter()
        .flat_map(|scene| &scene.meshes)
        .filter(|mesh| mesh.entity_id == entity_id)
        .flat_map(|mesh| geometry_of(&store, mesh).positions.clone())
        .skip(2)
        .step_by(3)
        .map(f64::from)
        .reduce(f64::max)
        .map(|z| (z * 1e6).round() / 1e6)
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
        shown: None,
    }
}
