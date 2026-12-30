//! „Spiegeln“ in the open project, at Seam B (ADR 0001): the orchestrator passes the
//! transformation on to the Project Kernel, keeps it as the Undo Step „Spiegeln“ and reloads
//! the scenes (#145).

use application_orchestrator::{
    ChangeOperation, ChangeStatus, ObjectTransform, Orchestrator, ProjectState, SceneMesh,
    Transformation,
};

mod support;
use support::{FakeEngine, UserDataFolder, geometry_of, orchestrator_with};

/// „Spiegeln“ of `entity_ids` at the axis through `from` and `to`, without copies.
fn mirroring(entity_ids: &[&str], from: [f64; 2], to: [f64; 2]) -> ObjectTransform {
    ObjectTransform {
        entity_ids: entity_ids.iter().map(|id| id.to_string()).collect(),
        transformation: Transformation::Mirror { axis: [from, to] },
        copies: 0,
    }
}

#[test]
fn a_mirrored_wall_lies_mirrored_in_the_scene_as_the_undo_step_spiegeln_and_rueckgaengig_brings_it_back()
 {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();

    // wall-003 runs on the ground Storey from (4, 0) to (4, 3); mirrored at x = 5 it runs
    // from (6, 3) to (6, 0), start and end swapped.
    let mirrored = orchestrator
        .transform_objects(&mirroring(&["wall-003"], [5.0, 0.0], [5.0, 1.0]))
        .unwrap();

    assert_eq!(
        mirrored.status,
        ChangeStatus::Accepted,
        "{:?}",
        mirrored.message
    );
    assert_eq!(mirrored.state.undo.as_deref(), Some("Spiegeln"));
    assert_eq!(
        positions_of(&orchestrator, &mirrored.state, "wall-003"),
        [6.0, 3.0, 0.0, 6.0, 0.0, 0.0, 6.0, 0.0, 2.8]
    );
    assert_eq!(
        mirrored
            .entries
            .iter()
            .map(|entry| (entry.entity_id.as_str(), entry.operation))
            .collect::<Vec<_>>(),
        [("wall-003", ChangeOperation::Updated)]
    );

    let undone = orchestrator.undo().unwrap();

    assert_eq!(
        (undone.state.undo.as_deref(), undone.state.redo.as_deref()),
        (None, Some("Spiegeln"))
    );
    assert_eq!(undone.state.scenes, opened.scenes);
}

#[test]
fn a_blocked_mirroring_names_the_kernels_errors_and_is_no_undo_step() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();

    let blocked = orchestrator
        .transform_objects(&mirroring(&["wall-001"], [0.0, 0.0], [f64::NAN, 1.0]))
        .unwrap();

    assert_eq!(blocked.status, ChangeStatus::Blocked);
    let message = blocked.message.unwrap();
    assert!(
        message.starts_with("Die Bauteile wurden nicht gespiegelt: "),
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
