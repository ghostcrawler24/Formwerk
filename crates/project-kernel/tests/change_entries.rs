//! Change Entries im Ergebnis (#137): every change the kernel accepts gives the Change
//! Entries of the project before and after it, one entry per Project Entity with created,
//! updated or deleted; a blocked change gives none.

use project_kernel::{
    ChangeOperation, ChangeOutcome, ChangeStatus, NewWall, ParameterSetting, ProjectChange,
    apply_change,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// „Wand anlegen“ of a wall from `start` to `end` on the Storey `base_storey`.
fn create_wall(base_storey: &str, start: [f64; 2], end: [f64; 2]) -> ProjectChange {
    ProjectChange::CreateWall(NewWall {
        base_storey: base_storey.to_string(),
        start,
        end,
        parameters: vec![
            ParameterSetting::number("height", 2.8),
            ParameterSetting::number("thickness", 0.24),
        ],
        connections: Default::default(),
    })
}

/// wall-001 from (0, 0) to (4, 0) and wall-002 from (0, 3) to (4, 3), not connected.
fn project_with_two_walls() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    for change in [
        create_wall("storey-ground", [0.0, 0.0], [4.0, 0.0]),
        create_wall("storey-ground", [0.0, 3.0], [4.0, 3.0]),
    ] {
        let outcome = apply_change(fixture.path(), &change).unwrap();
        assert_eq!(outcome.status(), ChangeStatus::Accepted);
    }
    fixture
}

/// The entries of `outcome` as (entity ID, operation).
fn entries(outcome: &ChangeOutcome) -> Vec<(&str, ChangeOperation)> {
    outcome
        .entries()
        .iter()
        .map(|entry| (entry.entity_id(), entry.operation()))
        .collect()
}

#[test]
fn moving_two_walls_gives_two_updated_entries() {
    let fixture = project_with_two_walls();

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::MoveObjects {
            entity_ids: vec!["wall-001".to_string(), "wall-002".to_string()],
            offset: [1.0, 0.5],
        },
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(
        entries(&outcome),
        [
            ("wall-001", ChangeOperation::Updated),
            ("wall-002", ChangeOperation::Updated),
        ]
    );
}

#[test]
fn deleting_a_wall_gives_one_deleted_entry() {
    let fixture = project_with_two_walls();

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::DeleteObjects(vec!["wall-002".to_string()]),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(entries(&outcome), [("wall-002", ChangeOperation::Deleted)]);
    assert_eq!(
        outcome.entries()[0].record_paths().before(),
        Some(std::path::Path::new("objects/wall-002/object.json"))
    );
}

#[test]
fn creating_a_wall_gives_one_created_entry() {
    let fixture = ProjectFixture::empty_project();

    let outcome = apply_change(
        fixture.path(),
        &create_wall("storey-ground", [0.0, 0.0], [4.0, 0.0]),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(entries(&outcome), [("wall-001", ChangeOperation::Created)]);
}

#[test]
fn undoing_a_move_gives_the_moved_walls_as_updated() {
    let fixture = project_with_two_walls();
    let moved = apply_change(
        fixture.path(),
        &ProjectChange::MoveObjects {
            entity_ids: vec!["wall-001".to_string()],
            offset: [1.0, 0.0],
        },
    )
    .unwrap();

    let undone = apply_change(fixture.path(), moved.undo().unwrap()).unwrap();

    assert_eq!(undone.status(), ChangeStatus::Accepted);
    assert_eq!(entries(&undone), [("wall-001", ChangeOperation::Updated)]);
}

#[test]
fn a_blocked_change_gives_no_entries() {
    let fixture = ProjectFixture::empty_project();

    let outcome = apply_change(
        fixture.path(),
        &create_wall("storey-upper", [0.0, 0.0], [4.0, 0.0]),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert!(outcome.entries().is_empty());
}
