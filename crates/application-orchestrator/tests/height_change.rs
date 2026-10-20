//! „Höhe ändern“ in the open project, at Seam B (ADR 0001): the orchestrator passes the new
//! height of a wall on to the Project Kernel, keeps it as the Undo Step „Höhe ändern“ and
//! reloads the scenes.

use application_orchestrator::{ChangeStatus, ProjectState, SceneWall};

mod support;
use support::{FakeEngine, UserDataFolder, orchestrator_with};

#[test]
fn a_new_height_reaches_the_scene_and_undo_restores_the_old_one() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();
    let old_height = wall_of(&opened, "wall-003").height;
    assert_ne!(old_height, 3.25);

    let changed = orchestrator.change_height("wall-003", 3.25).unwrap();

    assert_eq!(
        changed.status,
        ChangeStatus::Accepted,
        "{:?}",
        changed.message
    );
    assert_eq!(
        changed.state.undo_steps.first().map(String::as_str),
        Some("Höhe ändern")
    );
    assert_eq!(wall_of(&changed.state, "wall-003").height, 3.25);

    let undone = orchestrator.undo().unwrap();

    assert_eq!(undone.status, ChangeStatus::Accepted);
    assert_eq!(
        (
            undone.state.undo_steps.first().map(String::as_str),
            undone.state.redo.as_deref()
        ),
        (None, Some("Höhe ändern"))
    );
    assert_eq!(wall_of(&undone.state, "wall-003").height, old_height);
    assert_eq!(undone.state.scenes, opened.scenes);
}

#[test]
fn a_blocked_height_names_the_kernels_errors_and_is_no_undo_step() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();

    let blocked = orchestrator.change_height("wall-001", 0.0).unwrap();

    assert_eq!(blocked.status, ChangeStatus::Blocked);
    assert_eq!(
        blocked.message.as_deref(),
        Some(
            "Die Höhe wurde nicht geändert: \
             wall wall-001 parameters.height must be greater than zero."
        )
    );
    assert_eq!(blocked.state, opened);
}

/// The wall `entity_id` in plan in the scenes of `state`.
fn wall_of<'a>(state: &'a ProjectState, entity_id: &str) -> &'a SceneWall {
    state
        .scenes
        .iter()
        .flat_map(|scene| &scene.walls)
        .find(|wall| wall.entity_id == entity_id)
        .unwrap_or_else(|| panic!("no wall {entity_id}"))
}
