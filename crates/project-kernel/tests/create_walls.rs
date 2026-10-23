//! „Wände anlegen“ (`CreateWalls`): several new walls in one change, e.g. a Polywand or a
//! Rechteck of the wall tool. In an open or closed chain each wall is connected end to
//! start to the next one (closed: the last one to the first one as well); the connections
//! each wall names, e.g. at the start of the first and the end of the last, go in as with
//! „Wand anlegen“.

use project_kernel::{
    ChangeOperation, ChangeStatus, NewWall, ProjectChange, ProjectKernelError, WallChain,
    WallConnections, WallEnd, WallEndRef, apply_change, validate_project_path,
};
use serde_json::json;

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// A new wall from `start` to `end` on the ground Storey, 0.24 m thick and 2.80 m high,
/// connected to `connections`.
fn new_wall(start: [f64; 2], end: [f64; 2], connections: WallConnections) -> NewWall {
    NewWall {
        base_storey: "storey-ground".to_string(),
        start,
        end,
        parameters: vec![
            project_kernel::ParameterSetting::number("height", 2.8),
            project_kernel::ParameterSetting::number("thickness", 0.24),
        ],
        connections,
    }
}

/// „Wände anlegen“ of the walls through `points`, one wall from each point to the next, as
/// the chain `chain`; closed, the last wall runs back to the first point.
fn create_walls(points: &[[f64; 2]], chain: WallChain) -> ProjectChange {
    let mut ends = points
        .windows(2)
        .map(|pair| (pair[0], pair[1]))
        .collect::<Vec<_>>();
    if chain == WallChain::Closed {
        ends.push((points[points.len() - 1], points[0]));
    }
    ProjectChange::CreateWalls {
        walls: ends
            .into_iter()
            .map(|(start, end)| new_wall(start, end, WallConnections::default()))
            .collect(),
        chain,
    }
}

fn wall_end(wall_id: &str, end: WallEnd) -> WallEndRef {
    WallEndRef {
        wall_id: wall_id.to_string(),
        end,
    }
}

fn object_path(id: &str) -> String {
    format!("objects/{id}/object.json")
}

/// The record of the wall `id`, parsed.
fn wall(fixture: &ProjectFixture, id: &str) -> serde_json::Value {
    serde_json::from_str(&std::fs::read_to_string(fixture.path().join(object_path(id))).unwrap())
        .unwrap()
}

/// The paths of the records `outcome` changed, with `/`.
fn changed_paths(outcome: &project_kernel::ChangeOutcome) -> Vec<String> {
    outcome
        .changed_records()
        .iter()
        .map(|record| record.path().to_string_lossy().replace('\\', "/"))
        .collect()
}

const RECTANGLE: [[f64; 2]; 4] = [[0.0, 0.0], [5.0, 0.0], [5.0, 4.0], [0.0, 4.0]];

#[test]
fn a_closed_chain_of_four_walls_is_one_change_connected_all_round() {
    let fixture = ProjectFixture::empty_project();

    let outcome =
        apply_change(fixture.path(), &create_walls(&RECTANGLE, WallChain::Closed)).unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    assert_eq!(
        outcome.new_entity_ids(),
        ["wall-001", "wall-002", "wall-003", "wall-004"]
    );
    // One Change Entry per new wall.
    assert_eq!(
        outcome
            .entries()
            .iter()
            .map(|entry| (entry.entity_id(), entry.operation()))
            .collect::<Vec<_>>(),
        [
            ("wall-001", ChangeOperation::Created),
            ("wall-002", ChangeOperation::Created),
            ("wall-003", ChangeOperation::Created),
            ("wall-004", ChangeOperation::Created),
        ]
    );
    assert_eq!(
        changed_paths(&outcome),
        [
            object_path("wall-001"),
            object_path("wall-002"),
            object_path("wall-003"),
            object_path("wall-004"),
            "id-counters.json".to_string(),
        ]
    );
    // Each wall: two axis points, as with „Wand anlegen“; its start connected to the end of
    // the one before, its end to the start of the next one.
    assert_eq!(
        wall(&fixture, "wall-001")["placement"],
        json!({ "coordinateFrame": "project", "axis": [[0.0, 0.0, 0.0], [5.0, 0.0, 0.0]] })
    );
    assert_eq!(
        wall(&fixture, "wall-001")["references"]["connections"],
        json!({
            "start": [{ "wallRef": "wall-004", "end": "end" }],
            "end": [{ "wallRef": "wall-002", "end": "start" }],
        })
    );
    assert_eq!(
        wall(&fixture, "wall-003")["references"]["connections"],
        json!({
            "start": [{ "wallRef": "wall-002", "end": "end" }],
            "end": [{ "wallRef": "wall-004", "end": "start" }],
        })
    );
    assert_eq!(
        wall(&fixture, "wall-004")["placement"]["axis"],
        json!([[0.0, 4.0, 0.0], [0.0, 0.0, 0.0]])
    );
    assert_eq!(
        wall(&fixture, "wall-004")["references"]["connections"],
        json!({
            "start": [{ "wallRef": "wall-003", "end": "end" }],
            "end": [{ "wallRef": "wall-001", "end": "start" }],
        })
    );
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}

