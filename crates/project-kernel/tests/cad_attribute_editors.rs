//! The parameter lists of Pen Sets, Hatch Patterns, Surfaces, Building Materials and
//! Assemblies and „Attribute ändern“ with them, at Seam A (ADR 0001): the fields of #61,
//! lists of rows (pens, line families, layers of an Assembly) and the values the kernel
//! blocks with its Validation Errors.

use std::path::Path;

use project_kernel::{
    CadAttributeEdit, CadAttributeKind, ChangeStatus, ParameterKind, ParameterSetting,
    ParameterValue, ProjectChange, apply_change, cad_attribute_parameter_list,
    cad_attribute_values, create_project, load_project,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// A new project with the standard set of CAD Attributes.
fn new_project() -> ProjectFixture {
    let fixture = ProjectFixture::empty_folder("Musterhaus");
    create_project(fixture.path()).unwrap();
    fixture
}

fn entry(root: &Path, path: &str, id: &str) -> Value {
    let json: Value =
        serde_json::from_str(&std::fs::read_to_string(root.join(path)).unwrap()).unwrap();
    json["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["id"] == id)
        .cloned()
        .unwrap_or(Value::Null)
}

fn set(key: &str, value: ParameterValue) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(value),
    }
}

fn none(key: &str) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: None,
    }
}

fn number(value: f64) -> ParameterValue {
    ParameterValue::Number(value)
}

fn text(value: &str) -> ParameterValue {
    ParameterValue::Text(value.to_string())
}

fn rows(rows: Vec<Vec<ParameterSetting>>) -> ParameterValue {
    ParameterValue::Rows(rows)
}

fn change(id: &str, settings: Vec<ParameterSetting>) -> ProjectChange {
    ProjectChange::ChangeCadAttributes(vec![CadAttributeEdit::Change {
        id: id.to_string(),
        settings,
    }])
}

/// The messages of the errors that block `outcome`.
fn messages(outcome: &project_kernel::ChangeOutcome) -> Vec<String> {
    outcome
        .report()
        .diagnostics()
        .iter()
        .map(|diagnostic| diagnostic.message().to_string())
        .collect()
}

fn keys(kind: CadAttributeKind) -> Vec<String> {
    cad_attribute_parameter_list(kind)
        .into_iter()
        .map(|parameter| parameter.key)
        .collect()
}

#[test]
fn every_kind_lists_the_fields_of_its_entries() {
    assert_eq!(keys(CadAttributeKind::PenSet), ["name", "pens"]);
    assert_eq!(
        keys(CadAttributeKind::HatchPattern),
        [
            "name",
            "kind",
            "lines",
            "scale",
            "foregroundPen",
            "backgroundPen",
            "opacity"
        ]
    );
    assert_eq!(
        keys(CadAttributeKind::Surface),
        [
            "name",
            "color",
            "texture",
            "textureSize.0",
            "textureSize.1",
            "roughness",
            "metalness",
            "transparency"
        ]
    );
    assert_eq!(
        keys(CadAttributeKind::BuildingMaterial),
        [
            "name",
            "cutHatchRef",
            "cutForegroundPen",
            "cutBackgroundPen",
            "surfaceRef",
            "priority",
            "physical.conductivity",
            "physical.density",
            "physical.heatCapacity"
        ]
    );
    assert_eq!(keys(CadAttributeKind::Assembly), ["name", "layers"]);

    let assembly = cad_attribute_parameter_list(CadAttributeKind::Assembly);
    let ParameterKind::Table(columns) = &assembly[1].kind else {
        panic!(
            "the layers of an Assembly are a table: {:?}",
            assembly[1].kind
        );
    };
    let columns: Vec<(&str, &ParameterKind)> = columns
        .iter()
        .map(|column| (column.key.as_str(), &column.kind))
        .collect();
    assert_eq!(
        columns,
        [
            (
                "materialRef",
                &ParameterKind::CadAttribute(CadAttributeKind::BuildingMaterial)
            ),
            ("thickness", &ParameterKind::Length),
            ("core", &ParameterKind::Switch),
        ]
    );
    let priority = cad_attribute_parameter_list(CadAttributeKind::BuildingMaterial)
        .into_iter()
        .find(|parameter| parameter.key == "priority")
        .unwrap();
    assert_eq!(priority.kind, ParameterKind::Integer);
    assert_eq!(priority.max.map(|bound| bound.value), Some(999.0));
}

