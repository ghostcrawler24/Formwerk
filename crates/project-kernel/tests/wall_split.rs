//! „Wand teilen“ (`SplitWall`): a new point on the axis of a wall goes to a target point in
//! plan; the wall keeps its ID up to the new point, and a new wall with the same parameters
//! runs from there to the old end, connected to the first one at the new point.

use project_kernel::{
    ChangeOutcome, ChangeStatus, NewWall, ProjectChange, ProjectKernelError, ValidationSeverity,
    WallConnections, WallEnd, WallEndRef, WallSplit, apply_change, validate_project_path,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WALL_001: &str = "objects/wall-001/object.json";
const WALL_002: &str = "objects/wall-002/object.json";
const WALL_003: &str = "objects/wall-003/object.json";

/// „Wand teilen“ of `wall_id` at `distance` from the start of its axis, the new point going
/// to `target`, connected to nothing there.
fn split_wall(wall_id: &str, distance: f64, target: [f64; 2]) -> ProjectChange {
    ProjectChange::SplitWall(WallSplit {
        wall_id: wall_id.to_string(),
        distance,
        target,
        connections: Vec::new(),
    })
}

/// „Wand anlegen“ of a wall from `start` to `end` on the ground Storey, connected at its
/// start to `connections`.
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
            end: Vec::new(),
            ..WallConnections::default()
        },
    };
    let outcome = apply_change(fixture.path(), &ProjectChange::CreateWall(wall)).unwrap();
    assert_eq!(outcome.status(), ChangeStatus::Accepted);
}

fn wall_end(wall_id: &str, end: WallEnd) -> WallEndRef {
    WallEndRef {
        wall_id: wall_id.to_string(),
        end,
    }
}

/// wall-001 from (0, 0) to (4, 0) and wall-002 from (4, 0) to (4, 3), connected at the
/// corner (4, 0) by „Wand anlegen“.
fn project_with_corner() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    create_wall(&fixture, [0.0, 0.0], [4.0, 0.0], Vec::new());
    create_wall(
        &fixture,
        [4.0, 0.0],
        [4.0, 3.0],
        vec![wall_end("wall-001", WallEnd::End)],
    );
    fixture
}

/// The paths of the records `outcome` changed, with `/`.
fn changed_paths(outcome: &ChangeOutcome) -> Vec<String> {
    outcome
        .changed_records()
        .iter()
        .map(|record| record.path().to_string_lossy().replace('\\', "/"))
        .collect()
}

fn read(fixture: &ProjectFixture, path: &str) -> String {
    std::fs::read_to_string(fixture.path().join(path)).unwrap()
}

/// The record at `path`, parsed.
fn json(fixture: &ProjectFixture, path: &str) -> serde_json::Value {
    serde_json::from_str(&read(fixture, path)).unwrap()
}

