//! „Schnittpunkt“ (`JoinCorners`): two walls whose axes are not parallel are
//! lengthened or shortened, each at the end nearer to the intersection of their axes, up to
//! that point, and connected there (Verknüpfung, see `wall_connections.rs`).

use project_kernel::{
    ChangeOutcome, ChangeStatus, NewWall, ProjectChange, ValidationSeverity, WallConnections,
    WallEnd, WallEndRef, apply_change,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WALL_001: &str = "objects/wall-001/object.json";
const WALL_002: &str = "objects/wall-002/object.json";
const WALL_003: &str = "objects/wall-003/object.json";

/// „Wand anlegen“ on the ground Storey with the start values of the wall tool.
fn create_wall(start: [f64; 2], end: [f64; 2]) -> ProjectChange {
    ProjectChange::CreateWall(NewWall {
        base_storey: "storey-ground".to_string(),
        start,
        end,
        parameters: vec![
            project_kernel::ParameterSetting::number("height", 2.8),
            project_kernel::ParameterSetting::number("thickness", 0.24),
        ],
        connections: WallConnections::default(),
    })
}

/// A project with one wall per axis, `wall-001`, `wall-002`, … in this order, made by
/// „Wand anlegen“.
fn project_with_walls(axes: &[([f64; 2], [f64; 2])]) -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    for &(start, end) in axes {
        let outcome = apply_change(fixture.path(), &create_wall(start, end)).unwrap();
        assert_eq!(outcome.status(), ChangeStatus::Accepted);
    }
    fixture
}

fn join_corners(wall_ids: &[&str]) -> ProjectChange {
    ProjectChange::JoinCorners(wall_ids.iter().map(|id| id.to_string()).collect())
}

fn read(fixture: &ProjectFixture, path: &str) -> String {
    std::fs::read_to_string(fixture.path().join(path)).unwrap()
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

/// `wall-001` from (0, 0) to (4, 0), its end connected to the end of `wall-002`.
const WALL_001_JOINED: &str = r#"{
  "id": "wall-001",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Wand",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground",
    "connections": {
      "end": [
        {
          "wallRef": "wall-002",
          "end": "end"
        }
      ]
    }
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
    "thickness": 0.24,
    "cutContourPen": 1,
    "referenceSide": "center"
  }
}
"#;

/// `wall-002` from (4, 3) to (4, 0), its end connected to the end of `wall-001`.
const WALL_002_JOINED: &str = r#"{
  "id": "wall-002",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Wand",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground",
    "connections": {
      "end": [
        {
          "wallRef": "wall-001",
          "end": "end"
        }
      ]
    }
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [
        4.0,
        3.0,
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
    "thickness": 0.24,
    "cutContourPen": 1,
    "referenceSide": "center"
  }
}
"#;

#[test]
fn a_wall_too_short_and_one_too_long_end_in_the_intersection_of_their_axes_and_are_connected_there()
{
    // wall-001 stops 1 m before the axis of wall-002, wall-002 runs 1 m past wall-001.
    let fixture = project_with_walls(&[([0.0, 0.0], [3.0, 0.0]), ([4.0, 3.0], [4.0, -1.0])]);

    let outcome = apply_change(fixture.path(), &join_corners(&["wall-001", "wall-002"])).unwrap();

    assert_accepted(&outcome);
    assert_eq!(read(&fixture, WALL_001), WALL_001_JOINED);
    assert_eq!(read(&fixture, WALL_002), WALL_002_JOINED);
    assert_eq!(changed_paths(&outcome), [WALL_001, WALL_002]);
}

/// The axis of the wall record at `path` in plan, `[[x, y]; 2]`.
fn plan_axis(fixture: &ProjectFixture, path: &str) -> [[f64; 2]; 2] {
    let json: Value = serde_json::from_str(&read(fixture, path)).unwrap();
    let point = |index: usize| {
        let at = |coordinate: usize| {
            json["placement"]["axis"][index][coordinate]
                .as_f64()
                .unwrap()
        };
        [at(0), at(1)]
    };
    [point(0), point(1)]
}

/// `references.connections` of the wall record at `path`, `null` without.
fn connections(fixture: &ProjectFixture, path: &str) -> Value {
    let json: Value = serde_json::from_str(&read(fixture, path)).unwrap();
    json["references"]["connections"].clone()
}

#[test]
fn a_slanted_wall_moves_its_nearer_end_to_the_intersection_and_its_far_end_stays() {
    // wall-002 runs along x + y = 6; its start (5, 1) is nearer to the corner (6, 0).
    let fixture = project_with_walls(&[([0.0, 0.0], [2.0, 0.0]), ([5.0, 1.0], [3.0, 3.0])]);

    let outcome = apply_change(fixture.path(), &join_corners(&["wall-002", "wall-001"])).unwrap();

    assert_accepted(&outcome);
    assert_eq!(changed_paths(&outcome), [WALL_002, WALL_001]);
    assert_eq!(plan_axis(&fixture, WALL_001), [[0.0, 0.0], [6.0, 0.0]]);
    assert_eq!(plan_axis(&fixture, WALL_002), [[6.0, 0.0], [3.0, 3.0]]);
    assert_eq!(
        connections(&fixture, WALL_001),
        json!({ "end": [{ "wallRef": "wall-002", "end": "start" }] })
    );
    assert_eq!(
        connections(&fixture, WALL_002),
        json!({ "start": [{ "wallRef": "wall-001", "end": "end" }] })
    );
}

