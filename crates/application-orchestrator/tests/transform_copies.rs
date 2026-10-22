//! Copies of „Transformieren“ in the open project, at Seam B (ADR 0001): a copy while
//! moving, rotating or mirroring is the Undo Step „Kopieren“, with a Change Entry „created“
//! per copy, and copies one after the other are one Undo Step each (#147).

use application_orchestrator::{
    ChangeOperation, ChangeStatus, ObjectTransform, ProjectState, Transformation,
};

mod support;
use support::{FakeEngine, UserDataFolder, orchestrator_with};

/// One copy of `entity_ids` moved by `offset`.
fn moved_copy(entity_ids: &[&str], offset: [f64; 2]) -> ObjectTransform {
    ObjectTransform {
        entity_ids: entity_ids.iter().map(|id| id.to_string()).collect(),
        transformation: Transformation::Move { offset },
        copies: 1,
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

#[test]
fn a_copy_while_moving_is_the_undo_step_kopieren_with_one_created_entry_and_the_original_stays() {
    let user_data = UserDataFolder::new();
    // wall-001 and wall-003 on the ground Storey, wall-002 on the upper one.
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();

    let copied = orchestrator
        .transform_objects(&moved_copy(&["wall-003"], [1.0, 0.0]))
        .unwrap();

    assert_eq!(
        copied.status,
        ChangeStatus::Accepted,
        "{:?}",
        copied.message
    );
    assert_eq!(copied.state.undo.as_deref(), Some("Kopieren"));
    assert_eq!(
        copied
            .entries
            .iter()
            .map(|entry| (entry.entity_id.as_str(), entry.operation))
            .collect::<Vec<_>>(),
        [("wall-004", ChangeOperation::Created)]
    );
    assert_eq!(
        walls_on(&copied.state, "storey-ground"),
        ["wall-001", "wall-003", "wall-004"]
    );
    let wall = |state: &ProjectState, id: &str| {
        state
            .scenes
            .iter()
            .flat_map(|scene| &scene.walls)
            .find(|wall| wall.entity_id == id)
            .cloned()
            .unwrap_or_else(|| panic!("no wall {id}"))
    };
    assert_eq!(wall(&copied.state, "wall-003"), wall(&opened, "wall-003"));
    assert_eq!(
        wall(&copied.state, "wall-004").axis[0][0],
        wall(&opened, "wall-003").axis[0][0] + 1.0
    );
}

#[test]
fn copies_one_after_the_other_are_one_undo_step_kopieren_each() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();

    orchestrator
        .transform_objects(&moved_copy(&["wall-003"], [1.0, 0.0]))
        .unwrap();
    let second = orchestrator
        .transform_objects(&moved_copy(&["wall-003"], [2.0, 0.0]))
        .unwrap();

    assert_eq!(second.state.undo_steps, ["Kopieren", "Kopieren"]);
    assert_eq!(
        walls_on(&second.state, "storey-ground"),
        ["wall-001", "wall-003", "wall-004", "wall-005"]
    );

    let undone = orchestrator.undo().unwrap();

    assert_eq!(undone.state.undo_steps, ["Kopieren"]);
    assert_eq!(
        walls_on(&undone.state, "storey-ground"),
        ["wall-001", "wall-003", "wall-004"]
    );
}

#[test]
fn a_blocked_copy_names_the_kernels_errors_and_is_no_undo_step() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();

    let blocked = orchestrator
        .transform_objects(&ObjectTransform {
            entity_ids: vec!["wall-001".to_string()],
            transformation: Transformation::Rotate {
                centre: [0.0, 0.0],
                angle: f64::NAN,
            },
            copies: 1,
        })
        .unwrap();

    assert_eq!(blocked.status, ChangeStatus::Blocked);
    let message = blocked.message.unwrap();
    assert!(
        message.starts_with("Die Bauteile wurden nicht kopiert: "),
        "{message}"
    );
    assert_eq!(blocked.state, opened);
}