#[test]
fn splitting_a_wall_in_the_middle_with_a_target_beside_it_gives_two_connected_walls_and_the_old_end_connections_go_to_the_new_one()
 {
    let fixture = project_with_corner();

    let outcome = apply_change(fixture.path(), &split_wall("wall-001", 2.0, [2.0, 1.0])).unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    assert_eq!(outcome.new_entity_ids(), ["wall-003"]);
    assert_eq!(
        changed_paths(&outcome),
        [WALL_001, WALL_003, WALL_002, "id-counters.json"]
    );
    // The old wall keeps its ID and runs from its start to the new point.
    assert_eq!(
        json(&fixture, WALL_001)["placement"]["axis"],
        serde_json::json!([[0.0, 0.0, 0.0], [2.0, 1.0, 0.0]])
    );
    assert_eq!(
        json(&fixture, WALL_001)["references"]["connections"],
        serde_json::json!({ "end": [{ "wallRef": "wall-003", "end": "start" }] })
    );
    // The new wall runs from the new point to the old end, with the same fields in the same
    // order, and takes over the connection of the old end.
    assert_eq!(
        read(&fixture, WALL_003),
        r#"{
  "id": "wall-003",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Wand",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground",
    "connections": {
      "start": [
        {
          "wallRef": "wall-001",
          "end": "end"
        }
      ],
      "end": [
        {
          "wallRef": "wall-002",
          "end": "start"
        }
      ]
    }
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [
        2.0,
        1.0,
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
"#
    );
    // The partner of the old end is connected to the new wall instead, and stays in place.
    assert_eq!(
        json(&fixture, WALL_002)["references"]["connections"],
        serde_json::json!({ "start": [{ "wallRef": "wall-003", "end": "end" }] })
    );
    assert_eq!(
        json(&fixture, WALL_002)["placement"]["axis"],
        serde_json::json!([[4.0, 0.0, 0.0], [4.0, 3.0, 0.0]])
    );
    assert_eq!(
        json(&fixture, "id-counters.json")["counters"],
        serde_json::json!({ "wall": 3 })
    );
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}

const WINDOW_IN_WALL_001: &str = "objects/wall-001/window-001.json";
const WINDOW_IN_WALL_002: &str = "objects/wall-002/window-001.json";
const DOOR_IN_WALL_001: &str = "objects/wall-001/door-001.json";

/// The wall `wall-001` from (0, 0) to (4, 0) hosting `window-001` (centre 2.0 m from its
/// start, 1.0 m wide) and `door-001` (centre 0.7 m, 0.9 m wide).
fn project_with_hosted_openings() -> ProjectFixture {
    let fixture = ProjectFixture::new();
    fixture.write(
        WALL_001,
        include_str!("../../../fixtures/valid-wall-hosted-opening/objects/wall-001/object.json"),
    );
    fixture.write(
        WINDOW_IN_WALL_001,
        include_str!(
            "../../../fixtures/valid-wall-hosted-opening/objects/wall-001/window-001.json"
        ),
    );
    fixture.write(
        DOOR_IN_WALL_001,
        include_str!("../../../fixtures/valid-wall-hosted-opening/objects/wall-001/door-001.json"),
    );
    fixture
}

#[test]
fn a_window_beyond_the_new_point_goes_into_the_new_wall_with_its_distance_from_there_and_one_before_it_stays()
 {
    let fixture = project_with_hosted_openings();
    let window_before = read(&fixture, WINDOW_IN_WALL_001);
    let door_before = read(&fixture, DOOR_IN_WALL_001);

    let outcome = apply_change(fixture.path(), &split_wall("wall-001", 1.2, [1.2, 1.0])).unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    assert_eq!(
        changed_paths(&outcome),
        [
            WALL_001,
            WALL_002,
            WINDOW_IN_WALL_002,
            WINDOW_IN_WALL_001,
            "id-counters.json"
        ]
    );
    assert!(!fixture.path().join(WINDOW_IN_WALL_001).exists());
    // Only the host and the distance change: 2.0 m from the old start is 0.8 m from the new
    // point, where the new wall starts.
    assert_eq!(
        read(&fixture, WINDOW_IN_WALL_002),
        window_before
            .replace(r#""hostRef": "wall-001""#, r#""hostRef": "wall-002""#)
            .replace(
                r#""centerDistanceAlongHost": 2.0"#,
                r#""centerDistanceAlongHost": 0.8"#
            )
    );
    // The door at 0.7 m stays in the old wall, unchanged.
    assert_eq!(read(&fixture, DOOR_IN_WALL_001), door_before);
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}

#[test]
fn what_sits_in_a_window_that_goes_into_the_new_wall_goes_into_its_folder_as_well_over_two_levels()
{
    let fixture = project_with_hosted_openings();
    // A sash in the window and a handle in the sash, flat in the folder of the wall:
    // subblocks whose host is a subblock, which validation does not allow yet (M7).
    let subblock = |id: &str, host: &str| {
        format!(
            r#"{{
  "id": "{id}",
  "recordSchemaVersion": 1,
  "type": "window",
  "role": "subblock",
  "name": "Part Of The Window",
  "layerRef": "layer-001",
  "references": {{
    "hostRef": "{host}"
  }},
  "placement": {{
    "coordinateFrame": "host"
  }}
}}
"#
        )
    };
    fixture.write(
        "objects/wall-001/window-sash-001.json",
        subblock("window-sash-001", "window-001"),
    );
    fixture.write(
        "objects/wall-001/window-handle-001.json",
        subblock("window-handle-001", "window-sash-001"),
    );

    let outcome = apply_change(fixture.path(), &split_wall("wall-001", 1.2, [1.2, 1.0])).unwrap();

    // Blocked for the sash and the handle, as before the split; the report describes the
    // project with the split, where both lie flat in the folder of the new wall with the
    // window, unchanged, and none is left in that of the old one.
    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    let paths_of = |id: &str| {
        outcome
            .report()
            .diagnostics()
            .iter()
            .filter(|diagnostic| diagnostic.project_entity_id() == Some(id))
            .filter_map(|diagnostic| diagnostic.path())
            .map(|path| path.to_string_lossy().replace('\\', "/"))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        paths_of("window-sash-001"),
        ["objects/wall-002/window-sash-001.json"]
    );
    assert_eq!(
        paths_of("window-handle-001"),
        ["objects/wall-002/window-handle-001.json"]
    );
}

