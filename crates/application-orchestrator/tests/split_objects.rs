//! „Teilen“ in the open project, at Seam B (ADR 0001): the orchestrator passes the walls and
//! the line on to the Project Kernel, keeps the change as one Undo Step „Teilen“ and gives a
//! Change Entry per wall it split or created (#154).

use application_orchestrator::{ChangeOperation, ChangeStatus, ProjectState, SceneWall};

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

#[test]
fn splitting_two_walls_at_a_line_is_one_undo_step_teilen_with_an_entry_per_wall() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();
    // On the ground Storey wall-001 runs from (0, 0) to (4, 0) and wall-003 from (4, 0) to
    // (4, 3); the highest wall ID is wall-003.
    let ids = ["wall-001".to_string(), "wall-003".to_string()];

    // y = x − 3 crosses wall-001 at (3, 0) and wall-003 at (4, 1).
    let split = orchestrator
        .split_objects(&ids, [[2.0, -1.0], [5.0, 2.0]])
        .unwrap();

    assert_eq!(split.status, ChangeStatus::Accepted, "{:?}", split.message);
    assert_eq!(split.state.undo.as_deref(), Some("Teilen"));
    assert_eq!(
        wall_of(&split.state, "wall-001").axis,
        [[0.0, 0.0], [3.0, 0.0]]
    );
    assert_eq!(
        wall_of(&split.state, "wall-004").axis,
        [[3.0, 0.0], [4.0, 0.0]]
    );
    assert_eq!(
        wall_of(&split.state, "wall-003").axis,
        [[4.0, 0.0], [4.0, 1.0]]
    );
    assert_eq!(
        wall_of(&split.state, "wall-005").axis,
        [[4.0, 1.0], [4.0, 3.0]]
    );
    let entries = split
        .entries
        .iter()
        .map(|entry| (entry.entity_id.as_str(), entry.operation))
        .collect::<Vec<_>>();
    assert_eq!(
        entries,
        [
            ("wall-001", ChangeOperation::Updated),
            ("wall-003", ChangeOperation::Updated),
            ("wall-004", ChangeOperation::Created),
            ("wall-005", ChangeOperation::Created),
        ]
    );

    let undone = orchestrator.undo().unwrap();

    assert_eq!(undone.status, ChangeStatus::Accepted);
    assert_eq!(
        (undone.state.undo.as_deref(), undone.state.redo.as_deref()),
        (None, Some("Teilen"))
    );
    assert_eq!(undone.state.scenes, opened.scenes);
}

#[test]
fn a_line_that_crosses_none_of_the_walls_is_an_error_and_no_undo_step() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();

    let error = orchestrator
        .split_objects(&["wall-001".to_string()], [[0.0, 1.0], [4.0, 1.0]])
        .unwrap_err();

    assert_eq!(
        error.to_string(),
        "invalid change: the line through (0, 1) and (4, 1) crosses none of the walls \
         wall-001 between the ends of its reference line"
    );
    assert!(orchestrator.undo().is_err(), "no Undo Step");
}
