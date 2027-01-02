use std::path::Path;

use project_kernel::{
    ChangeStatus, ProjectChange, RecordReplacement, ValidationReport, ValidationSeverity,
    ValidationStatus, apply_change, load_project, validate_project,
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

#[test]
fn hosted_openings_require_the_host_coordinate_frame() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/wall-001/window-missing-frame.json",
        r#"{"id":"window-missing-frame","recordSchemaVersion":1,"type":"window","role":"subblock","layerRef":"layer-001","references":{"hostRef":"wall-001"},"placement":{},"parameters":{"opening":{"centerDistanceAlongHost":2,"width":1,"height":1},"sillHeight":0.8}}"#,
    );
    fixture.write(
        "objects/wall-001/window-project-frame.json",
        r#"{"id":"window-project-frame","recordSchemaVersion":1,"type":"window","role":"subblock","layerRef":"layer-001","references":{"hostRef":"wall-001"},"placement":{"coordinateFrame":"project"},"parameters":{"opening":{"centerDistanceAlongHost":3.4,"width":1,"height":1},"sillHeight":0.8}}"#,
    );

    let report = validate(&fixture);

    assert_eq!(report.status(), ValidationStatus::Invalid);
    assert_eq!(
        diagnostic_tuples(&report),
        [
            (
                ValidationSeverity::Error,
                Some(Path::new("objects/wall-001/window-missing-frame.json")),
                Some("window-missing-frame"),
                "subblock window-missing-frame placement.coordinateFrame must be host",
            ),
            (
                ValidationSeverity::Error,
                Some(Path::new("objects/wall-001/window-project-frame.json")),
                Some("window-project-frame"),
                "subblock window-project-frame placement.coordinateFrame must be host",
            ),
        ]
    );
}

#[test]
fn hosted_openings_require_the_opening_declaration_and_each_dimension_field() {
    let fixture = ProjectFixture::new();
    for (id, parameters) in [
        ("window-01-missing-opening", r#"{"sillHeight":0.8}"#),
        (
            "window-02-missing-center-distance",
            r#"{"opening":{"width":1,"height":1},"sillHeight":0.8}"#,
        ),
        (
            "window-03-missing-width",
            r#"{"opening":{"centerDistanceAlongHost":2,"height":1},"sillHeight":0.8}"#,
        ),
        (
            "window-04-missing-height",
            r#"{"opening":{"centerDistanceAlongHost":2,"width":1},"sillHeight":0.8}"#,
        ),
    ] {
        fixture.write(
            &format!("objects/wall-001/{id}.json"),
            format!(
                r#"{{"id":"{id}","recordSchemaVersion":1,"type":"window","role":"subblock","layerRef":"layer-001","references":{{"hostRef":"wall-001"}},"placement":{{"coordinateFrame":"host"}},"parameters":{parameters}}}"#
            ),
        );
    }

    let report = validate(&fixture);

    assert_eq!(report.status(), ValidationStatus::Invalid);
    assert_eq!(
        diagnostic_tuples(&report),
        [
            (
                ValidationSeverity::Error,
                Some(Path::new("objects/wall-001/window-01-missing-opening.json")),
                Some("window-01-missing-opening"),
                "window subblock window-01-missing-opening must declare parameters.opening",
            ),
            (
                ValidationSeverity::Error,
                Some(Path::new(
                    "objects/wall-001/window-02-missing-center-distance.json"
                )),
                Some("window-02-missing-center-distance"),
                "window opening window-02-missing-center-distance must declare parameters.opening.centerDistanceAlongHost",
            ),
            (
                ValidationSeverity::Error,
                Some(Path::new("objects/wall-001/window-03-missing-width.json")),
                Some("window-03-missing-width"),
                "window opening window-03-missing-width must declare parameters.opening.width",
            ),
            (
                ValidationSeverity::Error,
                Some(Path::new("objects/wall-001/window-04-missing-height.json")),
                Some("window-04-missing-height"),
                "window opening window-04-missing-height must declare parameters.opening.height",
            ),
        ]
    );
}

#[test]
fn hosted_openings_reject_non_positive_width_and_height() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/wall-001/window-non-positive-size.json",
        r#"{"id":"window-non-positive-size","recordSchemaVersion":1,"type":"window","role":"subblock","layerRef":"layer-001","references":{"hostRef":"wall-001"},"placement":{"coordinateFrame":"host"},"parameters":{"opening":{"centerDistanceAlongHost":2,"width":0,"height":-1},"sillHeight":0.8}}"#,
    );

    let report = validate(&fixture);

    assert_eq!(report.status(), ValidationStatus::Invalid);
    assert_eq!(
        diagnostic_tuples(&report),
        [
            (
                ValidationSeverity::Error,
                Some(Path::new("objects/wall-001/window-non-positive-size.json")),
                Some("window-non-positive-size"),
                "window opening window-non-positive-size width must be greater than zero",
            ),
            (
                ValidationSeverity::Error,
                Some(Path::new("objects/wall-001/window-non-positive-size.json")),
                Some("window-non-positive-size"),
                "window opening window-non-positive-size height must be greater than zero",
            ),
        ]
    );
}

