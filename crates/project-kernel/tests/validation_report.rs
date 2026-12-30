use std::path::Path;

use project_kernel::{
    ValidationReport, ValidationSeverity, ValidationStatus, load_project, validate_project,
    validate_project_path,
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

/// Writes the floor plan View `id` of the Storey `storey_id`, under which the documentation of
/// a test lies.
fn write_view(fixture: &ProjectFixture, id: &str, storey_id: &str) {
    fixture.write(
        &format!("views/{id}/view.json"),
        format!(
            r#"{{"id":"{id}","recordSchemaVersion":1,"type":"view","viewType":"floorPlan","name":"{id}","storeyRef":"{storey_id}"}}"#
        ),
    );
}

#[test]
fn structured_documentation_status_reference_takes_precedence_over_ordinary_reference() {
    let fixture = ProjectFixture::new();
    write_view(&fixture, "view-ground", "storey-ground");
    fixture.write(
        "views/view-ground/annotations/annotation-reference-precedence.json",
        r#"{
            "id": "annotation-reference-precedence",
            "recordSchemaVersion": 1,
            "type": "annotationObject",
            "annotationType": "text",
            "references": {
                "viewRef": "view-ground",
                "relatedObjectRef": "wall-001"
            },
            "status": {
                "state": "needsReview",
                "relatedObjectId": "wall-status-missing"
            }
        }"#,
    );

    let snapshot = load_project(fixture.path()).expect("fixture should load");
    let report = validate_project(&snapshot);

    assert_eq!(
        diagnostic_tuples(&report),
        [(
            ValidationSeverity::Warning,
            Some(Path::new(
                "views/view-ground/annotations/annotation-reference-precedence.json"
            )),
            Some("annotation-reference-precedence"),
            "annotation annotation-reference-precedence is orphaned: related 3D Object wall-status-missing is missing",
        )]
    );
}

#[test]
fn explicit_documentation_status_reason_takes_precedence_over_generated_fallback() {
    let fixture = ProjectFixture::new();
    write_view(&fixture, "view-ground", "storey-ground");
    fixture.write(
        "views/view-ground/overrides/override-reason-precedence.json",
        r#"{
            "id": "override-reason-precedence",
            "recordSchemaVersion": 1,
            "type": "viewOverride",
            "overrideType": "graphical",
            "references": {
                "viewRef": "view-ground",
                "targetObjectRef": "wall-ordinary-missing"
            },
            "status": {
                "state": "orphaned",
                "reason": "explicit review reason",
                "relatedObjectId": "wall-status-missing"
            }
        }"#,
    );

    let snapshot = load_project(fixture.path()).expect("fixture should load");
    let report = validate_project(&snapshot);

    assert_eq!(
        diagnostic_tuples(&report),
        [(
            ValidationSeverity::Warning,
            Some(Path::new(
                "views/view-ground/overrides/override-reason-precedence.json"
            )),
            Some("override-reason-precedence"),
            "view override override-reason-precedence is orphaned: explicit review reason",
        )]
    );
}

#[test]
fn unknown_documentation_status_still_warns_for_a_missing_3d_object() {
    let fixture = ProjectFixture::new();
    write_view(&fixture, "view-ground", "storey-ground");
    fixture.write(
        "views/view-ground/annotations/annotation-unknown-status.json",
        r#"{
            "id": "annotation-unknown-status",
            "recordSchemaVersion": 1,
            "type": "annotationObject",
            "annotationType": "text",
            "references": {
                "viewRef": "view-ground",
                "relatedObjectRef": "wall-unknown-status-missing"
            },
            "status": {
                "state": "futureStatus"
            }
        }"#,
    );

    let snapshot = load_project(fixture.path()).expect("fixture should load");
    let report = validate_project(&snapshot);

    assert_eq!(
        diagnostic_tuples(&report),
        [(
            ValidationSeverity::Warning,
            Some(Path::new(
                "views/view-ground/annotations/annotation-unknown-status.json"
            )),
            Some("annotation-unknown-status"),
            "annotation annotation-unknown-status is orphaned: related 3D Object wall-unknown-status-missing is missing",
        )]
    );
}

#[test]
fn mixed_report_is_invalid_without_discarding_later_warnings_or_shared_record_attribution() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "storeys.json",
        r#"{
            "recordSchemaVersion": 2,
            "type": "storeyCollection",
            "storeys": [
                {"id": "storey-ground", "name": "Ground", "elevation": 0},
                {"id": "storey-upper", "name": "Upper", "elevation": 3}
            ]
        }"#,
    );
    write_view(&fixture, "view-ground", "storey-ground");
    write_view(&fixture, "view-upper", "storey-upper");
    fixture.write(
        "views/view-ground/annotations/annotation-stale.json",
        r#"{
            "id": "annotation-stale",
            "recordSchemaVersion": 1,
            "type": "annotationObject",
            "annotationType": "text",
            "references": {
                "viewRef": "view-ground",
                "relatedObjectRef": "wall-001"
            },
            "status": {
                "state": "stale",
                "reason": "wall geometry changed"
            }
        }"#,
    );

    let snapshot = load_project(fixture.path()).expect("fixture should load");
    let report = validate_project(&snapshot);

    assert_eq!(report.status(), ValidationStatus::Invalid);
    assert!(!report.is_success());
    assert_eq!(
        diagnostic_tuples(&report),
        [
            (
                ValidationSeverity::Error,
                Some(Path::new("storeys.json")),
                None,
                "storeys.json recordSchemaVersion must be integer 1",
            ),
            (
                ValidationSeverity::Warning,
                Some(Path::new(
                    "views/view-ground/annotations/annotation-stale.json"
                )),
                Some("annotation-stale"),
                "annotation annotation-stale is stale: wall geometry changed",
            ),
        ]
    );
}

#[test]
fn path_validation_matches_explicit_loading_followed_by_snapshot_validation() {
    let fixture = ProjectFixture::new();
    write_view(&fixture, "view-ground", "storey-ground");
    fixture.write(
        "views/view-ground/overrides/override-path-validation.json",
        r#"{
            "id": "override-path-validation",
            "recordSchemaVersion": 1,
            "type": "viewOverride",
            "overrideType": "graphical",
            "references": {
                "viewRef": "view-ground",
                "targetObjectRef": "wall-001"
            },
            "status": {
                "state": "stale",
                "reason": "display needs regeneration"
            }
        }"#,
    );

    let snapshot = load_project(fixture.path()).expect("explicit loading should succeed");
    let explicit_report = validate_project(&snapshot);
    let path_report =
        validate_project_path(fixture.path()).expect("path-based loading should succeed");

    assert_eq!(path_report, explicit_report);
    assert_eq!(path_report.status(), ValidationStatus::Valid);
    assert_eq!(path_report.diagnostics().len(), 1);
}
