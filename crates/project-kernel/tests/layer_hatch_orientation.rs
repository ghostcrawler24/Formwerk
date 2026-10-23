//! Orientation of the cut hatch per layer of an Assembly at Seam A (ADR 0001, #195): the
//! table „Schichten“ has the optional column `hatchOrientation` (`global` or `element`,
//! missing = `global`), checked like the wall's field. The wall's `hatchOrientation` applies
//! only with thickness (correction of 23.10.2026): at a wall with Assembly each layer has its
//! own, a field of the wall is ignored and goes on switching to an Assembly; the typed wall
//! parameters carry the orientation resolved per layer.

use project_kernel::{
    CadAttributeEdit, CadAttributeKind, ChangeStatus, HatchFrame, HatchOrientation, ParameterKind,
    ParameterOption, ParameterSetting, ParameterValue, ProjectChange, ProjectKernelError,
    ProjectSnapshot, apply_change, cad_attribute_parameter_list, cad_attribute_values,
    create_project, derive_wall_parameters, load_project, object_parameters, parameter_list,
    validate_project,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WALL_001: &str = "objects/wall-001/object.json";

/// A new project in a fresh folder, with the standard set.
fn new_project() -> ProjectFixture {
    let fixture = ProjectFixture::empty_folder("Musterhaus");
    create_project(fixture.path()).unwrap();
    fixture
}

fn read_json(fixture: &ProjectFixture, path: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(fixture.path().join(path)).unwrap()).unwrap()
}

fn set(key: &str, value: ParameterValue) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(value),
    }
}

fn empty(key: &str) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: None,
    }
}

fn text(text: &str) -> ParameterValue {
    ParameterValue::Text(text.to_string())
}

/// Applies `edit` to the layers of the Assembly `id` in `fixture`.
fn edit_layers(fixture: &ProjectFixture, id: &str, edit: impl FnOnce(&mut Vec<Value>)) {
    let mut json = read_json(fixture, "cad/assemblies.json");
    let entry = json["entries"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|entry| entry["id"] == id)
        .unwrap();
    edit(entry["layers"].as_array_mut().unwrap());
    fixture.write(
        "cad/assemblies.json",
        serde_json::to_string_pretty(&json).unwrap() + "\n",
    );
}

/// `wall-001` from (1, 2) to (4, 6) on the Layer `layer-001` with `parameters`.
fn write_wall(fixture: &ProjectFixture, parameters: Value) {
    let record = json!({
        "id": "wall-001",
        "recordSchemaVersion": 1,
        "type": "wall",
        "role": "block",
        "name": "Wand",
        "layerRef": "layer-001",
        "references": { "baseStorey": "storey-ground" },
        "placement": {
            "coordinateFrame": "project",
            "axis": [[1.0, 2.0, 0.0], [4.0, 6.0, 0.0]]
        },
        "parameters": parameters
    });
    fixture.write(
        WALL_001,
        serde_json::to_string_pretty(&record).unwrap() + "\n",
    );
}

/// The orientation of each layer of wall-001 in the typed wall parameters.
fn layer_orientations(snapshot: &ProjectSnapshot) -> Vec<HatchOrientation> {
    derive_wall_parameters(snapshot)
        .iter()
        .find(|wall| wall.entity_id() == "wall-001")
        .expect("the wall has parameters")
        .layers()
        .iter()
        .map(|layer| layer.hatch_orientation())
        .collect()
}