#[test]
fn windows_require_sill_height_and_doors_require_threshold_height() {
    let fixture = ProjectFixture::new();
    for (id, object_type) in [
        ("door-missing-threshold", "door"),
        ("window-missing-sill", "window"),
    ] {
        fixture.write(
            &format!("objects/wall-001/{id}.json"),
            format!(
                r#"{{"id":"{id}","recordSchemaVersion":1,"type":"{object_type}","role":"subblock","layerRef":"layer-001","references":{{"hostRef":"wall-001"}},"placement":{{"coordinateFrame":"host"}},"parameters":{{"opening":{{"centerDistanceAlongHost":2,"width":1,"height":1}}}}}}"#
            ),
        );
    }

    let report = validate(&fixture);

    assert_eq!(report.status(), ValidationStatus::Invalid);
    assert_eq!(
        diagnostic_tuples(&report),
        [
            (
                ValidationSeverity::Error,
                Some(Path::new("objects/wall-001/door-missing-threshold.json")),
                Some("door-missing-threshold"),
                "door opening door-missing-threshold must declare parameters.thresholdHeight",
            ),
            (
                ValidationSeverity::Error,
                Some(Path::new("objects/wall-001/window-missing-sill.json")),
                Some("window-missing-sill"),
                "window opening window-missing-sill must declare parameters.sillHeight",
            ),
        ]
    );
}

#[test]
fn hosted_openings_require_an_existing_wall_block_host() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/slab-host/object.json",
        r#"{"id":"slab-host","recordSchemaVersion":1,"type":"slab","role":"block","layerRef":"layer-001","references":{"baseStorey":"storey-ground"},"parameters":{"thickness":0.2}}"#,
    );
    fixture.write(
        "objects/slab-host/door-non-wall-host.json",
        r#"{"id":"door-non-wall-host","recordSchemaVersion":1,"type":"door","role":"subblock","layerRef":"layer-001","references":{"hostRef":"slab-host"},"placement":{"coordinateFrame":"host"},"parameters":{"opening":{"centerDistanceAlongHost":2,"width":1,"height":2},"thresholdHeight":0}}"#,
    );
    fixture.write(
        "objects/wall-001/window-host-subblock.json",
        r#"{"id":"window-host-subblock","recordSchemaVersion":1,"type":"window","role":"subblock","layerRef":"layer-001","references":{"hostRef":"wall-001"},"placement":{"coordinateFrame":"host"},"parameters":{"opening":{"centerDistanceAlongHost":2,"width":1,"height":1},"sillHeight":0.8}}"#,
    );
    fixture.write(
        "objects/wall-001/door-non-block-host.json",
        r#"{"id":"door-non-block-host","recordSchemaVersion":1,"type":"door","role":"subblock","layerRef":"layer-001","references":{"hostRef":"window-host-subblock"},"placement":{"coordinateFrame":"host"},"parameters":{"opening":{"centerDistanceAlongHost":2,"width":1,"height":2},"thresholdHeight":0}}"#,
    );
    fixture.write(
        "objects/wall-001/window-missing-host-54.json",
        r#"{"id":"window-missing-host-54","recordSchemaVersion":1,"type":"window","role":"subblock","layerRef":"layer-001","references":{"hostRef":"wall-missing-54"},"placement":{"coordinateFrame":"host"},"parameters":{"opening":{"centerDistanceAlongHost":2,"width":1,"height":1},"sillHeight":0.8}}"#,
    );

    let report = validate(&fixture);

    assert_eq!(report.status(), ValidationStatus::Invalid);
    assert_eq!(
        diagnostic_tuples(&report),
        [
            (
                ValidationSeverity::Error,
                Some(Path::new("objects/slab-host/door-non-wall-host.json")),
                Some("door-non-wall-host"),
                "door subblock door-non-wall-host requires a wall host, got slab host slab-host",
            ),
            (
                ValidationSeverity::Error,
                Some(Path::new("objects/wall-001/door-non-block-host.json")),
                Some("door-non-block-host"),
                "door subblock door-non-block-host requires a wall host, got window host window-host-subblock",
            ),
            (
                ValidationSeverity::Error,
                Some(Path::new("objects/wall-001/window-missing-host-54.json")),
                Some("window-missing-host-54"),
                "subblock window-missing-host-54 references missing host Block wall-missing-54",
            ),
        ]
    );
}

