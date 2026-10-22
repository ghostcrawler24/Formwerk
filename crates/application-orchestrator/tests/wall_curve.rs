//! „Kante krümmen“ in the open project, at Seam B (ADR 0001): the orchestrator passes the
//! wall and the point the arc runs through on to the Project Kernel, keeps the change as the
//! Undo Step „Kante krümmen“ and reloads the scenes.

use application_orchestrator::{ChangeOperation, ChangeStatus, ProjectState, SceneWall, WallCurve};

mod support;
use support::{FakeEngine, UserDataFolder, orchestrator_with};

fn wall_curve(wall_id: &str, through: [f64; 2]) -> WallCurve {
    WallCurve {
        wall_id: wall_id.to_string(),
        through,
    }
}

#[test]
fn a_curved_wall_runs_on_its_arc_in_the_scene_is_the_undo_step_kante_kruemmen_and_rueckgaengig_makes_it_straight()
 {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();
    let built_on_opening = engine.built_walls().len();
    // wall-001 runs straight on the ground Storey from (0, 0) to (4, 0).
    assert_eq!(wall_of(&opened, "wall-001").arc_angle, 0.0);

    let curved = orchestrator
        .curve_wall(&wall_curve("wall-001", [2.0, 2.0]))
        .unwrap();

    assert_eq!(
        curved.status,
        ChangeStatus::Accepted,
        "{:?}",
        curved.message
    );
    assert_eq!(curved.state.undo.as_deref(), Some("Kante krümmen"));
    let wall = wall_of(&curved.state, "wall-001");
    assert_eq!(wall.arc_angle, 180.0);
    assert_eq!(wall.axis, [[0.0, 0.0], [4.0, 0.0]]);
    assert!(
        curved
            .entries
            .iter()
            .any(|entry| entry.entity_id == "wall-001"
                && entry.operation == ChangeOperation::Updated),
        "{:?}",
        curved.entries
    );
    assert!(
        engine.built_walls()[built_on_opening..].contains(&"wall-001".to_string()),
        "the curved wall goes to the engine again"
    );

    let undone = orchestrator.undo().unwrap();

    assert_eq!(undone.status, ChangeStatus::Accepted);
    assert_eq!(
        (undone.state.undo.as_deref(), undone.state.redo.as_deref()),
        (None, Some("Kante krümmen"))
    );
    assert_eq!(undone.state.scenes, opened.scenes);
}

#[test]
fn a_point_on_the_line_of_the_axis_outside_the_wall_is_an_error_with_the_kernels_text() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();

    let error = orchestrator
        .curve_wall(&wall_curve("wall-001", [6.0, 0.0]))
        .unwrap_err();

    assert_eq!(
        error.to_string(),
        "invalid change: no arc of wall-001 runs through (6, 0): it lies on the line of its \
         axis, but not between its ends"
    );
}

/// The wall data of `entity_id` in the scenes of `state`.
fn wall_of<'a>(state: &'a ProjectState, entity_id: &str) -> &'a SceneWall {
    state
        .scenes
        .iter()
        .flat_map(|scene| &scene.walls)
        .find(|wall| wall.entity_id == entity_id)
        .unwrap_or_else(|| panic!("no wall {entity_id}"))
}
