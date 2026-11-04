//! Arc walls (`placement.arcAngle`): a wall runs on a circular arc between the two points of
//! its axis. The kernel reads and checks the angle, gives it to the geometry with the typed
//! wall parameters, measures bounding box, quantities and the fit of openings along the arc,
//! keeps it when a wall is moved and refuses the edits that come later for arcs, at Seam A
//! (ADR 0001).

use std::f64::consts::PI;

use project_kernel::{
    ChangeOutcome, ChangeStatus, CornerMove, ParameterBound, ParameterGroup, ParameterKind,
    ParameterSetting, ParameterValue, ProjectChange, ProjectKernelError, ValidationSeverity,
    WallEnd, WallEndRef, WallSplit, apply_change, derive_project_outputs, derive_wall_parameters,
    load_project, object_parameters, parameter_list, validate_project_path,
};
use serde_json::Value;

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WALL_001: &str = "objects/wall-001/object.json";

/// `wall-001` from (0, 0) to (4, 0) at z = 0, 0.24 m thick around its axis and 2.8 m high,
/// with `placement.arcAngle` set to `arc_angle` (a JSON value); `null` for none.
fn arc_wall(arc_angle: &str) -> String {
    let arc = if arc_angle == "null" {
        String::new()
    } else {
        format!(r#","arcAngle":{arc_angle}"#)
    };
    format!(
        r#"{{"id":"wall-001","recordSchemaVersion":1,"type":"wall","role":"block","layerRef":"layer-001","references":{{"baseStorey":"storey-ground"}},"placement":{{"coordinateFrame":"project","axis":[[0.0,0.0,0.0],[4.0,0.0,0.0]]{arc}}},"parameters":{{"height":2.8,"thickness":0.24}}}}"#
    )
}

fn project_with_arc_wall(arc_angle: &str) -> ProjectFixture {
    let fixture = ProjectFixture::new();
    fixture.write(WALL_001, arc_wall(arc_angle));
    fixture
}

fn error_messages(fixture: &ProjectFixture) -> Vec<String> {
    let report = validate_project_path(fixture.path()).unwrap();
    report
        .diagnostics_of(ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect()
}

fn outcome_errors(outcome: &ChangeOutcome) -> Vec<String> {
    outcome
        .report()
        .diagnostics_of(ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect()
}

fn json(fixture: &ProjectFixture, path: &str) -> Value {
    let text = std::fs::read_to_string(fixture.path().join(path)).unwrap();
    serde_json::from_str(&text).unwrap()
}

fn assert_close(actual: f64, expected: f64, what: &str) {
    assert!(
        (actual - expected).abs() < 1e-6,
        "{what}: {actual} is not {expected}"
    );
}

#[test]
fn the_typed_parameters_carry_the_arc_angle_and_a_wall_without_one_is_straight() {
    for (arc_angle, expected) in [("null", 0.0), ("0", 0.0), ("90", 90.0), ("-270.5", -270.5)] {
        let fixture = project_with_arc_wall(arc_angle);
        let snapshot = load_project(fixture.path()).unwrap();

        let walls = derive_wall_parameters(&snapshot);

        assert_eq!(walls.len(), 1, "{arc_angle}");
        assert_eq!(walls[0].arc_angle(), expected, "{arc_angle}");
        assert_eq!(walls[0].axis(), [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]]);
    }
}

#[test]
fn an_arc_angle_is_a_number_of_degrees_whose_magnitude_is_less_than_360() {
    for valid in ["359.9", "-359.9", "180", "0"] {
        assert_eq!(
            error_messages(&project_with_arc_wall(valid)),
            Vec::<String>::new(),
            "{valid}"
        );
    }
    for invalid in ["360", "-360", "400", "\"90\""] {
        let fixture = project_with_arc_wall(invalid);

        assert_eq!(
            error_messages(&fixture),
            [
                "wall wall-001 placement.arcAngle must be a number of degrees greater than -360 and less than 360"
            ],
            "{invalid}"
        );
        let snapshot = load_project(fixture.path()).unwrap();
        assert_eq!(derive_wall_parameters(&snapshot), [], "{invalid}");
    }
}

#[test]
fn bounding_box_and_quantities_of_an_arc_wall_follow_the_arc() {
    // A half circle over the axis from (0, 0) to (4, 0): radius 2 around (2, 0). Positive
    // bulges to the left of the axis (+y), negative to the right.
    for (arc_angle, min_y, max_y) in [("180", 0.0, 2.12), ("-180", -2.12, 0.0)] {
        let fixture = project_with_arc_wall(arc_angle);
        let snapshot = load_project(fixture.path()).unwrap();

        let outputs = derive_project_outputs(&snapshot);

        let bounding_box = outputs.bounding_geometry()[0].bounding_box();
        let expected_min = [-0.12, min_y, 0.0];
        let expected_max = [4.12, max_y, 2.8];
        for axis in 0..3 {
            assert_close(bounding_box.min()[axis], expected_min[axis], "min");
            assert_close(bounding_box.max()[axis], expected_max[axis], "max");
        }
        let summary = &outputs.quantity_summaries()[0];
        let quantity = |name| summary.quantity(name).unwrap();
        // The reference line is the half circle of radius 2; the body the ring between the
        // radii 1.88 and 2.12.
        assert_close(quantity("length"), 2.0 * PI, "length");
        assert_close(quantity("grossSideArea"), 2.0 * PI * 2.8, "side area");
        assert_close(
            quantity("volume"),
            PI / 2.0 * (2.12 * 2.12 - 1.88 * 1.88) * 2.8,
            "volume",
        );
    }
}

/// A window of `width` with its centre `centre` metres along the host `wall-001`.
fn write_window(fixture: &ProjectFixture, centre: f64, width: f64) {
    fixture.write(
        "objects/wall-001/window-001.json",
        format!(
            r#"{{"id":"window-001","recordSchemaVersion":1,"type":"window","role":"subblock","layerRef":"layer-001","references":{{"hostRef":"wall-001"}},"placement":{{"coordinateFrame":"host"}},"parameters":{{"opening":{{"centerDistanceAlongHost":{centre},"width":{width},"height":1.2}},"sillHeight":0.9}}}}"#
        ),
    );
}

#[test]
fn an_opening_fits_into_an_arc_wall_by_the_length_of_the_arc() {
    // The half circle is 2π ≈ 6.28 m long, the chord only 4 m.
    let fixture = project_with_arc_wall("180");
    write_window(&fixture, 5.5, 1.0);
    assert_eq!(error_messages(&fixture), Vec::<String>::new());

    // Beyond the end it is no error but a warning (#330).
    write_window(&fixture, 6.0, 1.0);
    assert_eq!(error_messages(&fixture), Vec::<String>::new());
    let report = validate_project_path(fixture.path()).unwrap();
    let warnings = report
        .diagnostics_of(ValidationSeverity::Warning)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect::<Vec<_>>();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(
        warnings[0].starts_with("window opening window-001 extends beyond host wall length 6.28"),
        "{warnings:?}"
    );
}

#[test]
fn an_opening_whose_host_has_no_readable_arc_is_reported_on_the_host_and_not_skipped_silently() {
    // The window would fit on the 4 m chord; without a readable arc the length is unknown.
    let fixture = project_with_arc_wall("\"90\"");
    write_window(&fixture, 2.0, 1.0);

    assert_eq!(
        error_messages(&fixture),
        [
            "wall wall-001 placement.arcAngle must be a number of degrees greater than -360 and less than 360"
        ]
    );
}

#[test]
fn moving_an_arc_wall_and_its_corner_keeps_its_arc_angle() {
    let fixture = project_with_arc_wall("90");

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::MoveObjects {
            entity_ids: vec!["wall-001".to_string()],
            offset: [1.0, 2.0],
        },
    )
    .unwrap();
    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::MoveCorner(CornerMove {
            corner: WallEndRef {
                wall_id: "wall-001".to_string(),
                end: WallEnd::End,
            },
            target: [6.0, 4.0],
            connections: Vec::new(),
            bodies: Vec::new(),
            staying: Vec::new(),
        }),
    )
    .unwrap();
    assert_eq!(outcome.status(), ChangeStatus::Accepted);

    let placement = json(&fixture, WALL_001)["placement"].clone();
    assert_eq!(
        placement,
        serde_json::json!({
            "coordinateFrame": "project",
            "axis": [[1.0, 2.0, 0.0], [6.0, 4.0, 0.0]],
            "arcAngle": 90
        })
    );
}

