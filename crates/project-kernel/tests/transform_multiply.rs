//! „Multiplizieren“ (#148) in the Project Kernel: a row of `n` copies is one change
//! „Transformieren“ (`TransformObjects`) with `copies` = `n` and the step of the row; copy
//! `i` lies at `i` steps, each a Change Entry „created“, and Rückgängig takes the whole row
//! back byte for byte. The methods Verteilen and Füllen are the UI's: the kernel only knows
//! „`n` copies with a step“.

use project_kernel::{
    ChangeOperation, ChangeOutcome, ChangeStatus, NewWall, ObjectTransform, ParameterSetting,
    ProjectChange, Transformation, WallConnections, apply_change, validate_project_path,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

fn record_path(id: &str) -> String {
    format!("objects/{id}/object.json")
}

fn row(entity_ids: &[&str], step: Transformation, copies: u32) -> ProjectChange {
    ProjectChange::TransformObjects(ObjectTransform {
        entity_ids: entity_ids.iter().map(|id| id.to_string()).collect(),
        transformation: step,
        copies,
    })
}

fn axis(fixture: &ProjectFixture, id: &str) -> Value {
    let text = std::fs::read_to_string(fixture.path().join(record_path(id))).unwrap();
    serde_json::from_str::<Value>(&text).unwrap()["placement"]["axis"].clone()
}

#[track_caller]
fn accept(fixture: &ProjectFixture, change: &ProjectChange) -> ChangeOutcome {
    let outcome = apply_change(fixture.path(), change).unwrap();
    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    outcome
}

/// A project with the one wall wall-001 from (0, 0) to (4, 0) on the ground Storey.
fn project_with_one_wall() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    let wall = NewWall {
        base_storey: "storey-ground".to_string(),
        start: [0.0, 0.0],
        end: [4.0, 0.0],
        parameters: vec![
            ParameterSetting::number("height", 2.8),
            ParameterSetting::number("thickness", 0.24),
        ],
        connections: WallConnections::default(),
    };
    accept(&fixture, &ProjectChange::CreateWall(wall));
    fixture
}

#[test]
fn three_copies_at_a_spacing_of_three_metres_lie_at_three_six_and_nine_metres_each_created() {
    let fixture = project_with_one_wall();
    let before = fixture.files();

    let outcome = accept(
        &fixture,
        &row(
            &["wall-001"],
            Transformation::Move { offset: [0.0, 3.0] },
            3,
        ),
    );

    assert_eq!(
        outcome.new_entity_ids(),
        ["wall-002", "wall-003", "wall-004"]
    );
    assert_eq!(
        axis(&fixture, "wall-002"),
        json!([[0.0, 3.0, 0.0], [4.0, 3.0, 0.0]])
    );
    assert_eq!(
        axis(&fixture, "wall-003"),
        json!([[0.0, 6.0, 0.0], [4.0, 6.0, 0.0]])
    );
    assert_eq!(
        axis(&fixture, "wall-004"),
        json!([[0.0, 9.0, 0.0], [4.0, 9.0, 0.0]])
    );
    assert_eq!(
        axis(&fixture, "wall-001"),
        json!([[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]])
    );
    assert_eq!(
        outcome
            .entries()
            .iter()
            .map(|entry| (entry.entity_id(), entry.operation()))
            .collect::<Vec<_>>(),
        [
            ("wall-002", ChangeOperation::Created),
            ("wall-003", ChangeOperation::Created),
            ("wall-004", ChangeOperation::Created),
        ]
    );
    assert!(validate_project_path(fixture.path()).unwrap().is_success());

    // Rückgängig of the one change brings every file back byte for byte, all three copies
    // at once; only the ID counter stays.
    accept(&fixture, outcome.undo().unwrap());
    let but_counters = |files: Vec<(String, String)>| {
        files
            .into_iter()
            .filter(|(path, _)| path != "id-counters.json")
            .collect::<Vec<_>>()
    };
    assert_eq!(but_counters(fixture.files()), but_counters(before));
}

#[test]
fn a_rotated_row_turns_copy_by_copy_by_one_more_step_about_the_same_centre() {
    let fixture = project_with_one_wall();

    accept(
        &fixture,
        &row(
            &["wall-001"],
            Transformation::Rotate {
                centre: [0.0, 0.0],
                angle: 30.0,
            },
            3,
        ),
    );

    let half_root_three = 3f64.sqrt() / 2.0;
    for (id, [x, y]) in [
        ("wall-002", [4.0 * half_root_three, 2.0]),
        ("wall-003", [2.0, 4.0 * half_root_three]),
        ("wall-004", [0.0, 4.0]),
    ] {
        let end = axis(&fixture, id)[1].clone();
        let (end_x, end_y) = (end[0].as_f64().unwrap(), end[1].as_f64().unwrap());
        assert!(
            (end_x - x).abs() <= 1e-9 && (end_y - y).abs() <= 1e-9,
            "{id}: {end}"
        );
        assert_eq!(axis(&fixture, id)[0], json!([0.0, 0.0, 0.0]), "{id}");
    }
}
