//! „Höhe ändern“ (`ChangeHeight`): the kernel gives a wall a new height and rewrites only
//! `parameters.height` of its record; the axis and every other field stay.

use project_kernel::{ChangeStatus, ProjectChange, ProjectKernelError, apply_change};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WALL_001: &str = "objects/wall-001/object.json";

/// „Höhe ändern“ of the wall `wall_id` to `height` metres.
fn change_height(wall_id: &str, height: f64) -> ProjectChange {
    ProjectChange::ChangeHeight {
        wall_id: wall_id.to_string(),
        height,
    }
}

/// `wall-001` with a field the kernel does not know, in the compact layout of a record
/// written by hand.
const WALL: &str = r#"{
  "id": "wall-001",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]]
  },
  "parameters": {
    "height": 2.8,
    "thickness": 0.24,
    "finish": "plaster"
  }
}
"#;

#[test]
fn changing_the_height_writes_only_the_height() {
    let fixture = ProjectFixture::empty_project();
    fixture.write(WALL_001, WALL);

    let outcome = apply_change(fixture.path(), &change_height("wall-001", 3.1)).unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    let written: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(fixture.path().join(WALL_001)).unwrap())
            .unwrap();
    let mut expected: serde_json::Value = serde_json::from_str(WALL).unwrap();
    expected["parameters"]["height"] = serde_json::json!(3.1);
    assert_eq!(written, expected);
    let changed = outcome
        .changed_records()
        .iter()
        .map(|record| record.path().to_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(changed, [WALL_001]);
    assert!(outcome.new_entity_ids().is_empty());
    assert!(outcome.undo().is_some());
}

#[test]
fn a_height_of_zero_or_less_is_blocked_and_writes_nothing() {
    for height in [0.0, -1.0, f64::NAN] {
        let fixture = ProjectFixture::new();
        let files_before = fixture.files();

        let outcome = apply_change(fixture.path(), &change_height("wall-001", height)).unwrap();

        assert_eq!(outcome.status(), ChangeStatus::Blocked, "{height}");
        assert!(
            outcome
                .report()
                .diagnostics()
                .iter()
                .any(|diagnostic| diagnostic
                    .message()
                    .contains("wall wall-001 parameters.height must be greater than zero")),
            "{height}: {:?}",
            outcome.report()
        );
        assert!(outcome.changed_records().is_empty());
        assert!(outcome.undo().is_none());
        assert_eq!(fixture.files(), files_before, "{height}");
    }
}

#[test]
fn an_unknown_id_or_a_component_that_is_no_wall_is_an_invalid_change() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/slab-direct-001/object.json",
        include_str!("../../../fixtures/valid-thickness-rules/objects/slab-direct-001/object.json"),
    );
    let files_before = fixture.files();

    for (wall_id, reason) in [
        ("wall-009", "wall-009 is no 3D Object of the project"),
        ("slab-direct-001", "slab-direct-001 is no wall"),
    ] {
        let error = apply_change(fixture.path(), &change_height(wall_id, 3.0)).unwrap_err();

        assert!(
            matches!(&error, ProjectKernelError::InvalidChange { reason: actual } if actual == reason),
            "{wall_id}: {error:?}"
        );
        assert_eq!(fixture.files(), files_before, "{wall_id}");
    }
}
