//! „Drehen“ (`TransformObjects` with the transformation `Rotate`, #144): the kernel turns
//! the axes of the components named about a centre in plan, rewrites only their records and
//! keeps everything else in them; connections to components that stay where they are
//! dissolve, as with „Verschieben“.

use project_kernel::{
    ChangeOutcome, ChangeStatus, NewWall, ObjectTransform, ProjectChange, ProjectKernelError,
    Transformation, WallConnections, WallEnd, WallEndRef, apply_change, validate_project_path,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WALL_001: &str = "objects/wall-001/object.json";
const WALL_002: &str = "objects/wall-002/object.json";
const WALL_003: &str = "objects/wall-003/object.json";

/// „Drehen“ of the components `entity_ids` about `centre` by `angle` degrees
/// counter-clockwise, without copies.
fn rotate(entity_ids: &[&str], centre: [f64; 2], angle: f64) -> ProjectChange {
    ProjectChange::TransformObjects(ObjectTransform {
        entity_ids: entity_ids.iter().map(|id| id.to_string()).collect(),
        transformation: Transformation::Rotate { centre, angle },
        copies: 0,
    })
}

/// Two Storeys, the upper one at 3.0 m.
const TWO_STOREYS: &str = include_str!("../../../fixtures/valid-two-storeys/storeys.json");

/// `wall-001` on the upper Storey from (0, 0) to (4, 0), with fields the kernel does not
/// know, in and beside its placement, in the compact layout of a record written by hand.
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

fn read(fixture: &ProjectFixture, path: &str) -> String {
    std::fs::read_to_string(fixture.path().join(path)).unwrap()
}

fn json_of(fixture: &ProjectFixture, path: &str) -> Value {
    serde_json::from_str(&read(fixture, path)).unwrap()
}

fn assert_accepted(outcome: &ChangeOutcome) {
    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
}

fn changed_paths(outcome: &ChangeOutcome) -> Vec<String> {
    outcome
        .changed_records()
        .iter()
        .map(|record| record.path().to_string_lossy().replace('\\', "/"))
        .collect()
}

#[test]
fn rotating_a_wall_by_90_degrees_turns_x_and_y_of_its_axis_about_the_centre_rounded_and_keeps_z_and_unknown_fields_in_order()
 {
    let fixture = ProjectFixture::empty_project();
    fixture.write("storeys.json", TWO_STOREYS);
    fixture.write(WALL_001, UPPER_WALL);

    let outcome = apply_change(fixture.path(), &rotate(&["wall-001"], [1.0, 0.0], 90.0)).unwrap();

    assert_accepted(&outcome);
    // In floating point, cos 90° is 6.1e-17; rounded to 1e-9 m nothing of it is left.
    assert_eq!(
        read(&fixture, WALL_001),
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
        1.0,
        -1.0,
        3.0
      ],
      [
        1.0,
        3.0,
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
    assert_eq!(changed_paths(&outcome), [WALL_001]);
    assert!(
        outcome.new_entity_ids().is_empty(),
        "rotating gives out no ID"
    );
}

#[test]
fn an_arc_wall_keeps_its_arc_angle_when_rotated() {
    let fixture = ProjectFixture::empty_project();
    fixture.write(
        WALL_001,
        r#"{"id":"wall-001","recordSchemaVersion":1,"type":"wall","role":"block","layerRef":"layer-001","references":{"baseStorey":"storey-ground"},"placement":{"coordinateFrame":"project","axis":[[0.0,0.0,0.0],[4.0,0.0,0.0]],"arcAngle":90.0},"parameters":{"height":2.8,"thickness":0.24}}"#,
    );

    let outcome = apply_change(fixture.path(), &rotate(&["wall-001"], [0.0, 0.0], -30.0)).unwrap();

    assert_accepted(&outcome);
    let wall = json_of(&fixture, WALL_001);
    assert_eq!(wall["placement"]["arcAngle"], json!(90.0));
    // (4, 0) turned by −30°: (4 cos 30°, −4 sin 30°), to 1e-9 m.
    assert_eq!(
        wall["placement"]["axis"],
        json!([[0.0, 0.0, 0.0], [3.464101615, -2.0, 0.0]])
    );
}

/// „Wand anlegen“ of a wall from `start` to `end` on the ground Storey, its start
/// connected to `connections`.
fn create_wall(
    fixture: &ProjectFixture,
    start: [f64; 2],
    end: [f64; 2],
    connections: Vec<WallEndRef>,
) {
    let wall = NewWall {
        base_storey: "storey-ground".to_string(),
        start,
        end,
        parameters: vec![
            project_kernel::ParameterSetting::number("height", 2.8),
            project_kernel::ParameterSetting::number("thickness", 0.24),
        ],
        connections: WallConnections {
            start: connections,
            ..WallConnections::default()
        },
    };
    let outcome = apply_change(fixture.path(), &ProjectChange::CreateWall(wall)).unwrap();
    assert_accepted(&outcome);
}

fn wall_end(wall_id: &str, end: WallEnd) -> WallEndRef {
    WallEndRef {
        wall_id: wall_id.to_string(),
        end,
    }
}

/// wall-001 (0, 0)–(4, 0), wall-002 (4, 0)–(4, 3) and wall-003 (4, 3)–(0, 3), connected
/// end to start at (4, 0) and (4, 3) by „Wand anlegen“.
fn project_with_three_walls() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    create_wall(&fixture, [0.0, 0.0], [4.0, 0.0], Vec::new());
    create_wall(
        &fixture,
        [4.0, 0.0],
        [4.0, 3.0],
        vec![wall_end("wall-001", WallEnd::End)],
    );
    create_wall(
        &fixture,
        [4.0, 3.0],
        [0.0, 3.0],
        vec![wall_end("wall-002", WallEnd::End)],
    );
    fixture
}

fn connections(fixture: &ProjectFixture, path: &str) -> Value {
    json_of(fixture, path)["references"]["connections"].clone()
}

#[test]
fn connections_between_rotated_walls_stay_and_those_to_a_wall_that_stays_dissolve_in_both() {
    let fixture = project_with_three_walls();

    let outcome = apply_change(
        fixture.path(),
        &rotate(&["wall-001", "wall-002"], [0.0, 0.0], 180.0),
    )
    .unwrap();

    assert_accepted(&outcome);
    assert_eq!(changed_paths(&outcome), [WALL_001, WALL_002, WALL_003]);
    assert_eq!(
        json_of(&fixture, WALL_002)["placement"]["axis"],
        json!([[-4.0, 0.0, 0.0], [-4.0, -3.0, 0.0]])
    );
    assert_eq!(
        connections(&fixture, WALL_001),
        json!({ "end": [{ "wallRef": "wall-002", "end": "start" }] })
    );
    assert_eq!(
        connections(&fixture, WALL_002),
        json!({ "start": [{ "wallRef": "wall-001", "end": "end" }] })
    );
    assert_eq!(connections(&fixture, WALL_003), Value::Null);
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}

#[test]
fn a_rotation_by_0_degrees_changes_nothing_not_even_a_connection_to_a_wall_that_stays() {
    for angle in [0.0, 360.0, -720.0] {
        let fixture = project_with_three_walls();
        let files_before = fixture.files();

        let outcome =
            apply_change(fixture.path(), &rotate(&["wall-002"], [1.0, 2.0], angle)).unwrap();

        assert_accepted(&outcome);
        assert!(outcome.changed_records().is_empty(), "{angle}°");
        assert_eq!(fixture.files(), files_before, "{angle}°");
    }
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
fn hosted_openings_rotate_with_their_wall_and_their_files_stay_unchanged() {
    for entity_ids in [vec!["wall-001"], vec!["window-001", "wall-001"]] {
        let fixture = project_with_hosted_openings();
        let files_before = fixture.files();

        let outcome = apply_change(fixture.path(), &rotate(&entity_ids, [0.0, 0.0], 45.0)).unwrap();

        assert_accepted(&outcome);
        assert_eq!(changed_paths(&outcome), [WALL_001], "{entity_ids:?}");
        let unchanged = |files: Vec<(String, String)>| {
            files
                .into_iter()
                .filter(|(path, _)| path != WALL_001)
                .collect::<Vec<_>>()
        };
        assert_eq!(unchanged(fixture.files()), unchanged(files_before));
    }
}

/// A Block in the coordinate frame of a host, but without one (`references.hostRef`).
const BLOCK_IN_HOST_FRAME: &str = r#"{
  "id": "column-001",
  "recordSchemaVersion": 1,
  "type": "column",
  "role": "block",
  "name": "Column without host",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "host",
    "axis": [
      [1.0, 1.0, 0.0],
      [1.0, 1.0, 2.8]
    ]
  },
  "parameters": {
    "height": 2.8
  }
}
"#;

