//! „Ecke verschieben“ (`MoveCorner`): the chosen end of a wall's axis goes to a target point
//! in plan, the other end stays; the kernel rewrites only x and y of that point.

use project_kernel::{
    ChangeOutcome, ChangeStatus, CornerMove, NewWall, ProjectChange, ProjectKernelError,
    ValidationSeverity, WallConnections, WallEnd, WallEndRef, apply_change, validate_project_path,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WALL_001: &str = "objects/wall-001/object.json";
const WALL_002: &str = "objects/wall-002/object.json";

/// „Ecke verschieben“ of the end `end` of `wall_id` to `target` in plan.
fn move_corner(wall_id: &str, end: WallEnd, target: [f64; 2]) -> ProjectChange {
    move_corner_onto(wall_id, end, target, Vec::new())
}

/// „Ecke verschieben“ of the end `end` of `wall_id` to `target`, connected there to the wall
/// ends `connections`.
fn move_corner_onto(
    wall_id: &str,
    end: WallEnd,
    target: [f64; 2],
    connections: Vec<WallEndRef>,
) -> ProjectChange {
    ProjectChange::MoveCorner(CornerMove {
        corner: WallEndRef {
            wall_id: wall_id.to_string(),
            end,
        },
        target,
        connections,
        bodies: Vec::new(),
        staying: Vec::new(),
    })
}

/// „Ecke verschieben“ of the end `end` of `wall_id` to `target`, the walls `staying` (not
/// selected) staying where they are.
fn move_corner_leaving(
    wall_id: &str,
    end: WallEnd,
    target: [f64; 2],
    staying: &[&str],
) -> ProjectChange {
    ProjectChange::MoveCorner(CornerMove {
        corner: wall_end(wall_id, end),
        target,
        connections: Vec::new(),
        bodies: Vec::new(),
        staying: staying.iter().map(|id| id.to_string()).collect(),
    })
}

/// Two Storeys, the upper one at 3.0 m.
const TWO_STOREYS: &str = include_str!("../../../fixtures/valid-two-storeys/storeys.json");

/// `wall-001` on the upper Storey, with fields the kernel does not know, in and beside its
/// placement, and in the compact layout of a record written by hand.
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

#[test]
fn moving_a_corner_changes_only_x_and_y_of_that_axis_point_and_keeps_z_the_other_point_and_unknown_fields()
 {
    let fixture = ProjectFixture::empty_project();
    fixture.write("storeys.json", TWO_STOREYS);
    fixture.write(WALL_001, UPPER_WALL);

    let outcome = apply_change(
        fixture.path(),
        &move_corner("wall-001", WallEnd::End, [5.5, 1.25]),
    )
    .unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    assert_eq!(
        std::fs::read_to_string(fixture.path().join(WALL_001)).unwrap(),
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
        0.0,
        0.0,
        3.0
      ],
      [
        5.5,
        1.25,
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
    let changed = outcome
        .changed_records()
        .iter()
        .map(|record| record.path().to_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(changed, [WALL_001], "moving a corner gives out no ID");
    assert!(outcome.new_entity_ids().is_empty());
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}

#[test]
fn a_target_coordinate_is_rounded_to_a_nanometre() {
    let fixture = ProjectFixture::new();

    let outcome = apply_change(
        fixture.path(),
        &move_corner("wall-001", WallEnd::Start, [0.1 + 0.2, -1.000_000_000_4]),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    let text = read(&fixture, WALL_001);
    assert!(
        text.contains("      [\n        0.3,\n        -1.0,\n        0.0\n      ],\n"),
        "{text}"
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
fn a_corner_moved_onto_the_other_end_is_blocked_for_length_zero_and_writes_nothing() {
    let fixture = ProjectFixture::new();
    let files_before = fixture.files();

    // wall-001 runs from (0, 0) to (4, 0).
    let outcome = apply_change(
        fixture.path(),
        &move_corner("wall-001", WallEnd::End, [0.0, 0.0]),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert_eq!(
        error_messages(&outcome),
        ["wall wall-001 placement.axis must have a length greater than zero in plan"]
    );
    assert!(outcome.changed_records().is_empty());
    assert!(outcome.undo().is_none());
    assert_eq!(fixture.files(), files_before);
}

/// The wall `wall-001` from (0, 0) to (4, 0) hosting `window-001` (centre 2.0 m from its
/// start, 1.0 m wide) and `door-001` (centre 0.7 m, 0.9 m wide).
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
fn hosted_openings_keep_their_distance_from_the_start_and_their_files_stay_unchanged() {
    let fixture = project_with_hosted_openings();
    let files_before = fixture.files();

    // Shorter at the end, but still long enough for the window up to 2.5 m.
    let outcome = apply_change(
        fixture.path(),
        &move_corner("wall-001", WallEnd::End, [3.0, 0.0]),
    )
    .unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    let unchanged = |files: Vec<(String, String)>| {
        files
            .into_iter()
            .filter(|(path, _)| path != WALL_001)
            .collect::<Vec<_>>()
    };
    assert_eq!(unchanged(fixture.files()), unchanged(files_before));
}

#[test]
fn a_corner_move_after_which_an_opening_no_longer_fits_is_valid_with_a_warning() {
    let fixture = project_with_hosted_openings();
    let window =
        std::fs::read_to_string(fixture.path().join("objects/wall-001/window-001.json")).unwrap();

    // The window reaches 2.5 m from the start; the wall would be 2.4 m long.
    let outcome = apply_change(
        fixture.path(),
        &move_corner("wall-001", WallEnd::End, [2.4, 0.0]),
    )
    .unwrap();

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
    // The opening stays as it is.
    assert_eq!(
        std::fs::read_to_string(fixture.path().join("objects/wall-001/window-001.json")).unwrap(),
        window
    );
}

#[test]
fn moving_a_corner_of_an_unknown_id_or_of_no_wall_is_an_invalid_change() {
    let fixture = project_with_hosted_openings();
    let files_before = fixture.files();

    for (id, reason) in [
        ("wall-009", "wall-009 is no wall of the project"),
        ("window-001", "window-001 is no wall of the project"),
    ] {
        let error =
            apply_change(fixture.path(), &move_corner(id, WallEnd::Start, [1.0, 1.0])).unwrap_err();

        assert!(
            matches!(&error, ProjectKernelError::InvalidChange { reason: actual } if actual == reason),
            "{id}: {error:?}"
        );
        assert_eq!(fixture.files(), files_before, "{id}");
    }
}

#[test]
fn undo_of_a_corner_move_restores_the_folder_byte_for_byte_and_redo_repeats_it() {
    let fixture = ProjectFixture::empty_project();
    fixture.write("storeys.json", TWO_STOREYS);
    fixture.write(WALL_001, UPPER_WALL);
    let files_before = fixture.files();
    let outcome = apply_change(
        fixture.path(),
        &move_corner("wall-001", WallEnd::Start, [-1.0, 2.0]),
    )
    .unwrap();
    let files_after = fixture.files();

    let undone = apply_change(fixture.path(), outcome.undo().unwrap()).unwrap();

    assert_eq!(undone.status(), ChangeStatus::Accepted);
    assert_eq!(fixture.files(), files_before);

    apply_change(fixture.path(), outcome.redo().unwrap()).unwrap();

    assert_eq!(fixture.files(), files_after);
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

/// The paths of the records `outcome` changed, with `/`.
fn changed_paths(outcome: &ChangeOutcome) -> Vec<String> {
    outcome
        .changed_records()
        .iter()
        .map(|record| record.path().to_string_lossy().replace('\\', "/"))
        .collect()
}

/// The record at `path`, parsed.
fn json(fixture: &ProjectFixture, path: &str) -> serde_json::Value {
    serde_json::from_str(&read(fixture, path)).unwrap()
}

fn read(fixture: &ProjectFixture, path: &str) -> String {
    std::fs::read_to_string(fixture.path().join(path)).unwrap()
}

#[test]
fn a_connected_corner_moves_the_connected_end_along_keeps_the_connection_and_undo_restores_both_files()
 {
    let fixture = project_with_corner();
    let files_before = fixture.files();

    let outcome = apply_change(
        fixture.path(),
        &move_corner("wall-001", WallEnd::End, [5.0, 1.0]),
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
        json(&fixture, WALL_001)["placement"]["axis"],
        serde_json::json!([[0.0, 0.0, 0.0], [5.0, 1.0, 0.0]])
    );
    // The start of wall-002 follows, its end stays.
    assert_eq!(
        json(&fixture, WALL_002)["placement"]["axis"],
        serde_json::json!([[5.0, 1.0, 0.0], [4.0, 3.0, 0.0]])
    );
    assert_eq!(
        json(&fixture, WALL_001)["references"]["connections"],
        serde_json::json!({ "end": [{ "wallRef": "wall-002", "end": "start" }] })
    );
    assert_eq!(
        json(&fixture, WALL_002)["references"]["connections"],
        serde_json::json!({ "start": [{ "wallRef": "wall-001", "end": "end" }] })
    );
    assert!(validate_project_path(fixture.path()).unwrap().is_success());

    let undone = apply_change(fixture.path(), outcome.undo().unwrap()).unwrap();

    assert_eq!(undone.status(), ChangeStatus::Accepted);
    assert_eq!(fixture.files(), files_before);
}

#[test]
fn a_connected_corner_moved_onto_its_own_place_changes_no_file_and_keeps_its_connection() {
    let fixture = project_with_corner();
    let files_before = fixture.files();

    let outcome = apply_change(
        fixture.path(),
        &move_corner("wall-001", WallEnd::End, [4.0, 0.0]),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert!(outcome.changed_records().is_empty());
    assert_eq!(fixture.files(), files_before);
    assert!(read(&fixture, WALL_001).contains(r#""wallRef": "wall-002""#));
}

#[test]
fn a_corner_moved_onto_a_free_wall_end_connects_both_walls() {
    let fixture = ProjectFixture::empty_project();
    create_wall(&fixture, [0.0, 0.0], [4.0, 0.0], Vec::new());
    create_wall(&fixture, [6.0, 0.0], [6.0, 3.0], Vec::new());

    let outcome = apply_change(
        fixture.path(),
        &move_corner_onto(
            "wall-001",
            WallEnd::End,
            [6.0, 0.0],
            vec![wall_end("wall-002", WallEnd::Start)],
        ),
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
        json(&fixture, WALL_001)["placement"]["axis"],
        serde_json::json!([[0.0, 0.0, 0.0], [6.0, 0.0, 0.0]])
    );
    assert_eq!(
        json(&fixture, WALL_001)["references"]["connections"],
        serde_json::json!({ "end": [{ "wallRef": "wall-002", "end": "start" }] })
    );
    assert_eq!(
        json(&fixture, WALL_002)["references"]["connections"],
        serde_json::json!({ "start": [{ "wallRef": "wall-001", "end": "end" }] })
    );
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}

#[test]
fn a_connected_corner_moved_onto_a_wall_end_takes_its_partner_along_and_connects_all_three() {
    let fixture = project_with_corner();
    create_wall(&fixture, [6.0, 0.0], [8.0, 2.0], Vec::new());

    let outcome = apply_change(
        fixture.path(),
        &move_corner_onto(
            "wall-001",
            WallEnd::End,
            [6.0, 0.0],
            vec![wall_end("wall-003", WallEnd::Start)],
        ),
    )
    .unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    assert_eq!(
        json(&fixture, WALL_002)["placement"]["axis"],
        serde_json::json!([[6.0, 0.0, 0.0], [4.0, 3.0, 0.0]])
    );
    assert_eq!(
        json(&fixture, WALL_001)["references"]["connections"],
        serde_json::json!({ "end": [
            { "wallRef": "wall-002", "end": "start" },
            { "wallRef": "wall-003", "end": "start" }
        ] })
    );
    assert_eq!(
        json(&fixture, WALL_002)["references"]["connections"],
        serde_json::json!({ "start": [
            { "wallRef": "wall-001", "end": "end" },
            { "wallRef": "wall-003", "end": "start" }
        ] })
    );
    assert_eq!(
        json(&fixture, "objects/wall-003/object.json")["references"]["connections"],
        serde_json::json!({ "start": [
            { "wallRef": "wall-001", "end": "end" },
            { "wallRef": "wall-002", "end": "start" }
        ] })
    );
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}

#[test]
fn a_corner_moved_beside_the_wall_end_it_is_to_be_connected_to_is_blocked_and_writes_nothing() {
    let fixture = ProjectFixture::empty_project();
    create_wall(&fixture, [0.0, 0.0], [4.0, 0.0], Vec::new());
    create_wall(&fixture, [6.0, 0.0], [6.0, 3.0], Vec::new());
    let files_before = fixture.files();

    let outcome = apply_change(
        fixture.path(),
        &move_corner_onto(
            "wall-001",
            WallEnd::End,
            [5.9, 0.0],
            vec![wall_end("wall-002", WallEnd::Start)],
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
    assert_eq!(fixture.files(), files_before);
}

#[test]
fn a_corner_lengthened_past_a_staying_partner_turns_the_l_corner_into_a_t_joint_in_both_files() {
    let fixture = project_with_corner();
    let files_before = fixture.files();
    let partner_axis = json(&fixture, WALL_002)["placement"]["axis"].clone();

    let outcome = apply_change(
        fixture.path(),
        &move_corner_leaving("wall-001", WallEnd::End, [6.0, 0.0], &["wall-002"]),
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
        json(&fixture, WALL_001)["placement"]["axis"],
        serde_json::json!([[0.0, 0.0, 0.0], [6.0, 0.0, 0.0]])
    );
    assert_eq!(json(&fixture, WALL_002)["placement"]["axis"], partner_axis);
    assert_eq!(
        json(&fixture, WALL_001)["references"]["connections"],
        serde_json::json!({ "body": [{ "wallRef": "wall-002", "end": "start" }] })
    );
    assert_eq!(
        json(&fixture, WALL_002)["references"]["connections"],
        serde_json::json!({ "start": [{ "wallRef": "wall-001", "end": "body" }] })
    );
    assert!(validate_project_path(fixture.path()).unwrap().is_success());

    let undone = apply_change(fixture.path(), outcome.undo().unwrap()).unwrap();

    assert_eq!(undone.status(), ChangeStatus::Accepted);
    assert_eq!(fixture.files(), files_before);
}

#[test]
fn a_corner_turned_or_shortened_away_from_a_staying_partner_dissolves_the_connection_in_both_files()
{
    // Turned: the angle changes. Shortened: the walls no longer touch.
    for target in [[5.0, 1.0], [3.0, 0.0]] {
        let fixture = project_with_corner();
        let mut partner_before = json(&fixture, WALL_002);

        let outcome = apply_change(
            fixture.path(),
            &move_corner_leaving("wall-001", WallEnd::End, target, &["wall-002"]),
        )
        .unwrap();

        assert_eq!(
            outcome.status(),
            ChangeStatus::Accepted,
            "{target:?}: {:?}",
            outcome.report()
        );
        assert_eq!(changed_paths(&outcome), [WALL_001, WALL_002], "{target:?}");
        assert_eq!(
            json(&fixture, WALL_001)["placement"]["axis"],
            serde_json::json!([[0.0, 0.0, 0.0], [target[0], target[1], 0.0]]),
            "{target:?}"
        );
        assert_eq!(
            json(&fixture, WALL_001)["references"]["connections"],
            serde_json::Value::Null,
            "{target:?}"
        );
        // The partner only loses its connection.
        partner_before["references"]
            .as_object_mut()
            .unwrap()
            .remove("connections");
        assert_eq!(json(&fixture, WALL_002), partner_before, "{target:?}");
        assert!(validate_project_path(fixture.path()).unwrap().is_success());
    }
}

/// `project_with_corner` with wall-001 bent: from (0, 0) to (4, 0) on a quarter circle about
/// (2, -2), bulging to the left.
fn project_with_arc_corner() -> ProjectFixture {
    let fixture = project_with_corner();
    let mut wall = json(&fixture, WALL_001);
    wall["placement"]["arcAngle"] = serde_json::json!(90);
    fixture.write(WALL_001, serde_json::to_string_pretty(&wall).unwrap());
    fixture
}

#[test]
fn an_arc_wall_lengthened_on_its_circle_past_a_staying_partner_keeps_the_circle_and_connects_it_as_t()
 {
    let fixture = project_with_arc_corner();
    let files_before = fixture.files();

    // A further quarter circle about (2, -2): a half circle from (0, 0) to (4, -4).
    let outcome = apply_change(
        fixture.path(),
        &move_corner_leaving("wall-001", WallEnd::End, [4.0, -4.0], &["wall-002"]),
    )
    .unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    let wall = json(&fixture, WALL_001);
    assert_eq!(
        wall["placement"]["axis"],
        serde_json::json!([[0.0, 0.0, 0.0], [4.0, -4.0, 0.0]])
    );
    assert_eq!(wall["placement"]["arcAngle"].as_f64(), Some(180.0));
    assert_eq!(
        wall["references"]["connections"],
        serde_json::json!({ "body": [{ "wallRef": "wall-002", "end": "start" }] })
    );
    assert_eq!(
        json(&fixture, WALL_002)["references"]["connections"],
        serde_json::json!({ "start": [{ "wallRef": "wall-001", "end": "body" }] })
    );
    assert!(validate_project_path(fixture.path()).unwrap().is_success());

    let undone = apply_change(fixture.path(), outcome.undo().unwrap()).unwrap();

    assert_eq!(undone.status(), ChangeStatus::Accepted);
    assert_eq!(fixture.files(), files_before);
}

#[test]
fn an_arc_wall_moved_off_its_circle_keeps_its_arc_angle_and_dissolves_the_connection_to_a_staying_partner()
 {
    let fixture = project_with_arc_corner();

    let outcome = apply_change(
        fixture.path(),
        &move_corner_leaving("wall-001", WallEnd::End, [5.0, 0.0], &["wall-002"]),
    )
    .unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    let wall = json(&fixture, WALL_001);
    assert_eq!(wall["placement"]["arcAngle"].as_f64(), Some(90.0));
    assert_eq!(wall["references"]["connections"], serde_json::Value::Null);
    assert_eq!(
        json(&fixture, WALL_002)["references"]["connections"],
        serde_json::Value::Null
    );
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}

#[test]
fn a_corner_whose_partners_all_move_along_ignores_staying_walls_that_are_not_connected_to_it() {
    let fixture = project_with_corner();
    create_wall(&fixture, [6.0, 0.0], [8.0, 2.0], Vec::new());

    let outcome = apply_change(
        fixture.path(),
        &move_corner_leaving("wall-001", WallEnd::End, [5.0, 1.0], &["wall-003"]),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(changed_paths(&outcome), [WALL_001, WALL_002]);
    assert_eq!(
        json(&fixture, WALL_002)["placement"]["axis"],
        serde_json::json!([[5.0, 1.0, 0.0], [4.0, 3.0, 0.0]])
    );
}
