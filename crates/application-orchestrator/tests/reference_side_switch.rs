//! „Bezugsseite umschalten“ in the open project, at Seam B (ADR 0001): the orchestrator
//! passes the walls on to the Project Kernel, keeps the change as the Undo Step
//! „Bezugsseite ändern“ and reloads the scenes.

use application_orchestrator::{ChangeStatus, ProjectState, ReferenceSide, SceneWall};

mod support;
use support::{FakeEngine, UserDataFolder, orchestrator_with};

#[test]
fn switched_walls_get_the_next_reference_side_in_the_scene_in_one_undo_step() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();
    let built_on_opening = engine.built_walls();
    // wall-003 runs on the ground Storey from (4, 0) to (4, 3), without a Reference Side.
    assert_eq!(
        wall_of(&opened, "wall-003").reference_side,
        ReferenceSide::Center
    );

    let switched = orchestrator
        .switch_reference_sides(&["wall-003".to_string()])
        .unwrap();

    assert_eq!(
        switched.status,
        ChangeStatus::Accepted,
        "{:?}",
        switched.message
    );
    assert_eq!(
        switched.state.undo_steps.first().map(String::as_str),
        Some("Bezugsseite ändern")
    );
    let wall = wall_of(&switched.state, "wall-003");
    assert_eq!(wall.reference_side, ReferenceSide::Right);
    // Looking up along y, right is +x: the axis jumps half of 0.24 m to the right edge.
    assert_eq!(wall.axis, [[4.12, 0.0], [4.12, 3.0]]);
    assert_eq!(
        engine.built_walls()[built_on_opening.len()..],
        ["wall-003"],
        "only the switched wall goes to the engine again"
    );
    assert_eq!(
        engine.last_built_wall().map(|wall| wall.reference_side),
        Some(geometry::ReferenceSide::Right)
    );

    let undone = orchestrator.undo().unwrap();

    assert_eq!(undone.status, ChangeStatus::Accepted);
    assert_eq!(
        (
            undone.state.undo_steps.first().map(String::as_str),
            undone.state.redo.as_deref()
        ),
        (None, Some("Bezugsseite ändern"))
    );
    assert_eq!(undone.state.scenes, opened.scenes);
}

/// The scene wall `entity_id` in the scenes of `state`.
fn wall_of<'a>(state: &'a ProjectState, entity_id: &str) -> &'a SceneWall {
    state
        .scenes
        .iter()
        .flat_map(|scene| &scene.walls)
        .find(|wall| wall.entity_id == entity_id)
        .unwrap_or_else(|| panic!("no scene wall {entity_id}"))
}
