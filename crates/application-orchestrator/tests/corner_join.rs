//! „Schnittpunkt“ (the change `JoinCorners`) in the open project, at Seam B (ADR 0001): the
//! orchestrator passes the two walls on to the Project Kernel, keeps the change as the Undo
//! Step „Schnittpunkt“ and reloads the scenes.

use application_orchestrator::{
    ChangeStatus, DiagnosticSeverity, ProjectState, SceneMesh, SceneWall, WallConnections, WallEnd,
    WallEndRef,
};

mod support;
use support::{FakeEngine, UserDataFolder, orchestrator_with};

fn ids(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| id.to_string()).collect()
}

#[test]
fn joined_walls_end_in_their_corner_connected_and_rueckgaengig_takes_it_back() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    // wall-003 then runs from (4.5, 0.5) to (4.5, 3.5), beside wall-001 from (0, 0) to (4, 0).
    let moved = orchestrator
        .move_objects(&ids(&["wall-003"]), [0.5, 0.5])
        .unwrap();
    assert_eq!(moved.status, ChangeStatus::Accepted, "{:?}", moved.message);
    let built_before = engine.built_walls().len();

    let joined = orchestrator
        .join_corners(&ids(&["wall-001", "wall-003"]))
        .unwrap();

    assert_eq!(
        joined.status,
        ChangeStatus::Accepted,
        "{:?}",
        joined.message
    );
    assert_eq!(joined.state.undo.as_deref(), Some("Schnittpunkt"));
    assert_eq!(
        mesh_of(&joined.state, "wall-001").positions,
        [0.0, 0.0, 0.0, 4.5, 0.0, 0.0, 4.5, 0.0, 2.8]
    );
    assert_eq!(
        mesh_of(&joined.state, "wall-003").positions,
        [4.5, 0.0, 0.0, 4.5, 3.5, 0.0, 4.5, 3.5, 2.8]
    );
    let end_of = |wall_id: &str, end| WallEndRef {
        wall_id: wall_id.to_string(),
        end,
    };
    assert_eq!(
        wall_of(&joined.state, "wall-001").connections,
        WallConnections {
            start: Vec::new(),
            end: vec![end_of("wall-003", WallEnd::Start)],
            ..WallConnections::default()
        }
    );
    let mut built = engine.built_walls()[built_before..].to_vec();
    built.sort();
    assert_eq!(built, ["wall-001", "wall-003"]);

    let undone = orchestrator.undo().unwrap();

    assert_eq!(undone.status, ChangeStatus::Accepted);
    assert_eq!(
        (undone.state.undo.as_deref(), undone.state.redo.as_deref()),
        (Some("Verschieben"), Some("Schnittpunkt"))
    );
    assert_eq!(undone.state.scenes, moved.state.scenes);
}

#[test]
fn a_join_after_which_a_window_no_longer_fits_goes_through_and_the_state_carries_the_warning() {
    let user_data = UserDataFolder::new();
    // wall-001 from (0, 0) to (4, 0) with a window from 1.5 to 2.5 m along it; wall-002
    // crosses it at x = 2.2, so the window no longer fits (#330).
    let project = support::fixture_project("valid-wall-hosted-opening");
    project.write(
        "objects/wall-002/object.json",
        r#"{
  "id": "wall-002",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Wand",
  "layerRef": "layer-001",
  "references": { "baseStorey": "storey-ground" },
  "placement": { "coordinateFrame": "project", "axis": [[2.2, 3.0, 0.0], [2.2, -1.0, 0.0]] },
  "parameters": { "height": 2.8, "thickness": 0.24 }
}
"#,
    );
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();

    let joined = orchestrator
        .join_corners(&ids(&["wall-001", "wall-002"]))
        .unwrap();

    assert_eq!(
        joined.status,
        ChangeStatus::Accepted,
        "{:?}",
        joined.message
    );
    assert_eq!(joined.state.undo.as_deref(), Some("Schnittpunkt"));
    let warnings = joined
        .state
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.severity == DiagnosticSeverity::Warning)
        // The door of 0.9 m of the fixture is narrow (#347), which is no subject here.
        .filter(|diagnostic| diagnostic.code.as_deref() != Some("narrowDoor"))
        .map(|diagnostic| {
            (
                diagnostic.entity_id.as_deref(),
                diagnostic.message.as_str(),
                diagnostic.code.as_deref(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        warnings,
        [(
            Some("window-001"),
            "window opening window-001 extends beyond host wall length 2.2",
            Some("openingDoesNotFit")
        )]
    );
}

/// The display mesh of `entity_id` in the scenes of `state`.
fn mesh_of<'a>(state: &'a ProjectState, entity_id: &str) -> &'a SceneMesh {
    state
        .scenes
        .iter()
        .flat_map(|scene| &scene.meshes)
        .find(|mesh| mesh.entity_id == entity_id)
        .unwrap_or_else(|| panic!("{entity_id} has no mesh"))
}

/// The wall data of `entity_id` in the scenes of `state`.
fn wall_of<'a>(state: &'a ProjectState, entity_id: &str) -> &'a SceneWall {
    state
        .scenes
        .iter()
        .flat_map(|scene| &scene.walls)
        .find(|wall| wall.entity_id == entity_id)
        .unwrap_or_else(|| panic!("{entity_id} has no wall data"))
}
