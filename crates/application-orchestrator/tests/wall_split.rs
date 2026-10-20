//! „Wand teilen“ in the open project, at Seam B (ADR 0001): the orchestrator passes the wall,
//! the split point and the target on to the Project Kernel, keeps the change as the Undo Step
//! „Wand teilen“ and reloads the scenes.

use application_orchestrator::{
    ChangeStatus, ProjectState, SceneWall, WallEnd, WallEndRef, WallSplit,
};

mod support;
use support::{FakeEngine, UserDataFolder, orchestrator_with};

/// „Wand teilen“ of `wall_id` at `distance` from its start, the new point going to `target`.
fn wall_split(wall_id: &str, distance: f64, target: [f64; 2]) -> WallSplit {
    WallSplit {
        wall_id: wall_id.to_string(),
        distance,
        target,
        connections: Vec::new(),
    }
}

fn wall_end(wall_id: &str, end: WallEnd) -> WallEndRef {
    WallEndRef {
        wall_id: wall_id.to_string(),
        end,
    }
}

#[test]
fn a_split_wall_gives_both_walls_in_its_scene_only_they_go_to_the_engine_and_rueckgaengig_brings_the_one_back()
 {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();
    let built_on_opening = engine.built_walls().len();
    // wall-001 runs on the ground Storey from (0, 0) to (4, 0); the highest wall ID is
    // wall-003.
    assert_eq!(wall_of(&opened, "wall-001").axis, [[0.0, 0.0], [4.0, 0.0]]);

    let split = orchestrator
        .split_wall(&wall_split("wall-001", 2.0, [2.0, 1.0]))
        .unwrap();

    assert_eq!(split.status, ChangeStatus::Accepted, "{:?}", split.message);
    assert_eq!(
        split.state.undo_steps.first().map(String::as_str),
        Some("Wand teilen")
    );
    let first = wall_of(&split.state, "wall-001");
    let second = wall_of(&split.state, "wall-004");
    assert_eq!(first.axis, [[0.0, 0.0], [2.0, 1.0]]);
    assert_eq!(second.axis, [[2.0, 1.0], [4.0, 0.0]]);
    assert_eq!(
        first.connections.end,
        [wall_end("wall-004", WallEnd::Start)]
    );
    assert_eq!(
        second.connections.start,
        [wall_end("wall-001", WallEnd::End)]
    );
    assert_eq!(
        (second.thickness, second.reference_side),
        (first.thickness, first.reference_side)
    );
    let ground = &split.state.scenes[0];
    assert!(
        ground.walls.iter().any(|wall| wall.entity_id == "wall-004")
            && ground
                .meshes
                .iter()
                .any(|mesh| mesh.entity_id == "wall-004"),
        "the new wall stands on the ground Storey"
    );
    let mut rebuilt = engine.built_walls()[built_on_opening..].to_vec();
    rebuilt.sort();
    assert_eq!(
        rebuilt,
        ["wall-001", "wall-004"],
        "only the changed walls go to the engine again"
    );

    let undone = orchestrator.undo().unwrap();

    assert_eq!(undone.status, ChangeStatus::Accepted);
    assert_eq!(
        (
            undone.state.undo_steps.first().map(String::as_str),
            undone.state.redo.as_deref()
        ),
        (None, Some("Wand teilen"))
    );
    assert_eq!(
        undone.state.scenes, opened.scenes,
        "wall-001 is one wall again"
    );
}

#[test]
fn a_blocked_split_names_the_kernels_errors_and_is_no_undo_step() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();

    // Connected at the target to the start of wall-003, which lies elsewhere, at (4, 0).
    let blocked = orchestrator
        .split_wall(&WallSplit {
            connections: vec![wall_end("wall-003", WallEnd::Start)],
            ..wall_split("wall-001", 2.0, [2.0, 1.0])
        })
        .unwrap();

    assert_eq!(blocked.status, ChangeStatus::Blocked);
    let message = blocked.message.unwrap();
    assert!(
        message.starts_with(
            "Die Wand wurde nicht geteilt: wall wall-001 is connected at its end to the start \
             of wall wall-003, but they do not meet in plan"
        ),
        "{message}"
    );
    assert_eq!(blocked.state, opened);
}

#[test]
fn a_target_on_the_line_of_the_axis_is_an_error_with_the_kernels_text() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();

    let error = orchestrator
        .split_wall(&wall_split("wall-001", 2.0, [3.0, 0.0]))
        .unwrap_err();

    assert_eq!(
        error.to_string(),
        "invalid change: the target (3, 0) lies on the line of the axis of wall-001, so \
         splitting it makes no new corner"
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
