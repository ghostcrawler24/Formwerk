//! „Verschieben“ (`MoveObjects`): the kernel adds an offset in plan to the axis of the
//! components named, rewrites only their records and keeps everything else in them.

use project_kernel::{
    ChangeStatus, ProjectChange, ProjectKernelError, apply_change, validate_project_path,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WALL_001: &str = "objects/wall-001/object.json";

/// „Verschieben“ of the components `entity_ids` by `offset` in plan.
fn move_objects(entity_ids: &[&str], offset: [f64; 2]) -> ProjectChange {
    ProjectChange::MoveObjects {
        entity_ids: entity_ids.iter().map(|id| id.to_string()).collect(),
        offset,
    }
}

/// Two Storeys, the upper one at 3.0 m.
const TWO_STOREYS: &str = include_str!("../../../fixtures/valid-two-storeys/storeys.json");

/// `wall-001` on the upper Storey, with fields the kernel does not know, in and beside its
/// placement, and in the compact layout of a record written by hand.
const UPPER_WALL: &str = r#"{
  "id": "wall-001",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Upper Wall",
  "comment": "drawn by hand",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-upper"
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [0.0, 0.0, 3.0],
      [4.0, 0.0, 3.0]
    ],
    "snapTo": "grid"
  },
  "parameters": {
    "height": 2.8,
    "thickness": 0.24
  }
}
"#;

#[test]
fn moving_a_wall_changes_only_x_and_y_of_its_axis_and_keeps_z_and_unknown_fields_in_order() {
    let fixture = ProjectFixture::empty_project();
    fixture.write("storeys.json", TWO_STOREYS);
    fixture.write(WALL_001, UPPER_WALL);

    let outcome = apply_change(fixture.path(), &move_objects(&["wall-001"], [1.5, -0.25])).unwrap();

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
  "name": "Upper Wall",
  "comment": "drawn by hand",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-upper"
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [
        1.5,
        -0.25,
        3.0
      ],
      [
        5.5,
        -0.25,
        3.0
      ]
    ],
    "snapTo": "grid"
  },
  "parameters": {
    "height": 2.8,
    "thickness": 0.24
  }
}
"#
    );
    let changed = outcome
        .changed_records()
        .iter()
        .map(|record| record.path().to_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(changed, [WALL_001], "moving gives out no ID");
    assert!(outcome.new_entity_ids().is_empty());
}

#[test]
fn a_moved_coordinate_is_rounded_to_a_nanometre_so_no_floating_point_rest_reaches_the_file() {
    let fixture = ProjectFixture::new();
    let wall = std::fs::read_to_string(fixture.path().join(WALL_001))
        .unwrap()
        .replace("[0.0, 0.0, 0.0]", "[0.1, 0.0, 0.0]");
    fixture.write(WALL_001, wall);

    // In floating point, 0.1 + 0.2 is 0.30000000000000004.
    let outcome = apply_change(fixture.path(), &move_objects(&["wall-001"], [0.2, 0.0])).unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    let text = std::fs::read_to_string(fixture.path().join(WALL_001)).unwrap();
    assert!(
        text.contains("      [\n        0.3,\n        0.0,\n        0.0\n      ],\n"),
        "{text}"
    );
}

/// The wall `wall-001` hosting `window-001` and `door-001`, in the host's coordinate frame.
fn project_with_hosted_openings() -> ProjectFixture {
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
    fixture
}

#[test]
fn hosted_openings_move_with_their_wall_and_their_files_stay_unchanged() {
    for entity_ids in [vec!["wall-001"], vec!["window-001", "wall-001"]] {
        let fixture = project_with_hosted_openings();
        let files_before = fixture.files();

        let outcome = apply_change(fixture.path(), &move_objects(&entity_ids, [1.0, 2.0])).unwrap();

        assert_eq!(outcome.status(), ChangeStatus::Accepted, "{entity_ids:?}");
        assert!(outcome.report().is_success());
        assert!(validate_project_path(fixture.path()).unwrap().is_success());
        let changed = outcome
            .changed_records()
            .iter()
            .map(|record| record.path().to_str().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(changed, [WALL_001], "{entity_ids:?}");
        let unchanged = |files: Vec<(String, String)>| {
            files
                .into_iter()
                .filter(|(path, _)| path != WALL_001)
                .collect::<Vec<_>>()
        };
        assert_eq!(unchanged(fixture.files()), unchanged(files_before));
    }
}

#[test]
fn moving_a_subblock_alone_a_component_without_axis_an_unknown_id_or_nothing_is_an_invalid_change()
{
    let fixture = project_with_hosted_openings();
    fixture.write(
        "objects/slab-direct-001/object.json",
        include_str!("../../../fixtures/valid-thickness-rules/objects/slab-direct-001/object.json"),
    );
    let files_before = fixture.files();

    for (entity_ids, reason) in [
        (
            vec!["window-001"],
            "window-001 is a Subblock of wall-001 and moves only with its host",
        ),
        (
            vec!["wall-001", "slab-direct-001"],
            "slab-direct-001 has no axis in plan to move",
        ),
        (
            vec!["wall-001", "wall-009"],
            "wall-009 is no 3D Object of the project",
        ),
        (vec![], "moving needs at least one 3D Object"),
    ] {
        let error =
            apply_change(fixture.path(), &move_objects(&entity_ids, [1.0, 0.0])).unwrap_err();

        assert!(
            matches!(&error, ProjectKernelError::InvalidChange { reason: actual } if actual == reason),
            "{entity_ids:?}: {error:?}"
        );
        assert_eq!(fixture.files(), files_before, "{entity_ids:?}");
    }
}

#[test]
fn a_move_whose_result_has_a_validation_error_is_blocked_and_writes_nothing() {
    let fixture = ProjectFixture::new();
    let files_before = fixture.files();

    let outcome = apply_change(
        fixture.path(),
        &move_objects(&["wall-001"], [f64::NAN, 0.0]),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert!(outcome.changed_records().is_empty());
    assert!(outcome.undo().is_none());
    assert_eq!(fixture.files(), files_before);
}
