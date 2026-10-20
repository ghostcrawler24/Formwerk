//! „Dicke ändern“ (`ChangeThickness`): the kernel gives a wall a new total thickness and
//! rewrites only `parameters.thickness` of its record; the axis, which is its reference line,
//! stays where it is.

use project_kernel::{
    ChangeStatus, ProjectChange, ProjectKernelError, apply_change, validate_project_path,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WALL_001: &str = "objects/wall-001/object.json";

/// „Dicke ändern“ of the wall `wall_id` to `thickness` metres.
fn change_thickness(wall_id: &str, thickness: f64) -> ProjectChange {
    ProjectChange::ChangeThickness {
        wall_id: wall_id.to_string(),
        thickness,
    }
}

/// `wall-001` with the Reference Side `left` and fields the kernel does not know, in and
/// beside its parameters, in the compact layout of a record written by hand.
const LEFT_WALL: &str = r#"{
  "id": "wall-001",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Left Wall",
  "comment": "drawn by hand",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [0.0, 0.0, 0.0],
      [4.0, 0.0, 0.0]
    ]
  },
  "parameters": {
    "height": 2.8,
    "thickness": 0.24,
    "finish": "plaster",
    "referenceSide": "left"
  }
}
"#;

#[test]
fn changing_the_thickness_writes_only_the_thickness_and_keeps_axis_and_unknown_fields() {
    let fixture = ProjectFixture::empty_project();
    fixture.write(WALL_001, LEFT_WALL);

    let outcome = apply_change(fixture.path(), &change_thickness("wall-001", 0.365)).unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    assert_eq!(
        std::fs::read_to_string(fixture.path().join(WALL_001)).unwrap(),
        r#"{
  "id": "wall-001",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Left Wall",
  "comment": "drawn by hand",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [
        0.0,
        0.0,
        0.0
      ],
      [
        4.0,
        0.0,
        0.0
      ]
    ]
  },
  "parameters": {
    "height": 2.8,
    "thickness": 0.365,
    "finish": "plaster",
    "referenceSide": "left"
  }
}
"#
    );
    let changed = outcome
        .changed_records()
        .iter()
        .map(|record| record.path().to_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        changed,
        [WALL_001],
        "changing the thickness gives out no ID"
    );
    assert!(outcome.new_entity_ids().is_empty());
    assert!(outcome.undo().is_some());
}

#[test]
fn hosted_openings_stay_when_their_wall_gets_a_new_thickness() {
    let fixture = ProjectFixture::new();
    fixture.write(
        WALL_001,
        include_str!("../../../fixtures/valid-wall-hosted-opening/objects/wall-001/object.json"),
    );
    fixture.write(
        "objects/wall-001/window-001.json",
        include_str!(
            "../../../fixtures/valid-wall-hosted-opening/objects/wall-001/window-001.json"
        ),
    );
    fixture.write(
        "objects/wall-001/door-001.json",
        include_str!("../../../fixtures/valid-wall-hosted-opening/objects/wall-001/door-001.json"),
    );
    let files_before = fixture.files();

    let outcome = apply_change(fixture.path(), &change_thickness("wall-001", 0.3)).unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
    let unchanged = |files: Vec<(String, String)>| {
        files
            .into_iter()
            .filter(|(path, _)| path != WALL_001)
            .collect::<Vec<_>>()
    };
    assert_eq!(unchanged(fixture.files()), unchanged(files_before));
}

#[test]
fn a_thickness_of_zero_or_less_is_blocked_and_writes_nothing() {
    for thickness in [0.0, -0.1, f64::NAN] {
        let fixture = ProjectFixture::new();
        let files_before = fixture.files();

        let outcome =
            apply_change(fixture.path(), &change_thickness("wall-001", thickness)).unwrap();

        assert_eq!(outcome.status(), ChangeStatus::Blocked, "{thickness}");
        assert!(
            outcome
                .report()
                .diagnostics()
                .iter()
                .any(|diagnostic| diagnostic
                    .message()
                    .contains("wall wall-001 parameters.thickness must be greater than zero")),
            "{thickness}: {:?}",
            outcome.report()
        );
        assert!(outcome.changed_records().is_empty());
        assert!(outcome.undo().is_none());
        assert_eq!(fixture.files(), files_before, "{thickness}");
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
        let error = apply_change(fixture.path(), &change_thickness(wall_id, 0.3)).unwrap_err();

        assert!(
            matches!(&error, ProjectKernelError::InvalidChange { reason: actual } if actual == reason),
            "{wall_id}: {error:?}"
        );
        assert_eq!(fixture.files(), files_before, "{wall_id}");
    }
}