#[test]
fn not_two_walls_an_unknown_id_and_parallel_axes_are_invalid_changes_that_write_nothing() {
    // wall-002 runs parallel to wall-001, the other way round; wall-003 crosses both.
    let fixture = project_with_walls(&[
        ([0.0, 0.0], [4.0, 0.0]),
        ([0.0, 3.0], [-2.0, 3.0]),
        ([5.0, -1.0], [5.0, 4.0]),
    ]);
    let before = fixture.files();

    for (wall_ids, reason) in [
        (
            &["wall-001", "wall-002"][..],
            "the axes of wall-001 and wall-002 are parallel and have no corner",
        ),
        (
            &["wall-001", "wall-009"][..],
            "wall-009 is no wall of the project",
        ),
        (
            &["wall-001"][..],
            "joining corners needs exactly two walls, not 1",
        ),
        (
            &["wall-001", "wall-002", "wall-003"][..],
            "joining corners needs exactly two walls, not 3",
        ),
        (
            &["wall-001", "wall-001"][..],
            "joining corners needs two different walls, not wall-001 twice",
        ),
    ] {
        let error = apply_change(fixture.path(), &join_corners(wall_ids)).unwrap_err();

        assert_eq!(error.to_string(), format!("invalid change: {reason}"));
        assert_eq!(fixture.files(), before);
    }
}

#[test]
fn rueckgaengig_restores_both_walls_byte_for_byte() {
    let fixture = project_with_walls(&[([0.0, 0.0], [3.0, 0.0]), ([4.0, 3.0], [4.0, -1.0])]);
    let before = fixture.files();

    let outcome = apply_change(fixture.path(), &join_corners(&["wall-001", "wall-002"])).unwrap();
    assert_accepted(&outcome);
    let undo = apply_change(fixture.path(), outcome.undo().unwrap()).unwrap();

    assert_accepted(&undo);
    assert_eq!(fixture.files(), before);
}

#[test]
fn a_window_that_no_longer_fits_its_shortened_wall_is_valid_with_a_warning_and_stays_as_it_is() {
    // The window spans 1.5 to 2.5 m along wall-001, which would end at 2.2 m.
    let fixture = project_with_walls(&[([0.0, 0.0], [4.0, 0.0]), ([2.2, 3.0], [2.2, -1.0])]);
    let window = include_str!(
        "../../../fixtures/valid-wall-hosted-opening/objects/wall-001/window-001.json"
    );
    fixture.write("objects/wall-001/window-001.json", window);

    let outcome = apply_change(fixture.path(), &join_corners(&["wall-001", "wall-002"])).unwrap();

    assert_accepted(&outcome);
    let warnings = outcome
        .report()
        .diagnostics_of(ValidationSeverity::Warning)
        .map(|diagnostic| diagnostic.message())
        .collect::<Vec<_>>();
    assert_eq!(
        warnings,
        ["window opening window-001 extends beyond host wall length 2.2"]
    );
    // Formwerk moves and shrinks nothing by itself.
    assert_eq!(
        std::fs::read_to_string(fixture.path().join("objects/wall-001/window-001.json")).unwrap(),
        window
    );
}

#[test]
fn a_moved_end_leaves_the_wall_it_was_connected_to_in_both_walls() {
    let fixture = project_with_walls(&[([0.0, 0.0], [3.0, 0.0]), ([4.0, 3.0], [4.0, -1.0])]);
    // wall-003 from (3, 0) to (3, 2), its start connected to the end of wall-001.
    let mut wall_003 = NewWall {
        base_storey: "storey-ground".to_string(),
        start: [3.0, 0.0],
        end: [3.0, 2.0],
        parameters: vec![
            project_kernel::ParameterSetting::number("height", 2.8),
            project_kernel::ParameterSetting::number("thickness", 0.24),
        ],
        connections: WallConnections::default(),
    };
    wall_003.connections.start.push(WallEndRef {
        wall_id: "wall-001".to_string(),
        end: WallEnd::End,
    });
    let created = apply_change(fixture.path(), &ProjectChange::CreateWall(wall_003)).unwrap();
    assert_accepted(&created);

    let outcome = apply_change(fixture.path(), &join_corners(&["wall-001", "wall-002"])).unwrap();

    assert_accepted(&outcome);
    assert_eq!(changed_paths(&outcome), [WALL_001, WALL_002, WALL_003]);
    assert_eq!(read(&fixture, WALL_001), WALL_001_JOINED);
    assert_eq!(connections(&fixture, WALL_003), Value::Null);
}

#[test]
fn joining_walls_joined_already_changes_no_file() {
    let fixture = project_with_walls(&[([0.0, 0.0], [3.0, 0.0]), ([4.0, 3.0], [4.0, -1.0])]);
    let joined = apply_change(fixture.path(), &join_corners(&["wall-001", "wall-002"])).unwrap();
    assert_accepted(&joined);

    let again = apply_change(fixture.path(), &join_corners(&["wall-002", "wall-001"])).unwrap();

    assert_accepted(&again);
    assert_eq!(changed_paths(&again), Vec::<String>::new());
}