#[test]
fn the_values_of_an_assembly_hold_its_layers_as_rows() {
    let fixture = new_project();
    let snapshot = load_project(fixture.path()).unwrap();
    let inner = snapshot
        .cad_attributes()
        .iter()
        .find(|entry| entry.id() == "assembly-002")
        .unwrap();

    let layer = |material: &str, thickness: f64, core: bool| {
        vec![
            set("materialRef", text(material)),
            set("thickness", number(thickness)),
            set("core", ParameterValue::Switch(core)),
        ]
    };
    assert_eq!(
        cad_attribute_values(inner),
        [
            set("name", text("Innenwand")),
            set(
                "layers",
                rows(vec![
                    layer("material-004", 0.01, false),
                    layer("material-002", 0.115, true),
                    layer("material-004", 0.01, false),
                ])
            ),
        ]
    );
}

#[test]
fn a_building_material_gets_its_cut_surface_priority_and_physical_values() {
    let fixture = new_project();

    let outcome = apply_change(
        fixture.path(),
        &change(
            "material-002",
            vec![
                set("cutHatchRef", text("hatch-004")),
                set("cutForegroundPen", number(3.0)),
                none("cutBackgroundPen"),
                set("surfaceRef", text("surface-005")),
                set("priority", number(850.0)),
                none("physical.density"),
            ],
        ),
    )
    .unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        messages(&outcome)
    );
    assert_eq!(
        entry(
            fixture.path(),
            "cad/building-materials.json",
            "material-002"
        ),
        json!({
            "id": "material-002", "name": "Mauerwerk", "cutHatchRef": "hatch-004",
            "cutForegroundPen": 3, "cutBackgroundPen": null, "surfaceRef": "surface-005",
            "priority": 850,
            "physical": { "conductivity": 0.44, "heatCapacity": 1000.0 }
        })
    );
}

#[test]
fn a_priority_outside_0_to_999_is_blocked_with_the_kernels_message() {
    let fixture = new_project();

    let outcome = apply_change(
        fixture.path(),
        &change("material-001", vec![set("priority", number(1000.0))]),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert!(
        messages(&outcome).contains(
            &"Building Material material-001 priority must be an integer from 0 to 999".to_string()
        ),
        "{:?}",
        messages(&outcome)
    );
}

#[test]
fn the_layers_of_an_assembly_are_written_in_their_new_order() {
    let fixture = new_project();

    let outcome = apply_change(
        fixture.path(),
        &change(
            "assembly-002",
            vec![set(
                "layers",
                rows(vec![
                    vec![
                        set("materialRef", text("material-002")),
                        set("thickness", number(0.24)),
                        set("core", ParameterValue::Switch(true)),
                    ],
                    vec![
                        set("materialRef", text("material-004")),
                        set("thickness", number(0.015)),
                        set("core", ParameterValue::Switch(false)),
                    ],
                ]),
            )],
        ),
    )
    .unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        messages(&outcome)
    );
    assert_eq!(
        entry(fixture.path(), "cad/assemblies.json", "assembly-002")["layers"],
        json!([
            { "materialRef": "material-002", "thickness": 0.24, "core": true },
            { "materialRef": "material-004", "thickness": 0.015, "core": false }
        ])
    );
}

#[test]
fn an_assembly_without_a_layer_is_blocked() {
    let fixture = new_project();

    let outcome = apply_change(
        fixture.path(),
        &change("assembly-001", vec![set("layers", rows(vec![]))]),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert!(
        messages(&outcome)
            .contains(&"Assembly assembly-001 layers must contain at least one layer".to_string()),
        "{:?}",
        messages(&outcome)
    );
}

#[test]
fn a_pen_number_used_twice_is_blocked() {
    let fixture = new_project();
    let pen = |number: f64, color: &str, width: f64| {
        vec![
            set("number", ParameterValue::Number(number)),
            set("color", text(color)),
            set("width", ParameterValue::Number(width)),
        ]
    };

    let blocked = apply_change(
        fixture.path(),
        &change(
            "pen-set-001",
            vec![set(
                "pens",
                rows(vec![pen(1.0, "#000000", 0.13), pen(1.0, "#ff0000", 0.5)]),
            )],
        ),
    )
    .unwrap();

    assert_eq!(blocked.status(), ChangeStatus::Blocked);
    assert!(
        messages(&blocked).contains(&"Pen Set pen-set-001 pen number 1 is used twice".to_string()),
        "{:?}",
        messages(&blocked)
    );
}

#[test]
fn a_pen_gets_a_new_color_and_width() {
    let fixture = new_project();
    let snapshot = load_project(fixture.path()).unwrap();
    let pen_set = snapshot
        .cad_attributes()
        .iter()
        .find(|entry| entry.id() == "pen-set-001")
        .unwrap();
    let Some(ParameterValue::Rows(mut pens)) = cad_attribute_values(pen_set)[1].value.clone()
    else {
        panic!("pens are rows");
    };
    pens[2] = vec![
        set("number", number(3.0)),
        set("color", text("#ff0000")),
        set("width", number(0.3)),
    ];

    let outcome = apply_change(
        fixture.path(),
        &change("pen-set-001", vec![set("pens", rows(pens))]),
    )
    .unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        messages(&outcome)
    );
    assert_eq!(
        entry(fixture.path(), "cad/pen-sets.json", "pen-set-001")["pens"][2],
        json!({ "number": 3, "color": "#ff0000", "width": 0.3 })
    );
}

