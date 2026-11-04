//! „Stutzen“ (`TrimWall`): the part of a straight wall around a point on it, between the
//! nearest crossings of its reference line with the reference lines of other walls of its
//! storey (or up to its end), is cut off. A middle piece leaves two walls; a new end that
//! lies strictly between the ends of the crossing wall is connected to it as a T.

use project_kernel::{
    ChangeOperation, ChangeOutcome, ChangeStatus, NewWall, ProjectChange, ProjectKernelError,
    WallConnections, WallEnd, WallEndRef, WallTrim, apply_change, validate_project_path,
};
use serde_json::json;

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WALL_001: &str = "objects/wall-001/object.json";
const WALL_002: &str = "objects/wall-002/object.json";
const WALL_003: &str = "objects/wall-003/object.json";
const WALL_004: &str = "objects/wall-004/object.json";
const WALL_005: &str = "objects/wall-005/object.json";

/// „Stutzen“ of `wall_id` at the point `point` on it.
fn trim_wall(wall_id: &str, point: [f64; 2]) -> ProjectChange {
    ProjectChange::TrimWall(WallTrim {
        wall_id: wall_id.to_string(),
        point,
    })
}

fn wall_end(wall_id: &str, end: WallEnd) -> WallEndRef {
    WallEndRef {
        wall_id: wall_id.to_string(),
        end,
    }
}

/// „Wand anlegen“ of a wall from `start` to `end` on `storey`, with `connections`.
fn create_wall_on(
    fixture: &ProjectFixture,
    storey: &str,
    start: [f64; 2],
    end: [f64; 2],
    connections: WallConnections,
) {
    let wall = NewWall {
        base_storey: storey.to_string(),
        start,
        end,
        parameters: vec![
            project_kernel::ParameterSetting::number("height", 2.8),
            project_kernel::ParameterSetting::number("thickness", 0.24),
        ],
        connections,
    };
    let outcome = apply_change(fixture.path(), &ProjectChange::CreateWall(wall)).unwrap();
    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
}

/// „Wand anlegen“ of an unconnected wall from `start` to `end` on the ground Storey.
fn create_wall(fixture: &ProjectFixture, start: [f64; 2], end: [f64; 2]) {
    create_wall_on(
        fixture,
        "storey-ground",
        start,
        end,
        WallConnections::default(),
    );
}

/// wall-001 from (0, 0) to (4, 0), then the walls `crossing` (start, end), as `wall-002` …
fn project_with_walls(crossing: &[([f64; 2], [f64; 2])]) -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    create_wall(&fixture, [0.0, 0.0], [4.0, 0.0]);
    for (start, end) in crossing {
        create_wall(&fixture, *start, *end);
    }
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
fn record(fixture: &ProjectFixture, path: &str) -> serde_json::Value {
    serde_json::from_str(&read(fixture, path)).unwrap()
}

fn axis(fixture: &ProjectFixture, path: &str) -> serde_json::Value {
    record(fixture, path)["placement"]["axis"].clone()
}

fn connections(fixture: &ProjectFixture, path: &str) -> serde_json::Value {
    record(fixture, path)["references"]["connections"].clone()
}

fn assert_accepted(outcome: &ChangeOutcome) {
    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
}

#[test]
fn trimming_the_overhang_beyond_a_crossing_wall_cuts_the_wall_back_to_its_reference_line_and_connects_it_there_as_a_t()
 {
    // wall-002 crosses wall-001 at (3, 0).
    let fixture = project_with_walls(&[([3.0, -1.0], [3.0, 1.0])]);

    let outcome = apply_change(fixture.path(), &trim_wall("wall-001", [3.5, 0.05])).unwrap();

    assert_accepted(&outcome);
    assert!(outcome.new_entity_ids().is_empty());
    assert_eq!(changed_paths(&outcome), [WALL_001, WALL_002]);
    assert_eq!(
        axis(&fixture, WALL_001),
        json!([[0.0, 0.0, 0.0], [3.0, 0.0, 0.0]])
    );
    assert_eq!(
        connections(&fixture, WALL_001),
        json!({ "end": [{ "wallRef": "wall-002", "end": "body" }] })
    );
    assert_eq!(
        connections(&fixture, WALL_002),
        json!({ "body": [{ "wallRef": "wall-001", "end": "end" }] })
    );
    assert_eq!(
        axis(&fixture, WALL_002),
        json!([[3.0, -1.0, 0.0], [3.0, 1.0, 0.0]])
    );
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}

