//! Layer-Kombinationen (#176) at Seam A (ADR 0001): the state of the Layers saved under a
//! name as the entries of `cad/layer-combinations.json`, a kind of CAD Attribute of
//! „Attribute ändern“ that is not part of the standard set, and their validation: a Layer
//! named twice is an error, a missing one only a warning, and naming a Layer is no use of it.

use project_kernel::{
    CadAttributeEdit, CadAttributeKind, ChangeStatus, ParameterKind, ParameterSetting,
    ParameterValue, ProjectChange, ValidationReport, ValidationSeverity, apply_change,
    cad_attribute_parameter_list, cad_attribute_usages, cad_attribute_values, load_project,
    new_cad_attribute_values, validate_project,
};
use serde_json::json;

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// The minimal valid project (`wall-001` on `layer-001`) with the Layers „Wand“ (shown),
/// „Möbel“ (hidden, as wireframe, Verschneidungsgruppe 0, in the folder „Möblierung“) and
/// „Stützen“ (locked, without the fields with a standard value).
fn project_with_layers() -> ProjectFixture {
    let fixture = ProjectFixture::new();
    let layers = json!({
        "recordSchemaVersion": 1,
        "entries": [
            { "id": "layer-001", "name": "Wand", "visible": true },
            {
                "id": "layer-002",
                "name": "Möbel",
                "visible": false,
                "wireframe": true,
                "intersectionGroup": 0,
                "locked": false,
                "folder": "Möblierung"
            },
            { "id": "layer-003", "name": "Stützen", "visible": true, "locked": true }
        ]
    });
    fixture.write(
        "cad/layers.json",
        serde_json::to_string_pretty(&layers).unwrap(),
    );
    fixture
}

fn read(fixture: &ProjectFixture, path: &str) -> String {
    std::fs::read_to_string(fixture.path().join(path)).unwrap()
}

fn name(name: &str) -> ParameterSetting {
    ParameterSetting {
        key: "name".to_string(),
        value: Some(ParameterValue::Text(name.to_string())),
    }
}

/// A Layer of a combination: `layerRef`, `visible`, `locked`, `wireframe`,
/// `intersectionGroup`.
type Row<'a> = (&'a str, bool, bool, bool, u32);

/// The cells of `row` as the editor and the panel send them.
fn cells((layer, visible, locked, wireframe, group): Row) -> Vec<ParameterSetting> {
    let cell = |key: &str, value| ParameterSetting {
        key: key.to_string(),
        value: Some(value),
    };
    vec![
        cell("layerRef", ParameterValue::Text(layer.to_string())),
        cell("visible", ParameterValue::Switch(visible)),
        cell("locked", ParameterValue::Switch(locked)),
        cell("wireframe", ParameterValue::Switch(wireframe)),
        cell(
            "intersectionGroup",
            ParameterValue::Number(f64::from(group)),
        ),
    ]
}

/// The parameter `layers` of a combination, a row per Layer.
fn layers(rows: &[Row]) -> ParameterSetting {
    ParameterSetting {
        key: "layers".to_string(),
        value: Some(ParameterValue::Rows(
            rows.iter().copied().map(cells).collect(),
        )),
    }
}

/// A new combination `combination_name` of `rows`.
fn new_combination(combination_name: &str, rows: &[Row]) -> CadAttributeEdit {
    CadAttributeEdit::Create {
        kind: CadAttributeKind::LayerCombination,
        settings: vec![name(combination_name), layers(rows)],
    }
}

fn change(fixture: &ProjectFixture, edits: Vec<CadAttributeEdit>) -> ChangeStatus {
    apply_change(fixture.path(), &ProjectChange::ChangeCadAttributes(edits))
        .unwrap()
        .status()
}

