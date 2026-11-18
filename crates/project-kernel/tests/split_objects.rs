//! „Teilen“ (`SplitObjects`, #154): every wall of the selection whose reference line the
//! (infinite) line through two points crosses, strictly between its ends, falls apart there
//! into walls connected at each cut; the connections of the old end go over to the last part,
//! as with „Wand teilen“, and an arc wall gives each part its share of the arc angle.

use project_kernel::{
    ChangeOperation, ChangeOutcome, ChangeStatus, NewWall, ParameterSetting, ProjectChange,
    ProjectKernelError, WallConnections, WallEnd, WallEndRef, apply_change, validate_project_path,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WALL_001: &str = "objects/wall-001/object.json";
const WALL_002: &str = "objects/wall-002/object.json";
const WALL_003: &str = "objects/wall-003/object.json";
const WALL_004: &str = "objects/wall-004/object.json";

/// „Teilen“ of the walls `ids` at the line through `from` and `to`.
fn split_objects(ids: &[&str], from: [f64; 2], to: [f64; 2]) -> ProjectChange {
    ProjectChange::SplitObjects {
        entity_ids: ids.iter().map(ToString::to_string).collect(),
        line: [from, to],
    }
}

fn wall_end(wall_id: &str, end: WallEnd) -> WallEndRef {
    WallEndRef {
        wall_id: wall_id.to_string(),
        end,
    }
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
            ParameterSetting::number("height", 2.8),
            ParameterSetting::number("thickness", 0.24),
        ],
        connections: WallConnections {
            start: connections,
            ..WallConnections::default()
        },
    };
    let outcome = apply_change(fixture.path(), &ProjectChange::CreateWall(wall)).unwrap();
    assert_eq!(outcome.status(), ChangeStatus::Accepted);
}

/// wall-001 from (0, 0) to (4, 0) and wall-002 from (4, 0) to (4, 3), connected at the
/// corner (4, 0).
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

/// An arc wall `wall-001` from (0, 0) to (4, 0) with the arc angle `arc_angle`, 0.24 m thick
/// around its axis.
fn project_with_arc_wall(arc_angle: f64) -> ProjectFixture {
    let fixture = ProjectFixture::new();
    fixture.write(
        WALL_001,
        format!(
            r#"{{"id":"wall-001","recordSchemaVersion":1,"type":"wall","role":"block","layerRef":"layer-001","references":{{"baseStorey":"storey-ground"}},"placement":{{"coordinateFrame":"project","axis":[[0.0,0.0,0.0],[4.0,0.0,0.0]],"arcAngle":{arc_angle}}},"parameters":{{"height":2.8,"thickness":0.24}}}}"#
        ),
    );
    fixture
}

fn changed_paths(outcome: &ChangeOutcome) -> Vec<String> {
    outcome
        .changed_records()
        .iter()
        .map(|record| record.path().to_string_lossy().replace('\\', "/"))
        .collect()
}

fn json_of(fixture: &ProjectFixture, path: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(fixture.path().join(path)).unwrap()).unwrap()
}

fn entries(outcome: &ChangeOutcome) -> Vec<(&str, ChangeOperation)> {
    outcome
        .entries()
        .iter()
        .map(|entry| (entry.entity_id(), entry.operation()))
        .collect()
}

fn assert_accepted(outcome: &ChangeOutcome) {
    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
}

fn assert_close(actual: &Value, expected: f64, what: &str) {
    let actual = actual
        .as_f64()
        .unwrap_or_else(|| panic!("{what}: {actual}"));
    assert!(
        (actual - expected).abs() < 1e-6,
        "{what}: {actual} is not {expected}"
    );
}

