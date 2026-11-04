//! „Versetzen“ (`OffsetWall`): one wall goes across its axis by a distance, positive to the
//! left, straight in parallel and on an arc concentrically. Straight neighbours at its
//! corners follow to the new intersection and stay connected; T joints whose end leaves
//! the reference line dissolve.

use project_kernel::{
    ChangeOperation, ChangeOutcome, ChangeStatus, NewWall, ProjectChange, ProjectKernelError,
    WallConnections, WallEnd, WallEndRef, apply_change, validate_project_path,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WALL_001: &str = "objects/wall-001/object.json";
const WALL_002: &str = "objects/wall-002/object.json";
const WALL_003: &str = "objects/wall-003/object.json";

fn offset_wall(wall_id: &str, distance: f64) -> ProjectChange {
    ProjectChange::OffsetWall {
        wall_id: wall_id.to_string(),
        distance,
    }
}

fn wall_end(wall_id: &str, end: WallEnd) -> WallEndRef {
    WallEndRef {
        wall_id: wall_id.to_string(),
        end,
    }
}

/// „Wand anlegen“ of a wall from `start` to `end` on the ground Storey with `connections`.
fn create_wall(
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
    assert_eq!(outcome.status(), ChangeStatus::Accepted);
}

fn at_start(partner: WallEndRef) -> WallConnections {
    WallConnections {
        start: vec![partner],
        ..WallConnections::default()
    }
}

fn read(fixture: &ProjectFixture, path: &str) -> String {
    std::fs::read_to_string(fixture.path().join(path)).unwrap()
}

fn json_of(fixture: &ProjectFixture, path: &str) -> Value {
    serde_json::from_str(&read(fixture, path)).unwrap()
}

fn axis_of(fixture: &ProjectFixture, path: &str) -> Value {
    json_of(fixture, path)["placement"]["axis"].clone()
}

fn connections_of(fixture: &ProjectFixture, path: &str) -> Value {
    json_of(fixture, path)["references"]["connections"].clone()
}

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

fn changed_paths(outcome: &ChangeOutcome) -> Vec<String> {
    outcome
        .changed_records()
        .iter()
        .map(|record| record.path().to_string_lossy().replace('\\', "/"))
        .collect()
}

/// A room side: wall-001 from (0, 0) to (4, 0); wall-002 goes up from its end to (4, 3);
/// wall-003 comes down from (0, 3) to its start. Both corners are connected.
fn project_with_two_corners() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    create_wall(&fixture, [0.0, 0.0], [4.0, 0.0], WallConnections::default());
    create_wall(
        &fixture,
        [4.0, 0.0],
        [4.0, 3.0],
        at_start(wall_end("wall-001", WallEnd::End)),
    );
    create_wall(
        &fixture,
        [0.0, 3.0],
        [0.0, 0.0],
        WallConnections {
            end: vec![wall_end("wall-001", WallEnd::Start)],
            ..WallConnections::default()
        },
    );
    fixture
}

#[test]
fn a_straight_wall_goes_across_in_parallel_and_its_neighbours_follow_to_the_new_corners() {
    let fixture = project_with_two_corners();
    let connections_before =
        [WALL_001, WALL_002, WALL_003].map(|path| connections_of(&fixture, path));

    // 0.5 m to the left of wall-001, which runs along +x: up to y = 0.5.
    let outcome = accept(&fixture, &offset_wall("wall-001", 0.5));

    assert_eq!(
        axis_of(&fixture, WALL_001),
        json!([[0.0, 0.5, 0.0], [4.0, 0.5, 0.0]])
    );
    assert_eq!(
        axis_of(&fixture, WALL_002),
        json!([[4.0, 0.5, 0.0], [4.0, 3.0, 0.0]])
    );
    assert_eq!(
        axis_of(&fixture, WALL_003),
        json!([[0.0, 3.0, 0.0], [0.0, 0.5, 0.0]])
    );
    for (path, before) in [WALL_001, WALL_002, WALL_003]
        .into_iter()
        .zip(connections_before)
    {
        assert_ne!(before, Value::Null, "{path}");
        assert_eq!(connections_of(&fixture, path), before, "{path}");
    }
    assert_eq!(changed_paths(&outcome), [WALL_001, WALL_003, WALL_002]);
    let mut entries = outcome
        .entries()
        .iter()
        .map(|entry| (entry.entity_id().to_string(), entry.operation()))
        .collect::<Vec<_>>();
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        entries,
        ["wall-001", "wall-002", "wall-003"].map(|id| (id.to_string(), ChangeOperation::Updated))
    );
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}