/// Error messages of the report of `outcome`.
fn error_messages(outcome: &ChangeOutcome) -> Vec<String> {
    outcome
        .report()
        .diagnostics_of(ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect()
}

#[test]
fn a_window_over_the_new_point_that_no_longer_fits_into_its_half_is_valid_with_a_warning() {
    let fixture = project_with_hosted_openings();

    // The window from 1.5 to 2.5 m: its centre at 2.0 m goes into the new wall, where it
    // would begin 0.5 m before its start.
    let outcome = apply_change(fixture.path(), &split_wall("wall-001", 2.0, [2.0, 1.0])).unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    assert_eq!(error_messages(&outcome), Vec::<String>::new());
    let warnings = outcome
        .report()
        .diagnostics_of(ValidationSeverity::Warning)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect::<Vec<_>>();
    assert!(
        warnings.iter().any(|warning| {
            warning.starts_with("window opening window-001 extends beyond host wall length")
        }),
        "{warnings:?}"
    );
    // The window goes into the new wall, keeps its size and sticks out of it.
    assert_eq!(outcome.new_entity_ids(), ["wall-002"]);
    assert!(fixture.path().join(WINDOW_IN_WALL_002).exists());
    assert!(!fixture.path().join(WINDOW_IN_WALL_001).exists());
}

#[test]
fn a_target_on_the_line_of_the_axis_a_split_point_not_between_the_ends_and_an_unknown_id_are_invalid_changes()
 {
    let fixture = project_with_hosted_openings();
    let files_before = fixture.files();

    for (change, reason) in [
        (
            split_wall("wall-001", 2.0, [2.5, 0.0]),
            "the target (2.5, 0) lies on the line of the axis of wall-001, so splitting it \
             makes no new corner",
        ),
        (
            // Beyond the end, and off the line by less than a nanometre.
            split_wall("wall-001", 2.0, [5.0, 0.000_000_000_4]),
            "the target (5, 0) lies on the line of the axis of wall-001, so splitting it \
             makes no new corner",
        ),
        (
            split_wall("wall-001", 0.0, [0.0, 1.0]),
            "the split point of wall-001 must lie between the ends of its axis, more than 0 \
             and less than 4 from its start, not 0",
        ),
        (
            split_wall("wall-001", 4.5, [4.5, 1.0]),
            "the split point of wall-001 must lie between the ends of its axis, more than 0 \
             and less than 4 from its start, not 4.5",
        ),
        (
            split_wall("wall-009", 2.0, [2.0, 1.0]),
            "wall-009 is no wall of the project",
        ),
        (
            split_wall("window-001", 0.5, [2.0, 1.0]),
            "window-001 is no wall of the project",
        ),
    ] {
        let error = apply_change(fixture.path(), &change).unwrap_err();

        assert!(
            matches!(
                &error,
                ProjectKernelError::InvalidChange { reason: actual } if actual == reason
            ),
            "{change:?}: {error:?}"
        );
        assert_eq!(fixture.files(), files_before, "{change:?}");
    }
}

#[test]
fn undo_of_a_split_restores_every_file_byte_for_byte_and_the_new_id_does_not_come_back() {
    let fixture = project_with_hosted_openings();
    let files_before = fixture.files();
    let outcome = apply_change(fixture.path(), &split_wall("wall-001", 1.2, [1.2, 1.0])).unwrap();
    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    let files_after = fixture.files();

    let undone = apply_change(fixture.path(), outcome.undo().unwrap()).unwrap();

    assert_eq!(undone.status(), ChangeStatus::Accepted);
    // Every file is back, the window in the folder of wall-001 included; only the counter
    // stays, so that wall-002 is never given out again.
    let without_counter = |files: Vec<(String, String)>| {
        files
            .into_iter()
            .filter(|(path, _)| path != "id-counters.json")
            .collect::<Vec<_>>()
    };
    assert_eq!(without_counter(fixture.files()), files_before);
    assert!(!fixture.path().join("objects/wall-002").exists());

    apply_change(fixture.path(), outcome.redo().unwrap()).unwrap();

    assert_eq!(fixture.files(), files_after);

    apply_change(fixture.path(), outcome.undo().unwrap()).unwrap();
    let again = apply_change(fixture.path(), &split_wall("wall-001", 1.2, [1.2, 1.0])).unwrap();

    assert_eq!(again.new_entity_ids(), ["wall-003"]);
}

#[test]
fn a_target_snapped_onto_a_wall_end_connects_both_walls_there() {
    let fixture = ProjectFixture::empty_project();
    create_wall(&fixture, [0.0, 0.0], [4.0, 0.0], Vec::new());
    create_wall(&fixture, [2.0, 2.0], [2.0, 4.0], Vec::new());

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::SplitWall(WallSplit {
            wall_id: "wall-001".to_string(),
            distance: 2.0,
            target: [2.0, 2.0],
            connections: vec![wall_end("wall-002", WallEnd::Start)],
        }),
    )
    .unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    assert_eq!(
        changed_paths(&outcome),
        [WALL_001, WALL_003, WALL_002, "id-counters.json"]
    );
    assert_eq!(
        json(&fixture, WALL_001)["references"]["connections"],
        serde_json::json!({ "end": [
            { "wallRef": "wall-003", "end": "start" },
            { "wallRef": "wall-002", "end": "start" }
        ] })
    );
    assert_eq!(
        json(&fixture, WALL_003)["references"]["connections"],
        serde_json::json!({ "start": [
            { "wallRef": "wall-001", "end": "end" },
            { "wallRef": "wall-002", "end": "start" }
        ] })
    );
    assert_eq!(
        json(&fixture, WALL_002)["references"]["connections"],
        serde_json::json!({ "start": [
            { "wallRef": "wall-001", "end": "end" },
            { "wallRef": "wall-003", "end": "start" }
        ] })
    );
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}
