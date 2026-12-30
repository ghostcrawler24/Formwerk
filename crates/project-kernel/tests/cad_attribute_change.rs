//! „Attribute ändern“ (`ChangeCadAttributes`): creating, changing and deleting entries of
//! the CAD Attributes under `cad/` in one change, the parameter list of a kind, and how
//! often each entry is used, at Seam A (ADR 0001).

use project_kernel::{
    CadAttributeEdit, CadAttributeKind, ChangeStatus, ParameterKind, ParameterSetting,
    ParameterValue, ProjectChange, ProjectKernelError, apply_change, cad_attribute_parameter_list,
    cad_attribute_record_path, cad_attribute_usages, cad_attribute_values, load_project,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

fn read(fixture: &ProjectFixture, path: &str) -> String {
    std::fs::read_to_string(fixture.path().join(path)).unwrap()
}

fn set(key: &str, value: ParameterValue) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(value),
    }
}

fn name(name: &str) -> ParameterSetting {
    set("name", ParameterValue::Text(name.to_string()))
}

fn visible(visible: bool) -> ParameterSetting {
    set("visible", ParameterValue::Switch(visible))
}

fn change(edits: Vec<CadAttributeEdit>) -> ProjectChange {
    ProjectChange::ChangeCadAttributes(edits)
}

#[test]
fn a_layer_has_a_name_and_is_visible_or_not() {
    let list = cad_attribute_parameter_list(CadAttributeKind::Layer);

    let keys: Vec<(&str, &ParameterKind)> = list
        .iter()
        .map(|parameter| (parameter.key.as_str(), &parameter.kind))
        .collect();
    assert_eq!(
        keys,
        [
            ("name", &ParameterKind::Text),
            ("visible", &ParameterKind::Switch),
            ("wireframe", &ParameterKind::Switch),
            ("intersectionGroup", &ParameterKind::Integer),
            ("locked", &ParameterKind::Switch),
            ("folder", &ParameterKind::Text),
        ]
    );
}

#[test]
fn a_new_layer_gets_the_next_id_and_goes_to_the_end_of_its_file() {
    let fixture = ProjectFixture::new();

    let outcome = apply_change(
        fixture.path(),
        &change(vec![CadAttributeEdit::Create {
            kind: CadAttributeKind::Layer,
            settings: vec![name("Möbel"), visible(false)],
        }]),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(outcome.new_entity_ids(), ["layer-002"]);
    assert_eq!(
        read(&fixture, "cad/layers.json"),
        r#"{
  "recordSchemaVersion": 1,
  "entries": [
    {
      "id": "layer-001",
      "name": "Wand",
      "visible": true
    },
    {
      "id": "layer-002",
      "name": "Möbel",
      "visible": false
    }
  ]
}
"#
    );
    assert!(read(&fixture, "id-counters.json").contains(r#""layer": 2"#));
}

#[test]
fn creating_changing_and_deleting_in_one_change_writes_each_file_once() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "cad/layers.json",
        r#"{
  "recordSchemaVersion": 1,
  "entries": [
    { "id": "layer-001", "name": "Wand", "visible": true, "remark": "kept" },
    { "id": "layer-007", "name": "Alt", "visible": true }
  ]
}
"#,
    );

    let outcome = apply_change(
        fixture.path(),
        &change(vec![
            CadAttributeEdit::Change {
                id: "layer-001".to_string(),
                settings: vec![name("Wände"), visible(false)],
            },
            CadAttributeEdit::Delete {
                id: "layer-007".to_string(),
            },
            CadAttributeEdit::Create {
                kind: CadAttributeKind::Layer,
                settings: vec![name("Neu"), visible(true)],
            },
        ]),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    // IDs never come back: the deleted layer-007 is above the counter.
    assert_eq!(outcome.new_entity_ids(), ["layer-008"]);
    let paths: Vec<String> = outcome
        .changed_records()
        .iter()
        .map(|record| record.path().to_string_lossy().replace('\\', "/"))
        .collect();
    assert_eq!(paths, ["cad/layers.json", "id-counters.json"]);
    assert_eq!(
        read(&fixture, "cad/layers.json"),
        r#"{
  "recordSchemaVersion": 1,
  "entries": [
    {
      "id": "layer-001",
      "name": "Wände",
      "visible": false,
      "remark": "kept"
    },
    {
      "id": "layer-008",
      "name": "Neu",
      "visible": true
    }
  ]
}
"#
    );
}

#[test]
fn deleting_a_layer_in_use_is_blocked_and_leaves_the_files() {
    let fixture = ProjectFixture::new();
    let before = read(&fixture, "cad/layers.json");

    let outcome = apply_change(
        fixture.path(),
        &change(vec![CadAttributeEdit::Delete {
            id: "layer-001".to_string(),
        }]),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert!(
        outcome
            .report()
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.message()
                == "3D Object wall-001 layerRef references missing Layer layer-001"),
        "{:?}",
        outcome.report().diagnostics()
    );
    assert_eq!(read(&fixture, "cad/layers.json"), before);
}