#[test]
fn trimming_before_the_first_crossing_moves_the_start_and_its_connections_dissolve() {
    // wall-002 crosses wall-001 at (1, 0); wall-003 is connected to the start of wall-001.
    let fixture = project_with_walls(&[([1.0, -1.0], [1.0, 1.0])]);
    create_wall_on(
        &fixture,
        "storey-ground",
        [0.0, 0.0],
        [0.0, 2.0],
        WallConnections {
            start: vec![wall_end("wall-001", WallEnd::Start)],
            ..WallConnections::default()
        },
    );

    let outcome = apply_change(fixture.path(), &trim_wall("wall-001", [0.4, 0.0])).unwrap();

    assert_accepted(&outcome);
    assert_eq!(
        axis(&fixture, WALL_001),
        json!([[1.0, 0.0, 0.0], [4.0, 0.0, 0.0]])
    );
    assert_eq!(
        connections(&fixture, WALL_001),
        json!({ "start": [{ "wallRef": "wall-002", "end": "body" }] })
    );
    // The corner at the old start is gone, in both walls.
    assert_eq!(connections(&fixture, WALL_003), serde_json::Value::Null);
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}

#[test]
fn trimming_the_middle_piece_between_two_crossing_walls_leaves_two_walls_each_connected_as_a_t_and_the_old_end_goes_to_the_new_wall()
 {
    // wall-002 is connected to the end of wall-001 at (4, 0), whose reference line ends
    // there and so does not cross it; wall-003 and wall-004 cross it at x = 1 and x = 3.
    let fixture = ProjectFixture::empty_project();
    create_wall(&fixture, [0.0, 0.0], [4.0, 0.0]);
    create_wall_on(
        &fixture,
        "storey-ground",
        [4.0, 0.0],
        [4.0, 3.0],
        WallConnections {
            start: vec![wall_end("wall-001", WallEnd::End)],
            ..WallConnections::default()
        },
    );
    create_wall(&fixture, [1.0, -1.0], [1.0, 1.0]);
    create_wall(&fixture, [3.0, -1.0], [3.0, 1.0]);

    let outcome = apply_change(fixture.path(), &trim_wall("wall-001", [2.0, -0.1])).unwrap();

    assert_accepted(&outcome);
    assert_eq!(outcome.new_entity_ids(), ["wall-005"]);
    // One Change Entry per wall: the new one created, the others changed.
    let mut entries = outcome
        .entries()
        .iter()
        .map(|entry| (entry.entity_id(), entry.operation()))
        .collect::<Vec<_>>();
    entries.sort_by_key(|(id, _)| id.to_string());
    assert_eq!(
        entries,
        [
            ("wall-001", ChangeOperation::Updated),
            ("wall-002", ChangeOperation::Updated),
            ("wall-003", ChangeOperation::Updated),
            ("wall-004", ChangeOperation::Updated),
            ("wall-005", ChangeOperation::Created),
        ]
    );
    assert_eq!(
        changed_paths(&outcome),
        [
            WALL_001,
            WALL_005,
            WALL_002,
            WALL_003,
            WALL_004,
            "id-counters.json"
        ]
    );
    assert_eq!(
        axis(&fixture, WALL_001),
        json!([[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]])
    );
    assert_eq!(
        connections(&fixture, WALL_001),
        json!({ "end": [{ "wallRef": "wall-003", "end": "body" }] })
    );
    assert_eq!(
        axis(&fixture, WALL_005),
        json!([[3.0, 0.0, 0.0], [4.0, 0.0, 0.0]])
    );
    assert_eq!(
        connections(&fixture, WALL_005),
        json!({
            "start": [{ "wallRef": "wall-004", "end": "body" }],
            "end": [{ "wallRef": "wall-002", "end": "start" }]
        })
    );
    assert_eq!(
        connections(&fixture, WALL_002),
        json!({ "start": [{ "wallRef": "wall-005", "end": "end" }] })
    );
    assert_eq!(
        connections(&fixture, WALL_003),
        json!({ "body": [{ "wallRef": "wall-001", "end": "end" }] })
    );
    assert_eq!(
        connections(&fixture, WALL_004),
        json!({ "body": [{ "wallRef": "wall-005", "end": "start" }] })
    );
    // The new wall is a copy of the record of wall-001, with its own ID.
    let mut copy = record(&fixture, WALL_001);
    copy["id"] = json!("wall-005");
    copy["placement"] = record(&fixture, WALL_005)["placement"].clone();
    copy["references"] = record(&fixture, WALL_005)["references"].clone();
    assert_eq!(record(&fixture, WALL_005), copy);
    assert_eq!(
        record(&fixture, "id-counters.json")["counters"],
        json!({ "wall": 5 })
    );
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}

