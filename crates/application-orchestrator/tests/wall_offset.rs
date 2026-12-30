//! „Versetzen“ in the open project, at Seam B (ADR 0001): the orchestrator passes the wall
//! and the distance on to the Project Kernel, keeps the change as the Undo Step
//! „Versetzen“, reports a Change Entry per wall and reloads the scenes.

use application_orchestrator::{
    ChangeOperation, ChangeStatus, Orchestrator, ProjectState, SceneMesh,
};

mod support;
use support::{FakeEngine, UserDataFolder, geometry_of, orchestrator_with};

fn ids(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| id.to_string()).collect()
}

#[test]
fn an_offset_wall_takes_its_corner_along_is_one_undo_step_versetzen_and_rueckgaengig_takes_it_back()
{
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    // wall-001 from (0, 0) to (4, 0) and wall-003 from (4, 0) to (4, 3) meet there already;
    // „Schnittpunkt“ connects them.
    let joined = orchestrator
        .join_corners(&ids(&["wall-001", "wall-003"]))
        .unwrap();
    assert_eq!(
        joined.status,
        ChangeStatus::Accepted,
        "{:?}",
        joined.message
    );

    let offset = orchestrator.offset_wall("wall-001", 0.5).unwrap();

    assert_eq!(
        offset.status,
        ChangeStatus::Accepted,
        "{:?}",
        offset.message
    );
    assert_eq!(offset.state.undo.as_deref(), Some("Versetzen"));
    assert_eq!(offset.state.undo_steps, ["Versetzen", "Schnittpunkt"]);
    assert_eq!(
        positions_of(&orchestrator, &offset.state, "wall-001"),
        [0.0, 0.5, 0.0, 4.0, 0.5, 0.0, 4.0, 0.5, 2.8]
    );
    assert_eq!(
        positions_of(&orchestrator, &offset.state, "wall-003"),
        [4.0, 0.5, 0.0, 4.0, 3.0, 0.0, 4.0, 3.0, 2.8]
    );
    let mut entries = offset
        .entries
        .iter()
        .map(|entry| (entry.entity_id.as_str(), entry.operation))
        .collect::<Vec<_>>();
    entries.sort_by_key(|entry| entry.0);
    assert_eq!(
        entries,
        [
            ("wall-001", ChangeOperation::Updated),
            ("wall-003", ChangeOperation::Updated)
        ]
    );

    let undone = orchestrator.undo().unwrap();

    assert_eq!(
        (undone.state.undo.as_deref(), undone.state.redo.as_deref()),
        (Some("Schnittpunkt"), Some("Versetzen"))
    );
    assert_eq!(undone.state.scenes, joined.state.scenes);
}

#[test]
fn an_offset_of_zero_is_no_undo_step() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();

    let offset = orchestrator.offset_wall("wall-001", 0.0).unwrap();

    assert_eq!(offset.status, ChangeStatus::Accepted);
    assert_eq!(offset.state, opened);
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

/// The vertex positions of the mesh of `entity_id` in `state`, which `orchestrator` answered.
fn positions_of(orchestrator: &Orchestrator, state: &ProjectState, entity_id: &str) -> Vec<f32> {
    let geometry = geometry_of(&orchestrator.mesh_store(), mesh_of(state, entity_id));
    geometry.positions.clone()
}
