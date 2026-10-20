//! „Dicke ändern“ in the open project, at Seam B (ADR 0001): the orchestrator passes the new
//! thickness of a wall on to the Project Kernel, keeps it as the Undo Step „Dicke ändern“
//! and reloads the scenes.

use application_orchestrator::{ChangeStatus, ProjectState, SceneWall};

mod support;
use support::{FakeEngine, UserDataFolder, orchestrator_with};

#[test]
fn a_new_thickness_reaches_the_scene_and_only_that_wall_goes_to_the_engine_again() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();
    let built_on_opening = engine.built_walls().len();

    let changed = orchestrator.change_thickness("wall-003", 0.365).unwrap();

    assert_eq!(
        changed.status,
        ChangeStatus::Accepted,
        "{:?}",
        changed.message
    );
    assert_eq!(changed.state.undo.as_deref(), Some("Dicke ändern"));
    assert_eq!(wall_of(&changed.state, "wall-003").thickness, 0.365);
    assert_eq!(
        wall_of(&changed.state, "wall-003").axis,
        wall_of(&opened, "wall-003").axis,
        "the reference line stays"
    );
    assert_eq!(
        engine.built_walls()[built_on_opening..],
        ["wall-003"],
        "only the changed wall goes to the engine again"
    );
    // wall-003 runs from (4, 0) to (4, 3), centred on its axis.
    support::assert_footprint(
        engine.last_built_footprint(),
        [4.0 - 0.1825, 0.0],
        [4.0 + 0.1825, 3.0],
    );

    let undone = orchestrator.undo().unwrap();

    assert_eq!(undone.status, ChangeStatus::Accepted);
    assert_eq!(
        (undone.state.undo.as_deref(), undone.state.redo.as_deref()),
        (None, Some("Dicke ändern"))
    );
    assert_eq!(undone.state.scenes, opened.scenes);
}

#[test]
fn a_blocked_thickness_names_the_kernels_errors_and_is_no_undo_step() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();

    let blocked = orchestrator.change_thickness("wall-001", 0.0).unwrap();

    assert_eq!(blocked.status, ChangeStatus::Blocked);
    assert_eq!(
        blocked.message.as_deref(),
        Some(
            "Die Dicke wurde nicht geändert: \
             wall wall-001 parameters.thickness must be greater than zero."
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
