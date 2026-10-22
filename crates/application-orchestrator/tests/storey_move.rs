//! „Auf Geschoss verschieben“ and „Auf Geschoss kopieren“ in the open project, at Seam B
//! (ADR 0001): the orchestrator passes the change on to the Project Kernel, keeps it as an
//! Undo Step of that name and reloads the scenes.

use application_orchestrator::{ChangeStatus, ProjectState};

mod support;
use support::{FakeEngine, UserDataFolder, orchestrator_with};

/// IDs of the walls in the scene of the Storey `storey_id`.
fn walls_on(state: &ProjectState, storey_id: &str) -> Vec<String> {
    state
        .scenes
        .iter()
        .find(|scene| scene.storey_id == storey_id)
        .unwrap_or_else(|| panic!("no scene of {storey_id}"))
        .walls
        .iter()
        .map(|wall| wall.entity_id.clone())
        .collect()
}

#[test]
fn a_wall_moved_to_the_upper_storey_stands_in_its_scene_and_rueckgaengig_brings_it_back() {
    let user_data = UserDataFolder::new();
    // wall-001 and wall-003 on the ground Storey, wall-002 on the upper one.
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();

    let moved = orchestrator
        .move_to_storeys(
            &["wall-003".to_string()],
            &["storey-upper".to_string()],
            false,
        )
        .unwrap();

    assert_eq!(moved.status, ChangeStatus::Accepted, "{:?}", moved.message);
    assert_eq!(
        moved.state.undo.as_deref(),
        Some("Auf Geschoss verschieben")
    );
    assert_eq!(walls_on(&moved.state, "storey-ground"), ["wall-001"]);
    assert_eq!(
        walls_on(&moved.state, "storey-upper"),
        ["wall-002", "wall-003"]
    );

    let undone = orchestrator.undo().unwrap();

    assert_eq!(undone.status, ChangeStatus::Accepted);
    assert_eq!(undone.state.scenes, opened.scenes);
}

#[test]
fn copies_on_another_storey_are_the_undo_step_auf_geschoss_kopieren() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();

    let copied = orchestrator
        .move_to_storeys(
            &["wall-001".to_string(), "wall-003".to_string()],
            &["storey-upper".to_string()],
            true,
        )
        .unwrap();

    assert_eq!(
        copied.status,
        ChangeStatus::Accepted,
        "{:?}",
        copied.message
    );
    assert_eq!(copied.state.undo.as_deref(), Some("Auf Geschoss kopieren"));
    assert_eq!(
        walls_on(&copied.state, "storey-ground"),
        ["wall-001", "wall-003"]
    );
    assert_eq!(
        walls_on(&copied.state, "storey-upper"),
        ["wall-002", "wall-004", "wall-005"]
    );
}

#[test]
fn moving_to_the_own_storey_is_no_undo_step() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();

    let result = orchestrator
        .move_to_storeys(
            &["wall-001".to_string()],
            &["storey-ground".to_string()],
            false,
        )
        .unwrap();

    assert_eq!(result.status, ChangeStatus::Accepted);
    assert_eq!(result.state.undo, None);
    assert_eq!(result.state.scenes, opened.scenes);
}
