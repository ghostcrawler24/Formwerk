use std::path::Path;

use project_kernel::{
    ValidationReport, ValidationSeverity, ValidationStatus, load_project, validate_project,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

fn diagnostic_tuples(
    report: &ValidationReport,
) -> Vec<(ValidationSeverity, Option<&Path>, Option<&str>, &str)> {
    report
        .diagnostics()
        .iter()
        .map(|diagnostic| {
            (
                diagnostic.severity(),
                diagnostic.path(),
                diagnostic.project_entity_id(),
                diagnostic.message(),
            )
        })
        .collect()
}

fn validate(fixture: &ProjectFixture) -> ValidationReport {
    let snapshot = load_project(fixture.path()).expect("complete Project Snapshot should load");
    validate_project(&snapshot)
}

fn write_wall(fixture: &ProjectFixture, id: &str, axis: &str, parameters: &str) {
    fixture.write(
        &format!("objects/{id}/object.json"),
        format!(
            r#"{{"id":"{id}","recordSchemaVersion":1,"type":"wall","role":"block","layerRef":"layer-001","references":{{"baseStorey":"storey-ground"}},"placement":{{"coordinateFrame":"project","axis":{axis}}},"parameters":{parameters}}}"#
        ),
    );
}

#[test]
fn walls_that_the_geometry_engine_cannot_build_are_validation_errors_on_their_record() {
    // The fixture keeps the valid straight wall-001 from minimal-valid-project.
    let fixture = ProjectFixture::new();
    write_wall(
        &fixture,
        "wall-axis-malformed",
        "[[0,1,0],[4,1]]",
        r#"{"height":2.8,"thickness":0.24}"#,
    );
    write_wall(
        &fixture,
        "wall-axis-sloped",
        "[[0,3,0],[4,3,1]]",
        r#"{"height":2.8,"thickness":0.24}"#,
    );
    write_wall(
        &fixture,
        "wall-axis-without-plan-length",
        "[[2,2,0],[2,2,0]]",
        r#"{"height":2.8,"thickness":0.24}"#,
    );
    write_wall(
        &fixture,
        "wall-height-missing",
        "[[0,4,0],[4,4,0]]",
        r#"{"thickness":0.24}"#,
    );
    write_wall(
        &fixture,
        "wall-height-zero",
        "[[0,5,0],[4,5,0]]",
        r#"{"height":0,"thickness":0.24}"#,
    );

    let report = validate(&fixture);

    assert_eq!(report.status(), ValidationStatus::Invalid);
    assert_eq!(
        diagnostic_tuples(&report),
        [
            (
                ValidationSeverity::Error,
                Some(Path::new("objects/wall-axis-malformed/object.json")),
                Some("wall-axis-malformed"),
                "wall wall-axis-malformed placement.axis must contain exactly two points with three finite numbers each",
            ),
            (
                ValidationSeverity::Error,
                Some(Path::new("objects/wall-axis-sloped/object.json")),
                Some("wall-axis-sloped"),
                "wall wall-axis-sloped placement.axis endpoints must have the same z coordinate",
            ),
            (
                ValidationSeverity::Error,
                Some(Path::new(
                    "objects/wall-axis-without-plan-length/object.json"
                )),
                Some("wall-axis-without-plan-length"),
                "wall wall-axis-without-plan-length placement.axis must have a length greater than zero in plan",
            ),
            (
                ValidationSeverity::Error,
                Some(Path::new("objects/wall-height-missing/object.json")),
                Some("wall-height-missing"),
                "wall wall-height-missing must declare parameters.height",
            ),
            (
                ValidationSeverity::Error,
                Some(Path::new("objects/wall-height-zero/object.json")),
                Some("wall-height-zero"),
                "wall wall-height-zero parameters.height must be greater than zero",
            ),
        ]
    );
}

#[test]
fn a_straight_horizontal_wall_with_positive_height_stays_valid() {
    let fixture = ProjectFixture::new();
    write_wall(
        &fixture,
        "wall-diagonal-raised",
        "[[1,1,3],[4,5,3]]",
        r#"{"height":0.5,"thickness":0.24,"baseOffset":3}"#,
    );

    let report = validate(&fixture);

    assert_eq!(report.status(), ValidationStatus::Valid);
    assert_eq!(diagnostic_tuples(&report), []);
}

#[test]
fn every_axis_that_is_not_two_points_of_three_numbers_is_malformed() {
    for (case, placement) in [
        ("missing axis", r#"{"coordinateFrame":"project"}"#),
        (
            "axis is not an array",
            r#"{"coordinateFrame":"project","axis":"not-an-axis"}"#,
        ),
        (
            "single point",
            r#"{"coordinateFrame":"project","axis":[[0,0,0]]}"#,
        ),
        (
            "three points",
            r#"{"coordinateFrame":"project","axis":[[0,0,0],[2,0,0],[4,0,0]]}"#,
        ),
        (
            "point with four numbers",
            r#"{"coordinateFrame":"project","axis":[[0,0,0,0],[4,0,0,0]]}"#,
        ),
        (
            "non-numeric coordinate",
            r#"{"coordinateFrame":"project","axis":[[0,0,0],[4,"bad",0]]}"#,
        ),
    ] {
        let fixture = ProjectFixture::new();
        fixture.write(
            "objects/wall-001/object.json",
            format!(
                r#"{{"id":"wall-001","recordSchemaVersion":1,"type":"wall","role":"block","layerRef":"layer-001","references":{{"baseStorey":"storey-ground"}},"placement":{placement},"parameters":{{"height":2.8,"thickness":0.24}}}}"#
            ),
        );

        let report = validate(&fixture);

        assert_eq!(report.status(), ValidationStatus::Invalid, "{case}");
        assert_eq!(
            diagnostic_tuples(&report),
            [(
                ValidationSeverity::Error,
                Some(Path::new("objects/wall-001/object.json")),
                Some("wall-001"),
                "wall wall-001 placement.axis must contain exactly two points with three finite numbers each",
            )],
            "{case}"
        );
    }
}

#[test]
fn reference_side_is_left_right_or_center_and_may_be_missing() {
    for (case, parameters) in [
        (
            "left",
            r#"{"height":2.8,"thickness":0.24,"referenceSide":"left"}"#,
        ),
        (
            "right",
            r#"{"height":2.8,"thickness":0.24,"referenceSide":"right"}"#,
        ),
        (
            "center",
            r#"{"height":2.8,"thickness":0.24,"referenceSide":"center"}"#,
        ),
        ("missing", r#"{"height":2.8,"thickness":0.24}"#),
    ] {
        let fixture = ProjectFixture::new();
        write_wall(&fixture, "wall-001", "[[0,0,0],[4,0,0]]", parameters);

        let report = validate(&fixture);

        assert_eq!(report.status(), ValidationStatus::Valid, "{case}");
        assert_eq!(diagnostic_tuples(&report), [], "{case}");
    }
}

#[test]
fn every_other_reference_side_is_a_validation_error_also_the_old_centered() {
    for (case, reference_side) in [
        ("old name of the middle", r#""centered""#),
        ("upper case", r#""Left""#),
        ("value of a slab", r#""top""#),
        ("empty text", r#""""#),
        ("not a text", "0"),
        ("null", "null"),
    ] {
        let fixture = ProjectFixture::new();
        write_wall(
            &fixture,
            "wall-001",
            "[[0,0,0],[4,0,0]]",
            &format!(r#"{{"height":2.8,"thickness":0.24,"referenceSide":{reference_side}}}"#),
        );

        let report = validate(&fixture);

        assert_eq!(report.status(), ValidationStatus::Invalid, "{case}");
        assert_eq!(
            diagnostic_tuples(&report),
            [(
                ValidationSeverity::Error,
                Some(Path::new("objects/wall-001/object.json")),
                Some("wall-001"),
                "wall wall-001 parameters.referenceSide must be left, right, center, layer or free",
            )],
            "{case}"
        );
    }
}