/// The messages of the Validation Errors of `snapshot`.
fn errors(snapshot: &ProjectSnapshot) -> Vec<String> {
    validate_project(snapshot)
        .diagnostics_of(project_kernel::ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect()
}

/// The value of `hatchOrientation` in the settings of wall-001.
fn setting_of(snapshot: &ProjectSnapshot) -> Option<ParameterValue> {
    object_parameters(snapshot, "wall-001")
        .expect("the wall has values")
        .into_iter()
        .find(|setting| setting.key == "hatchOrientation")
        .and_then(|setting| setting.value)
}

#[test]
fn a_layer_of_an_assembly_has_the_optional_orientation_of_its_cut_hatch_after_its_lines() {
    let assembly = cad_attribute_parameter_list(CadAttributeKind::Assembly);
    let ParameterKind::Table(columns) = &assembly[1].kind else {
        panic!("the layers of an Assembly are a table");
    };
    let column = columns.last().expect("the table has columns");
    assert_eq!(
        (
            column.key.as_str(),
            column.label.as_str(),
            &column.kind,
            column.optional
        ),
        (
            "hatchOrientation",
            "Ausrichtung der Schnittschraffur",
            &ParameterKind::Choice(vec![
                ParameterOption::new("global", "Global"),
                ParameterOption::new("element", "Am Element"),
            ]),
            true
        ),
        "after the end lines (#180), empty for global"
    );
    let fixture = new_project();
    let snapshot = load_project(fixture.path()).unwrap();
    let entry = snapshot
        .cad_attributes()
        .iter()
        .find(|entry| entry.id() == "assembly-002")
        .unwrap();
    let Some(ParameterValue::Rows(rows)) = cad_attribute_values(entry)
        .into_iter()
        .find(|setting| setting.key == "layers")
        .and_then(|setting| setting.value)
    else {
        panic!("the layers are rows");
    };
    let mut rows: Vec<Vec<ParameterSetting>> = rows
        .into_iter()
        .map(|row| {
            assert_eq!(
                row[row.len() - 2],
                empty("hatchOrientation"),
                "an old layer has none"
            );
            row
        })
        .collect();
    rows[0].retain(|cell| cell.key != "hatchOrientation");
    rows[0].push(set("hatchOrientation", text("element")));
    rows[1].retain(|cell| cell.key != "hatchOrientation");
    rows[1].push(set("hatchOrientation", text("global")));

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::ChangeCadAttributes(vec![CadAttributeEdit::Change {
            id: "assembly-002".to_string(),
            settings: vec![set("layers", ParameterValue::Rows(rows))],
        }]),
    )
    .unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    let layers = read_json(&fixture, "cad/assemblies.json")["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["id"] == "assembly-002")
        .unwrap()["layers"]
        .clone();
    let orientations: Vec<&Value> = layers
        .as_array()
        .unwrap()
        .iter()
        .map(|layer| &layer["hatchOrientation"])
        .collect();
    assert_eq!(
        orientations,
        [&json!("element"), &json!("global"), &Value::Null],
        "an empty cell writes no field"
    );
}

#[test]
fn an_orientation_of_a_layer_other_than_global_or_element_is_a_validation_error() {
    let fixture = new_project();
    edit_layers(&fixture, "assembly-002", |layers| {
        layers[0]["hatchOrientation"] = json!("element");
        layers[2]["hatchOrientation"] = json!("global");
    });
    assert_eq!(
        errors(&load_project(fixture.path()).unwrap()),
        Vec::<String>::new()
    );

    edit_layers(&fixture, "assembly-002", |layers| {
        layers[0]["hatchOrientation"] = json!("diagonal");
        layers[2]["hatchOrientation"] = json!(1);
    });

    assert_eq!(
        errors(&load_project(fixture.path()).unwrap()),
        [
            "Assembly assembly-002 layer 1 hatchOrientation must be global or element",
            "Assembly assembly-002 layer 3 hatchOrientation must be global or element",
        ]
    );
}

#[test]
fn a_wall_with_assembly_takes_the_orientation_of_each_layer_and_ignores_a_field_of_its_own() {
    let fixture = new_project();
    edit_layers(&fixture, "assembly-002", |layers| {
        layers[0]["hatchOrientation"] = json!("element");
        layers[1]["hatchOrientation"] = json!("global");
    });
    // A field left from before the correction of 23.10.2026 (#195) counts for nothing.
    write_wall(
        &fixture,
        json!({ "height": 2.8, "assemblyRef": "assembly-002", "hatchOrientation": "element" }),
    );
    let snapshot = load_project(fixture.path()).unwrap();

    assert_eq!(errors(&snapshot), Vec::<String>::new());
    assert_eq!(
        layer_orientations(&snapshot),
        [
            HatchOrientation::Element,
            HatchOrientation::Global,
            HatchOrientation::Global
        ],
        "each layer its own, global without one"
    );
    let wall = derive_wall_parameters(&snapshot)
        .into_iter()
        .find(|wall| wall.entity_id() == "wall-001")
        .unwrap();
    // From (1, 2) along (0.6, 0.8).
    assert_eq!(
        wall.hatch_frame(0),
        HatchFrame {
            origin: [1.0, 2.0],
            x_axis: [0.6, 0.8],
            y_axis: [-0.8, 0.6],
        }
    );
    assert_eq!(
        wall.hatch_frame(1),
        HatchFrame {
            origin: [0.0, 0.0],
            x_axis: [1.0, 0.0],
            y_axis: [0.0, 1.0],
        }
    );
    assert_eq!(
        setting_of(&snapshot),
        Some(text("global")),
        "its own field is ignored: the standard, ready for a switch to thickness"
    );

    let error = apply_change(
        fixture.path(),
        &ProjectChange::ChangeObjectParameters {
            entity_ids: vec!["wall-001".to_string()],
            settings: vec![set("hatchOrientation", text("element"))],
        },
    )
    .unwrap_err();

    assert!(
        matches!(&error, ProjectKernelError::InvalidChange { reason }
            if reason == "hatchOrientation does not apply to wall-001 with structure assembly"),
        "only the Assembly's layers are set: {error}"
    );
}

#[test]
fn the_field_of_the_wall_applies_only_with_thickness() {
    let list = parameter_list("wall").unwrap();
    let orientation = list
        .iter()
        .find(|parameter| parameter.key == "hatchOrientation")
        .unwrap();
    let material = list
        .iter()
        .find(|parameter| parameter.key == "materialRef")
        .unwrap();

    assert!(!orientation.optional, "global without the field");
    assert_eq!(
        orientation.condition, material.condition,
        "like the Building Material: only with thickness"
    );

    let fixture = new_project();
    write_wall(
        &fixture,
        json!({ "height": 2.8, "thickness": 0.24, "materialRef": "material-002" }),
    );
    let snapshot = load_project(fixture.path()).unwrap();
    assert_eq!(
        setting_of(&snapshot),
        Some(text("global")),
        "a wall with direct thickness shows global without the field, as before"
    );
    assert_eq!(layer_orientations(&snapshot), [HatchOrientation::Global]);
}

#[test]
fn switching_a_wall_to_an_assembly_removes_its_orientation() {
    let fixture = new_project();
    write_wall(
        &fixture,
        json!({
            "height": 2.8,
            "thickness": 0.24,
            "materialRef": "material-002",
            "hatchOrientation": "element"
        }),
    );

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::ChangeObjectParameters {
            entity_ids: vec!["wall-001".to_string()],
            settings: vec![
                set("structure", text("assembly")),
                set("assemblyRef", text("assembly-002")),
            ],
        },
    )
    .unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    assert_eq!(
        read_json(&fixture, WALL_001)["parameters"],
        json!({ "height": 2.8, "assemblyRef": "assembly-002" }),
        "like the Building Material"
    );
}

#[test]
fn a_project_of_m3_4_without_the_fields_stays_valid_and_global() {
    let folder = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/valid-thickness-rules");
    let before = std::fs::read_to_string(folder.join("cad/assemblies.json")).unwrap();
    let snapshot = load_project(&folder).unwrap();

    assert_eq!(errors(&snapshot), Vec::<String>::new());
    let wall = derive_wall_parameters(&snapshot)
        .into_iter()
        .find(|wall| wall.entity_id() == "wall-assembly-001")
        .unwrap();
    assert!(
        wall.layers()
            .iter()
            .all(|layer| layer.hatch_orientation() == HatchOrientation::Global)
    );
    assert_eq!(
        std::fs::read_to_string(folder.join("cad/assemblies.json")).unwrap(),
        before
    );
}