#[test]
fn a_layer_without_a_name_is_blocked() {
    let fixture = ProjectFixture::new();

    let outcome = apply_change(
        fixture.path(),
        &change(vec![CadAttributeEdit::Create {
            kind: CadAttributeKind::Layer,
            settings: vec![visible(true)],
        }]),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
}

#[test]
fn unknown_ids_keys_and_values_of_the_wrong_kind_are_invalid_changes() {
    let fixture = ProjectFixture::new();
    for (edit, expected) in [
        (
            CadAttributeEdit::Change {
                id: "layer-099".to_string(),
                settings: vec![name("X")],
            },
            "layer-099 is no CAD Attribute of the project",
        ),
        (
            CadAttributeEdit::Delete {
                id: "wall-001".to_string(),
            },
            "wall-001 is no CAD Attribute of the project",
        ),
        (
            CadAttributeEdit::Create {
                kind: CadAttributeKind::Layer,
                settings: vec![name("X"), set("colour", ParameterValue::Number(1.0))],
            },
            "colour is no parameter of a Layer",
        ),
        (
            CadAttributeEdit::Change {
                id: "layer-001".to_string(),
                settings: vec![set("visible", ParameterValue::Number(1.0))],
            },
            "visible takes on or off",
        ),
    ] {
        let error = apply_change(fixture.path(), &change(vec![edit])).unwrap_err();

        match error {
            ProjectKernelError::InvalidChange { reason } => assert_eq!(reason, expected),
            other => panic!("expected an invalid change, got {other:?}"),
        }
    }
}

#[test]
fn undo_gives_every_file_its_text_back() {
    let fixture = ProjectFixture::new();
    let before = read(&fixture, "cad/layers.json");
    let outcome = apply_change(
        fixture.path(),
        &change(vec![CadAttributeEdit::Change {
            id: "layer-001".to_string(),
            settings: vec![visible(false)],
        }]),
    )
    .unwrap();

    apply_change(fixture.path(), outcome.undo().unwrap()).unwrap();

    assert_eq!(read(&fixture, "cad/layers.json"), before);
}

#[test]
fn the_values_of_an_entry_follow_its_parameter_list() {
    let fixture = ProjectFixture::new();
    let snapshot = load_project(fixture.path()).unwrap();
    let layer = &snapshot.cad_attributes()[0];

    assert_eq!(
        cad_attribute_values(layer),
        [
            name("Wand"),
            visible(true),
            // The standard set writes neither wireframe (#172), intersectionGroup (#173) nor
            // locked (#171): without them the Layer is solid, in group 1 and open, their
            // standards, which the editor shows.
            set("wireframe", ParameterValue::Switch(false)),
            set("intersectionGroup", ParameterValue::Number(1.0)),
            set("locked", ParameterValue::Switch(false)),
            // Nor a folder (#174): at the top, an empty field.
            ParameterSetting {
                key: "folder".to_string(),
                value: None
            }
        ]
    );
}

#[test]
fn usages_count_the_components_and_entries_that_reference_an_entry() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "cad/layers.json",
        r#"{
  "recordSchemaVersion": 1,
  "entries": [
    { "id": "layer-001", "name": "Wand", "visible": true },
    { "id": "layer-002", "name": "Leer", "visible": true }
  ]
}
"#,
    );
    let snapshot = load_project(fixture.path()).unwrap();

    let usages = cad_attribute_usages(&snapshot);

    assert_eq!(usages.get("layer-001"), Some(&1));
    assert_eq!(usages.get("layer-002"), None);
}

/// The Building Materials of the parts of windows, doors and their types (#611): each record and
/// each entry counts once, however many parts name the material.
#[test]
fn a_building_material_of_a_part_of_a_window_door_or_type_counts_as_used() {
    let fixture = ProjectFixture::new();
    let entries =
        |entries: Value| json!({ "recordSchemaVersion": 1, "entries": entries }).to_string();
    let material = |id: &str| json!({ "id": id, "name": id });
    fixture.write(
        "cad/building-materials.json",
        entries(json!([
            material("material-001"),
            material("material-002"),
            material("material-003")
        ])),
    );
    fixture.write(
        "cad/window-types.json",
        entries(json!([{
            "id": "window-type-001",
            "name": "Holz",
            "values": { "frame": { "materialRef": "material-001" } }
        }])),
    );
    let opening = |id: &str, kind: &str, parameters: Value| {
        fixture.write(
            &format!("objects/{id}/object.json"),
            json!({ "id": id, "recordSchemaVersion": 1, "type": kind, "parameters": parameters })
                .to_string(),
        );
    };
    opening(
        "window-001",
        "window",
        json!({
            "frame": { "materialRef": "material-001" },
            "glazing": { "materialRef": "material-001" }
        }),
    );
    opening(
        "door-001",
        "door",
        json!({ "leaf": { "materialRef": "material-002" } }),
    );

    let usages = cad_attribute_usages(&load_project(fixture.path()).unwrap());

    assert_eq!(usages.get("material-001"), Some(&2), "window and type");
    assert_eq!(usages.get("material-002"), Some(&1), "door");
    assert_eq!(usages.get("material-003"), None);
}

/// Where a parameter stands in the entry (#511): the values of a type below `values`.
#[test]
fn a_parameter_of_an_entry_has_its_path_in_the_record() {
    let path = cad_attribute_record_path;
    assert_eq!(
        path(CadAttributeKind::Layer, "name").as_deref(),
        Some("name")
    );
    assert_eq!(
        path(CadAttributeKind::WindowType, "frame.depth").as_deref(),
        Some("values.frame.depth")
    );
    assert_eq!(path(CadAttributeKind::Layer, "frame.depth"), None);
}