#[test]
fn a_saved_layer_combination_stands_in_cad_layer_combinations_json_with_all_values_of_each_layer() {
    let fixture = project_with_layers();

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::ChangeCadAttributes(vec![new_combination(
            "Baueingabe",
            &[
                ("layer-001", true, false, false, 1),
                ("layer-002", false, true, true, 0),
            ],
        )]),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(outcome.new_entity_ids(), ["layer-combination-001"]);
    assert_eq!(
        read(&fixture, "cad/layer-combinations.json"),
        r#"{
  "recordSchemaVersion": 1,
  "entries": [
    {
      "id": "layer-combination-001",
      "name": "Baueingabe",
      "layers": [
        {
          "layerRef": "layer-001",
          "visible": true,
          "locked": false,
          "wireframe": false,
          "intersectionGroup": 1
        },
        {
          "layerRef": "layer-002",
          "visible": false,
          "locked": true,
          "wireframe": true,
          "intersectionGroup": 0
        }
      ]
    }
  ]
}
"#
    );
    assert!(read(&fixture, "id-counters.json").contains(r#""layer-combination": 1"#));
    // The Layers themselves stay as they are.
    assert!(!read(&fixture, "cad/layers.json").contains("layer-combination"));
}

#[test]
fn the_editor_has_name_and_a_table_of_layer_sichtbar_gesperrt_drahtmodell_verschneidungsgruppe() {
    let list = cad_attribute_parameter_list(CadAttributeKind::LayerCombination);

    let keys: Vec<&str> = list
        .iter()
        .map(|parameter| parameter.key.as_str())
        .collect();
    assert_eq!(keys, ["name", "layers"]);
    let ParameterKind::Table(columns) = &list[1].kind else {
        panic!("layers should be a table: {:?}", list[1].kind);
    };
    let columns: Vec<(&str, &str, &ParameterKind)> = columns
        .iter()
        .map(|column| (column.key.as_str(), column.label.as_str(), &column.kind))
        .collect();
    assert_eq!(
        columns,
        [
            (
                "layerRef",
                "Layer",
                &ParameterKind::CadAttribute(CadAttributeKind::Layer)
            ),
            ("visible", "Sichtbar", &ParameterKind::Switch),
            ("locked", "Gesperrt", &ParameterKind::Switch),
            ("wireframe", "Drahtmodell", &ParameterKind::Switch),
            (
                "intersectionGroup",
                "Verschneidungsgruppe",
                &ParameterKind::Integer
            ),
        ]
    );
    assert_eq!(list[1].label, "Layer");
}

#[test]
fn a_new_combination_starts_with_the_state_of_every_layer_and_reads_back_row_by_row() {
    let fixture = project_with_layers();
    let snapshot = load_project(fixture.path()).unwrap();

    let values = new_cad_attribute_values(&snapshot, CadAttributeKind::LayerCombination);

    // The standard values where a Layer has no field.
    assert_eq!(
        values,
        [
            name("Neue Layer-Kombination"),
            layers(&[
                ("layer-001", true, false, false, 1),
                ("layer-002", false, false, true, 0),
                ("layer-003", true, true, false, 1),
            ]),
        ]
    );

    let status = change(
        &fixture,
        vec![CadAttributeEdit::Create {
            kind: CadAttributeKind::LayerCombination,
            settings: values,
        }],
    );
    assert_eq!(status, ChangeStatus::Accepted);
    let snapshot = load_project(fixture.path()).unwrap();
    let combination = snapshot
        .cad_attributes()
        .iter()
        .find(|entry| entry.kind() == CadAttributeKind::LayerCombination)
        .expect("the combination should be saved");
    assert_eq!(combination.id(), "layer-combination-001");
    assert_eq!(combination.name(), "Neue Layer-Kombination");
    let Some(ParameterValue::Rows(rows)) = cad_attribute_values(combination)
        .into_iter()
        .find(|setting| setting.key == "layers")
        .and_then(|setting| setting.value)
    else {
        panic!("the combination should have its layers as rows");
    };
    // Each row as written, then its position (#168).
    let position = |position: f64| ParameterSetting {
        key: "row".to_string(),
        value: Some(ParameterValue::Number(position)),
    };
    let mut second = cells(("layer-002", false, false, true, 0));
    second.push(position(1.0));
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[1], second);
}