#[test]
fn splitting_an_arc_wall_and_joining_its_corner_come_later() {
    let fixture = project_with_arc_wall("90");
    fixture.write(
        "objects/wall-002/object.json",
        arc_wall("null").replace("wall-001", "wall-002").replace(
            "[[0.0,0.0,0.0],[4.0,0.0,0.0]]",
            "[[6.0,1.0,0.0],[6.0,5.0,0.0]]",
        ),
    );
    let files_before = fixture.files();

    let split = apply_change(
        fixture.path(),
        &ProjectChange::SplitWall(WallSplit {
            wall_id: "wall-001".to_string(),
            distance: 2.0,
            target: [2.0, 1.0],
            connections: Vec::new(),
        }),
    );
    let join = apply_change(
        fixture.path(),
        &ProjectChange::JoinCorners(vec!["wall-002".to_string(), "wall-001".to_string()]),
    );

    for (result, reason) in [
        (split, "splitting wall-001 comes later for arc walls"),
        (
            join,
            "joining the corner of wall-001 comes later for arc walls",
        ),
    ] {
        match result {
            Err(ProjectKernelError::InvalidChange { reason: actual }) => {
                assert_eq!(actual, reason);
            }
            other => panic!("expected an invalid change, got {other:?}"),
        }
    }
    assert_eq!(fixture.files(), files_before);
}

