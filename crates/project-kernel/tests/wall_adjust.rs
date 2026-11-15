//! „Anpassen“ (`AdjustWalls`): the end of each wall nearer to a target wall goes onto the line
//! through the target's reference line, and is connected to it as a T strictly between its
//! ends, as a corner on one of its ends, and else not at all. Walls parallel to the target stay.

use project_kernel::{
    ChangeOperation, ChangeOutcome, ChangeStatus, NewWall, ProjectChange, ProjectKernelError,
    WallAdjust, WallConnections, WallEnd, WallEndRef, apply_change, parallel_to_target,
    validate_project_path,
};
use serde_json::json;

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WALL_001: &str = "objects/wall-001/object.json";
const WALL_002: &str = "objects/wall-002/object.json";
const WALL_003: &str = "objects/wall-003/object.json";
const WALL_004: &str = "objects/wall-004/object.json";

/// „Anpassen“ of the walls `wall_ids` to the wall `target_wall`.
fn adjust(wall_ids: &[&str], target_wall: &str) -> WallAdjust {
    WallAdjust {
        wall_ids: wall_ids.iter().map(|id| id.to_string()).collect(),
        target_wall: target_wall.to_string(),
    }
}

fn adjust_walls(wall_ids: &[&str], target_wall: &str) -> ProjectChange {
    ProjectChange::AdjustWalls(adjust(wall_ids, target_wall))
}

fn wall_end(wall_id: &str, end: WallEnd) -> WallEndRef {
    WallEndRef {
        wall_id: wall_id.to_string(),
        end,
    }
}

/// „Wand anlegen“ of a wall from `start` to `end` on the ground Storey, with `connections`.
fn create_connected_wall(
    fixture: &ProjectFixture,
    start: [f64; 2],
    end: [f64; 2],
    connections: WallConnections,
) {
    let wall = NewWall {
        base_storey: "storey-ground".to_string(),
        start,
        end,
        parameters: vec![
            project_kernel::ParameterSetting::number("height", 2.8),
            project_kernel::ParameterSetting::number("thickness", 0.24),
        ],
        connections,
    };
    let outcome = apply_change(fixture.path(), &ProjectChange::CreateWall(wall)).unwrap();
    assert_accepted(&outcome);
}

/// „Wand anlegen“ of an unconnected wall from `start` to `end` on the ground Storey.
fn create_wall(fixture: &ProjectFixture, start: [f64; 2], end: [f64; 2]) {
    create_connected_wall(fixture, start, end, WallConnections::default());
}

/// The facade wall-001 from (0, 0) to (6, 0), then the walls `others` (start, end), as
/// `wall-002` …
fn project_with_facade(others: &[([f64; 2], [f64; 2])]) -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    create_wall(&fixture, [0.0, 0.0], [6.0, 0.0]);
    for (start, end) in others {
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
fn several_walls_go_to_the_facade_in_one_change_each_at_its_nearer_end_as_a_t_or_a_corner() {
    // wall-002 stops 1 m short of the facade, wall-003 crosses it, wall-004 stops short of
    // its end at (6, 0).
    let fixture = project_with_facade(&[
        ([2.0, 3.0], [2.0, 1.0]),
        ([4.0, 2.0], [4.0, -1.0]),
        ([6.0, 4.0], [6.0, 1.0]),
    ]);

    let outcome = apply_change(
        fixture.path(),
        &adjust_walls(&["wall-002", "wall-003", "wall-004"], "wall-001"),
    )
    .unwrap();

    assert_accepted(&outcome);
    assert!(outcome.new_entity_ids().is_empty());
    assert_eq!(
        changed_paths(&outcome),
        [WALL_002, WALL_003, WALL_004, WALL_001]
    );
    // Lengthened, shortened (the end beyond the facade goes back), lengthened.
    assert_eq!(
        axis(&fixture, WALL_002),
        json!([[2.0, 3.0, 0.0], [2.0, 0.0, 0.0]])
    );
    assert_eq!(
        axis(&fixture, WALL_003),
        json!([[4.0, 2.0, 0.0], [4.0, 0.0, 0.0]])
    );
    assert_eq!(
        axis(&fixture, WALL_004),
        json!([[6.0, 4.0, 0.0], [6.0, 0.0, 0.0]])
    );
    assert_eq!(
        connections(&fixture, WALL_002),
        json!({ "end": [{ "wallRef": "wall-001", "end": "body" }] })
    );
    assert_eq!(
        connections(&fixture, WALL_003),
        json!({ "end": [{ "wallRef": "wall-001", "end": "body" }] })
    );
    assert_eq!(
        connections(&fixture, WALL_004),
        json!({ "end": [{ "wallRef": "wall-001", "end": "end" }] })
    );
    assert_eq!(
        connections(&fixture, WALL_001),
        json!({
            "end": [{ "wallRef": "wall-004", "end": "end" }],
            "body": [
                { "wallRef": "wall-002", "end": "end" },
                { "wallRef": "wall-003", "end": "end" }
            ]
        })
    );
    // The facade itself stays where it is.
    assert_eq!(
        axis(&fixture, WALL_001),
        json!([[0.0, 0.0, 0.0], [6.0, 0.0, 0.0]])
    );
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
        ]
    );
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}

