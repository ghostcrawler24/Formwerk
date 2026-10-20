use std::path::PathBuf;

use project_kernel::{ValidationSeverity, load_project, validate_project};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

#[test]
fn validation_reports_a_generic_object_with_no_parameters() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/generic-no-parameters-055/object.json",
        generic_object_record("generic-no-parameters-055", None),
    );

    let snapshot = load_project(fixture.path()).expect("fixture should load");
    let report = validate_project(&snapshot);

    assert_eq!(
        diagnostic_details(&report),
        vec![(
            ValidationSeverity::Error,
            Some(PathBuf::from(
                "objects/generic-no-parameters-055/object.json"
            )),
            Some("generic-no-parameters-055".to_string()),
            "genericObject generic-no-parameters-055 must declare parameters".to_string(),
        )]
    );
}

#[test]
fn validation_reports_missing_and_unsupported_generic_object_parameter_kinds_in_path_order() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/generic-missing-kind-055/object.json",
        generic_object_record("generic-missing-kind-055", Some(json!({}))),
    );
    fixture.write(
        "objects/generic-unsupported-kind-055/object.json",
        generic_object_record(
            "generic-unsupported-kind-055",
            Some(json!({ "kind": "procedural" })),
        ),
    );

    let snapshot = load_project(fixture.path()).expect("fixture should load");
    let report = validate_project(&snapshot);

    assert_eq!(
        diagnostic_details(&report),
        vec![
            (
                ValidationSeverity::Error,
                Some(PathBuf::from(
                    "objects/generic-missing-kind-055/object.json"
                )),
                Some("generic-missing-kind-055".to_string()),
                "genericObject generic-missing-kind-055 must declare parameters.kind".to_string(),
            ),
            (
                ValidationSeverity::Error,
                Some(PathBuf::from(
                    "objects/generic-unsupported-kind-055/object.json"
                )),
                Some("generic-unsupported-kind-055".to_string()),
                "genericObject generic-unsupported-kind-055 parameters.kind procedural is not part of the MVP scope".to_string(),
            ),
        ]
    );
}

#[test]
fn validation_reports_incomplete_primitive_and_asset_reference_parameters_in_path_order() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/generic-asset-missing-field-055/object.json",
        generic_object_record(
            "generic-asset-missing-field-055",
            Some(json!({ "kind": "assetReference" })),
        ),
    );
    fixture.write(
        "objects/generic-asset-missing-reference-055/object.json",
        generic_object_record(
            "generic-asset-missing-reference-055",
            Some(json!({
                "kind": "assetReference",
                "assetRef": "asset-missing-055"
            })),
        ),
    );
    fixture.write(
        "objects/generic-primitive-no-type-055/object.json",
        generic_object_record(
            "generic-primitive-no-type-055",
            Some(json!({ "kind": "primitive" })),
        ),
    );

    let snapshot = load_project(fixture.path()).expect("fixture should load");
    let report = validate_project(&snapshot);

    assert_eq!(
        diagnostic_details(&report),
        vec![
            (
                ValidationSeverity::Error,
                Some(PathBuf::from(
                    "objects/generic-asset-missing-field-055/object.json"
                )),
                Some("generic-asset-missing-field-055".to_string()),
                "genericObject generic-asset-missing-field-055 assetReference parameters must declare assetRef".to_string(),
            ),
            (
                ValidationSeverity::Error,
                Some(PathBuf::from(
                    "objects/generic-asset-missing-reference-055/object.json"
                )),
                Some("generic-asset-missing-reference-055".to_string()),
                "genericObject generic-asset-missing-reference-055 references missing Asset asset-missing-055".to_string(),
            ),
            (
                ValidationSeverity::Error,
                Some(PathBuf::from(
                    "objects/generic-primitive-no-type-055/object.json"
                )),
                Some("generic-primitive-no-type-055".to_string()),
                "genericObject generic-primitive-no-type-055 primitive parameters must declare primitiveType".to_string(),
            ),
        ]
    );
}

fn generic_object_record(id: &str, parameters: Option<Value>) -> String {
    let mut record = json!({
        "id": id,
        "recordSchemaVersion": 1,
        "type": "genericObject",
        "role": "block",
        "layerRef": "layer-001",
        "references": {
            "baseStorey": "storey-ground"
        },
        "placement": {
            "coordinateFrame": "project"
        }
    });
    if let Some(parameters) = parameters {
        record["parameters"] = parameters;
    }

    serde_json::to_string_pretty(&record).expect("generic object record should serialize")
}

fn diagnostic_details(
    report: &project_kernel::ValidationReport,
) -> Vec<(ValidationSeverity, Option<PathBuf>, Option<String>, String)> {
    report
        .diagnostics()
        .iter()
        .map(|diagnostic| {
            (
                diagnostic.severity(),
                diagnostic.path().map(PathBuf::from),
                diagnostic.project_entity_id().map(str::to_string),
                diagnostic.message().to_string(),
            )
        })
        .collect()
}