#[test]
fn a_line_across_a_straight_wall_splits_it_there_and_the_connections_of_its_old_end_go_to_the_new_part()
 {
    let fixture = project_with_corner();

    let outcome = apply_change(
        fixture.path(),
        &split_objects(&["wall-001"], [1.5, -1.0], [1.5, 1.0]),
    )
    .unwrap();

    assert_accepted(&outcome);
    assert_eq!(outcome.new_entity_ids(), ["wall-003"]);
    assert_eq!(
        changed_paths(&outcome),
        [WALL_001, WALL_003, WALL_002, "id-counters.json"]
    );
    let first = json_of(&fixture, WALL_001);
    assert_eq!(
        first["placement"]["axis"],
        json!([[0.0, 0.0, 0.0], [1.5, 0.0, 0.0]])
    );
    assert_eq!(
        first["references"]["connections"],
        json!({ "end": [{ "wallRef": "wall-003", "end": "start" }] })
    );
    let second = json_of(&fixture, WALL_003);
    assert_eq!(
        second["placement"],
        json!({ "coordinateFrame": "project", "axis": [[1.5, 0.0, 0.0], [4.0, 0.0, 0.0]] })
    );
    assert_eq!(second["parameters"], first["parameters"]);
    assert_eq!(
        second["references"]["connections"],
        json!({
            "start": [{ "wallRef": "wall-001", "end": "end" }],
            "end": [{ "wallRef": "wall-002", "end": "start" }],
        })
    );
    assert_eq!(
        json_of(&fixture, WALL_002)["references"]["connections"],
        json!({ "start": [{ "wallRef": "wall-003", "end": "end" }] })
    );
    // One Change Entry per wall: the split one and the partner updated, the new part created.
    assert_eq!(
        entries(&outcome),
        [
            ("wall-001", ChangeOperation::Updated),
            ("wall-002", ChangeOperation::Updated),
            ("wall-003", ChangeOperation::Created),
        ]
    );
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}

#[test]
fn a_line_across_two_selected_walls_splits_each_and_the_new_part_of_the_first_takes_its_corner() {
    let fixture = project_with_corner();

    // y = x − 3 crosses wall-001 at (3, 0) and wall-002 at (4, 1).
    let outcome = apply_change(
        fixture.path(),
        &split_objects(&["wall-001", "wall-002"], [2.0, -1.0], [5.0, 2.0]),
    )
    .unwrap();

    assert_accepted(&outcome);
    assert_eq!(outcome.new_entity_ids(), ["wall-003", "wall-004"]);
    let axis = |path| json_of(&fixture, path)["placement"]["axis"].clone();
    let connections = |path| json_of(&fixture, path)["references"]["connections"].clone();
    assert_eq!(axis(WALL_001), json!([[0.0, 0.0, 0.0], [3.0, 0.0, 0.0]]));
    assert_eq!(axis(WALL_003), json!([[3.0, 0.0, 0.0], [4.0, 0.0, 0.0]]));
    assert_eq!(axis(WALL_002), json!([[4.0, 0.0, 0.0], [4.0, 1.0, 0.0]]));
    assert_eq!(axis(WALL_004), json!([[4.0, 1.0, 0.0], [4.0, 3.0, 0.0]]));
    // The corner (4, 0) is now between the new part of wall-001 and the start of wall-002.
    assert_eq!(
        connections(WALL_003),
        json!({
            "start": [{ "wallRef": "wall-001", "end": "end" }],
            "end": [{ "wallRef": "wall-002", "end": "start" }],
        })
    );
    assert_eq!(
        connections(WALL_002),
        json!({
            "start": [{ "wallRef": "wall-003", "end": "end" }],
            "end": [{ "wallRef": "wall-004", "end": "start" }],
        })
    );
    assert_eq!(
        connections(WALL_004),
        json!({ "start": [{ "wallRef": "wall-002", "end": "end" }] })
    );
    assert_eq!(
        json_of(&fixture, "id-counters.json")["counters"],
        json!({ "wall": 4 })
    );
    assert_eq!(
        entries(&outcome),
        [
            ("wall-001", ChangeOperation::Updated),
            ("wall-002", ChangeOperation::Updated),
            ("wall-003", ChangeOperation::Created),
            ("wall-004", ChangeOperation::Created),
        ]
    );
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}

#[test]
fn a_selected_wall_the_line_does_not_cross_stays_as_it_is() {
    let fixture = project_with_corner();
    let wall_001_before = std::fs::read_to_string(fixture.path().join(WALL_001)).unwrap();

    // Parallel to wall-001, across wall-002 at (4, 1.5).
    let outcome = apply_change(
        fixture.path(),
        &split_objects(&["wall-001", "wall-002"], [-1.0, 1.5], [5.0, 1.5]),
    )
    .unwrap();

    assert_accepted(&outcome);
    assert_eq!(
        changed_paths(&outcome),
        [WALL_002, WALL_003, "id-counters.json"]
    );
    assert_eq!(
        std::fs::read_to_string(fixture.path().join(WALL_001)).unwrap(),
        wall_001_before
    );
}