#[test]
fn undo_of_an_offset_restores_every_file_byte_for_byte() {
    let fixture = project_with_two_corners();
    let before = [WALL_001, WALL_002, WALL_003].map(|path| read(&fixture, path));

    let outcome = accept(&fixture, &offset_wall("wall-001", -0.3));
    accept(&fixture, outcome.undo().unwrap());

    for (path, before) in [WALL_001, WALL_002, WALL_003].into_iter().zip(before) {
        assert_eq!(read(&fixture, path), before, "{path}");
    }
}

/// `wall-001` from (0, 0) to (4, 0) on an arc of 90°, bulging to the left (+y): its centre
/// lies at (2, -2), its radius is 2·√2.
const ARC_WALL: &str = r#"{"id":"wall-001","recordSchemaVersion":1,"type":"wall","role":"block","layerRef":"layer-001","references":{"baseStorey":"storey-ground"},"placement":{"coordinateFrame":"project","axis":[[0.0,0.0,0.0],[4.0,0.0,0.0]],"arcAngle":90},"parameters":{"height":2.8,"thickness":0.24}}"#;

fn assert_close(actual: f64, expected: f64, what: &str) {
    assert!(
        (actual - expected).abs() < 1e-8,
        "{what}: {actual} is not {expected}"
    );
}

#[test]
fn an_arc_wall_goes_across_concentrically_and_keeps_its_arc_angle() {
    let fixture = ProjectFixture::empty_project();
    fixture.write(WALL_001, ARC_WALL);

    // To the left: the arc runs clockwise round its centre, so its left is outwards and the
    // radius grows by 0.5 m.
    accept(&fixture, &offset_wall("wall-001", 0.5));

    let json = json_of(&fixture, WALL_001);
    assert_eq!(json["placement"]["arcAngle"], json!(90));
    let radius = 2.0 * 2f64.sqrt() + 0.5;
    let along = radius / 2f64.sqrt();
    let axis = &json["placement"]["axis"];
    for (index, [x, y]) in [[2.0 - along, -2.0 + along], [2.0 + along, -2.0 + along]]
        .into_iter()
        .enumerate()
    {
        assert_close(axis[index][0].as_f64().unwrap(), x, "x");
        assert_close(axis[index][1].as_f64().unwrap(), y, "y");
        assert_eq!(axis[index][2], json!(0.0));
    }
    assert_eq!(json["parameters"]["thickness"], json!(0.24));
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}

#[test]
fn a_straight_neighbour_on_the_radius_of_an_arc_wall_follows_and_stays_connected() {
    let fixture = ProjectFixture::empty_project();
    fixture.write(WALL_001, ARC_WALL);
    // wall-002 runs from the end (4, 0) of the arc away from its centre (2, -2).
    create_wall(
        &fixture,
        [4.0, 0.0],
        [6.0, 2.0],
        at_start(wall_end("wall-001", WallEnd::End)),
    );

    accept(&fixture, &offset_wall("wall-001", 0.5));

    let new_end = json_of(&fixture, WALL_001)["placement"]["axis"][1].clone();
    assert_eq!(axis_of(&fixture, WALL_002)[0], new_end);
    assert_eq!(
        connections_of(&fixture, WALL_002),
        json!({ "start": [{ "wallRef": "wall-001", "end": "end" }] })
    );
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}

#[test]
fn a_t_joint_on_the_body_of_the_offset_wall_dissolves_and_the_butting_wall_stays() {
    let fixture = ProjectFixture::empty_project();
    create_wall(&fixture, [0.0, 0.0], [4.0, 0.0], WallConnections::default());
    // wall-002 comes up from below and butts against the body of wall-001 at (2, 0).
    create_wall(
        &fixture,
        [2.0, -3.0],
        [2.0, 0.0],
        WallConnections {
            end_on_body: vec!["wall-001".to_string()],
            ..WallConnections::default()
        },
    );
    let wall_002_axis = axis_of(&fixture, WALL_002);
    assert_ne!(connections_of(&fixture, WALL_001), Value::Null);

    let outcome = accept(&fixture, &offset_wall("wall-001", 1.0));

    assert_eq!(connections_of(&fixture, WALL_001), Value::Null);
    assert_eq!(connections_of(&fixture, WALL_002), Value::Null);
    assert_eq!(axis_of(&fixture, WALL_002), wall_002_axis);
    assert_eq!(changed_paths(&outcome), [WALL_001, WALL_002]);
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}

