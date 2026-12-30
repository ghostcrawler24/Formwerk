//! „Verschieben“ in the open project, at Seam B (ADR 0001): the orchestrator passes the
//! move on to the Project Kernel, keeps it as the Undo Step „Verschieben“ and reloads the
//! scenes.

use application_orchestrator::{ChangeStatus, Orchestrator, ProjectState, SceneMesh};

mod support;
use support::{FakeEngine, UserDataFolder, geometry_of, orchestrator_with};

#[test]
fn a_moved_wall_moves_in_the_scene_of_its_storey_and_rueckgaengig_brings_it_back() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();
    let built_on_opening = engine.built_walls();
    // wall-003 runs on the ground Storey from (4, 0) to (4, 3).
    assert_eq!(
        positions_of(&orchestrator, &opened, "wall-003"),
        [4.0, 0.0, 0.0, 4.0, 3.0, 0.0, 4.0, 3.0, 2.8]
    );

    let moved = orchestrator
        .move_objects(&["wall-003".to_string()], [1.5, -0.25])
        .unwrap();

    assert_eq!(moved.status, ChangeStatus::Accepted, "{:?}", moved.message);
    assert_eq!(moved.state.undo.as_deref(), Some("Verschieben"));
    assert_eq!(
        positions_of(&orchestrator, &moved.state, "wall-003"),
        [5.5, -0.25, 0.0, 5.5, 2.75, 0.0, 5.5, 2.75, 2.8]
    );
    assert_eq!(
        mesh_of(&moved.state, "wall-001"),
        mesh_of(&opened, "wall-001")
    );
    assert_eq!(
        engine.built_walls()[built_on_opening.len()..],
        ["wall-003"],
        "only the moved wall goes to the engine again"
    );

    let undone = orchestrator.undo().unwrap();

    assert_eq!(undone.status, ChangeStatus::Accepted);
    assert_eq!(
        (undone.state.undo.as_deref(), undone.state.redo.as_deref()),
        (None, Some("Verschieben"))
    );
    assert_eq!(
        undone.state.scenes, opened.scenes,
        "wall-003 is back where it was"
    );
}

#[test]
fn a_blocked_move_names_the_kernels_errors_and_is_no_undo_step() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();

    let blocked = orchestrator
        .move_objects(&["wall-001".to_string()], [f64::NAN, 0.0])
        .unwrap();

    assert_eq!(blocked.status, ChangeStatus::Blocked);
    let message = blocked.message.unwrap();
    assert!(
        message.starts_with("Die Bauteile wurden nicht verschoben: "),
        "{message}"
    );
    assert_eq!(blocked.state, opened);
}

/// The display mesh of `entity_id` in the scenes of `state`.
fn mesh_of<'a>(state: &'a ProjectState, entity_id: &str) -> &'a SceneMesh {
    state
        .scenes
        .iter()
        .flat_map(|scene| &scene.meshes)
        .find(|mesh| mesh.entity_id == entity_id)
        .unwrap_or_else(|| panic!("no mesh of {entity_id}"))
}

/// The vertex positions of the mesh of `entity_id` in `state`, which `orchestrator` answered.
fn positions_of(orchestrator: &Orchestrator, state: &ProjectState, entity_id: &str) -> Vec<f32> {
    let geometry = geometry_of(&orchestrator.mesh_store(), mesh_of(state, entity_id));
    geometry.positions.clone()
}