#[test]
fn an_open_chain_connects_its_walls_in_a_row_and_its_first_start_and_last_end_to_existing_walls() {
    let fixture = ProjectFixture::empty_project();
    // wall-001 from (0, 0) to (0, 3) and wall-002 from (6, -1) to (6, 3).
    for (start, end) in [([0.0, 0.0], [0.0, 3.0]), ([6.0, -1.0], [6.0, 3.0])] {
        let change = ProjectChange::CreateWall(new_wall(start, end, WallConnections::default()));
        apply_change(fixture.path(), &change).unwrap();
    }
    let mut change = create_walls(
        &[[0.0, 3.0], [3.0, 3.0], [3.0, 1.0], [6.0, 1.0]],
        WallChain::Open,
    );
    let ProjectChange::CreateWalls { walls, .. } = &mut change else {
        unreachable!()
    };
    // Start of the first at the end of wall-001 (L), end of the last on the body of
    // wall-002 (T).
    walls[0].connections.start = vec![wall_end("wall-001", WallEnd::End)];
    walls[2].connections.end_on_body = vec!["wall-002".to_string()];

    let outcome = apply_change(fixture.path(), &change).unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    assert_eq!(
        outcome.new_entity_ids(),
        ["wall-003", "wall-004", "wall-005"]
    );
    assert_eq!(
        changed_paths(&outcome),
        [
            object_path("wall-003"),
            object_path("wall-004"),
            object_path("wall-005"),
            object_path("wall-001"),
            object_path("wall-002"),
            "id-counters.json".to_string(),
        ]
    );
    assert_eq!(
        wall(&fixture, "wall-003")["references"]["connections"],
        json!({
            "start": [{ "wallRef": "wall-001", "end": "end" }],
            "end": [{ "wallRef": "wall-004", "end": "start" }],
        })
    );
    assert_eq!(
        wall(&fixture, "wall-004")["references"]["connections"],
        json!({
            "start": [{ "wallRef": "wall-003", "end": "end" }],
            "end": [{ "wallRef": "wall-005", "end": "start" }],
        })
    );
    assert_eq!(
        wall(&fixture, "wall-005")["references"]["connections"],
        json!({
            "start": [{ "wallRef": "wall-004", "end": "end" }],
            "end": [{ "wallRef": "wall-002", "end": "body" }],
        })
    );
    assert_eq!(
        wall(&fixture, "wall-001")["references"]["connections"],
        json!({ "end": [{ "wallRef": "wall-003", "end": "start" }] })
    );
    assert_eq!(
        wall(&fixture, "wall-002")["references"]["connections"],
        json!({ "body": [{ "wallRef": "wall-005", "end": "end" }] })
    );
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}