#[test]
fn a_parallel_wall_stays_as_it_is_and_is_named_while_an_end_beyond_the_target_is_not_connected() {
    // wall-002 runs parallel to the facade, wall-003 meets the line of the facade beyond
    // its end, at (8, 0).
    let fixture = project_with_facade(&[([1.0, 2.0], [5.0, 2.0]), ([8.0, 3.0], [8.0, 1.0])]);
    let parallel_before = read(&fixture, WALL_002);
    let facade_before = read(&fixture, WALL_001);
    let change = adjust(&["wall-002", "wall-003"], "wall-001");

    let snapshot = project_kernel::load_project(fixture.path()).unwrap();
    assert_eq!(parallel_to_target(&snapshot, &change), ["wall-002"]);
    let outcome = apply_change(fixture.path(), &ProjectChange::AdjustWalls(change)).unwrap();

    assert_accepted(&outcome);
    assert_eq!(changed_paths(&outcome), [WALL_003]);
    assert_eq!(read(&fixture, WALL_002), parallel_before);
    assert_eq!(read(&fixture, WALL_001), facade_before);
    assert_eq!(
        axis(&fixture, WALL_003),
        json!([[8.0, 3.0, 0.0], [8.0, 0.0, 0.0]])
    );
    assert_eq!(connections(&fixture, WALL_003), serde_json::Value::Null);

    // Only parallel walls: nothing to write.
    let outcome = apply_change(fixture.path(), &adjust_walls(&["wall-002"], "wall-001")).unwrap();

    assert_accepted(&outcome);
    assert!(outcome.changed_records().is_empty());
}

#[test]
fn a_moved_end_leaves_its_connections_and_a_t_on_the_part_cut_off_dissolves() {
    // wall-002 from (2, 3) down across the facade to (2, -1); wall-003 is connected to its
    // end, wall-004 butts against its body at (2, -0.5), beyond the facade.
    let fixture = project_with_facade(&[([2.0, 3.0], [2.0, -1.0])]);
    create_connected_wall(
        &fixture,
        [2.0, -1.0],
        [4.0, -1.0],
        WallConnections {
            start: vec![wall_end("wall-002", WallEnd::End)],
            ..WallConnections::default()
        },
    );
    create_connected_wall(
        &fixture,
        [0.0, -0.5],
        [2.0, -0.5],
        WallConnections {
            end_on_body: vec!["wall-002".to_string()],
            ..WallConnections::default()
        },
    );

    let outcome = apply_change(fixture.path(), &adjust_walls(&["wall-002"], "wall-001")).unwrap();

    assert_accepted(&outcome);
    assert_eq!(
        axis(&fixture, WALL_002),
        json!([[2.0, 3.0, 0.0], [2.0, 0.0, 0.0]])
    );
    assert_eq!(
        connections(&fixture, WALL_002),
        json!({ "end": [{ "wallRef": "wall-001", "end": "body" }] })
    );
    // Both walls stay where they are, without a connection.
    assert_eq!(connections(&fixture, WALL_003), serde_json::Value::Null);
    assert_eq!(connections(&fixture, WALL_004), serde_json::Value::Null);
    assert_eq!(
        axis(&fixture, WALL_004),
        json!([[0.0, -0.5, 0.0], [2.0, -0.5, 0.0]])
    );
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}

#[test]
fn an_end_on_the_line_already_keeps_its_connections_and_is_connected_to_the_target() {
    // wall-002 starts on the facade at (3, 0) without a connection, wall-003 is connected to
    // its start there.
    let fixture = project_with_facade(&[([3.0, 0.0], [3.0, 2.0])]);
    create_connected_wall(
        &fixture,
        [3.0, 0.0],
        [5.0, 1.0],
        WallConnections {
            start: vec![wall_end("wall-002", WallEnd::Start)],
            ..WallConnections::default()
        },
    );

    let outcome = apply_change(fixture.path(), &adjust_walls(&["wall-002"], "wall-001")).unwrap();

    assert_accepted(&outcome);
    assert_eq!(
        axis(&fixture, WALL_002),
        json!([[3.0, 0.0, 0.0], [3.0, 2.0, 0.0]])
    );
    assert_eq!(
        connections(&fixture, WALL_002),
        json!({
            "start": [
                { "wallRef": "wall-003", "end": "start" },
                { "wallRef": "wall-001", "end": "body" }
            ]
        })
    );

    // Adjusted once more, nothing changes.
    let outcome = apply_change(fixture.path(), &adjust_walls(&["wall-002"], "wall-001")).unwrap();

    assert_accepted(&outcome);
    assert!(outcome.changed_records().is_empty());
}