#[test]
fn a_new_end_on_the_end_of_the_crossing_wall_is_connected_as_a_corner_and_its_t_on_the_cut_part_dissolves()
 {
    // wall-002 butts with its start against the body of wall-001 at (2, 0) (T); wall-003
    // butts with its end against it at (3, 0), on the part that is cut off.
    let fixture = ProjectFixture::empty_project();
    create_wall(&fixture, [0.0, 0.0], [4.0, 0.0]);
    create_wall_on(
        &fixture,
        "storey-ground",
        [2.0, 0.0],
        [2.0, 2.0],
        WallConnections {
            start_on_body: vec!["wall-001".to_string()],
            ..WallConnections::default()
        },
    );
    create_wall_on(
        &fixture,
        "storey-ground",
        [3.0, -2.0],
        [3.0, 0.0],
        WallConnections {
            end_on_body: vec!["wall-001".to_string()],
            ..WallConnections::default()
        },
    );

    let outcome = apply_change(fixture.path(), &trim_wall("wall-001", [3.5, 0.0])).unwrap();

    assert_accepted(&outcome);
    // wall-003 ends on the reference line of wall-001 and so crosses it at (3, 0).
    assert_eq!(
        axis(&fixture, WALL_001),
        json!([[0.0, 0.0, 0.0], [3.0, 0.0, 0.0]])
    );
    assert_eq!(
        connections(&fixture, WALL_001),
        json!({
            "end": [{ "wallRef": "wall-003", "end": "end" }],
            "body": [{ "wallRef": "wall-002", "end": "start" }]
        })
    );
    assert_eq!(
        connections(&fixture, WALL_003),
        json!({ "end": [{ "wallRef": "wall-001", "end": "end" }] })
    );
    assert!(validate_project_path(fixture.path()).unwrap().is_success());

    // Trimmed once more beyond wall-002, the T of wall-002 becomes a corner as well.
    let outcome = apply_change(fixture.path(), &trim_wall("wall-001", [2.5, 0.0])).unwrap();

    assert_accepted(&outcome);
    assert_eq!(
        axis(&fixture, WALL_001),
        json!([[0.0, 0.0, 0.0], [2.0, 0.0, 0.0]])
    );
    assert_eq!(
        connections(&fixture, WALL_001),
        json!({ "end": [{ "wallRef": "wall-002", "end": "start" }] })
    );
    assert_eq!(
        connections(&fixture, WALL_002),
        json!({ "start": [{ "wallRef": "wall-001", "end": "end" }] })
    );
    assert_eq!(connections(&fixture, WALL_003), serde_json::Value::Null);
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}

const WINDOW_IN_WALL_001: &str = "objects/wall-001/window-001.json";
const DOOR_IN_WALL_001: &str = "objects/wall-001/door-001.json";

/// The wall `wall-001` from (0, 0) to (4, 0) hosting `window-001` (centre 2.0 m from its
/// start, 1.0 m wide) and `door-001` (centre 0.7 m, 0.9 m wide), and walls crossing it at
/// each of `crossings` (x), as `wall-002` …
fn project_with_openings(crossings: &[f64]) -> ProjectFixture {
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
    for x in crossings {
        create_wall(&fixture, [*x, -1.0], [*x, 1.0]);
    }
    fixture
}

