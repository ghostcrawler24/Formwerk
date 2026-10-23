//! Ordner der Layer (#174) at Seam A (ADR 0001): a Layer may name its `folder`, a path with
//! „/“ without empty parts, at the top without one; the Layer editor has the field
//! *Ordner*. Switching several Layers, as a folder of the Ebenen-Panel does, is one change
//! with a Change Entry per Layer.

use project_kernel::{
    CadAttributeEdit, CadAttributeKind, ChangeOperation, ChangeStatus, ParameterKind,
    ParameterSetting, ParameterValue, ProjectChange, ValidationSeverity, apply_change,
    cad_attribute_parameter_list, cad_attribute_values, load_project, new_cad_attribute_values,
    validate_project,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// `cad/layers.json` with the given entries.
fn write_layers(fixture: &ProjectFixture, layers: Value) {
    let file = json!({ "recordSchemaVersion": 1, "entries": layers });
    fixture.write(
        "cad/layers.json",
        serde_json::to_string_pretty(&file).unwrap(),
    );
}

/// The Validation Errors of the project that name a folder.
fn folder_errors(fixture: &ProjectFixture) -> Vec<String> {
    validate_project(&load_project(fixture.path()).unwrap())
        .diagnostics_of(ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message().to_string())
        .filter(|message| message.contains("folder"))
        .collect()
}

fn read(fixture: &ProjectFixture, path: &str) -> String {
    std::fs::read_to_string(fixture.path().join(path)).unwrap()
}

#[test]
fn a_folder_is_a_path_with_slashes_without_empty_parts_and_may_be_missing() {
    let fixture = ProjectFixture::new();
    // The Layer of an M3 project has no folder and stays valid.
    assert_eq!(folder_errors(&fixture), Vec::<String>::new());

    for valid in ["", "Tragwerk", "Tragwerk/Wände", "Möblierung/Küche/Geräte"] {
        write_layers(
            &fixture,
            json!([{ "id": "layer-001", "name": "Wand", "visible": true, "folder": valid }]),
        );
        assert_eq!(folder_errors(&fixture), Vec::<String>::new(), "{valid}");
    }
    for invalid in [
        json!("/Tragwerk"),
        json!("Tragwerk/"),
        json!("Tragwerk//Wände"),
        json!(" "),
        json!("Tragwerk/ /Wände"),
        json!(7),
        Value::Null,
    ] {
        write_layers(
            &fixture,
            json!([
                { "id": "layer-001", "name": "Wand", "visible": true },
                { "id": "layer-002", "name": "Stützen", "visible": true, "folder": invalid }
            ]),
        );
        assert_eq!(
            folder_errors(&fixture),
            [r#"Layer layer-002 folder must be a path like "Tragwerk/Wände""#],
            "{invalid}"
        );
    }
}

#[test]
fn the_layer_editor_has_the_field_ordner_empty_for_a_layer_at_the_top() {
    let list = cad_attribute_parameter_list(CadAttributeKind::Layer);
    let parameter = list
        .iter()
        .find(|parameter| parameter.key == "folder")
        .expect("a Layer should have a folder");
    assert_eq!(parameter.label, "Ordner");
    assert_eq!(parameter.kind, ParameterKind::Text);
    // Empty: at the top.
    assert!(parameter.optional);

    let fixture = ProjectFixture::new();
    write_layers(
        &fixture,
        json!([
            { "id": "layer-001", "name": "Wand", "visible": true },
            { "id": "layer-002", "name": "Stützen", "visible": true, "folder": "Tragwerk/Wände" }
        ]),
    );
    let snapshot = load_project(fixture.path()).unwrap();
    let folder = |settings: Vec<ParameterSetting>| {
        settings
            .into_iter()
            .find(|setting| setting.key == "folder")
            .and_then(|setting| setting.value)
    };
    assert_eq!(
        folder(new_cad_attribute_values(&snapshot, CadAttributeKind::Layer)),
        None
    );
    assert_eq!(
        folder(cad_attribute_values(&snapshot.cad_attributes()[0])),
        None
    );
    assert_eq!(
        folder(cad_attribute_values(&snapshot.cad_attributes()[1])),
        Some(ParameterValue::Text("Tragwerk/Wände".to_string()))
    );
}

#[test]
fn a_folder_is_written_at_the_layer_an_empty_one_takes_it_to_the_top_and_an_invalid_one_is_blocked()
{
    let fixture = ProjectFixture::new();
    let change = |value: Option<&str>| {
        apply_change(
            fixture.path(),
            &ProjectChange::ChangeCadAttributes(vec![CadAttributeEdit::Change {
                id: "layer-001".to_string(),
                settings: vec![ParameterSetting {
                    key: "folder".to_string(),
                    value: value.map(|path| ParameterValue::Text(path.to_string())),
                }],
            }]),
        )
        .unwrap()
    };

    let blocked = change(Some("Tragwerk//Wände"));
    assert_eq!(blocked.status(), ChangeStatus::Blocked);
    let accepted = change(Some("Tragwerk/Wände"));

    assert_eq!(accepted.status(), ChangeStatus::Accepted);
    assert_eq!(
        read(&fixture, "cad/layers.json"),
        r#"{
  "recordSchemaVersion": 1,
  "entries": [
    {
      "id": "layer-001",
      "name": "Wand",
      "visible": true,
      "folder": "Tragwerk/Wände"
    }
  ]
}
"#
    );

    assert_eq!(change(None).status(), ChangeStatus::Accepted);
    assert!(!read(&fixture, "cad/layers.json").contains("folder"));
}

#[test]
fn switching_several_layers_is_one_change_with_a_change_entry_per_layer() {
    let fixture = ProjectFixture::new();
    write_layers(
        &fixture,
        json!([
            { "id": "layer-001", "name": "Wand", "visible": true },
            { "id": "layer-002", "name": "Stützen", "visible": true, "folder": "Tragwerk" },
            { "id": "layer-003", "name": "Wände", "visible": true, "folder": "Tragwerk/Wände" }
        ]),
    );
    let hidden = |id: &str| CadAttributeEdit::Change {
        id: id.to_string(),
        settings: vec![ParameterSetting {
            key: "visible".to_string(),
            value: Some(ParameterValue::Switch(false)),
        }],
    };

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::ChangeCadAttributes(vec![hidden("layer-002"), hidden("layer-003")]),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    let entries: Vec<(&str, ChangeOperation)> = outcome
        .entries()
        .iter()
        .map(|entry| (entry.entity_id(), entry.operation()))
        .collect();
    assert_eq!(
        entries,
        [
            ("layer-002", ChangeOperation::Updated),
            ("layer-003", ChangeOperation::Updated)
        ]
    );
    // One file, one change: Rückgängig takes both back at once.
    let paths: Vec<String> = outcome
        .changed_records()
        .iter()
        .map(|record| record.path().to_string_lossy().replace('\\', "/"))
        .collect();
    assert_eq!(paths, ["cad/layers.json"]);
    let undone = apply_change(fixture.path(), outcome.undo().unwrap()).unwrap();
    assert_eq!(undone.status(), ChangeStatus::Accepted);
    assert!(!read(&fixture, "cad/layers.json").contains("false"));
}