#[test]
fn unchained_walls_are_one_change_without_connections_between_them() {
    let fixture = ProjectFixture::empty_project();

    let outcome = apply_change(
        fixture.path(),
        &create_walls(&[[0.0, 0.0], [4.0, 0.0], [4.0, 3.0]], WallChain::Unchained),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(outcome.new_entity_ids(), ["wall-001", "wall-002"]);
    assert!(wall(&fixture, "wall-001")["references"]["connections"].is_null());
    assert!(wall(&fixture, "wall-002")["references"]["connections"].is_null());
}

#[test]
fn a_chain_whose_walls_do_not_meet_is_blocked_and_writes_nothing() {
    let fixture = ProjectFixture::empty_project();
    let files_before = fixture.files();
    let change = ProjectChange::CreateWalls {
        walls: vec![
            new_wall([0.0, 0.0], [4.0, 0.0], WallConnections::default()),
            new_wall([4.0, 1.0], [4.0, 3.0], WallConnections::default()),
        ],
        chain: WallChain::Open,
    };

    let outcome = apply_change(fixture.path(), &change).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert!(outcome.changed_records().is_empty());
    assert_eq!(fixture.files(), files_before);
}

#[test]
fn no_walls_and_a_closed_chain_of_fewer_than_three_walls_are_invalid_changes() {
    let fixture = ProjectFixture::empty_project();
    let files_before = fixture.files();

    for (change, reason) in [
        (
            ProjectChange::CreateWalls {
                walls: Vec::new(),
                chain: WallChain::Open,
            },
            "creating walls needs at least one wall",
        ),
        (
            create_walls(&[[0.0, 0.0], [4.0, 0.0]], WallChain::Closed),
            "a closed chain needs at least three walls, not 2",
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
        assert_eq!(fixture.files(), files_before);
    }
}

#[test]
fn undo_of_a_chain_removes_every_new_wall_and_restores_the_connected_walls_byte_for_byte() {
    let fixture = ProjectFixture::empty_project();
    let first = ProjectChange::CreateWall(new_wall(
        [-3.0, 0.0],
        [0.0, 0.0],
        WallConnections::default(),
    ));
    apply_change(fixture.path(), &first).unwrap();
    let files_before = fixture.files();
    let mut change = create_walls(&RECTANGLE, WallChain::Closed);
    let ProjectChange::CreateWalls { walls, .. } = &mut change else {
        unreachable!()
    };
    walls[0].connections.start = vec![wall_end("wall-001", WallEnd::End)];
    let outcome = apply_change(fixture.path(), &change).unwrap();
    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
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
    assert!(!fixture.path().join("objects/wall-002").exists());

    apply_change(fixture.path(), outcome.redo().unwrap()).unwrap();

    assert_eq!(fixture.files(), files_after);
}

#[test]
fn a_new_wall_with_the_parameter_arc_angle_is_an_arc_wall_connected_like_wand_anlegen() {
    // The arcs of the wall tool (#157) send one wall with its two axis points and the arc
    // angle among its parameters, e.g. a tangential arc from the end of wall-001 along +x
    // to (6, 2): a quarter circle bulging right.
    let fixture = ProjectFixture::empty_project();
    let first =
        ProjectChange::CreateWall(new_wall([0.0, 0.0], [4.0, 0.0], WallConnections::default()));
    apply_change(fixture.path(), &first).unwrap();
    let mut arc = new_wall(
        [4.0, 0.0],
        [6.0, 2.0],
        WallConnections {
            start: vec![wall_end("wall-001", WallEnd::End)],
            ..WallConnections::default()
        },
    );
    arc.parameters
        .push(project_kernel::ParameterSetting::number("arcAngle", -90.0));

    let outcome = apply_change(fixture.path(), &ProjectChange::CreateWall(arc)).unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    assert_eq!(outcome.new_entity_ids(), ["wall-002"]);
    // The arc angle lies in the placement, beside the axis, not among the parameters.
    assert_eq!(
        wall(&fixture, "wall-002")["placement"],
        json!({
            "coordinateFrame": "project",
            "axis": [[4.0, 0.0, 0.0], [6.0, 2.0, 0.0]],
            "arcAngle": -90.0,
        })
    );
    assert!(wall(&fixture, "wall-002")["parameters"]["arcAngle"].is_null());
    assert_eq!(
        wall(&fixture, "wall-002")["references"]["connections"],
        json!({ "start": [{ "wallRef": "wall-001", "end": "end" }] })
    );
    assert_eq!(
        wall(&fixture, "wall-001")["references"]["connections"],
        json!({ "end": [{ "wallRef": "wall-002", "end": "start" }] })
    );
    assert!(validate_project_path(fixture.path()).unwrap().is_success());

    // A full circle is no arc angle the project may have: blocked, nothing is written.
    let files_before = fixture.files();
    let mut full = new_wall([0.0, 2.0], [0.0, 4.0], WallConnections::default());
    full.parameters
        .push(project_kernel::ParameterSetting::number("arcAngle", 360.0));

    let outcome = apply_change(fixture.path(), &ProjectChange::CreateWall(full)).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert_eq!(
        outcome
            .report()
            .diagnostics()
            .iter()
            .map(|diagnostic| diagnostic.message())
            .collect::<Vec<_>>(),
        [
            "wall wall-003 placement.arcAngle must be a number of degrees greater than -360 and less than 360"
        ]
    );
    assert_eq!(fixture.files(), files_before);
}

#[test]
fn an_open_chain_with_an_arc_piece_is_valid_and_connected_end_to_start() {
    // A Polywand with the Segment „Bogen: tangential“ (#202): a straight wall, the arc on
    // from its end along +x to (6, 2), a quarter circle bulging right, and a straight wall
    // on from the tangent at the end of the arc, along +y.
    let fixture = ProjectFixture::empty_project();
    let mut change = create_walls(
        &[[0.0, 0.0], [4.0, 0.0], [6.0, 2.0], [6.0, 5.0]],
        WallChain::Open,
    );
    let ProjectChange::CreateWalls { walls, .. } = &mut change else {
        unreachable!()
    };
    walls[1]
        .parameters
        .push(project_kernel::ParameterSetting::number("arcAngle", -90.0));

    let outcome = apply_change(fixture.path(), &change).unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    assert_eq!(
        outcome.new_entity_ids(),
        ["wall-001", "wall-002", "wall-003"]
    );
    assert!(wall(&fixture, "wall-001")["placement"]["arcAngle"].is_null());
    assert_eq!(
        wall(&fixture, "wall-002")["placement"],
        json!({
            "coordinateFrame": "project",
            "axis": [[4.0, 0.0, 0.0], [6.0, 2.0, 0.0]],
            "arcAngle": -90.0,
        })
    );
    assert!(wall(&fixture, "wall-003")["placement"]["arcAngle"].is_null());
    assert_eq!(
        wall(&fixture, "wall-001")["references"]["connections"],
        json!({ "end": [{ "wallRef": "wall-002", "end": "start" }] })
    );
    assert_eq!(
        wall(&fixture, "wall-002")["references"]["connections"],
        json!({
            "start": [{ "wallRef": "wall-001", "end": "end" }],
            "end": [{ "wallRef": "wall-003", "end": "start" }],
        })
    );
    assert_eq!(
        wall(&fixture, "wall-003")["references"]["connections"],
        json!({ "start": [{ "wallRef": "wall-002", "end": "end" }] })
    );
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}
