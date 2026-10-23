//! Verknüpfung of walls: a wall stores, per end of its axis, the wall ends it is connected
//! to (`references.connections`), in both walls. „Wand anlegen“ writes a connection into
//! both walls, „Verschieben“ dissolves it when a wall moves without its partner, „Löschen“
//! removes it from the partner, and validation checks that both walls agree and meet.

use project_kernel::{
    ChangeOutcome, ChangeStatus, NewWall, ProjectChange, ValidationSeverity, WallConnections,
    WallEnd, WallEndRef, apply_change, validate_project_path,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WALL_001: &str = "objects/wall-001/object.json";
const WALL_002: &str = "objects/wall-002/object.json";

fn end_of(wall_id: &str, end: WallEnd) -> WallEndRef {
    WallEndRef {
        wall_id: wall_id.to_string(),
        end,
    }
}

/// „Wand anlegen“ on the ground Storey with the start values of the wall tool, connected
/// at its start to `start` and at its end to `end`.
fn create_wall(
    start_point: [f64; 2],
    end_point: [f64; 2],
    start: Vec<WallEndRef>,
    end: Vec<WallEndRef>,
) -> ProjectChange {
    ProjectChange::CreateWall(NewWall {
        base_storey: "storey-ground".to_string(),
        start: start_point,
        end: end_point,
        parameters: vec![
            project_kernel::ParameterSetting::number("height", 2.8),
            project_kernel::ParameterSetting::number("thickness", 0.24),
        ],
        connections: WallConnections {
            start,
            end,
            ..WallConnections::default()
        },
    })
}

fn read(fixture: &ProjectFixture, path: &str) -> String {
    std::fs::read_to_string(fixture.path().join(path)).unwrap()
}

/// A project with `wall-001` from (0, 0) to (4, 0), made by „Wand anlegen“.
fn project_with_wall_001() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    let outcome = apply_change(
        fixture.path(),
        &create_wall([0.0, 0.0], [4.0, 0.0], Vec::new(), Vec::new()),
    )
    .unwrap();
    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    fixture
}

/// `wall-001` from (0, 0) to (4, 0), its end connected to the start of `wall-002`.
const WALL_001_CONNECTED: &str = r#"{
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
          "end": "start"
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