#[test]
fn windows_and_doors_keep_their_place_when_the_start_is_trimmed_and_go_into_the_second_wall_beyond_a_middle_piece()
 {
    let fixture = project_with_openings(&[0.2]);
    let window_before = read(&fixture, WINDOW_IN_WALL_001);
    let door_before = read(&fixture, DOOR_IN_WALL_001);

    let outcome = apply_change(fixture.path(), &trim_wall("wall-001", [0.1, 0.0])).unwrap();

    assert_accepted(&outcome);
    // Their distance counts from the new start, 0.2 m further on.
    assert_eq!(
        read(&fixture, WINDOW_IN_WALL_001),
        window_before.replace(
            r#""centerDistanceAlongHost": 2.0"#,
            r#""centerDistanceAlongHost": 1.8"#
        )
    );
    assert_eq!(
        read(&fixture, DOOR_IN_WALL_001),
        door_before.replace(
            r#""centerDistanceAlongHost": 0.7"#,
            r#""centerDistanceAlongHost": 0.5"#
        )
    );

    // Between the door (up to 1.15 m) and the window (from 1.5 m), now 1.1 and 1.2 m from
    // the new start.
    let fixture = project_with_openings(&[1.3, 1.4]);
    let outcome = apply_change(fixture.path(), &trim_wall("wall-001", [1.35, 0.0])).unwrap();

    assert_accepted(&outcome);
    assert_eq!(outcome.new_entity_ids(), ["wall-004"]);
    assert_eq!(read(&fixture, DOOR_IN_WALL_001), door_before);
    assert!(!fixture.path().join(WINDOW_IN_WALL_001).exists());
    assert_eq!(
        read(&fixture, "objects/wall-004/window-001.json"),
        window_before
            .replace(r#""hostRef": "wall-001""#, r#""hostRef": "wall-004""#)
            .replace(
                r#""centerDistanceAlongHost": 2.0"#,
                r#""centerDistanceAlongHost": 0.6"#
            )
    );
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}

#[test]
fn a_window_in_the_cut_off_part_is_valid_with_a_warning_and_stays_as_it_is() {
    // The window from 1.5 to 2.5 m lies in the part beyond the crossing at x = 1.3.
    let fixture = project_with_openings(&[1.3]);
    let window_before = read(&fixture, WINDOW_IN_WALL_001);

    let outcome = apply_change(fixture.path(), &trim_wall("wall-001", [3.0, 0.0])).unwrap();

    assert_accepted(&outcome);
    let warnings = outcome
        .report()
        .diagnostics_of(project_kernel::ValidationSeverity::Warning)
        // The door of 0.9 m of the fixture is narrow (#347), which is no subject here.
        .filter(|diagnostic| diagnostic.code() != Some("narrowDoor"))
        .map(|diagnostic| diagnostic.message().to_string())
        .collect::<Vec<_>>();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(
        warnings[0].starts_with("window opening window-001 extends beyond host wall length"),
        "{warnings:?}"
    );
    assert_eq!(read(&fixture, WINDOW_IN_WALL_001), window_before);
}

#[test]
fn without_a_crossing_wall_of_its_storey_an_arc_wall_and_a_point_beside_the_wall_are_invalid_changes()
 {
    let fixture = ProjectFixture::empty_project();
    fixture.write(
        "storeys.json",
        include_str!("../../../fixtures/valid-two-storeys/storeys.json"),
    );
    create_wall(&fixture, [0.0, 0.0], [4.0, 0.0]);
    // wall-002 ends 0.5 m before the line of wall-001, wall-003 runs along it, and wall-004
    // crosses it, but on the upper Storey.
    create_wall(&fixture, [2.0, 0.5], [2.0, 2.0]);
    create_wall(&fixture, [5.0, 0.0], [7.0, 0.0]);
    create_wall_on(
        &fixture,
        "storey-upper",
        [3.0, -1.0],
        [3.0, 1.0],
        WallConnections::default(),
    );
    let mut arc = record(&fixture, WALL_002);
    arc["placement"]["arcAngle"] = json!(30.0);
    fixture.write(WALL_002, format!("{arc:#}\n"));
    let files_before = fixture.files();

    for (change, reason) in [
        (
            trim_wall("wall-001", [3.5, 0.0]),
            "no other wall of its storey crosses the reference line of wall-001, \
             so there is nothing to trim",
        ),
        (
            trim_wall("wall-002", [2.0, 1.0]),
            "trimming wall-002 comes later for arc walls",
        ),
        (
            trim_wall("wall-001", [4.5, 0.0]),
            "the point (4.5, 0) does not lie beside the axis of wall-001 between its ends",
        ),
        (
            trim_wall("wall-009", [1.0, 0.0]),
            "wall-009 is no wall of the project",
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
fn undo_of_a_trim_restores_every_file_byte_for_byte() {
    let fixture = project_with_walls(&[([1.0, -1.0], [1.0, 1.0]), ([3.0, -1.0], [3.0, 1.0])]);
    let files_before = fixture.files();
    let outcome = apply_change(fixture.path(), &trim_wall("wall-001", [2.0, 0.0])).unwrap();
    assert_accepted(&outcome);
    let files_after = fixture.files();

    let undone = apply_change(fixture.path(), outcome.undo().unwrap()).unwrap();

    assert_eq!(undone.status(), ChangeStatus::Accepted);
    // Only the counter stays, so that wall-004 is never given out again.
    let without_counter = |files: Vec<(String, String)>| {
        files
            .into_iter()
            .filter(|(path, _)| path != "id-counters.json")
            .collect::<Vec<_>>()
    };
    assert_eq!(
        without_counter(fixture.files()),
        without_counter(files_before)
    );
    assert!(!fixture.path().join(WALL_004).exists());

    apply_change(fixture.path(), outcome.redo().unwrap()).unwrap();

    assert_eq!(fixture.files(), files_after);
}
