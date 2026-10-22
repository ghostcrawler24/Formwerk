//! „Anpassen“ in the open project, at Seam B (ADR 0001): the orchestrator passes the walls and
//! the target wall on to the Project Kernel, keeps the change as the Undo Step „Anpassen“,
//! names the walls parallel to the target in the notice and reloads the scenes.

use application_orchestrator::{
    ChangeOperation, ChangeStatus, NewWall, ProjectState, SceneWall, WallAdjust, WallEnd,
    WallEndRef,
};

mod support;
use support::{FakeEngine, UserDataFolder, orchestrator_with};

fn wall_of<'a>(state: &'a ProjectState, entity_id: &str) -> &'a SceneWall {
    state
        .scenes
        .iter()
        .flat_map(|scene| &scene.walls)
        .find(|wall| wall.entity_id == entity_id)
        .unwrap_or_else(|| panic!("no wall {entity_id}"))
}

/// A straight wall on the ground Storey from `start` to `end`, connected to nothing.
fn new_wall(start: [f64; 2], end: [f64; 2]) -> NewWall {
    NewWall {
        base_storey: "storey-ground".to_string(),
        start,
        end,
        parameters: vec![
            application_orchestrator::ParameterSetting::number("height", 2.8),
            application_orchestrator::ParameterSetting::number("thickness", 0.24),
        ],
        connections: Default::default(),
    }
}

fn adjust(wall_ids: &[&str], target_wall: &str) -> WallAdjust {
    WallAdjust {
        wall_ids: wall_ids.iter().map(|id| id.to_string()).collect(),
        target_wall: target_wall.to_string(),
    }
}

#[test]
fn walls_adjusted_to_a_facade_are_the_undo_step_anpassen_and_the_parallel_one_is_named() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    // wall-001 runs on the ground Storey from (0, 0) to (4, 0); wall-004 stops 1 m short of
    // it, wall-005 runs parallel to it.
    orchestrator
        .create_wall(&new_wall([2.0, 3.0], [2.0, 1.0]))
        .unwrap();
    let drawn = orchestrator
        .create_wall(&new_wall([1.0, 2.0], [3.0, 2.0]))
        .unwrap();
    assert_eq!(drawn.status, ChangeStatus::Accepted, "{:?}", drawn.message);

    let adjusted = orchestrator
        .adjust_walls(&adjust(&["wall-004", "wall-005"], "wall-001"))
        .unwrap();

    assert_eq!(
        adjusted.status,
        ChangeStatus::Accepted,
        "{:?}",
        adjusted.message
    );
    assert_eq!(adjusted.state.undo.as_deref(), Some("Anpassen"));
    assert_eq!(
        adjusted.notice.as_deref(),
        Some("Parallel zur Ziel-Wand und daher nicht angepasst: wall-005.")
    );
    let mut entries = adjusted
        .entries
        .iter()
        .map(|entry| (entry.entity_id.as_str(), entry.operation))
        .collect::<Vec<_>>();
    entries.sort_by_key(|(id, _)| id.to_string());
    assert_eq!(
        entries,
        [
            ("wall-001", ChangeOperation::Updated),
            ("wall-004", ChangeOperation::Updated),
        ]
    );
    let wall = wall_of(&adjusted.state, "wall-004");
    assert_eq!(wall.axis, [[2.0, 3.0], [2.0, 0.0]]);
    assert_eq!(wall.connections.end_on_body, ["wall-001"]);
    assert_eq!(
        wall_of(&adjusted.state, "wall-001").connections.body,
        [WallEndRef {
            wall_id: "wall-004".to_string(),
            end: WallEnd::End,
        }]
    );
    assert_eq!(
        wall_of(&adjusted.state, "wall-005").axis,
        [[1.0, 2.0], [3.0, 2.0]]
    );

    let undone = orchestrator.undo().unwrap();

    assert_eq!(undone.status, ChangeStatus::Accepted);
    assert_eq!(
        (undone.state.undo.as_deref(), undone.state.redo.as_deref()),
        (Some("Wand anlegen"), Some("Anpassen"))
    );
    assert_eq!(undone.state.scenes, drawn.state.scenes);

    // Only the parallel wall: no Undo Step, the notice all the same.
    let unchanged = orchestrator
        .adjust_walls(&adjust(&["wall-005"], "wall-001"))
        .unwrap();

    assert_eq!(unchanged.status, ChangeStatus::Accepted);
    assert_eq!(unchanged.state.undo.as_deref(), Some("Wand anlegen"));
    assert_eq!(
        unchanged.notice.as_deref(),
        Some("Parallel zur Ziel-Wand und daher nicht angepasst: wall-005.")
    );
}

#[test]
fn the_target_among_the_walls_is_an_error_with_the_kernels_text_and_no_undo_step() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator
        .create_wall(&new_wall([2.0, 3.0], [2.0, 1.0]))
        .unwrap();
    let opened = orchestrator.project_state().unwrap();

    let error = orchestrator
        .adjust_walls(&adjust(&["wall-004"], "wall-004"))
        .unwrap_err();

    assert!(
        error
            .to_string()
            .contains("wall-004 is the target wall and cannot be adjusted to itself"),
        "{error}"
    );
    assert_eq!(orchestrator.project_state().unwrap(), opened);
}
