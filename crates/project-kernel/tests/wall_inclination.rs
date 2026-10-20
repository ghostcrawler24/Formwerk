//! Inclined walls at Seam A (ADR 0001): `parameters.inclination` leans a straight wall
//! across its axis. The kernel offers it in the typed wall parameters, its bounding box and
//! volume follow the leaning body, the parameter list has a field for it, and an inclination
//! that is no number, of 90 degrees or more, or on an arc wall is a Validation Error.

use std::path::Path;

use project_kernel::{
    ChangeStatus, ParameterBound, ParameterGroup, ParameterKind, ParameterSetting, ParameterValue,
    ProjectChange, ProjectSnapshot, ValidationSeverity, apply_change, derive_project_outputs,
    derive_wall_parameters, load_project, parameter_list, validate_project,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

fn write_wall(fixture: &ProjectFixture, id: &str, placement: &str, parameters: &str) {
    fixture.write(
        &format!("objects/{id}/object.json"),
        format!(
            r#"{{"id":"{id}","recordSchemaVersion":1,"type":"wall","role":"block","layerRef":"layer-001","references":{{"baseStorey":"storey-ground"}},"placement":{{"coordinateFrame":"project","axis":[[0,0,0],[4,0,0]]{placement}}},"parameters":{parameters}}}"#
        ),
    );
}

fn inclination_of(snapshot: &ProjectSnapshot, id: &str) -> Option<f64> {
    derive_wall_parameters(snapshot)
        .iter()
        .find(|wall| wall.entity_id() == id)
        .map(|wall| wall.inclination())
}

/// Error messages of the 3D Object `id`.
fn errors_of(snapshot: &ProjectSnapshot, id: &str) -> Vec<String> {
    validate_project(snapshot)
        .diagnostics()
        .iter()
        .filter(|diagnostic| {
            diagnostic.severity() == ValidationSeverity::Error
                && diagnostic.project_entity_id() == Some(id)
        })
        .map(|diagnostic| diagnostic.message().to_string())
        .collect()
}

#[test]
fn the_typed_parameters_carry_the_inclination_and_a_wall_without_one_is_upright() {
    let fixture = ProjectFixture::empty_project();
    write_wall(
        &fixture,
        "wall-upright",
        "",
        r#"{"height":2.8,"thickness":0.24}"#,
    );
    write_wall(
        &fixture,
        "wall-leaning",
        "",
        r#"{"height":2.8,"thickness":0.24,"inclination":-12.5}"#,
    );
    let snapshot = load_project(fixture.path()).expect("test project should load");

    assert_eq!(inclination_of(&snapshot, "wall-upright"), Some(0.0));
    assert_eq!(inclination_of(&snapshot, "wall-leaning"), Some(-12.5));
    assert_eq!(errors_of(&snapshot, "wall-leaning"), Vec::<String>::new());
}

#[test]
fn bounding_box_and_volume_of_an_inclined_wall_follow_its_leaning_body() {
    let fixture = ProjectFixture::empty_project();
    // tan 45° = 1: the top lies 2 m right of the bottom (towards -y), still 2 m high.
    write_wall(
        &fixture,
        "wall-001",
        "",
        r#"{"height":2,"thickness":0.2,"referenceSide":"left","inclination":45}"#,
    );
    let snapshot = load_project(fixture.path()).expect("test project should load");

    let outputs = derive_project_outputs(&snapshot);
    let bounding_box = outputs
        .bounding_geometry()
        .iter()
        .find(|geometry| geometry.entity_id() == "wall-001")
        .expect("the kernel derives the bounding box")
        .bounding_box();
    let rounded = |point: &[f64; 3]| point.map(|value| (value * 1e9).round() / 1e9);
    assert_eq!(
        (rounded(bounding_box.min()), rounded(bounding_box.max())),
        ([0.0, -2.2, 0.0], [4.0, 0.0, 2.0])
    );
    let volume = outputs
        .quantity_summaries()
        .iter()
        .find(|summary| summary.entity_id() == "wall-001")
        .and_then(|summary| summary.quantity("volume"));
    assert_eq!(
        volume,
        Some(1.6),
        "leaning keeps length × height × thickness"
    );
}

#[test]
fn an_inclination_that_is_no_number_or_90_degrees_or_more_or_on_an_arc_is_a_validation_error() {
    let fixture = ProjectFixture::empty_project();
    for (id, placement, inclination) in [
        ("wall-text", "", r#""steep""#),
        ("wall-90", "", "90"),
        ("wall-minus-95", "", "-95"),
        ("wall-arc", r#","arcAngle":30"#, "10"),
    ] {
        write_wall(
            &fixture,
            id,
            placement,
            &format!(r#"{{"height":2.8,"thickness":0.24,"inclination":{inclination}}}"#),
        );
    }
    write_wall(
        &fixture,
        "wall-arc-upright",
        r#","arcAngle":30"#,
        r#"{"height":2.8,"thickness":0.24,"inclination":0}"#,
    );
    write_wall(
        &fixture,
        "wall-89",
        "",
        r#"{"height":2.8,"thickness":0.24,"inclination":-89.9}"#,
    );
    let snapshot = load_project(fixture.path()).expect("test project should load");

    for id in ["wall-text", "wall-90", "wall-minus-95"] {
        assert_eq!(
            errors_of(&snapshot, id),
            [format!(
                "wall {id} parameters.inclination must be a number of degrees greater than -90 and less than 90"
            )],
        );
        assert_eq!(inclination_of(&snapshot, id), None, "{id} is not readable");
    }
    assert!(
        errors_of(&snapshot, "wall-arc").contains(
            &"wall wall-arc parameters.inclination applies to a straight axis only".to_string()
        ),
        "{:?}",
        errors_of(&snapshot, "wall-arc")
    );
    assert!(
        !errors_of(&snapshot, "wall-arc-upright")
            .iter()
            .any(|message| message.contains("inclination")),
        "an arc wall without lean is no inclination error"
    );
    assert_eq!(errors_of(&snapshot, "wall-89"), Vec::<String>::new());
}

#[test]
fn the_parameter_list_of_the_wall_has_the_inclination_as_an_angle_below_90_degrees() {
    let list = parameter_list("wall").expect("the wall has a parameter list");
    let inclination = list
        .iter()
        .find(|parameter| parameter.key == "inclination")
        .expect("the wall has an inclination");

    assert_eq!(inclination.label, "Neigung");
    assert_eq!(inclination.group, ParameterGroup::Geometry);
    assert_eq!(inclination.kind, ParameterKind::Angle);
    let open = |value| {
        Some(ParameterBound {
            value,
            inclusive: false,
        })
    };
    assert_eq!(
        (inclination.min, inclination.max),
        (open(-90.0), open(90.0))
    );
}

#[test]
fn einstellungen_aendern_sets_the_inclination_and_a_wall_without_one_shows_0() {
    let fixture = ProjectFixture::empty_project();
    write_wall(
        &fixture,
        "wall-001",
        "",
        r#"{"height":2.8,"thickness":0.24}"#,
    );
    let path = Path::new("objects/wall-001/object.json");
    let snapshot = load_project(fixture.path()).expect("test project should load");
    assert_eq!(
        project_kernel::object_parameters(&snapshot, "wall-001")
            .expect("the wall has values")
            .into_iter()
            .find(|setting| setting.key == "inclination")
            .and_then(|setting| setting.value),
        Some(ParameterValue::Number(0.0))
    );

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::ChangeObjectParameters {
            entity_ids: vec!["wall-001".to_string()],
            settings: vec![ParameterSetting {
                key: "inclination".to_string(),
                value: Some(ParameterValue::Number(15.0)),
            }],
        },
    )
    .expect("the change applies");

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    let written = std::fs::read_to_string(fixture.path().join(path)).unwrap();
    assert!(written.contains(r#""inclination": 15.0"#), "{written}");
    let snapshot = load_project(fixture.path()).expect("test project should load");
    assert_eq!(inclination_of(&snapshot, "wall-001"), Some(15.0));
}

#[test]
fn einstellungen_aendern_with_an_inclination_of_0_removes_the_field_like_an_arc_angle_of_0() {
    let fixture = ProjectFixture::empty_project();
    write_wall(
        &fixture,
        "wall-001",
        "",
        r#"{"height":2.8,"thickness":0.24,"inclination":15}"#,
    );

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::ChangeObjectParameters {
            entity_ids: vec!["wall-001".to_string()],
            settings: vec![ParameterSetting {
                key: "inclination".to_string(),
                value: Some(ParameterValue::Number(0.0)),
            }],
        },
    )
    .expect("the change applies");

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    let written =
        std::fs::read_to_string(fixture.path().join("objects/wall-001/object.json")).unwrap();
    assert!(!written.contains("inclination"), "{written}");
    let snapshot = load_project(fixture.path()).expect("test project should load");
    assert_eq!(inclination_of(&snapshot, "wall-001"), Some(0.0));
}