#[test]
fn unreadable_host_wall_dimensions_are_reported_on_the_wall_instead_of_the_opening() {
    let cases = [
        (
            "missing wall axis",
            r#"{"id":"wall-001","recordSchemaVersion":1,"type":"wall","role":"block","layerRef":"layer-001","references":{"baseStorey":"storey-ground"},"placement":{"coordinateFrame":"project"},"parameters":{"height":2.8,"thickness":0.24}}"#,
            r#"{"id":"window-issue-54","recordSchemaVersion":1,"type":"window","role":"subblock","layerRef":"layer-001","references":{"hostRef":"wall-001"},"placement":{"coordinateFrame":"host"},"parameters":{"opening":{"centerDistanceAlongHost":99,"width":2,"height":1},"sillHeight":0.8}}"#,
            "wall wall-001 placement.axis must contain exactly two points with three finite numbers each",
        ),
        (
            "malformed wall axis",
            r#"{"id":"wall-001","recordSchemaVersion":1,"type":"wall","role":"block","layerRef":"layer-001","references":{"baseStorey":"storey-ground"},"placement":{"coordinateFrame":"project","axis":"not-an-axis"},"parameters":{"height":2.8,"thickness":0.24}}"#,
            r#"{"id":"window-issue-54","recordSchemaVersion":1,"type":"window","role":"subblock","layerRef":"layer-001","references":{"hostRef":"wall-001"},"placement":{"coordinateFrame":"host"},"parameters":{"opening":{"centerDistanceAlongHost":99,"width":2,"height":1},"sillHeight":0.8}}"#,
            "wall wall-001 placement.axis must contain exactly two points with three finite numbers each",
        ),
        (
            "missing wall height",
            r#"{"id":"wall-001","recordSchemaVersion":1,"type":"wall","role":"block","layerRef":"layer-001","references":{"baseStorey":"storey-ground"},"placement":{"coordinateFrame":"project","axis":[[0,0,0],[4,0,0]]},"parameters":{"thickness":0.24}}"#,
            r#"{"id":"window-issue-54","recordSchemaVersion":1,"type":"window","role":"subblock","layerRef":"layer-001","references":{"hostRef":"wall-001"},"placement":{"coordinateFrame":"host"},"parameters":{"opening":{"centerDistanceAlongHost":2,"width":1,"height":99}}}"#,
            "wall wall-001 must declare parameters.height",
        ),
        (
            "malformed wall height",
            r#"{"id":"wall-001","recordSchemaVersion":1,"type":"wall","role":"block","layerRef":"layer-001","references":{"baseStorey":"storey-ground"},"placement":{"coordinateFrame":"project","axis":[[0,0,0],[4,0,0]]},"parameters":{"height":"not-a-number","thickness":0.24}}"#,
            r#"{"id":"window-issue-54","recordSchemaVersion":1,"type":"window","role":"subblock","layerRef":"layer-001","references":{"hostRef":"wall-001"},"placement":{"coordinateFrame":"host"},"parameters":{"opening":{"centerDistanceAlongHost":2,"width":1,"height":99}}}"#,
            "wall wall-001 parameters.height must be greater than zero",
        ),
    ];

    for (case, wall, opening, wall_message) in cases {
        let fixture = ProjectFixture::new();
        fixture.write("objects/wall-001/object.json", wall);
        fixture.write("objects/wall-001/window-issue-54.json", opening);

        let report = validate(&fixture);

        assert_eq!(report.status(), ValidationStatus::Invalid, "{case}");
        assert_eq!(
            diagnostic_tuples(&report),
            [(
                ValidationSeverity::Error,
                Some(Path::new("objects/wall-001/object.json")),
                Some("wall-001"),
                wall_message,
            )],
            "{case}"
        );
    }
}

/// A window or door in `wall-001` (4 m long, 2.8 m high) as a record.
fn opening_record(
    object_type: &str,
    id: &str,
    centre: f64,
    width: f64,
    offset: f64,
    height: f64,
) -> String {
    let offset_field = if object_type == "window" {
        "sillHeight"
    } else {
        "thresholdHeight"
    };
    format!(
        r#"{{"id":"{id}","recordSchemaVersion":1,"type":"{object_type}","role":"subblock","layerRef":"layer-001","references":{{"hostRef":"wall-001"}},"placement":{{"coordinateFrame":"host"}},"parameters":{{"opening":{{"centerDistanceAlongHost":{centre},"width":{width},"height":{height}}},"{offset_field}":{offset}}}}}"#
    )
}

#[test]
fn an_opening_that_reaches_beyond_its_wall_is_valid_without_diagnostic() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/wall-001/window-too-long.json",
        opening_record("window", "window-too-long", 3.8, 1.0, 0.8, 1.0),
    );
    fixture.write(
        "objects/wall-001/door-too-high.json",
        opening_record("door", "door-too-high", 1.0, 1.0, 0.0, 3.0),
    );

    let report = validate(&fixture);

    assert_eq!(report.status(), ValidationStatus::Valid);
    assert_eq!(diagnostic_tuples(&report), []);
}

