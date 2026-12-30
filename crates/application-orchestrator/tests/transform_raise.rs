//! „Erhöhen“ in the open project, at Seam B (ADR 0001): the orchestrator passes the
//! transformation on to the Project Kernel, keeps it as the Undo Step „Erhöhen“ and reloads
//! the scenes (#146).

use application_orchestrator::{
    ChangeOperation, ChangeStatus, ObjectTransform, Orchestrator, ProjectState, SceneMesh,
    Transformation,
};

mod support;
use support::{FakeEngine, UserDataFolder, geometry_of, orchestrator_with};

/// „Erhöhen“ of `entity_ids` by `difference` metres, without copies.
fn raising(entity_ids: &[&str], difference: f64) -> ObjectTransform {
    ObjectTransform {
        entity_ids: entity_ids.iter().map(|id| id.to_string()).collect(),
        transformation: Transformation::Raise { difference },
        copies: 0,
    }
}

#[test]
fn a_raised_wall_goes_up_in_the_scene_of_its_storey_as_the_undo_step_erhoehen_and_rueckgaengig_brings_it_back()
 {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();

    // wall-003 runs on the ground Storey from (4, 0) to (4, 3) at z 0, 2.8 m high.
    let raised = orchestrator
        .transform_objects(&raising(&["wall-003"], 0.5))
        .unwrap();

    assert_eq!(
        raised.status,
        ChangeStatus::Accepted,
        "{:?}",
        raised.message
    );
    assert_eq!(raised.state.undo.as_deref(), Some("Erhöhen"));
    assert_eq!(
        positions_of(&orchestrator, &raised.state, "wall-003"),
        [4.0, 0.0, 0.5, 4.0, 3.0, 0.5, 4.0, 3.0, 3.3]
    );
    assert_eq!(
        raised
            .entries
            .iter()
            .map(|entry| (entry.entity_id.as_str(), entry.operation))
            .collect::<Vec<_>>(),
        [("wall-003", ChangeOperation::Updated)]
    );

    let undone = orchestrator.undo().unwrap();

    assert_eq!(
        (undone.state.undo.as_deref(), undone.state.redo.as_deref()),
        (None, Some("Erhöhen"))
    );
    assert_eq!(undone.state.scenes, opened.scenes);
}

#[test]
fn raising_by_0_is_accepted_without_undo_step() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();

    let result = orchestrator
        .transform_objects(&raising(&["wall-003"], 0.0))
        .unwrap();

    assert_eq!(result.status, ChangeStatus::Accepted);
    assert_eq!(result.state, opened);
    assert!(result.entries.is_empty());
}

#[test]
fn blocked_raising_names_the_kernels_errors_and_is_no_undo_step() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();

    let blocked = orchestrator
        .transform_objects(&raising(&["wall-001"], f64::NAN))
        .unwrap();

    assert_eq!(blocked.status, ChangeStatus::Blocked);
    let message = blocked.message.unwrap();
    assert!(
        message.starts_with("Die Bauteile wurden nicht erhöht: "),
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
