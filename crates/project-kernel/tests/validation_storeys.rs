use std::path::Path;

use project_kernel::{
    ValidationReport, ValidationSeverity, ValidationStatus, create_project, load_project,
    validate_project,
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

/// The empty project with `storeys` (JSON) as the list in `storeys.json`.
fn project_with_storeys(storeys: &str) -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    fixture.write(
        "storeys.json",
        format!(r#"{{"recordSchemaVersion":1,"type":"storeyCollection","storeys":{storeys}}}"#),
    );
    fixture
}

fn validate(fixture: &ProjectFixture) -> ValidationReport {
    let snapshot = load_project(fixture.path()).expect("complete Project Snapshot should load");
    validate_project(&snapshot)
}

#[test]
fn a_storey_collection_without_any_storey_is_a_validation_error() {
    let fixture = project_with_storeys("[]");

    let report = validate(&fixture);

    assert_eq!(report.status(), ValidationStatus::Invalid);
    assert_eq!(
        diagnostic_tuples(&report),
        [(
            ValidationSeverity::Error,
            Some(Path::new("storeys.json")),
            None,
            "storeys.json must contain at least one Storey",
        )]
    );
}

#[test]
fn two_storeys_at_the_same_elevation_are_a_validation_error_naming_the_upper_one() {
    let fixture = project_with_storeys(
        r#"[
            {"id":"storey-ground","name":"Erdgeschoss","elevation":0.0},
            {"id":"storey-001","name":"Obergeschoss","elevation":0.0}
        ]"#,
    );

    let report = validate(&fixture);

    assert_eq!(report.status(), ValidationStatus::Invalid);
    assert_eq!(
        diagnostic_tuples(&report),
        [(
            ValidationSeverity::Error,
            Some(Path::new("storeys.json")),
            Some("storey-001"),
            "Storey storey-001 elevation 0 must be greater than elevation 0 of the preceding Storey storey-ground",
        )]
    );
}

#[test]
fn each_storey_below_the_one_before_it_in_the_file_is_a_validation_error() {
    // Each Storey is compared with the one before it that has an elevation.
    let fixture = project_with_storeys(
        r#"[
            {"id":"storey-001","name":"Obergeschoss","elevation":3.0},
            {"id":"storey-ground","name":"Erdgeschoss","elevation":0.0},
            {"id":"storey-002","name":"Dachgeschoss"},
            {"id":"storey-003","name":"Dach","elevation":-0.5}
        ]"#,
    );

    let report = validate(&fixture);

    assert_eq!(
        diagnostic_tuples(&report),
        [
            (
                ValidationSeverity::Error,
                Some(Path::new("storeys.json")),
                Some("storey-ground"),
                "Storey storey-ground elevation 0 must be greater than elevation 3 of the preceding Storey storey-001",
            ),
            (
                ValidationSeverity::Error,
                Some(Path::new("storeys.json")),
                Some("storey-002"),
                "Storey storey-002 elevation must be a finite number",
            ),
            (
                ValidationSeverity::Error,
                Some(Path::new("storeys.json")),
                Some("storey-003"),
                "Storey storey-003 elevation -0.5 must be greater than elevation 0 of the preceding Storey storey-ground",
            ),
        ]
    );
}

#[test]
fn a_storey_error_names_no_project_entity_when_the_storey_has_no_id() {
    // With one other Storey, its record path alone would point to storey-ground.
    let fixture = project_with_storeys(
        r#"[
            {"id":"storey-ground","name":"Erdgeschoss","elevation":0.0},
            {"name":"","elevation":0.0}
        ]"#,
    );

    let report = validate(&fixture);

    let storey_errors = report
        .diagnostics()
        .iter()
        .filter(|diagnostic| diagnostic.message().starts_with("Storey <unknown>"))
        .map(|diagnostic| {
            (
                diagnostic.path(),
                diagnostic.project_entity_id(),
                diagnostic.message(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        storey_errors,
        [
            (
                Some(Path::new("storeys.json")),
                None,
                "Storey <unknown> must have a name that is not blank",
            ),
            (
                Some(Path::new("storeys.json")),
                None,
                "Storey <unknown> elevation 0 must be greater than elevation 0 of the preceding Storey storey-ground",
            ),
        ]
    );
}

#[test]
fn the_two_storey_fixture_and_a_new_project_stay_valid() {
    let two_storeys = load_project(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/valid-two-storeys"),
    )
    .expect("fixture should load");
    let new_project = ProjectFixture::empty_folder("Musterhaus");
    create_project(new_project.path()).expect("project should be created in an empty folder");

    for snapshot in [two_storeys, load_project(new_project.path()).unwrap()] {
        let report = validate_project(&snapshot);
        assert_eq!(diagnostic_tuples(&report), []);
        assert_eq!(report.status(), ValidationStatus::Valid);
    }
}

#[test]
fn without_a_height_the_kernel_derives_the_distance_to_the_next_storey_and_3_m_for_the_top_one() {
    // As in a project from before Storey heights; 6.2 - 2.8 rounds to 3.4.
    let fixture = project_with_storeys(
        r#"[
            {"id":"storey-001","name":"Untergeschoss","elevation":-2.5},
            {"id":"storey-ground","name":"Erdgeschoss","elevation":0.0},
            {"id":"storey-002","name":"Obergeschoss","elevation":2.8},
            {"id":"storey-003","name":"Dachgeschoss","elevation":6.2}
        ]"#,
    );
    let without_top_height = project_with_storeys(
        r#"[
            {"id":"storey-ground","name":"Erdgeschoss","elevation":0.0},
            {"id":"storey-001","name":"Obergeschoss","elevation":3.0,"height":4.5}
        ]"#,
    );

    for (fixture, heights) in [
        (
            &fixture,
            &[
                ("storey-001", 2.5),
                ("storey-ground", 2.8),
                ("storey-002", 3.4),
                ("storey-003", 3.0),
            ][..],
        ),
        (
            &without_top_height,
            &[("storey-ground", 3.0), ("storey-001", 4.5)][..],
        ),
    ] {
        let snapshot = load_project(fixture.path()).unwrap();
        let derived = snapshot
            .storeys()
            .iter()
            .map(|storey| (storey.id(), storey.height()))
            .collect::<Vec<_>>();
        assert_eq!(derived, heights);
        assert_eq!(
            validate_project(&snapshot).status(),
            ValidationStatus::Valid
        );
    }
}