#[test]
fn a_t_joint_whose_end_stays_on_the_reference_line_of_the_through_wall_stays() {
    let fixture = ProjectFixture::empty_project();
    create_wall(
        &fixture,
        [4.0, -3.0],
        [4.0, 3.0],
        WallConnections::default(),
    );
    // wall-002 butts with its end against the body of wall-001 at (4, 0).
    create_wall(
        &fixture,
        [0.0, 0.0],
        [4.0, 0.0],
        WallConnections {
            end_on_body: vec!["wall-001".to_string()],
            ..WallConnections::default()
        },
    );
    let connections_before = connections_of(&fixture, WALL_002);

    accept(&fixture, &offset_wall("wall-002", 1.0));

    assert_eq!(
        axis_of(&fixture, WALL_002),
        json!([[0.0, 1.0, 0.0], [4.0, 1.0, 0.0]])
    );
    assert_ne!(connections_before, Value::Null);
    assert_eq!(connections_of(&fixture, WALL_002), connections_before);
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}

#[test]
fn a_neighbour_in_line_stays_where_it_is_and_its_connection_dissolves() {
    let fixture = ProjectFixture::empty_project();
    create_wall(&fixture, [0.0, 0.0], [4.0, 0.0], WallConnections::default());
    create_wall(
        &fixture,
        [4.0, 0.0],
        [8.0, 0.0],
        at_start(wall_end("wall-001", WallEnd::End)),
    );
    let wall_002_axis = axis_of(&fixture, WALL_002);

    accept(&fixture, &offset_wall("wall-001", 0.2));

    assert_eq!(
        axis_of(&fixture, WALL_001),
        json!([[0.0, 0.2, 0.0], [4.0, 0.2, 0.0]])
    );
    assert_eq!(axis_of(&fixture, WALL_002), wall_002_axis);
    assert_eq!(connections_of(&fixture, WALL_001), Value::Null);
    assert_eq!(connections_of(&fixture, WALL_002), Value::Null);
}

#[test]
fn an_offset_of_zero_changes_no_record() {
    let fixture = project_with_two_corners();

    let outcome = accept(&fixture, &offset_wall("wall-001", 0.0));

    assert!(outcome.changed_records().is_empty());
}

fn invalid_reason(fixture: &ProjectFixture, change: &ProjectChange) -> String {
    match apply_change(fixture.path(), change) {
        Err(ProjectKernelError::InvalidChange { reason }) => reason,
        other => panic!("not an invalid change: {other:?}"),
    }
}

#[test]
fn an_unknown_wall_a_distance_that_is_not_finite_and_an_arc_offset_onto_its_centre_are_invalid() {
    let fixture = ProjectFixture::empty_project();
    fixture.write(WALL_001, ARC_WALL);

    assert_eq!(
        invalid_reason(&fixture, &offset_wall("wall-009", 1.0)),
        "wall-009 is no wall of the project"
    );
    assert_eq!(
        invalid_reason(&fixture, &offset_wall("wall-001", f64::NAN)),
        "offsetting wall-001 needs a finite distance, not NaN"
    );
    assert_eq!(
        invalid_reason(&fixture, &offset_wall("wall-001", -3.0)),
        "offsetting the arc wall wall-001 by -3 m reaches the centre of its arc"
    );
}

#[test]
fn a_window_that_no_longer_fits_the_wall_its_neighbour_dragged_shorter_is_valid_with_a_warning() {
    // wall-001 from (0, 0) to (4, 0) hosts window-001 from 1.5 to 2.5 m; offsetting wall-002
    // by 2 m to the left, to x = 2, takes the end of wall-001 to (2, 0).
    let fixture = project_with_two_corners();
    fixture.write(
        "objects/wall-001/window-001.json",
        include_str!(
            "../../../fixtures/valid-wall-hosted-opening/objects/wall-001/window-001.json"
        ),
    );
    let window_before = read(&fixture, "objects/wall-001/window-001.json");

    let outcome = accept(&fixture, &offset_wall("wall-002", 2.0));

    assert_eq!(
        axis_of(&fixture, WALL_001),
        json!([[0.0, 0.0, 0.0], [2.0, 0.0, 0.0]])
    );
    let warnings = outcome
        .report()
        .diagnostics_of(project_kernel::ValidationSeverity::Warning)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect::<Vec<_>>();
    assert_eq!(
        warnings,
        ["window opening window-001 extends beyond host wall length 2"]
    );
    assert_eq!(
        read(&fixture, "objects/wall-001/window-001.json"),
        window_before
    );
}
