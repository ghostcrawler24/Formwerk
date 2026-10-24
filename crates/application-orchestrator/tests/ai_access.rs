//! AI Access (#225) at Seam B (ADR 0001): „AI Access ändern“ locks or frees a list of
//! components for the AI as one Undo Step („Für KI sperren“, „Für KI freigeben“); the
//! Bauteil-Liste and the scene carry `aiAccess` per component.

use application_orchestrator::{AiAccess, ChangeStatus, Orchestrator};

mod support;
use support::{FakeEngine, UserDataFolder, orchestrator_with};

fn ids(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| id.to_string()).collect()
}

/// The ID and AI Access of every component of the Bauteil-Liste.
fn listed(orchestrator: &Orchestrator) -> Vec<(String, AiAccess)> {
    orchestrator
        .component_list()
        .unwrap()
        .into_iter()
        .map(|entry| (entry.id, entry.ai_access))
        .collect()
}

fn pairs(pairs: &[(&str, AiAccess)]) -> Vec<(String, AiAccess)> {
    pairs
        .iter()
        .map(|(id, access)| (id.to_string(), *access))
        .collect()
}

#[test]
fn locking_and_freeing_components_for_the_ai_are_undo_steps_of_their_own() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-wall-hosted-opening");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    let files_before = support::folder_contents(project.path());

    let locked = orchestrator
        .change_ai_access(&ids(&["wall-001", "window-001"]), AiAccess::Locked)
        .unwrap();

    assert_eq!(
        locked.status,
        ChangeStatus::Accepted,
        "{:?}",
        locked.message
    );
    assert_eq!(locked.state.undo.as_deref(), Some("Für KI sperren"));
    assert_eq!(locked.entries.len(), 2);
    assert!(
        std::fs::read_to_string(project.path().join("objects/wall-001/window-001.json"))
            .unwrap()
            .contains(r#""aiAccess": "locked""#)
    );
    assert_eq!(
        listed(&orchestrator),
        pairs(&[
            ("door-001", AiAccess::Free),
            ("wall-001", AiAccess::Locked),
            ("window-001", AiAccess::Locked),
        ])
    );

    let freed = orchestrator
        .change_ai_access(&ids(&["window-001"]), AiAccess::Free)
        .unwrap();

    assert_eq!(freed.state.undo.as_deref(), Some("Für KI freigeben"));
    assert_eq!(
        freed.state.undo_steps,
        ["Für KI freigeben", "Für KI sperren"]
    );
    orchestrator.undo().unwrap();
    orchestrator.undo().unwrap();
    assert_eq!(support::folder_contents(project.path()), files_before);
}

#[test]
fn the_scene_carries_ai_access_per_wall_and_mesh() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();

    let state = orchestrator
        .change_ai_access(&ids(&["wall-001"]), AiAccess::Locked)
        .unwrap()
        .state;

    let ground = &state.scenes[0];
    assert_eq!(
        ground
            .walls
            .iter()
            .map(|wall| (wall.entity_id.as_str(), wall.ai_access))
            .collect::<Vec<_>>(),
        [("wall-001", AiAccess::Locked), ("wall-003", AiAccess::Free)]
    );
    assert!(
        ground
            .meshes
            .iter()
            .all(|mesh| (mesh.ai_access == AiAccess::Locked) == (mesh.entity_id == "wall-001"))
    );
    assert!(
        state
            .all_storeys_scene
            .meshes
            .iter()
            .any(|mesh| mesh.entity_id == "wall-001" && mesh.ai_access == AiAccess::Locked)
    );
}

#[test]
fn ai_access_of_an_unknown_component_is_an_error() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();

    assert!(
        orchestrator
            .change_ai_access(&ids(&["wall-009"]), AiAccess::Locked)
            .is_err()
    );
}
