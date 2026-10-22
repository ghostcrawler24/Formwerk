//! „Multiplizieren“ in the open project, at Seam B (ADR 0001): a row of `n` copies in one
//! change is the one Undo Step „Multiplizieren“, with a Change Entry „created“ per copy;
//! Rückgängig takes the whole row back (#148).

use application_orchestrator::{
    ChangeOperation, ChangeStatus, ObjectTransform, ProjectState, Transformation,
};

mod support;
use support::{FakeEngine, UserDataFolder, orchestrator_with};

/// `copies` copies of `entity_ids`, copy `i` moved by `i` times `offset`.
fn moved_row(entity_ids: &[&str], offset: [f64; 2], copies: u32) -> ObjectTransform {
    ObjectTransform {
        entity_ids: entity_ids.iter().map(|id| id.to_string()).collect(),
        transformation: Transformation::Move { offset },
        copies,
    }
}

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

/// The axis of the wall `id` in plan, `[[x, y]; 2]`.
fn plan_axis(state: &ProjectState, id: &str) -> [[f64; 2]; 2] {
    let wall = state
        .scenes
        .iter()
        .flat_map(|scene| &scene.walls)
        .find(|wall| wall.entity_id == id)
        .unwrap_or_else(|| panic!("no wall {id}"));
    [
        [wall.axis[0][0], wall.axis[0][1]],
        [wall.axis[1][0], wall.axis[1][1]],
    ]
}

#[test]
fn three_copies_at_three_metres_are_the_one_undo_step_multiplizieren_with_a_created_entry_each() {
    let user_data = UserDataFolder::new();
    // wall-001 and wall-003 on the ground Storey, wall-002 on the upper one.
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();
    let [[x0, y0], [x1, y1]] = plan_axis(&opened, "wall-003");

    let multiplied = orchestrator
        .multiply_objects(&moved_row(&["wall-003"], [0.0, 3.0], 3))
        .unwrap();

    assert_eq!(
        multiplied.status,
        ChangeStatus::Accepted,
        "{:?}",
        multiplied.message
    );
    assert_eq!(multiplied.state.undo_steps, ["Multiplizieren"]);
    assert_eq!(
        multiplied
            .entries
            .iter()
            .map(|entry| (entry.entity_id.as_str(), entry.operation))
            .collect::<Vec<_>>(),
        [
            ("wall-004", ChangeOperation::Created),
            ("wall-005", ChangeOperation::Created),
            ("wall-006", ChangeOperation::Created),
        ]
    );
    for (id, dy) in [("wall-004", 3.0), ("wall-005", 6.0), ("wall-006", 9.0)] {
        let [[a, b], [c, d]] = plan_axis(&multiplied.state, id);
        assert!(
            (a - x0).abs() < 1e-9
                && (b - (y0 + dy)).abs() < 1e-9
                && (c - x1).abs() < 1e-9
                && (d - (y1 + dy)).abs() < 1e-9,
            "{id}: {:?}",
            [[a, b], [c, d]]
        );
    }
    assert_eq!(
        plan_axis(&multiplied.state, "wall-003"),
        [[x0, y0], [x1, y1]]
    );

    let undone = orchestrator.undo().unwrap();

    assert!(undone.state.undo_steps.is_empty());
    assert_eq!(undone.state.redo.as_deref(), Some("Multiplizieren"));
    assert_eq!(
        walls_on(&undone.state, "storey-ground"),
        ["wall-001", "wall-003"]
    );
}

#[test]
fn a_blocked_row_names_the_kernels_errors_and_is_no_undo_step() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();

    let blocked = orchestrator
        .multiply_objects(&ObjectTransform {
            entity_ids: vec!["wall-001".to_string()],
            transformation: Transformation::Rotate {
                centre: [0.0, 0.0],
                angle: f64::NAN,
            },
            copies: 2,
        })
        .unwrap();

    assert_eq!(blocked.status, ChangeStatus::Blocked);
    let message = blocked.message.unwrap();
    assert!(
        message.starts_with("Die Bauteile wurden nicht multipliziert: "),
        "{message}"
    );
    assert_eq!(blocked.state, opened);
}

#[test]
fn a_row_without_copies_is_an_error_and_changes_nothing() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();

    let error = orchestrator
        .multiply_objects(&moved_row(&["wall-003"], [0.0, 3.0], 0))
        .unwrap_err();

    assert_eq!(
        error.to_string(),
        "Multiplizieren braucht mindestens eine Kopie."
    );
    assert_eq!(orchestrator.project_state().unwrap(), opened);
}