#[test]
fn an_opening_that_does_not_touch_its_wall_is_a_validation_error_naming_both() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/wall-001/window-detached.json",
        opening_record("window", "window-detached", 5.0, 1.0, 0.8, 1.0),
    );

    let report = validate(&fixture);

    assert_eq!(report.status(), ValidationStatus::Invalid);
    assert_eq!(
        diagnostic_tuples(&report),
        [(
            ValidationSeverity::Error,
            Some(Path::new("objects/wall-001/window-detached.json")),
            Some("window-detached"),
            "window opening window-detached does not touch its host wall wall-001",
        )]
    );
    assert!(
        report
            .diagnostics()
            .iter()
            .all(|diagnostic| diagnostic.code() == Some("subblockDetached"))
    );
}

#[test]
fn two_openings_of_one_wall_that_overlap_are_a_validation_error_naming_both() {
    let fixture = ProjectFixture::new();
    // Window from 1.0 to 2.0 m, door from 1.45 to 2.45 m, both from the floor up.
    fixture.write(
        "objects/wall-001/window-001.json",
        opening_record("window", "window-001", 1.5, 1.0, 0.0, 2.0),
    );
    fixture.write(
        "objects/wall-001/door-001.json",
        opening_record("door", "door-001", 1.95, 1.0, 0.0, 2.1),
    );

    let report = validate(&fixture);

    assert_eq!(report.status(), ValidationStatus::Invalid);
    assert_eq!(
        diagnostic_tuples(&report),
        [(
            ValidationSeverity::Error,
            Some(Path::new("objects/wall-001/window-001.json")),
            Some("window-001"),
            "window opening window-001 overlaps door opening door-001",
        )]
    );
    assert_eq!(report.diagnostics()[0].code(), Some("openingsOverlap"));
}

#[test]
fn of_many_openings_in_one_wall_only_the_pair_that_overlaps_is_an_error() {
    // #302: 15 windows 20 cm wide side by side in the 4 m wall, 25 cm apart, and one more over
    // the 6th of them.
    let fixture = ProjectFixture::new();
    for index in 0..15 {
        let id = format!("window-{:03}", index + 1);
        fixture.write(
            &format!("objects/wall-001/{id}.json"),
            opening_record("window", &id, 0.15 + 0.25 * index as f64, 0.2, 0.5, 1.0),
        );
    }
    fixture.write(
        "objects/wall-001/window-016.json",
        opening_record("window", "window-016", 0.15 + 0.25 * 5.0, 0.2, 1.0, 1.0),
    );

    let report = validate(&fixture);

    assert_eq!(
        diagnostic_tuples(&report),
        [(
            ValidationSeverity::Error,
            Some(Path::new("objects/wall-001/window-016.json")),
            Some("window-016"),
            "window opening window-016 overlaps window opening window-006",
        )]
    );
}

#[test]
fn openings_that_touch_or_lie_above_each_other_do_not_overlap() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/wall-001/window-001.json",
        opening_record("window", "window-001", 1.5, 1.0, 0.5, 1.0),
    );
    // Beside it, touching at 2.0 m.
    fixture.write(
        "objects/wall-001/window-002.json",
        opening_record("window", "window-002", 2.5, 1.0, 0.5, 1.0),
    );
    // Above it, touching at 1.5 m height, over the same stretch.
    fixture.write(
        "objects/wall-001/window-003.json",
        opening_record("window", "window-003", 1.5, 1.0, 1.5, 0.5),
    );

    let report = validate(&fixture);

    assert_eq!(report.status(), ValidationStatus::Valid);
    assert_eq!(diagnostic_tuples(&report), []);
}

#[test]
fn a_change_that_makes_two_openings_overlap_is_blocked_and_writes_nothing() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/wall-001/window-001.json",
        opening_record("window", "window-001", 2.0, 1.0, 0.8, 1.0),
    );
    fixture.write(
        "objects/wall-001/door-001.json",
        opening_record("door", "door-001", 0.7, 0.9, 0.0, 2.1),
    );
    let files_before = fixture.files();

    // The door moves to 1.3 .. 2.2 m, into the window from 1.5 to 2.5 m.
    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::ReplaceRecords(vec![RecordReplacement {
            path: "objects/wall-001/door-001.json".into(),
            text: opening_record("door", "door-001", 1.75, 0.9, 0.0, 2.1),
        }]),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    let errors = outcome
        .report()
        .diagnostics_of(ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect::<Vec<_>>();
    assert_eq!(
        errors,
        ["window opening window-001 overlaps door opening door-001"]
    );
    assert_eq!(fixture.files(), files_before);
}