#[test]
fn switching_the_reference_side_of_an_arc_wall_keeps_its_body() {
    // Centre to right: the axis goes onto the right long face, the inner arc of radius 1.88
    // around (2, 0), and the arc angle stays.
    let fixture = project_with_arc_wall("180");

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::SwitchReferenceSides(vec!["wall-001".to_string()]),
    )
    .unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome_errors(&outcome)
    );
    let wall = json(&fixture, WALL_001);
    assert_eq!(
        wall["placement"]["axis"],
        serde_json::json!([[0.12, 0.0, 0.0], [3.88, 0.0, 0.0]])
    );
    assert_eq!(wall["placement"]["arcAngle"], serde_json::json!(180));
    assert_eq!(wall["parameters"]["referenceSide"], "right");
}

#[test]
fn the_arc_angle_is_set_in_the_settings_dialog() {
    let list = parameter_list("wall").unwrap();
    let arc = list
        .iter()
        .find(|parameter| parameter.key == "arcAngle")
        .expect("the wall has an arc angle");
    assert_eq!(
        (arc.label.as_str(), arc.group, &arc.kind),
        (
            "Bogenwinkel",
            ParameterGroup::Geometry,
            &ParameterKind::Angle
        )
    );
    assert_eq!(
        (arc.min, arc.max),
        (
            Some(ParameterBound {
                value: -360.0,
                inclusive: false
            }),
            Some(ParameterBound {
                value: 360.0,
                inclusive: false
            })
        )
    );

    let fixture = project_with_arc_wall("null");
    let arc_value = |fixture: &ProjectFixture| {
        let snapshot = load_project(fixture.path()).unwrap();
        object_parameters(&snapshot, "wall-001")
            .unwrap()
            .into_iter()
            .find(|setting| setting.key == "arcAngle")
            .and_then(|setting| setting.value)
    };
    assert_eq!(arc_value(&fixture), Some(ParameterValue::Number(0.0)));

    let set_arc = |degrees: f64| ProjectChange::ChangeObjectParameters {
        entity_ids: vec!["wall-001".to_string()],
        settings: vec![ParameterSetting {
            key: "arcAngle".to_string(),
            value: Some(ParameterValue::Number(degrees)),
        }],
    };
    let outcome = apply_change(fixture.path(), &set_arc(-45.0)).unwrap();
    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(
        json(&fixture, WALL_001)["placement"]["arcAngle"],
        serde_json::json!(-45.0)
    );
    assert_eq!(arc_value(&fixture), Some(ParameterValue::Number(-45.0)));

    // 0 is straight: the field goes.
    let outcome = apply_change(fixture.path(), &set_arc(0.0)).unwrap();
    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert!(
        !std::fs::read_to_string(fixture.path().join(WALL_001))
            .unwrap()
            .contains("arcAngle")
    );

    // 360 is blocked by validation.
    let outcome = apply_change(fixture.path(), &set_arc(360.0)).unwrap();
    assert_eq!(outcome.status(), ChangeStatus::Blocked);
}