#[test]
fn a_subblock_is_a_3d_object_with_a_host_for_every_change_of_a_list_of_components() {
    let fixture = project_with_hosted_openings();
    fixture.write("objects/column-001/object.json", BLOCK_IN_HOST_FRAME);

    // A host makes a Subblock, not the coordinate frame: the column has none, so it is no
    // Subblock but a component without an axis in the project's frame.
    for (change, reason) in [
        (
            rotate(&["column-001"], [0.0, 0.0], 90.0),
            "column-001 has no axis in plan to rotate",
        ),
        (
            ProjectChange::MoveObjects {
                entity_ids: vec!["column-001".to_string()],
                offset: [1.0, 0.0],
            },
            "column-001 has no axis in plan to move",
        ),
        (
            ProjectChange::MoveObjects {
                entity_ids: vec!["window-001".to_string()],
                offset: [1.0, 0.0],
            },
            "window-001 is a Subblock of wall-001 and moves only with its host",
        ),
        (
            ProjectChange::MoveToStoreys {
                entity_ids: vec!["door-001".to_string()],
                storeys: vec!["storey-ground".to_string()],
                copy: false,
            },
            "door-001 is a Subblock of wall-001 and goes to another storey only with its host",
        ),
    ] {
        let error = apply_change(fixture.path(), &change).unwrap_err();

        assert!(
            matches!(&error, ProjectKernelError::InvalidChange { reason: actual } if actual == reason),
            "{change:?}: {error:?}"
        );
    }
}

