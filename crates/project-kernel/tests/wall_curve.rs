//! „Kante krümmen“ (`CurveWall`): a wall runs on the arc through its two axis points and a
//! point the user drags, at Seam A (ADR 0001). `placement.arcAngle` follows from start,
//! point and end; a point on the chord makes the wall straight again. The axis points and
//! the corners stay; a T joint on the body whose end leaves the reference line dissolves.

use project_kernel::{
    ChangeOutcome, ChangeStatus, NewWall, ParameterSetting, ProjectChange, ProjectKernelError,
    WallConnections, WallCurve, WallEnd, WallEndRef, apply_change,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WALL_001: &str = "objects/wall-001/object.json";
const WALL_002: &str = "objects/wall-002/object.json";
const WALL_003: &str = "objects/wall-003/object.json";

fn curve_wall(wall_id: &str, through: [f64; 2]) -> ProjectChange {
    ProjectChange::CurveWall(WallCurve {
        wall_id: wall_id.to_string(),
        through,
    })
}

/// „Wand anlegen“ on the ground Storey from `start` to `end`, its start connected to
/// `start_at` and its end on the body of the walls `end_on_body`.
fn create_wall(
    fixture: &ProjectFixture,
    start: [f64; 2],
    end: [f64; 2],
    start_at: &[(&str, WallEnd)],
    end_on_body: &[&str],
) {
    let change = ProjectChange::CreateWall(NewWall {
        base_storey: "storey-ground".to_string(),
        start,
        end,
        parameters: vec![
            ParameterSetting::number("height", 2.8),
            ParameterSetting::number("thickness", 0.24),
        ],
        connections: WallConnections {
            start: start_at
                .iter()
                .map(|(wall_id, end)| WallEndRef {
                    wall_id: wall_id.to_string(),
                    end: *end,
                })
                .collect(),
            end_on_body: end_on_body.iter().map(|id| id.to_string()).collect(),
            ..WallConnections::default()
        },
    });
    accept(fixture, &change);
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

/// wall-001 from (0, 0) to (4, 0); wall-002 from (4, 0) up to (4, 3), connected to it at the
/// corner; wall-003 from (2, -2) up to (2, 0), its end on the body of wall-001 (T).
fn project_with_corner_and_tee() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    create_wall(&fixture, [0.0, 0.0], [4.0, 0.0], &[], &[]);
    create_wall(
        &fixture,
        [4.0, 0.0],
        [4.0, 3.0],
        &[("wall-001", WallEnd::End)],
        &[],
    );
    create_wall(&fixture, [2.0, -2.0], [2.0, 0.0], &[], &["wall-001"]);
    fixture
}

fn json(fixture: &ProjectFixture, path: &str) -> Value {
    let text = std::fs::read_to_string(fixture.path().join(path)).unwrap();
    serde_json::from_str(&text).unwrap()
}

fn assert_close(actual: f64, expected: f64, what: &str) {
    assert!(
        (actual - expected).abs() < 1e-9,
        "{what}: {actual} is not {expected}"
    );
}

#[test]
fn a_point_to_the_left_of_the_middle_gives_a_half_circle_and_the_axis_points_stay() {
    let fixture = project_with_corner_and_tee();

    accept(&fixture, &curve_wall("wall-001", [2.0, 2.0]));

    let wall = json(&fixture, WALL_001);
    // A half circle around (2, 0) through (2, 2), bulging to the left.
    assert_eq!(wall["placement"]["arcAngle"], json!(180.0));
    assert_eq!(
        wall["placement"]["axis"],
        json!([[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]])
    );
}

#[test]
fn a_point_to_the_right_gives_a_negative_arc_angle_from_the_rise_over_the_chord() {
    let fixture = project_with_corner_and_tee();

    accept(&fixture, &curve_wall("wall-001", [2.0, -1.0]));

    // A rise of 1 m over a chord of 4 m: radius (2² + 1²) / (2 · 1) = 2.5 m, and half the
    // central angle has the sine 2 / 2.5.
    let expected = -2.0 * (2.0f64 / 2.5).asin().to_degrees();
    let angle = json(&fixture, WALL_001)["placement"]["arcAngle"]
        .as_f64()
        .unwrap();
    assert_close(angle, expected, "arc angle");
}

#[test]
fn the_corner_stays_and_the_tee_whose_end_leaves_the_reference_line_dissolves_in_both_walls() {
    let fixture = project_with_corner_and_tee();

    accept(&fixture, &curve_wall("wall-001", [2.0, 2.0]));

    assert_eq!(
        json(&fixture, WALL_001)["references"]["connections"],
        json!({ "end": [{ "wallRef": "wall-002", "end": "start" }] })
    );
    assert_eq!(
        json(&fixture, WALL_002)["references"]["connections"],
        json!({ "start": [{ "wallRef": "wall-001", "end": "end" }] })
    );
    assert_eq!(
        json(&fixture, WALL_003)["references"].get("connections"),
        None
    );
    // wall-003 itself stays where it is.
    assert_eq!(
        json(&fixture, WALL_003)["placement"]["axis"],
        json!([[2.0, -2.0, 0.0], [2.0, 0.0, 0.0]])
    );
}

fn read(fixture: &ProjectFixture, path: &str) -> String {
    std::fs::read_to_string(fixture.path().join(path)).unwrap()
}

/// wall-001 from (0, 0) to (4, 0), alone.
fn project_with_wall() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    create_wall(&fixture, [0.0, 0.0], [4.0, 0.0], &[], &[]);
    fixture
}

