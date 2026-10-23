//! T joints (Verknüpfung end to body): the end of a wall connected to the body of another
//! wall. The butting wall names its partner with `end: "body"` under its end, the through
//! wall lists the butting end under `references.connections.body`. „Wand anlegen“ and
//! „Ecke verschieben“ write both, „Verschieben“ without the partner dissolves it, „Löschen“
//! removes it from the partner, „Wand teilen“ hands it over, and validation checks both
//! walls and that the end lies on the reference line strictly between the ends.

use project_kernel::{
    ChangeOutcome, ChangeStatus, CornerMove, NewWall, ParameterSetting, ProjectChange,
    ValidationSeverity, WallConnections, WallEnd, WallEndRef, WallSplit, apply_change,
    derive_wall_parameters, load_project, validate_project_path,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WALL_001: &str = "objects/wall-001/object.json";
const WALL_002: &str = "objects/wall-002/object.json";
const WALL_003: &str = "objects/wall-003/object.json";

fn end_of(wall_id: &str, end: WallEnd) -> WallEndRef {
    WallEndRef {
        wall_id: wall_id.to_string(),
        end,
    }
}

/// „Wand anlegen“ on the ground Storey from `start` to `end`, its end on the body of the
/// walls `end_on_body`.
fn create_wall(start: [f64; 2], end: [f64; 2], end_on_body: &[&str]) -> ProjectChange {
    ProjectChange::CreateWall(NewWall {
        base_storey: "storey-ground".to_string(),
        start,
        end,
        parameters: vec![
            ParameterSetting::number("height", 2.8),
            ParameterSetting::number("thickness", 0.24),
        ],
        connections: WallConnections {
            end_on_body: end_on_body.iter().map(|id| id.to_string()).collect(),
            ..WallConnections::default()
        },
    })
}

#[track_caller]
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

fn connections(fixture: &ProjectFixture, path: &str) -> Value {
    let text = std::fs::read_to_string(fixture.path().join(path)).unwrap();
    let json: Value = serde_json::from_str(&text).unwrap();
    json.pointer("/references/connections")
        .cloned()
        .unwrap_or(Value::Null)
}

fn validation_errors(fixture: &ProjectFixture) -> Vec<String> {
    validate_project_path(fixture.path())
        .unwrap()
        .diagnostics_of(ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect()
}

/// wall-001 from (0, 0) to (6, 0), and wall-002 from (3, 3) down to (3, 0), its end on the
/// body of wall-001.
fn project_with_tee() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    accept(&fixture, &create_wall([0.0, 0.0], [6.0, 0.0], &[]));
    accept(
        &fixture,
        &create_wall([3.0, 3.0], [3.0, 0.0], &["wall-001"]),
    );
    fixture
}

#[test]
fn creating_a_wall_whose_end_lies_on_the_reference_line_of_another_connects_them_as_t() {
    let fixture = project_with_tee();

    assert_eq!(
        connections(&fixture, WALL_002),
        json!({ "end": [{ "wallRef": "wall-001", "end": "body" }] })
    );
    assert_eq!(
        connections(&fixture, WALL_001),
        json!({ "body": [{ "wallRef": "wall-002", "end": "end" }] })
    );
    assert_eq!(validation_errors(&fixture), Vec::<String>::new());
    let walls = derive_wall_parameters(&load_project(fixture.path()).unwrap());
    let through = walls.iter().find(|w| w.entity_id() == "wall-001").unwrap();
    assert_eq!(
        through.connections().body,
        [end_of("wall-002", WallEnd::End)]
    );
}

#[test]
fn a_t_joint_whose_end_misses_the_reference_line_is_blocked() {
    let fixture = ProjectFixture::empty_project();
    accept(&fixture, &create_wall([0.0, 0.0], [6.0, 0.0], &[]));
    let before = fixture.files();

    // Beside the reference line, and on its end rather than strictly between its ends.
    for (start, end) in [([3.0, 3.0], [3.0, 0.1]), ([6.0, 3.0], [6.0, 0.0])] {
        let outcome =
            apply_change(fixture.path(), &create_wall(start, end, &["wall-001"])).unwrap();
        assert_eq!(outcome.status(), ChangeStatus::Blocked);
        let messages: Vec<String> = outcome
            .report()
            .diagnostics_of(ValidationSeverity::Error)
            .map(|diagnostic| diagnostic.message().to_string())
            .collect();
        assert_eq!(
            messages,
            [
                "wall wall-002 is connected at its end to the body of wall wall-001, but the end does not lie on its reference line between its ends"
            ]
        );
        assert_eq!(fixture.files(), before);
    }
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

#[test]
fn each_rule_of_t_joints_reports_its_own_validation_error() {
    let fixture = ProjectFixture::empty_project();
    // Butts against a missing wall, and against wall-002, which does not list it back.
    fixture.write(
        WALL_001,
        wall_record(
            "wall-001",
            [3.0, 3.0],
            [3.0, 0.0],
            Some(
                r#"{
      "start": [{ "wallRef": "wall-009", "end": "body" }],
      "end": [{ "wallRef": "wall-002", "end": "body" }]
    }"#,
            ),
        ),
    );
    // Lists an end on its body that does not butt against it.
    fixture.write(
        WALL_002,
        wall_record(
            "wall-002",
            [0.0, 0.0],
            [6.0, 0.0],
            Some(r#"{ "body": [{ "wallRef": "wall-003", "end": "start" }] }"#),
        ),
    );
    fixture.write(
        WALL_003,
        wall_record("wall-003", [0.0, 5.0], [4.0, 5.0], None),
    );
    // A body entry that names a body.
    fixture.write(
        "objects/wall-004/object.json",
        wall_record(
            "wall-004",
            [0.0, 8.0],
            [4.0, 8.0],
            Some(r#"{ "body": [{ "wallRef": "wall-003", "end": "body" }] }"#),
        ),
    );

    assert_eq!(
        validation_errors(&fixture),
        [
            "wall wall-001 is connected at its start to missing wall wall-009",
            "wall wall-001 is connected at its end to the body of wall wall-002, which is not connected back",
            "wall wall-002 is connected at its body to the start of wall wall-003, which is not connected back",
            "wall wall-004 references.connections must list, under start, end and body, wall ends with a wallRef and an end of start, end or body (body only under start and end)",
        ]
    );
}

#[test]
fn moving_the_butting_wall_without_the_through_wall_dissolves_the_t_joint_in_both() {
    let fixture = project_with_tee();

    accept(
        &fixture,
        &ProjectChange::MoveObjects {
            entity_ids: vec!["wall-002".to_string()],
            offset: [1.0, 0.0],
        },
    );

    assert_eq!(connections(&fixture, WALL_002), Value::Null);
    assert_eq!(connections(&fixture, WALL_001), Value::Null);
}

#[test]
fn moving_both_walls_together_keeps_the_t_joint() {
    let fixture = project_with_tee();

    accept(
        &fixture,
        &ProjectChange::MoveObjects {
            entity_ids: vec!["wall-001".to_string(), "wall-002".to_string()],
            offset: [1.0, 2.0],
        },
    );

    assert_eq!(
        connections(&fixture, WALL_001),
        json!({ "body": [{ "wallRef": "wall-002", "end": "end" }] })
    );
    assert_eq!(validation_errors(&fixture), Vec::<String>::new());
}

fn axis_of(fixture: &ProjectFixture, path: &str) -> Value {
    let text = std::fs::read_to_string(fixture.path().join(path)).unwrap();
    let json: Value = serde_json::from_str(&text).unwrap();
    json["placement"]["axis"].clone()
}

#[test]
fn switching_the_reference_side_of_the_through_wall_keeps_the_t_joint_and_the_butting_end_follows_along_its_axis()
 {
    let fixture = project_with_tee();

    accept(
        &fixture,
        &ProjectChange::SwitchReferenceSides(vec!["wall-001".to_string()]),
    );

    // `right` along +x: the reference line of wall-001 jumps to y = -0.12; the end of
    // wall-002 runs down its own axis onto it.
    assert_eq!(
        axis_of(&fixture, WALL_001),
        json!([[0.0, -0.12, 0.0], [6.0, -0.12, 0.0]])
    );
    assert_eq!(
        axis_of(&fixture, WALL_002),
        json!([[3.0, 3.0, 0.0], [3.0, -0.12, 0.0]])
    );
    assert_eq!(
        connections(&fixture, WALL_001),
        json!({ "body": [{ "wallRef": "wall-002", "end": "end" }] })
    );
    assert_eq!(validation_errors(&fixture), Vec::<String>::new());
}

#[test]
fn switching_the_reference_side_of_the_butting_wall_keeps_the_t_joint() {
    let fixture = project_with_tee();

    accept(
        &fixture,
        &ProjectChange::SwitchReferenceSides(vec!["wall-002".to_string()]),
    );

    // `right` along -y: the reference line jumps to x = 2.88, its end stays on y = 0.
    assert_eq!(
        axis_of(&fixture, WALL_002),
        json!([[2.88, 3.0, 0.0], [2.88, 0.0, 0.0]])
    );
    assert_eq!(
        connections(&fixture, WALL_002),
        json!({ "end": [{ "wallRef": "wall-001", "end": "body" }] })
    );
    assert_eq!(validation_errors(&fixture), Vec::<String>::new());
}

#[test]
fn deleting_either_wall_removes_the_t_joint_from_the_other() {
    for (deleted, kept) in [("wall-001", WALL_002), ("wall-002", WALL_001)] {
        let fixture = project_with_tee();

        accept(
            &fixture,
            &ProjectChange::DeleteObjects(vec![deleted.to_string()]),
        );

        assert_eq!(connections(&fixture, kept), Value::Null, "{deleted}");
    }
}

fn split_wall(wall_id: &str, distance: f64, target: [f64; 2]) -> ProjectChange {
    ProjectChange::SplitWall(WallSplit {
        wall_id: wall_id.to_string(),
        distance,
        target,
        connections: Vec::new(),
    })
}

#[test]
fn splitting_the_butting_wall_hands_its_t_joint_over_to_the_new_wall() {
    let fixture = project_with_tee();

    // wall-002 runs from (3, 3) to (3, 0); the new wall-003 gets its end on wall-001.
    accept(&fixture, &split_wall("wall-002", 1.0, [3.5, 2.0]));

    assert_eq!(
        connections(&fixture, WALL_003),
        json!({
            "start": [{ "wallRef": "wall-002", "end": "end" }],
            "end": [{ "wallRef": "wall-001", "end": "body" }]
        })
    );
    assert_eq!(
        connections(&fixture, WALL_001),
        json!({ "body": [{ "wallRef": "wall-003", "end": "end" }] })
    );
    assert_eq!(validation_errors(&fixture), Vec::<String>::new());
}

#[test]
fn splitting_the_through_wall_hands_the_t_joint_to_the_half_it_lies_on_and_dissolves_it_there_when_the_half_leaves_the_end()
 {
    let fixture = project_with_tee();

    // The end of wall-002 lies at 3 m, on the new wall-003 from (1, 1) to (6, 0), which no
    // longer runs through it.
    accept(&fixture, &split_wall("wall-001", 1.0, [1.0, 1.0]));

    assert_eq!(connections(&fixture, WALL_002), Value::Null);
    assert_eq!(
        connections(&fixture, WALL_003),
        json!({ "start": [{ "wallRef": "wall-001", "end": "end" }] })
    );
    assert_eq!(validation_errors(&fixture), Vec::<String>::new());
}

#[test]
fn moving_a_corner_onto_the_reference_line_of_a_wall_connects_it_there_as_t() {
    let fixture = ProjectFixture::empty_project();
    accept(&fixture, &create_wall([0.0, 0.0], [6.0, 0.0], &[]));
    accept(&fixture, &create_wall([2.0, 3.0], [2.0, 1.0], &[]));

    accept(
        &fixture,
        &ProjectChange::MoveCorner(CornerMove {
            corner: end_of("wall-002", WallEnd::End),
            target: [2.0, 0.0],
            connections: Vec::new(),
            bodies: vec!["wall-001".to_string()],
            staying: Vec::new(),
        }),
    );

    assert_eq!(
        connections(&fixture, WALL_002),
        json!({ "end": [{ "wallRef": "wall-001", "end": "body" }] })
    );
    assert_eq!(
        connections(&fixture, WALL_001),
        json!({ "body": [{ "wallRef": "wall-002", "end": "end" }] })
    );
}

#[test]
fn moving_a_corner_that_takes_the_end_off_the_reference_line_dissolves_the_t_joint() {
    // The butting end moves away, and the through wall turns away from the end.
    for (corner, target) in [
        (end_of("wall-002", WallEnd::End), [3.0, 1.0]),
        (end_of("wall-001", WallEnd::End), [6.0, 2.0]),
    ] {
        let fixture = project_with_tee();

        accept(
            &fixture,
            &ProjectChange::MoveCorner(CornerMove {
                corner,
                target,
                connections: Vec::new(),
                bodies: Vec::new(),
                staying: Vec::new(),
            }),
        );

        assert_eq!(connections(&fixture, WALL_001), Value::Null);
        assert_eq!(connections(&fixture, WALL_002), Value::Null);
    }
}

#[test]
fn the_cache_key_of_the_through_wall_changes_with_the_butting_wall() {
    let fixture = project_with_tee();
    let key = |fixture: &ProjectFixture| {
        derive_wall_parameters(&load_project(fixture.path()).unwrap())
            .into_iter()
            .find(|wall| wall.entity_id() == "wall-001")
            .unwrap()
            .metadata()
            .cache_key()
            .to_string()
    };
    let before = key(&fixture);

    accept(
        &fixture,
        &ProjectChange::MoveCorner(CornerMove {
            corner: end_of("wall-002", WallEnd::Start),
            target: [3.0, 4.0],
            connections: Vec::new(),
            bodies: Vec::new(),
            staying: Vec::new(),
        }),
    );

    assert_ne!(key(&fixture), before);
}
