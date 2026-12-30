//! „Lauflinie bearbeiten“ (#610) at Seam A (ADR 0001): a point of the Walking Line of a stair is
//! moved, inserted or deleted, one record changes and nothing else of the stair does.

use std::path::Path;

use project_kernel::{
    ChangeOutcome, ChangeStatus, ProjectChange, WalkingLineEdit, WalkingLineOperation,
    apply_change, derive_stair_parameters, load_project,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const STAIR: &str = include_str!("../../../fixtures/valid-stair/objects/stair-001/object.json");
const STOREYS: &str = include_str!("../../../fixtures/valid-stair/storeys.json");

/// The stair-001 of `valid-stair`: it rises 2.8 m on the straight Walking Line (1, 2) to (5.2, 2),
/// 1 m wide.
fn project() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    fixture.write("storeys.json", STOREYS);
    fixture.write("objects/stair-001/object.json", STAIR);
    fixture
}

/// The change of the stair `id` by `operation`.
fn edit(id: &str, operation: WalkingLineOperation) -> ProjectChange {
    ProjectChange::EditWalkingLine(WalkingLineEdit {
        stair_id: id.to_string(),
        operation,
    })
}

/// The accepted outcome of `operation` on stair-001 of `fixture`.
#[track_caller]
fn accepted(fixture: &ProjectFixture, operation: WalkingLineOperation) -> ChangeOutcome {
    let outcome = apply_change(fixture.path(), &edit("stair-001", operation)).unwrap();
    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report().diagnostics()
    );
    outcome
}

/// The record of stair-001 in `fixture`.
fn stair(fixture: &ProjectFixture) -> Value {
    let path = fixture.path().join("objects/stair-001/object.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// The number of landings of the only stair of `fixture`.
fn landings(fixture: &ProjectFixture) -> usize {
    let snapshot = load_project(fixture.path()).unwrap();
    derive_stair_parameters(&snapshot)[0]
        .layout()
        .landings()
        .len()
}

/// The error of `operation` on the object `id`, after which `fixture` is as before.
#[track_caller]
fn assert_invalid(
    fixture: &ProjectFixture,
    id: &str,
    operation: WalkingLineOperation,
    message: &str,
) {
    let before = stair(fixture);
    let error = apply_change(fixture.path(), &edit(id, operation)).unwrap_err();
    assert_eq!(error.to_string(), format!("invalid change: {message}"));
    assert_eq!(stair(fixture), before);
}

#[test]
fn inserting_moving_and_deleting_a_point_changes_only_the_walking_line() {
    let fixture = project();
    let original = stair(&fixture);

    let outcome = accepted(
        &fixture,
        WalkingLineOperation::InsertPoint {
            segment: 0,
            point: [3.5, 2.0],
        },
    );

    let paths: Vec<&Path> = outcome
        .changed_records()
        .iter()
        .map(|record| record.path())
        .collect();
    assert_eq!(paths, [Path::new("objects/stair-001/object.json")]);
    let mut expected = original.clone();
    expected["placement"]["walkingLine"] = json!([[1.0, 2.0], [3.5, 2.0], [5.2, 2.0]]);
    assert_eq!(stair(&fixture), expected);
    assert_eq!(
        landings(&fixture),
        0,
        "a point on the line makes no landing"
    );

    accepted(
        &fixture,
        WalkingLineOperation::MovePoint {
            index: 2,
            to: [3.5, 5.0],
        },
    );

    expected["placement"]["walkingLine"] = json!([[1.0, 2.0], [3.5, 2.0], [3.5, 5.0]]);
    assert_eq!(stair(&fixture), expected);
    assert_eq!(landings(&fixture), 1, "a turn makes a landing");

    accepted(&fixture, WalkingLineOperation::DeletePoint { index: 1 });

    expected["placement"]["walkingLine"] = json!([[1.0, 2.0], [3.5, 5.0]]);
    assert_eq!(stair(&fixture), expected);
    assert_eq!(landings(&fixture), 0);
}

#[test]
fn the_ends_of_the_walking_line_can_go_while_two_points_stay() {
    let fixture = project();
    accepted(
        &fixture,
        WalkingLineOperation::InsertPoint {
            segment: 0,
            point: [3.0, 2.0],
        },
    );

    accepted(&fixture, WalkingLineOperation::DeletePoint { index: 0 });

    assert_eq!(
        stair(&fixture)["placement"]["walkingLine"],
        json!([[3.0, 2.0], [5.2, 2.0]])
    );
    for index in [0, 1] {
        assert_invalid(
            &fixture,
            "stair-001",
            WalkingLineOperation::DeletePoint { index },
            "at least 2 points must stay in the Walking Line of stair-001",
        );
    }
}

#[test]
fn a_walking_line_no_stair_can_be_built_on_blocks_the_change() {
    let fixture = project();
    let before = stair(&fixture);
    for (operation, reason) in [
        (
            WalkingLineOperation::MovePoint {
                index: 1,
                to: [1.0, 2.0],
            },
            "point 2 must not lie on the point before it",
        ),
        (
            WalkingLineOperation::InsertPoint {
                segment: 0,
                point: [1.2, 2.2],
            },
            "is too short after point 1",
        ),
        (
            WalkingLineOperation::InsertPoint {
                segment: 0,
                point: [6.0, 2.0],
            },
            "must not run back on itself at point 2",
        ),
    ] {
        let outcome = apply_change(fixture.path(), &edit("stair-001", operation)).unwrap();

        assert_eq!(outcome.status(), ChangeStatus::Blocked, "{operation:?}");
        let diagnostics = outcome.report().diagnostics();
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.message().contains(reason)),
            "{operation:?}: {diagnostics:?}"
        );
        assert_eq!(stair(&fixture), before);
    }
}

#[test]
fn a_missing_point_or_piece_a_point_not_finite_and_no_stair_are_invalid() {
    let fixture = project();
    for (operation, message) in [
        (
            WalkingLineOperation::MovePoint {
                index: 2,
                to: [0.0, 0.0],
            },
            "stair-001 has no point 2 in its Walking Line",
        ),
        (
            WalkingLineOperation::DeletePoint { index: 2 },
            "stair-001 has no point 2 in its Walking Line",
        ),
        (
            WalkingLineOperation::InsertPoint {
                segment: 1,
                point: [0.0, 0.0],
            },
            "stair-001 has no piece 1 in its Walking Line",
        ),
        (
            WalkingLineOperation::MovePoint {
                index: 0,
                to: [f64::NAN, 0.0],
            },
            "a point of a Walking Line must be finite",
        ),
    ] {
        assert_invalid(&fixture, "stair-001", operation, message);
    }
    assert_invalid(
        &fixture,
        "stair-009",
        WalkingLineOperation::DeletePoint { index: 0 },
        "stair-009 is no stair",
    );
}
