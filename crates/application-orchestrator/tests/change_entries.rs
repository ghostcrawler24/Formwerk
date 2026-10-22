//! Change Entries im Ergebnis (#137), at Seam B (ADR 0001): the result of every change to
//! the open project carries the kernel's Change Entries, one per Project Entity with
//! created, updated or deleted; a blocked change carries none.

use application_orchestrator::{ChangeEntry, ChangeOperation, ChangeResult, ChangeStatus};

mod support;
use support::{FakeEngine, UserDataFolder, orchestrator_with};

/// The entries of `result` as (entity ID, operation, record path).
fn entries(result: &ChangeResult) -> Vec<(&str, ChangeOperation, &str)> {
    result
        .entries
        .iter()
        .map(
            |ChangeEntry {
                 entity_id,
                 operation,
                 record_path,
             }| { (entity_id.as_str(), *operation, record_path.as_str()) },
        )
        .collect()
}

#[test]
fn moving_two_walls_and_deleting_one_carries_their_entries_and_rueckgaengig_too() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();

    let moved = orchestrator
        .move_objects(
            &["wall-001".to_string(), "wall-003".to_string()],
            [1.0, 0.0],
        )
        .unwrap();

    assert_eq!(moved.status, ChangeStatus::Accepted, "{:?}", moved.message);
    assert_eq!(
        entries(&moved),
        [
            (
                "wall-001",
                ChangeOperation::Updated,
                "objects/wall-001/object.json"
            ),
            (
                "wall-003",
                ChangeOperation::Updated,
                "objects/wall-003/object.json"
            ),
        ]
    );

    let deleted = orchestrator
        .delete_objects(&["wall-002".to_string()])
        .unwrap();

    assert_eq!(
        deleted.status,
        ChangeStatus::Accepted,
        "{:?}",
        deleted.message
    );
    assert_eq!(
        entries(&deleted),
        [(
            "wall-002",
            ChangeOperation::Deleted,
            "objects/wall-002/object.json"
        )]
    );

    let undone = orchestrator.undo().unwrap();

    assert_eq!(undone.status, ChangeStatus::Accepted);
    assert_eq!(
        entries(&undone),
        [(
            "wall-002",
            ChangeOperation::Created,
            "objects/wall-002/object.json"
        )]
    );
}

#[test]
fn a_blocked_change_carries_no_entries() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();

    let blocked = orchestrator
        .move_objects(&["wall-001".to_string()], [f64::NAN, 0.0])
        .unwrap();

    assert_eq!(blocked.status, ChangeStatus::Blocked);
    assert!(blocked.entries.is_empty());
}

#[test]
fn rueckgaengig_of_a_file_changed_outside_formwerk_carries_no_entries() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator
        .move_objects(&["wall-001".to_string()], [1.0, 0.0])
        .unwrap();
    let wall = project.path().join("objects/wall-001/object.json");
    let text = std::fs::read_to_string(&wall).unwrap();
    // Saved again by hand, outside Formwerk.
    std::fs::write(&wall, format!("{text}\n")).unwrap();

    let undone = orchestrator.undo().unwrap();

    assert_eq!(undone.status, ChangeStatus::Blocked);
    assert!(undone.entries.is_empty());
}