#[test]
fn a_storey_height_that_is_no_number_greater_than_0_is_a_validation_error() {
    // The top Storey's height is free, but it must be a number greater than 0 as well.
    let fixture = project_with_storeys(
        r#"[
            {"id":"storey-ground","name":"Erdgeschoss","elevation":0.0,"height":0.0},
            {"id":"storey-001","name":"Obergeschoss","elevation":3.0,"height":"3.0"},
            {"id":"storey-002","name":"Dachgeschoss","elevation":6.0,"height":null},
            {"id":"storey-003","name":"Dach","elevation":9.0,"height":-1.0}
        ]"#,
    );

    let report = validate(&fixture);

    let messages = ["storey-ground", "storey-001", "storey-002", "storey-003"]
        .map(|id| format!("Storey {id} height must be a finite number greater than 0"));
    assert_eq!(
        diagnostic_tuples(&report),
        ["storey-ground", "storey-001", "storey-002", "storey-003"]
            .iter()
            .zip(&messages)
            .map(|(id, message)| (
                ValidationSeverity::Error,
                Some(Path::new("storeys.json")),
                Some(*id),
                message.as_str(),
            ))
            .collect::<Vec<_>>()
    );
}

#[test]
fn a_storey_height_other_than_the_distance_to_the_next_storey_is_a_validation_error() {
    // Off by more than 1e-9 m below storey-001; within it below storey-002, where
    // 6.2 - 3.2 is 3.0000000000000004; the top Storey's height is free.
    let fixture = project_with_storeys(
        r#"[
            {"id":"storey-ground","name":"Erdgeschoss","elevation":0.0,"height":3.0},
            {"id":"storey-001","name":"Obergeschoss","elevation":3.2,"height":3.0},
            {"id":"storey-002","name":"Dachgeschoss","elevation":6.2,"height":4.5}
        ]"#,
    );

    let report = validate(&fixture);

    assert_eq!(
        diagnostic_tuples(&report),
        [(
            ValidationSeverity::Error,
            Some(Path::new("storeys.json")),
            Some("storey-ground"),
            "Storey storey-ground height 3 must equal the distance 3.2 to the next Storey storey-001",
        )]
    );
}

#[test]
fn a_storey_without_a_name_that_is_more_than_whitespace_is_a_validation_error() {
    let fixture = project_with_storeys(
        r#"[
            {"id":"storey-ground","name":"Erdgeschoss","elevation":0.0},
            {"id":"storey-001","elevation":3.0},
            {"id":"storey-002","name":" \t ","elevation":6.0},
            {"id":"storey-003","name":42,"elevation":9.0},
            {"id":"storey-004","name":" Dach ","elevation":12.0}
        ]"#,
    );

    let report = validate(&fixture);

    assert_eq!(
        diagnostic_tuples(&report),
        [
            (
                ValidationSeverity::Error,
                Some(Path::new("storeys.json")),
                Some("storey-001"),
                "Storey storey-001 must have a name that is not blank",
            ),
            (
                ValidationSeverity::Error,
                Some(Path::new("storeys.json")),
                Some("storey-002"),
                "Storey storey-002 must have a name that is not blank",
            ),
            (
                ValidationSeverity::Error,
                Some(Path::new("storeys.json")),
                Some("storey-003"),
                "Storey storey-003 must have a name that is not blank",
            ),
        ]
    );
}

#[test]
fn a_storey_whose_elevation_is_missing_or_no_number_is_a_validation_error() {
    let fixture = project_with_storeys(
        r#"[
            {"id":"storey-ground","name":"Erdgeschoss","elevation":0.0},
            {"id":"storey-001","name":"Obergeschoss"},
            {"id":"storey-002","name":"Dachgeschoss","elevation":"6.0"},
            {"id":"storey-003","name":"Dach","elevation":null}
        ]"#,
    );

    let report = validate(&fixture);

    assert_eq!(
        diagnostic_tuples(&report),
        [
            (
                ValidationSeverity::Error,
                Some(Path::new("storeys.json")),
                Some("storey-001"),
                "Storey storey-001 elevation must be a finite number",
            ),
            (
                ValidationSeverity::Error,
                Some(Path::new("storeys.json")),
                Some("storey-002"),
                "Storey storey-002 elevation must be a finite number",
            ),
            (
                ValidationSeverity::Error,
                Some(Path::new("storeys.json")),
                Some("storey-003"),
                "Storey storey-003 elevation must be a finite number",
            ),
        ]
    );
}