#[test]
fn rotating_a_subblock_alone_a_component_without_axis_an_unknown_id_or_nothing_is_an_invalid_change()
 {
    let fixture = project_with_hosted_openings();
    fixture.write(
        "objects/slab-direct-001/object.json",
        include_str!("../../../fixtures/valid-thickness-rules/objects/slab-direct-001/object.json"),
    );
    let files_before = fixture.files();

    for (change, reason) in [
        (
            rotate(&["window-001"], [0.0, 0.0], 90.0),
            "window-001 is a Subblock of wall-001 and rotates only with its host",
        ),
        (
            rotate(&["wall-001", "slab-direct-001"], [0.0, 0.0], 90.0),
            "slab-direct-001 has no axis in plan to rotate",
        ),
        (
            rotate(&["wall-001", "wall-009"], [0.0, 0.0], 90.0),
            "wall-009 is no 3D Object of the project",
        ),
        (
            rotate(&[], [0.0, 0.0], 90.0),
            "rotating needs at least one 3D Object",
        ),
    ] {
        let error = apply_change(fixture.path(), &change).unwrap_err();

        assert!(
            matches!(&error, ProjectKernelError::InvalidChange { reason: actual } if actual == reason),
            "{change:?}: {error:?}"
        );
        assert_eq!(fixture.files(), files_before, "{change:?}");
    }
}

#[test]
fn a_rotation_whose_result_has_a_validation_error_is_blocked_and_writes_nothing() {
    let fixture = ProjectFixture::new();
    let files_before = fixture.files();

    let outcome =
        apply_change(fixture.path(), &rotate(&["wall-001"], [0.0, 0.0], f64::NAN)).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert!(outcome.changed_records().is_empty());
    assert_eq!(fixture.files(), files_before);
}

#[test]
fn undo_of_a_rotation_restores_every_file_byte_for_byte_and_redo_rotates_again() {
    let fixture = project_with_three_walls();
    let files_before = fixture.files();
    let outcome = apply_change(fixture.path(), &rotate(&["wall-002"], [4.0, 0.0], 90.0)).unwrap();
    assert_accepted(&outcome);
    let files_after = fixture.files();

    apply_change(fixture.path(), outcome.undo().unwrap()).unwrap();
    assert_eq!(fixture.files(), files_before);

    apply_change(fixture.path(), outcome.redo().unwrap()).unwrap();
    assert_eq!(fixture.files(), files_after);
    // The Change Entries name the rotated wall and both walls that lose their connection.
    let ids = outcome
        .entries()
        .iter()
        .map(|entry| entry.entity_id())
        .collect::<Vec<_>>();
    assert_eq!(ids.len(), 3, "{ids:?}");
}