#[test]
fn a_hatch_pattern_becomes_lines_and_back_to_solid() {
    let fixture = new_project();

    let lines = apply_change(
        fixture.path(),
        &change(
            "hatch-001",
            vec![
                set("kind", text("lines")),
                set(
                    "lines",
                    rows(vec![vec![
                        set("angle", number(30.0)),
                        set("spacing", number(2.5)),
                        set("offset", number(0.0)),
                    ]]),
                ),
                set("scale", text("model")),
                set("backgroundPen", number(9.0)),
                set("opacity", number(50.0)),
            ],
        ),
    )
    .unwrap();
    assert_eq!(
        lines.status(),
        ChangeStatus::Accepted,
        "{:?}",
        messages(&lines)
    );
    assert_eq!(
        entry(fixture.path(), "cad/hatch-patterns.json", "hatch-001"),
        json!({
            "id": "hatch-001", "name": "Vollfläche schwarz", "kind": "lines", "scale": "model",
            "foregroundPen": 1, "backgroundPen": 9, "opacity": 50,
            "lines": [{ "angle": 30.0, "spacing": 2.5, "offset": 0.0 }]
        })
    );

    let solid = apply_change(
        fixture.path(),
        &change("hatch-001", vec![set("kind", text("solid"))]),
    )
    .unwrap();
    assert_eq!(
        solid.status(),
        ChangeStatus::Accepted,
        "{:?}",
        messages(&solid)
    );
    assert!(
        entry(fixture.path(), "cad/hatch-patterns.json", "hatch-001")
            .get("lines")
            .is_none()
    );
}

#[test]
fn a_surface_gets_a_supplied_texture_and_its_size() {
    let fixture = new_project();

    let outcome = apply_change(
        fixture.path(),
        &change(
            "surface-002",
            vec![
                set("color", text("#aa3311")),
                set("texture", text("builtin:ziegel")),
                set("textureSize.0", number(0.25)),
                set("textureSize.1", number(0.125)),
                set("roughness", number(0.7)),
                set("transparency", number(0.1)),
            ],
        ),
    )
    .unwrap();
    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        messages(&outcome)
    );
    assert_eq!(
        entry(fixture.path(), "cad/surfaces.json", "surface-002"),
        json!({
            "id": "surface-002", "name": "Mauerwerk", "color": "#aa3311",
            "texture": "builtin:ziegel", "textureSize": [0.25, 0.125], "roughness": 0.7,
            "metalness": 0.0, "transparency": 0.1
        })
    );

    let without = apply_change(
        fixture.path(),
        &change("surface-002", vec![none("texture")]),
    )
    .unwrap();
    assert_eq!(
        without.status(),
        ChangeStatus::Accepted,
        "{:?}",
        messages(&without)
    );
    assert_eq!(
        entry(fixture.path(), "cad/surfaces.json", "surface-002")["texture"],
        Value::Null
    );
}

#[test]
fn new_entries_of_each_kind_start_valid() {
    let fixture = new_project();
    let snapshot = load_project(fixture.path()).unwrap();
    let edits = CadAttributeKind::ALL
        .into_iter()
        .map(|kind| CadAttributeEdit::Create {
            kind,
            settings: project_kernel::new_cad_attribute_values(&snapshot, kind),
        })
        .collect();

    let outcome = apply_change(fixture.path(), &ProjectChange::ChangeCadAttributes(edits)).unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        messages(&outcome)
    );
}