#[test]
fn renaming_changing_and_deleting_a_combination_go_through_attribute_aendern() {
    let fixture = project_with_layers();
    change(
        &fixture,
        vec![new_combination(
            "Baueingabe",
            &[("layer-001", true, false, false, 1)],
        )],
    );

    let changed = change(
        &fixture,
        vec![CadAttributeEdit::Change {
            id: "layer-combination-001".to_string(),
            settings: vec![
                name("Möblierung"),
                layers(&[("layer-002", true, false, false, 2)]),
            ],
        }],
    );

    assert_eq!(changed, ChangeStatus::Accepted);
    let text = read(&fixture, "cad/layer-combinations.json");
    assert!(text.contains(r#""name": "Möblierung""#), "{text}");
    assert!(text.contains(r#""layerRef": "layer-002""#), "{text}");
    assert!(!text.contains(r#""layerRef": "layer-001""#), "{text}");

    let deleted = change(
        &fixture,
        vec![CadAttributeEdit::Delete {
            id: "layer-combination-001".to_string(),
        }],
    );

    assert_eq!(deleted, ChangeStatus::Accepted);
    assert!(!read(&fixture, "cad/layer-combinations.json").contains("layer-combination-001"));
    // Its ID never comes back.
    change(&fixture, vec![new_combination("Neu", &[])]);
    assert!(read(&fixture, "cad/layer-combinations.json").contains("layer-combination-002"));
}

fn report(fixture: &ProjectFixture) -> ValidationReport {
    validate_project(&load_project(fixture.path()).unwrap())
}

fn messages(report: &ValidationReport, severity: ValidationSeverity) -> Vec<String> {
    report
        .diagnostics_of(severity)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect()
}

#[test]
fn a_project_without_cad_layer_combinations_json_has_no_combination_and_stays_valid() {
    let fixture = project_with_layers();

    let snapshot = load_project(fixture.path()).unwrap();

    assert!(!fixture.path().join("cad/layer-combinations.json").exists());
    assert!(
        snapshot
            .cad_attributes()
            .iter()
            .all(|entry| entry.kind() != CadAttributeKind::LayerCombination)
    );
    assert!(report(&fixture).diagnostics().is_empty());
}

#[test]
fn a_layer_named_twice_or_a_row_that_does_not_fit_is_a_validation_error() {
    let fixture = project_with_layers();
    fixture.write(
        "cad/layer-combinations.json",
        r#"{
  "recordSchemaVersion": 1,
  "entries": [
    {
      "id": "layer-combination-001",
      "name": "Doppelt",
      "layers": [
        { "layerRef": "layer-001", "visible": true, "locked": false, "wireframe": false, "intersectionGroup": 1 },
        { "layerRef": "layer-002", "visible": true, "locked": false, "wireframe": false, "intersectionGroup": 1 },
        { "layerRef": "layer-001", "visible": false, "locked": false, "wireframe": false, "intersectionGroup": 1 }
      ]
    },
    {
      "id": "layer-combination-002",
      "name": "Falsch",
      "layers": [
        { "visible": "ja", "wireframe": false, "intersectionGroup": -1 },
        { "layerRef": 7, "visible": true, "locked": true, "wireframe": false, "intersectionGroup": 1.5 }
      ]
    },
    { "id": "layer-combination-003", "name": "Ohne Layer" }
  ]
}
"#,
    );

    let report = report(&fixture);

    assert_eq!(
        messages(&report, ValidationSeverity::Error),
        [
            "Layer Combination layer-combination-001 layer 3 layerRef names Layer layer-001 a \
             second time",
            "Layer Combination layer-combination-002 layer 1 layerRef must be the ID of a Layer",
            "Layer Combination layer-combination-002 layer 1 visible must be true or false",
            "Layer Combination layer-combination-002 layer 1 locked must be true or false",
            "Layer Combination layer-combination-002 layer 1 intersectionGroup must be a whole \
             number of at least 0",
            "Layer Combination layer-combination-002 layer 2 layerRef must be the ID of a Layer",
            "Layer Combination layer-combination-002 layer 2 intersectionGroup must be a whole \
             number of at least 0",
            "Layer Combination layer-combination-003 layers must be a list of Layers",
        ]
    );
    let first = report
        .diagnostics_of(ValidationSeverity::Error)
        .next()
        .unwrap();
    assert_eq!(first.project_entity_id(), Some("layer-combination-001"));

    // Saving a Layer twice is blocked and writes nothing.
    let fixture = project_with_layers();
    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::ChangeCadAttributes(vec![new_combination(
            "Doppelt",
            &[
                ("layer-003", true, false, false, 1),
                ("layer-003", false, false, false, 1),
            ],
        )]),
    )
    .unwrap();
    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert_eq!(
        messages(outcome.report(), ValidationSeverity::Error),
        [
            "Layer Combination layer-combination-001 layer 2 layerRef names Layer layer-003 a \
          second time"
        ]
    );
    assert!(!fixture.path().join("cad/layer-combinations.json").exists());
}

#[test]
fn a_layer_only_a_combination_names_can_be_deleted_and_the_combination_stays_valid_with_a_warning()
{
    let fixture = project_with_layers();
    change(
        &fixture,
        vec![new_combination(
            "Baueingabe",
            &[
                ("layer-002", true, false, false, 1),
                ("layer-003", false, false, false, 1),
            ],
        )],
    );
    // Naming a Layer is no use of it.
    let usages = cad_attribute_usages(&load_project(fixture.path()).unwrap());
    assert_eq!(usages.get("layer-002"), None);
    assert_eq!(usages.get("layer-001"), Some(&1));

    let deleted = change(
        &fixture,
        vec![CadAttributeEdit::Delete {
            id: "layer-002".to_string(),
        }],
    );

    assert_eq!(deleted, ChangeStatus::Accepted);
    let report = report(&fixture);
    assert!(report.is_success(), "{:?}", report.diagnostics());
    assert_eq!(
        messages(&report, ValidationSeverity::Warning),
        [
            "Layer Combination layer-combination-001 layer 1 layerRef references missing Layer \
          layer-002"
        ]
    );
    let warning = report
        .diagnostics_of(ValidationSeverity::Warning)
        .next()
        .unwrap();
    assert_eq!(warning.project_entity_id(), Some("layer-combination-001"));
    // The combination keeps the row of the missing Layer.
    assert!(read(&fixture, "cad/layer-combinations.json").contains(r#""layerRef": "layer-002""#));
}