const WINDOW_IN_WALL_001: &str = "objects/wall-001/window-001.json";
const DOOR_IN_WALL_001: &str = "objects/wall-001/door-001.json";

#[test]
fn windows_and_doors_keep_their_place_in_plan_when_the_start_goes_to_the_target() {
    // wall-001 from (0, 0) to (4, 0) hosts window-001 (centre 2.0 m from its start) and
    // door-001 (centre 0.7 m); the target wall-002 runs across at x = -0.5.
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
    create_wall(&fixture, [-0.5, -2.0], [-0.5, 2.0]);
    let window_before = read(&fixture, WINDOW_IN_WALL_001);
    let door_before = read(&fixture, DOOR_IN_WALL_001);

    let outcome = apply_change(fixture.path(), &adjust_walls(&["wall-001"], "wall-002")).unwrap();

    assert_accepted(&outcome);
    assert_eq!(
        axis(&fixture, WALL_001),
        json!([[-0.5, 0.0, 0.0], [4.0, 0.0, 0.0]])
    );
    // Their distance counts from the new start, 0.5 m before the old one.
    assert_eq!(
        read(&fixture, WINDOW_IN_WALL_001),
        window_before.replace(
            r#""centerDistanceAlongHost": 2.0"#,
            r#""centerDistanceAlongHost": 2.5"#
        )
    );
    assert_eq!(
        read(&fixture, DOOR_IN_WALL_001),
        door_before.replace(
            r#""centerDistanceAlongHost": 0.7"#,
            r#""centerDistanceAlongHost": 1.2"#
        )
    );
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}

#[test]
fn arc_walls_the_target_among_the_walls_no_wall_and_an_unknown_id_are_invalid_changes() {
    let fixture = project_with_facade(&[([2.0, 3.0], [2.0, 1.0]), ([4.0, 3.0], [4.0, 1.0])]);
    let mut arc = record(&fixture, WALL_003);
    arc["placement"]["arcAngle"] = json!(30.0);
    fixture.write(WALL_003, format!("{arc:#}\n"));
    let files_before = fixture.files();

    for (change, reason) in [
        (
            adjust_walls(&["wall-002", "wall-003"], "wall-001"),
            "adjusting wall-003 comes later for arc walls",
        ),
        (
            adjust_walls(&["wall-002"], "wall-003"),
            "adjusting to wall-003 comes later for arc walls",
        ),
        (
            adjust_walls(&["wall-002", "wall-001"], "wall-001"),
            "wall-001 is the target wall and cannot be adjusted to itself",
        ),
        (
            adjust_walls(&[], "wall-001"),
            "adjusting needs at least one wall",
        ),
        (
            adjust_walls(&["wall-009"], "wall-001"),
            "wall-009 is no wall of the project",
        ),
        (
            adjust_walls(&["wall-002"], "wall-009"),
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
fn undo_of_an_adjustment_restores_every_file_byte_for_byte() {
    let fixture = project_with_facade(&[([2.0, 3.0], [2.0, 1.0]), ([6.0, 4.0], [6.0, 1.0])]);
    let files_before = fixture.files();
    let outcome = apply_change(
        fixture.path(),
        &adjust_walls(&["wall-002", "wall-003"], "wall-001"),
    )
    .unwrap();
    assert_accepted(&outcome);
    let files_after = fixture.files();
    assert_ne!(files_after, files_before);

    let undone = apply_change(fixture.path(), outcome.undo().unwrap()).unwrap();

    assert_eq!(undone.status(), ChangeStatus::Accepted);
    assert_eq!(fixture.files(), files_before);

    apply_change(fixture.path(), outcome.redo().unwrap()).unwrap();

    assert_eq!(fixture.files(), files_after);
}

#[test]
fn a_window_that_no_longer_fits_the_shortened_wall_is_valid_with_a_warning_and_stays_as_it_is() {
    // wall-001 from (0, 0) to (4, 0) hosts window-001 from 1.5 to 2.5 m; the target
    // wall-002 runs across at x = 2.2, so the end of wall-001 goes back to 2.2 m.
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
    create_wall(&fixture, [2.2, -2.0], [2.2, 2.0]);
    let window_before = read(&fixture, WINDOW_IN_WALL_001);

    let outcome = apply_change(fixture.path(), &adjust_walls(&["wall-001"], "wall-002")).unwrap();

    assert_accepted(&outcome);
    assert_eq!(
        axis(&fixture, WALL_001),
        json!([[0.0, 0.0, 0.0], [2.2, 0.0, 0.0]])
    );
    let warnings = outcome
        .report()
        .diagnostics_of(project_kernel::ValidationSeverity::Warning)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect::<Vec<_>>();
    assert_eq!(
        warnings,
        ["window opening window-001 extends beyond host wall length 2.2"]
    );
    assert_eq!(read(&fixture, WINDOW_IN_WALL_001), window_before);
}