#[test]
fn a_wall_end_on_the_body_beyond_the_cut_goes_to_the_body_of_the_new_part() {
    let fixture = ProjectFixture::empty_project();
    create_wall(&fixture, [0.0, 0.0], [4.0, 0.0], Vec::new());
    // wall-002 butts with its start against the body of wall-001 at (3, 0).
    let butting = NewWall {
        base_storey: "storey-ground".to_string(),
        start: [3.0, 0.0],
        end: [3.0, 2.0],
        parameters: vec![
            ParameterSetting::number("height", 2.8),
            ParameterSetting::number("thickness", 0.24),
        ],
        connections: WallConnections {
            start_on_body: vec!["wall-001".to_string()],
            ..WallConnections::default()
        },
    };
    assert_accepted(&apply_change(fixture.path(), &ProjectChange::CreateWall(butting)).unwrap());

    let outcome = apply_change(
        fixture.path(),
        &split_objects(&["wall-001"], [1.5, -1.0], [1.5, 1.0]),
    )
    .unwrap();

    assert_accepted(&outcome);
    assert_eq!(
        json_of(&fixture, WALL_002)["references"]["connections"],
        json!({ "start": [{ "wallRef": "wall-003", "end": "body" }] })
    );
    assert_eq!(
        json_of(&fixture, WALL_003)["references"]["connections"]["body"],
        json!([{ "wallRef": "wall-002", "end": "start" }])
    );
    assert_eq!(
        json_of(&fixture, WALL_001)["references"]["connections"],
        json!({ "end": [{ "wallRef": "wall-003", "end": "start" }] })
    );
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}

#[test]
fn an_arc_wall_is_split_where_the_line_crosses_its_arc_and_each_part_gets_its_share_of_the_angle() {
    // A half circle over (0, 0)–(4, 0) through (2, 2); x = 1 crosses it at (1, √3), a third
    // of the way along it.
    let fixture = project_with_arc_wall(180.0);

    let outcome = apply_change(
        fixture.path(),
        &split_objects(&["wall-001"], [1.0, -5.0], [1.0, 5.0]),
    )
    .unwrap();

    assert_accepted(&outcome);
    assert_eq!(outcome.new_entity_ids(), ["wall-002"]);
    let first = json_of(&fixture, WALL_001)["placement"].clone();
    let second = json_of(&fixture, WALL_002)["placement"].clone();
    assert_eq!(first["arcAngle"], json!(60.0));
    assert_eq!(second["arcAngle"], json!(120.0));
    assert_close(&first["axis"][1][0], 1.0, "x of the cut");
    assert_close(&first["axis"][1][1], 3f64.sqrt(), "y of the cut");
    assert_eq!(first["axis"][1], second["axis"][0]);
    assert_eq!(second["axis"][1], json!([4.0, 0.0, 0.0]));
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}

#[test]
fn an_arc_wall_the_line_crosses_twice_falls_into_three_parts_and_a_window_goes_into_the_middle_one()
{
    let fixture = project_with_arc_wall(180.0);
    // A window 1 m wide at the top of the arc, π m along it.
    fixture.write(
        "objects/wall-001/window-001.json",
        r#"{"id":"window-001","recordSchemaVersion":1,"type":"window","role":"subblock","layerRef":"layer-001","references":{"hostRef":"wall-001"},"placement":{"coordinateFrame":"host"},"parameters":{"opening":{"centerDistanceAlongHost":3.141592654,"width":1.0,"height":1.2},"sillHeight":0.9}}"#,
    );
    assert!(validate_project_path(fixture.path()).unwrap().is_success());

    // y = 1 crosses the arc at (2 − √3, 1) and (2 + √3, 1), a sixth and five sixths along it.
    let outcome = apply_change(
        fixture.path(),
        &split_objects(&["wall-001"], [-1.0, 1.0], [5.0, 1.0]),
    )
    .unwrap();

    assert_accepted(&outcome);
    assert_eq!(outcome.new_entity_ids(), ["wall-002", "wall-003"]);
    let placement = |path| json_of(&fixture, path)["placement"].clone();
    assert_eq!(placement(WALL_001)["arcAngle"], json!(30.0));
    assert_eq!(placement(WALL_002)["arcAngle"], json!(120.0));
    assert_eq!(placement(WALL_003)["arcAngle"], json!(30.0));
    assert_close(
        &placement(WALL_002)["axis"][0][0],
        2.0 - 3f64.sqrt(),
        "x of the first cut",
    );
    assert_close(
        &placement(WALL_002)["axis"][1][0],
        2.0 + 3f64.sqrt(),
        "x of the second cut",
    );
    assert_close(
        &placement(WALL_002)["axis"][1][1],
        1.0,
        "y of the second cut",
    );
    assert_eq!(
        placement(WALL_002)["axis"][1],
        placement(WALL_003)["axis"][0]
    );
    assert_eq!(
        json_of(&fixture, WALL_002)["references"]["connections"],
        json!({
            "start": [{ "wallRef": "wall-001", "end": "end" }],
            "end": [{ "wallRef": "wall-003", "end": "start" }],
        })
    );
    // The window lies in the middle part, π/3 m after its start.
    assert!(
        !fixture
            .path()
            .join("objects/wall-001/window-001.json")
            .exists()
    );
    let window = json_of(&fixture, "objects/wall-002/window-001.json");
    assert_eq!(window["references"]["hostRef"], json!("wall-002"));
    assert_close(
        &window["parameters"]["opening"]["centerDistanceAlongHost"],
        std::f64::consts::PI - std::f64::consts::PI / 3.0,
        "centre of the window",
    );
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}

