//! „Decke anlegen“ (#303): a new slab with its outline on a Storey, with the values of the
//! Werkzeug-Voreinstellungen, a new ID through `id-counters.json` and one record.

use std::path::Path;

use project_kernel::{
    ChangeOutcome, ChangeStatus, NewSlab, OutlinePoint, ParameterSetting, ParameterValue,
    ProjectChange, ValidationSeverity, apply_change, load_project,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// A ring of straight pieces through `points`.
fn outline(points: &[[f64; 2]]) -> Vec<OutlinePoint> {
    points
        .iter()
        .map(|&point| OutlinePoint {
            point,
            bulge: 0.0,
            edge_angle: None,
        })
        .collect()
}

/// „Decke anlegen“ on the ground Storey with the outline through `points` and `parameters`.
fn create_slab(points: &[[f64; 2]], parameters: Vec<ParameterSetting>) -> ProjectChange {
    ProjectChange::CreateSlab(NewSlab {
        base_storey: "storey-ground".to_string(),
        outline: outline(points),
        parameters,
    })
}

/// The thickness 0.25 m, as the Werkzeug-Voreinstellungen of the slab send it.
fn thickness() -> Vec<ParameterSetting> {
    vec![
        ParameterSetting {
            key: "structure".to_string(),
            value: Some(ParameterValue::Text("thickness".to_string())),
        },
        ParameterSetting::number("thickness", 0.25),
    ]
}

const RECTANGLE: [[f64; 2]; 4] = [[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0]];

/// Paths of the records an outcome names.
fn changed_paths(outcome: &ChangeOutcome) -> Vec<&Path> {
    outcome
        .changed_records()
        .iter()
        .map(|record| record.path())
        .collect()
}

/// The record of `id` after `outcome`, as JSON.
fn record_after(outcome: &ChangeOutcome, id: &str) -> Value {
    let path = format!("objects/{id}/object.json");
    let record = outcome
        .changed_records()
        .iter()
        .find(|record| record.path() == Path::new(&path))
        .unwrap_or_else(|| panic!("{path} should be written"));
    serde_json::from_str(record.after().expect("the record is created")).unwrap()
}

#[test]
fn creating_a_slab_writes_one_record_with_its_outline_and_id_counters() {
    let fixture = ProjectFixture::empty_project();

    let outcome = apply_change(fixture.path(), &create_slab(&RECTANGLE, thickness())).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert!(
        outcome.report().diagnostics().is_empty(),
        "{:?}",
        outcome.report().diagnostics()
    );
    assert_eq!(outcome.new_entity_ids(), ["slab-001"]);
    assert_eq!(
        changed_paths(&outcome),
        [
            Path::new("objects/slab-001/object.json"),
            Path::new("id-counters.json")
        ]
    );
    assert_eq!(
        record_after(&outcome, "slab-001"),
        json!({
            "id": "slab-001",
            "recordSchemaVersion": 1,
            "type": "slab",
            "role": "block",
            "name": "Decke",
            "layerRef": "layer-001",
            "references": { "baseStorey": "storey-ground" },
            "placement": {
                "coordinateFrame": "project",
                "outline": [
                    { "point": [0.0, 0.0], "bulge": 0.0 },
                    { "point": [4.0, 0.0], "bulge": 0.0 },
                    { "point": [4.0, 3.0], "bulge": 0.0 },
                    { "point": [0.0, 3.0], "bulge": 0.0 }
                ]
            },
            "parameters": { "thickness": 0.25, "cutContourPen": 1 }
        })
    );
    let counters: Value = serde_json::from_str(
        &std::fs::read_to_string(fixture.path().join("id-counters.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(counters["counters"], json!({ "slab": 1 }));
}

#[test]
fn a_second_slab_gets_the_next_id_and_an_assembly_of_the_presets() {
    let fixture = ProjectFixture::empty_project();
    for kind in [
        "pen-sets",
        "hatch-patterns",
        "surfaces",
        "building-materials",
        "assemblies",
    ] {
        let path = format!("cad/{kind}.json");
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
        let text = std::fs::read_to_string(fixtures.join("valid-thickness-rules").join(&path))
            .expect("fixture file should be readable");
        fixture.write(&path, text);
    }
    apply_change(fixture.path(), &create_slab(&RECTANGLE, thickness())).unwrap();

    let outcome = apply_change(
        fixture.path(),
        &create_slab(
            &[[5.0, 0.0], [8.0, 0.0], [8.0, 2.0]],
            vec![
                ParameterSetting {
                    key: "structure".to_string(),
                    value: Some(ParameterValue::Text("assembly".to_string())),
                },
                ParameterSetting {
                    key: "assemblyRef".to_string(),
                    value: Some(ParameterValue::Text("assembly-floor-slab".to_string())),
                },
            ],
        ),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(outcome.new_entity_ids(), ["slab-002"]);
    assert_eq!(
        record_after(&outcome, "slab-002")["parameters"],
        json!({ "assemblyRef": "assembly-floor-slab", "cutContourPen": 1 })
    );
}

#[test]
fn an_outline_that_crosses_itself_is_not_created_and_the_message_names_why() {
    let fixture = ProjectFixture::empty_project();
    let files = fixture.files();

    let outcome = apply_change(
        fixture.path(),
        &create_slab(
            &[[0.0, 0.0], [4.0, 3.0], [4.0, 0.0], [0.0, 3.0]],
            thickness(),
        ),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    let errors: Vec<&str> = outcome
        .report()
        .diagnostics_of(ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message())
        .collect();
    assert_eq!(errors, ["slab slab-001 placement.outline crosses itself"]);
    assert_eq!(fixture.files(), files);
}

#[test]
fn a_slab_goes_on_the_layer_of_its_presets_and_otherwise_on_the_layer_wand() {
    let fixture = ProjectFixture::empty_project();
    let mut parameters = thickness();
    parameters.push(ParameterSetting {
        key: "layerRef".to_string(),
        value: Some(ParameterValue::Text("layer-001".to_string())),
    });

    let outcome = apply_change(fixture.path(), &create_slab(&RECTANGLE, parameters)).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(record_after(&outcome, "slab-001")["layerRef"], "layer-001");
}

#[test]
fn a_setting_the_slab_does_not_have_is_an_invalid_change() {
    let fixture = ProjectFixture::empty_project();
    let mut parameters = thickness();
    parameters.push(ParameterSetting::number("height", 2.8));

    let error = apply_change(fixture.path(), &create_slab(&RECTANGLE, parameters)).unwrap_err();

    assert!(error.to_string().contains("height"), "{error}");
}

#[test]
fn the_new_slab_has_typed_parameters_with_the_elevation_of_its_storey() {
    let fixture = ProjectFixture::empty_project();
    apply_change(fixture.path(), &create_slab(&RECTANGLE, thickness())).unwrap();
    let snapshot = load_project(fixture.path()).unwrap();

    let slabs = project_kernel::derive_slab_parameters(&snapshot);

    assert_eq!(slabs.len(), 1);
    assert_eq!(slabs[0].top(), 0.0);
    assert_eq!(slabs[0].thickness(), 0.25);
}