#[test]
fn a_point_on_the_chord_makes_an_arc_wall_straight_and_writes_it_as_before() {
    let fixture = project_with_wall();
    let straight = read(&fixture, WALL_001);
    accept(&fixture, &curve_wall("wall-001", [2.0, -1.0]));

    accept(&fixture, &curve_wall("wall-001", [1.0, 0.0]));

    assert_eq!(read(&fixture, WALL_001), straight);
}

#[test]
fn an_arc_wall_bends_anew_and_the_same_arc_again_changes_no_record() {
    let fixture = project_with_wall();
    accept(&fixture, &curve_wall("wall-001", [2.0, -1.0]));

    accept(&fixture, &curve_wall("wall-001", [2.0, 2.0]));
    assert_eq!(
        json(&fixture, WALL_001)["placement"]["arcAngle"],
        json!(180.0)
    );

    // (2 + √2, √2) lies on the same half circle around (2, 0).
    let same = accept(
        &fixture,
        &curve_wall("wall-001", [2.0 + 2f64.sqrt(), 2f64.sqrt()]),
    );
    assert!(same.changed_records().is_empty());
    // A straight wall stays straight through a point on its chord.
    let fixture = project_with_wall();
    let unchanged = accept(&fixture, &curve_wall("wall-001", [3.0, 0.0]));
    assert!(unchanged.changed_records().is_empty());
}

#[test]
fn a_point_on_the_line_outside_the_ends_an_unknown_id_and_no_wall_are_invalid_changes() {
    let fixture = project_with_wall();
    let files_before = fixture.files();

    for (change, reason) in [
        (
            curve_wall("wall-001", [5.0, 0.0]),
            "no arc of wall-001 runs through (5, 0): it lies on the line of its axis, \
             but not between its ends",
        ),
        (
            curve_wall("wall-001", [0.0, 0.0]),
            "no arc of wall-001 runs through (0, 0): it lies on the line of its axis, \
             but not between its ends",
        ),
        (
            curve_wall("wall-001", [f64::NAN, 1.0]),
            "the point through which wall-001 is bent must be finite, not (NaN, 1)",
        ),
        (
            curve_wall("wall-009", [2.0, 1.0]),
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
fn undo_of_curving_restores_every_file_byte_for_byte() {
    let fixture = project_with_corner_and_tee();
    let files_before = fixture.files();
    let outcome = accept(&fixture, &curve_wall("wall-001", [2.0, 2.0]));
    let files_after = fixture.files();

    accept(&fixture, outcome.undo().unwrap());
    assert_eq!(fixture.files(), files_before);

    accept(&fixture, outcome.redo().unwrap());
    assert_eq!(fixture.files(), files_after);
}

#[test]
fn a_window_that_no_longer_touches_the_wall_made_straight_blocks_the_change() {
    let fixture = project_with_wall();
    accept(&fixture, &curve_wall("wall-001", [2.0, -1.0]));
    // The half circle is 2π ≈ 6.28 m long; the window lies from 5.0 to 6.0 m along it, wholly
    // beyond the 4 m of the chord, so it would no longer touch the straight wall (ADR 0018).
    let window = r#"{"id":"window-001","recordSchemaVersion":1,"type":"window","role":"subblock","layerRef":"layer-001","references":{"hostRef":"wall-001"},"placement":{"coordinateFrame":"host"},"parameters":{"opening":{"centerDistanceAlongHost":5.5,"width":1.0,"height":1.2},"sillHeight":0.9}}"#;
    fixture.write("objects/wall-001/window-001.json", window);

    let outcome = apply_change(fixture.path(), &curve_wall("wall-001", [1.0, 0.0])).unwrap();

    assert_eq!(outcome.status(), project_kernel::ChangeStatus::Blocked);
    assert!(outcome.changed_records().is_empty());
    let errors = outcome
        .report()
        .diagnostics_of(project_kernel::ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect::<Vec<_>>();
    assert_eq!(
        errors,
        ["window opening window-001 does not touch its host wall wall-001"]
    );
}