#[test]
fn a_line_that_crosses_no_wall_two_same_points_no_id_and_an_unknown_id_are_invalid_changes() {
    let fixture = project_with_corner();
    let files_before = fixture.files();

    for (change, reason) in [
        (
            split_objects(&["wall-001"], [0.0, 1.0], [4.0, 1.0]),
            "the line through (0, 1) and (4, 1) crosses none of the walls wall-001 between \
             the ends of its reference line",
        ),
        (
            // Through the end of wall-001 and the start of wall-002, not between their ends.
            split_objects(&["wall-001", "wall-002"], [4.0, 0.0], [5.0, -1.0]),
            "the line through (4, 0) and (5, -1) crosses none of the walls wall-001, wall-002 \
             between the ends of its reference line",
        ),
        (
            split_objects(&["wall-001"], [1.0, 1.0], [1.0, 1.0]),
            "the line through (1, 1) and (1, 1) needs two different points",
        ),
        (
            split_objects(&[], [1.0, -1.0], [1.0, 1.0]),
            "splitting needs at least one wall",
        ),
        (
            split_objects(&["wall-009"], [1.0, -1.0], [1.0, 1.0]),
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
fn undo_of_a_split_restores_every_file_byte_for_byte() {
    let fixture = project_with_corner();
    let files_before = fixture.files();
    let outcome = apply_change(
        fixture.path(),
        &split_objects(&["wall-001", "wall-002"], [2.0, -1.0], [5.0, 2.0]),
    )
    .unwrap();
    assert_accepted(&outcome);
    let files_after = fixture.files();

    let undone = apply_change(fixture.path(), outcome.undo().unwrap()).unwrap();

    assert_eq!(undone.status(), ChangeStatus::Accepted);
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
    assert!(!fixture.path().join("objects/wall-003").exists());
    assert!(!fixture.path().join("objects/wall-004").exists());

    apply_change(fixture.path(), outcome.redo().unwrap()).unwrap();

    assert_eq!(fixture.files(), files_after);
}

#[test]
fn a_window_that_no_longer_fits_into_its_part_blocks_the_split() {
    let fixture = project_with_corner();
    // A window from 1.5 to 2.5 m; the cut at x = 2 leaves it 0.5 m beyond the first part
    // and 0.5 m before the second.
    let window = r#"{"id":"window-001","recordSchemaVersion":1,"type":"window","role":"subblock","layerRef":"layer-001","references":{"hostRef":"wall-001"},"placement":{"coordinateFrame":"host"},"parameters":{"opening":{"centerDistanceAlongHost":2.0,"width":1.0,"height":1.2},"sillHeight":0.9}}"#;
    fixture.write("objects/wall-001/window-001.json", window);

    let outcome = apply_change(
        fixture.path(),
        &split_objects(&["wall-001"], [2.0, -1.0], [2.0, 1.0]),
    )
    .unwrap();

    assert_eq!(outcome.status(), project_kernel::ChangeStatus::Blocked);
    assert!(outcome.changed_records().is_empty());
    let errors = outcome
        .report()
        .diagnostics_of(project_kernel::ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect::<Vec<_>>();
    assert!(
        errors
            .iter()
            .any(|error| error
                .starts_with("window opening window-001 extends beyond host wall length")),
        "{errors:?}"
    );
}
