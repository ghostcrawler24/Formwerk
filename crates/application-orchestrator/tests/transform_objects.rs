//! „Drehen“ in the open project, at Seam B (ADR 0001): the orchestrator passes the
//! transformation on to the Project Kernel, keeps it as the Undo Step „Drehen“ and reloads
//! the scenes (#144).

use application_orchestrator::{
    ChangeOperation, ChangeStatus, ObjectTransform, Orchestrator, ProjectState, SceneMesh,
    Transformation,
};

mod support;
use support::{FakeEngine, UserDataFolder, geometry_of, orchestrator_with};

/// „Drehen“ of `entity_ids` about `centre` by `angle` degrees, without copies.
fn rotation(entity_ids: &[&str], centre: [f64; 2], angle: f64) -> ObjectTransform {
    ObjectTransform {
        entity_ids: entity_ids.iter().map(|id| id.to_string()).collect(),
        transformation: Transformation::Rotate { centre, angle },
        copies: 0,
    }
}

#[test]
fn a_rotated_wall_turns_in_the_scene_of_its_storey_as_the_undo_step_drehen_and_rueckgaengig_brings_it_back()
 {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();
    let built_on_opening = engine.built_walls();

    // wall-003 runs on the ground Storey from (4, 0) to (4, 3); a quarter turn about (4, 0).
    let rotated = orchestrator
        .transform_objects(&rotation(&["wall-003"], [4.0, 0.0], 90.0))
        .unwrap();

    assert_eq!(
        rotated.status,
        ChangeStatus::Accepted,
        "{:?}",
        rotated.message
    );
    assert_eq!(rotated.state.undo.as_deref(), Some("Drehen"));
    assert_eq!(
        positions_of(&orchestrator, &rotated.state, "wall-003"),
        [4.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 2.8]
    );
    assert_eq!(
        engine.built_walls()[built_on_opening.len()..],
        ["wall-003"],
        "only the rotated wall goes to the engine again"
    );
    assert_eq!(
        rotated
            .entries
            .iter()
            .map(|entry| (entry.entity_id.as_str(), entry.operation))
            .collect::<Vec<_>>(),
        [("wall-003", ChangeOperation::Updated)]
    );

    let undone = orchestrator.undo().unwrap();

    assert_eq!(
        (undone.state.undo.as_deref(), undone.state.redo.as_deref()),
        (None, Some("Drehen"))
    );
    assert_eq!(undone.state.scenes, opened.scenes);
}

#[test]
fn a_rotation_by_0_degrees_is_accepted_without_undo_step() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();

    let result = orchestrator
        .transform_objects(&rotation(&["wall-003"], [4.0, 0.0], 0.0))
        .unwrap();

    assert_eq!(result.status, ChangeStatus::Accepted);
    assert_eq!(result.state, opened);
    assert!(result.entries.is_empty());
}

#[test]
fn a_blocked_rotation_names_the_kernels_errors_and_is_no_undo_step() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();

    let blocked = orchestrator
        .transform_objects(&rotation(&["wall-001"], [0.0, 0.0], f64::NAN))
        .unwrap();

    assert_eq!(blocked.status, ChangeStatus::Blocked);
    let message = blocked.message.unwrap();
    assert!(
        message.starts_with("Die Bauteile wurden nicht gedreht: "),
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