/// `wall-002` from (4, 0) to (4, 3), its start connected to the end of `wall-001`.
const WALL_002_CONNECTED: &str = r#"{
  "id": "wall-002",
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
      ]
    }
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [
        4.0,
        0.0,
        0.0
      ],
      [
        4.0,
        3.0,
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
fn creating_a_wall_connected_to_the_end_of_wall_001_writes_the_connection_into_both_walls() {
    let fixture = project_with_wall_001();

    let outcome = apply_change(
        fixture.path(),
        &create_wall(
            [4.0, 0.0],
            [4.0, 3.0],
            vec![end_of("wall-001", WallEnd::End)],
            Vec::new(),
        ),
    )
    .unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    assert_eq!(read(&fixture, WALL_002), WALL_002_CONNECTED);
    assert_eq!(read(&fixture, WALL_001), WALL_001_CONNECTED);
    let paths = outcome
        .changed_records()
        .iter()
        .map(|record| record.path().to_string_lossy().replace('\\', "/"))
        .collect::<Vec<_>>();
    assert_eq!(paths, [WALL_002, WALL_001, "id-counters.json"]);
}

#[test]
fn a_wall_with_a_connection_that_does_not_meet_its_partner_is_blocked_and_changes_no_file() {
    let fixture = project_with_wall_001();
    let before = fixture.files();

    // The start (4, 0.5) lies half a metre beside the end of wall-001.
    let outcome = apply_change(
        fixture.path(),
        &create_wall(
            [4.0, 0.5],
            [4.0, 3.0],
            vec![end_of("wall-001", WallEnd::End)],
            Vec::new(),
        ),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert_eq!(
        error_messages(&outcome),
        [
            "wall wall-001 is connected at its end to the start of wall wall-002, but they do not meet in plan"
        ]
    );
    assert_eq!(fixture.files(), before);
}

fn error_messages(outcome: &ChangeOutcome) -> Vec<String> {
    outcome
        .report()
        .diagnostics_of(ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect()
}

/// A wall record by hand on the ground Storey from `start` to `end`, with `connections` as
/// the JSON of `references.connections`, if any.
fn wall_record(id: &str, start: [f64; 2], end: [f64; 2], connections: Option<&str>) -> String {
    let connections = connections
        .map(|connections| format!(",\n    \"connections\": {connections}"))
        .unwrap_or_default();
    format!(
        r#"{{
  "id": "{id}",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Wand",
  "layerRef": "layer-001",
  "references": {{
    "baseStorey": "storey-ground"{connections}
  }},
  "placement": {{
    "coordinateFrame": "project",
    "axis": [[{:?}, {:?}, 0.0], [{:?}, {:?}, 0.0]]
  }},
  "parameters": {{ "height": 2.8, "thickness": 0.24 }}
}}
"#,
        start[0], start[1], end[0], end[1]
    )
}

/// Path and message of each Validation Error of the project in `fixture`.
fn validation_errors(fixture: &ProjectFixture) -> Vec<(String, String)> {
    validate_project_path(fixture.path())
        .unwrap()
        .diagnostics_of(ValidationSeverity::Error)
        .map(|diagnostic| {
            (
                diagnostic
                    .path()
                    .map(|path| path.to_string_lossy().replace('\\', "/"))
                    .unwrap_or_default(),
                diagnostic.message().to_string(),
            )
        })
        .collect()
}

#[test]
fn a_connection_that_stands_in_both_walls_and_meets_in_plan_within_1e_9_m_is_valid() {
    let fixture = ProjectFixture::empty_project();
    fixture.write(
        WALL_001,
        wall_record(
            "wall-001",
            [0.0, 0.0],
            [4.0, 0.0],
            Some(r#"{ "end": [{ "wallRef": "wall-002", "end": "start" }] }"#),
        ),
    );
    fixture.write(
        WALL_002,
        wall_record(
            "wall-002",
            [4.000000001, 0.0],
            [4.0, 3.0],
            Some(r#"{ "start": [{ "wallRef": "wall-001", "end": "end" }] }"#),
        ),
    );

    assert_eq!(validation_errors(&fixture), []);
}

#[test]
fn each_rule_of_connections_reports_its_own_validation_error() {
    let fixture = ProjectFixture::empty_project();
    // A missing wall, and a connection that wall-002 does not have back.
    fixture.write(
        WALL_001,
        wall_record(
            "wall-001",
            [0.0, 0.0],
            [4.0, 0.0],
            Some(
                r#"{
      "start": [{ "wallRef": "wall-009", "end": "end" }],
      "end": [{ "wallRef": "wall-002", "end": "start" }]
    }"#,
            ),
        ),
    );
    fixture.write(
        WALL_002,
        wall_record("wall-002", [4.0, 0.0], [4.0, 3.0], None),
    );
    // Connected both ways, but 0.1 m apart; reported once.
    fixture.write(
        "objects/wall-003/object.json",
        wall_record(
            "wall-003",
            [0.0, 1.0],
            [4.0, 1.0],
            Some(r#"{ "end": [{ "wallRef": "wall-004", "end": "start" }] }"#),
        ),
    );
    fixture.write(
        "objects/wall-004/object.json",
        wall_record(
            "wall-004",
            [4.1, 1.0],
            [4.1, 3.0],
            Some(r#"{ "start": [{ "wallRef": "wall-003", "end": "end" }] }"#),
        ),
    );
    // No list of wall ends.
    fixture.write(
        "objects/wall-005/object.json",
        wall_record(
            "wall-005",
            [0.0, 5.0],
            [4.0, 5.0],
            Some(r#"{ "middle": [{ "wallRef": "wall-001", "end": "start" }] }"#),
        ),
    );

    let error = |path: &str, message: &str| (path.to_string(), message.to_string());
    assert_eq!(
        validation_errors(&fixture),
        [
            error(
                WALL_001,
                "wall wall-001 is connected at its start to missing wall wall-009"
            ),
            error(
                WALL_001,
                "wall wall-001 is connected at its end to the start of wall wall-002, which is not connected back"
            ),
            error(
                "objects/wall-003/object.json",
                "wall wall-003 is connected at its end to the start of wall wall-004, but they do not meet in plan"
            ),
            error(
                "objects/wall-005/object.json",
                "wall wall-005 references.connections must list, under start, end and body, wall ends with a wallRef and an end of start, end or body (body only under start and end)"
            ),
        ]
    );
}

/// wall-001 from (0, 0) to (4, 0) and wall-002 from (4, 0) to (4, 3), connected at the
/// corner (4, 0) by „Wand anlegen“, and wall-003 from (0, 5) to (4, 5), on its own.
fn project_with_corner() -> ProjectFixture {
    let fixture = project_with_wall_001();
    for change in [
        create_wall(
            [4.0, 0.0],
            [4.0, 3.0],
            vec![end_of("wall-001", WallEnd::End)],
            Vec::new(),
        ),
        create_wall([0.0, 5.0], [4.0, 5.0], Vec::new(), Vec::new()),
    ] {
        let outcome = apply_change(fixture.path(), &change).unwrap();
        assert_eq!(outcome.status(), ChangeStatus::Accepted);
    }
    fixture
}

fn move_objects(entity_ids: &[&str], offset: [f64; 2]) -> ProjectChange {
    ProjectChange::MoveObjects {
        entity_ids: entity_ids.iter().map(|id| id.to_string()).collect(),
        offset,
    }
}

fn changed_paths(outcome: &ChangeOutcome) -> Vec<String> {
    outcome
        .changed_records()
        .iter()
        .map(|record| record.path().to_string_lossy().replace('\\', "/"))
        .collect()
}

/// The text of wall-001 from (0, 0) to (4, 0) as „Wand anlegen“ writes it without
/// connections.
fn lone_wall_001() -> String {
    read(&project_with_wall_001(), WALL_001)
}

#[test]
fn moving_a_connected_wall_without_its_partner_dissolves_the_connection_in_both_walls() {
    let fixture = project_with_corner();

    let outcome = apply_change(fixture.path(), &move_objects(&["wall-002"], [0.5, 0.0])).unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    assert_eq!(changed_paths(&outcome), [WALL_002, WALL_001]);
    assert_eq!(read(&fixture, WALL_001), lone_wall_001());
    assert!(!read(&fixture, WALL_002).contains("connections"));
}

#[test]
fn moving_connected_walls_together_keeps_the_connection() {
    let fixture = project_with_corner();

    let outcome = apply_change(
        fixture.path(),
        &move_objects(&["wall-001", "wall-002"], [1.0, 2.0]),
    )
    .unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    assert_eq!(changed_paths(&outcome), [WALL_001, WALL_002]);
    assert_eq!(
        read(&fixture, WALL_001),
        WALL_001_CONNECTED
            .replacen("0.0,\n        0.0,", "1.0,\n        2.0,", 1)
            .replacen("4.0,\n        0.0,", "5.0,\n        2.0,", 1)
    );
    assert!(read(&fixture, WALL_002).contains(r#""wallRef": "wall-001""#));
    assert_eq!(validation_errors(&fixture), []);
}

#[test]
fn deleting_a_connected_wall_removes_the_connection_from_its_partner_and_undo_restores_both_byte_for_byte()
 {
    let fixture = project_with_corner();
    let before = fixture.files();

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::DeleteObjects(vec!["wall-002".to_string()]),
    )
    .unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    assert_eq!(changed_paths(&outcome), [WALL_002, WALL_001]);
    assert!(!fixture.path().join(WALL_002).exists());
    assert_eq!(read(&fixture, WALL_001), lone_wall_001());

    let undo = apply_change(fixture.path(), outcome.undo().unwrap()).unwrap();
    assert_eq!(undo.status(), ChangeStatus::Accepted);
    assert_eq!(fixture.files(), before);
}
