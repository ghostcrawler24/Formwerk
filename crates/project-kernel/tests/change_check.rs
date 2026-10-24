//! Prüfen ohne Anwenden (#221) at Seam A (ADR 0001): a change is checked on a project state
//! in memory and gives the same Change Entries and report as „Änderung anwenden“, with the
//! new state in memory, without writing; further changes can be checked on that state.
//! Both carry the Herkunft of the change, the user or the AI.

use project_kernel::{
    ChangeSource, ChangeStatus, NewWall, ParameterSetting, ProjectChange, apply_change,
    apply_change_from, check_change, load_project,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// „Wand anlegen“ of a wall from `start` to `end` on the ground Storey.
fn create_wall(start: [f64; 2], end: [f64; 2]) -> ProjectChange {
    create_wall_on("storey-ground", start, end)
}

/// „Wand anlegen“ of a wall from `start` to `end` on the Storey `base_storey`.
fn create_wall_on(base_storey: &str, start: [f64; 2], end: [f64; 2]) -> ProjectChange {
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

/// wall-001 from (0, 0) to (4, 0).
fn project_with_a_wall() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    let outcome = apply_change(fixture.path(), &create_wall([0.0, 0.0], [4.0, 0.0])).unwrap();
    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    fixture
}

fn move_wall_001() -> ProjectChange {
    ProjectChange::MoveObjects {
        entity_ids: vec!["wall-001".to_string()],
        offset: [1.0, 0.5],
    }
}

#[test]
fn checking_gives_the_outcome_of_applying_and_leaves_the_folder_unchanged() {
    let checked = project_with_a_wall();
    let applied = project_with_a_wall();
    let files_before = checked.files();

    let check = check_change(
        &load_project(checked.path()).unwrap(),
        &move_wall_001(),
        &ChangeSource::User,
    )
    .unwrap();
    let outcome = apply_change(applied.path(), &move_wall_001()).unwrap();

    assert_eq!(check.outcome().status(), ChangeStatus::Accepted);
    assert_eq!(check.outcome().entries(), outcome.entries());
    assert_eq!(check.outcome().report(), outcome.report());
    assert_eq!(check.outcome(), &outcome);
    assert_eq!(checked.files(), files_before);
}

#[test]
fn two_changes_checked_in_turn_give_the_outcomes_of_applying_them_in_turn() {
    let checked = project_with_a_wall();
    let applied = project_with_a_wall();
    let files_before = checked.files();
    // The second change needs the wall the first one creates.
    let changes = [
        create_wall([0.0, 3.0], [4.0, 3.0]),
        ProjectChange::MoveObjects {
            entity_ids: vec!["wall-002".to_string()],
            offset: [0.0, 1.0],
        },
    ];
    let source = ChangeSource::Ai {
        allowed_once: Vec::new(),
    };

    let mut state = load_project(checked.path()).unwrap();
    for change in &changes {
        let (checked_outcome, after) = check_change(&state, change, &source).unwrap().into_parts();
        let applied_outcome = apply_change_from(applied.path(), change, &source).unwrap();

        assert_eq!(checked_outcome.status(), ChangeStatus::Accepted);
        assert_eq!(checked_outcome, applied_outcome);
        state = after.expect("an accepted change gives the state after it");
    }
    assert_eq!(checked.files(), files_before);
}

#[test]
fn a_blocked_change_gives_no_state_after_it() {
    let fixture = project_with_a_wall();

    // A wall on a Storey the project lacks is a Validation Error.
    let check = check_change(
        &load_project(fixture.path()).unwrap(),
        &create_wall_on("storey-upper", [0.0, 3.0], [4.0, 3.0]),
        &ChangeSource::User,
    )
    .unwrap();

    assert_eq!(check.outcome().status(), ChangeStatus::Blocked);
    assert!(check.outcome().entries().is_empty());
    assert!(check.after().is_none());
}
