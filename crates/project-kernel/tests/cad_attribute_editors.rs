//! The parameter lists of Pen Sets, Hatch Patterns, Surfaces, Building Materials and
//! Assemblies and „Attribute ändern“ with them, at Seam A (ADR 0001): the fields of #61,
//! lists of rows (pens, line families, layers of an Assembly) and the values the kernel
//! blocks with its Validation Errors.

use std::path::Path;

use project_kernel::{
    CadAttributeEdit, CadAttributeKind, ChangeStatus, ParameterKind, ParameterOption,
    ParameterSetting, ParameterValue, ProjectChange, TableGrid, apply_change,
    cad_attribute_parameter_list, cad_attribute_values, create_project, load_project,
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
            "opacity",
            "useWith.drafting",
            "useWith.cut",
            "useWith.cover"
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
            "textureAlpha",
            "roughness",
            "metalness",
            "transparency",
            "emission.color",
            "emission.strength"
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
            "physical.heatCapacity",
            "environmental.embodiedEnergy",
            "environmental.embodiedCarbon"
        ]
    );
    assert_eq!(
        keys(CadAttributeKind::Assembly),
        [
            "name",
            "layers",
            "useWith.wall",
            "useWith.slab",
            "useWith.roof"
        ]
    );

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
    // Then pens and Line Types of the boundary and end lines (#180, see layer_lines.rs).
    assert_eq!(
        columns[..3],
        [
            (
                "materialRef",
                &ParameterKind::CadAttribute(CadAttributeKind::BuildingMaterial)
            ),
            ("thickness", &ParameterKind::Length),
            (
                "kind",
                &ParameterKind::Choice(vec![
                    ParameterOption::new("core", "Kern"),
                    ParameterOption::new("other", "andere Schicht"),
                    ParameterOption::new("finish", "Endbearbeitung"),
                ])
            ),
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

    // Each row with its position after the columns (#168); without pens and Line Types of
    // its boundary and end lines (#180) and without orientation of its cut hatch (#195).
    let empty = |key: &str| ParameterSetting {
        key: key.to_string(),
        value: None,
    };
    let layer = |material: &str, thickness: f64, kind: &str, row: f64| {
        vec![
            set("materialRef", text(material)),
            set("thickness", number(thickness)),
            set("kind", text(kind)),
            empty("boundaryPen"),
            empty("boundaryLineTypeRef"),
            empty("endPen"),
            empty("endLineTypeRef"),
            empty("hatchOrientation"),
            set("row", number(row)),
        ]
    };
    assert_eq!(
        cad_attribute_values(inner),
        [
            set("name", text("Innenwand")),
            set(
                "layers",
                rows(vec![
                    layer("material-004", 0.01, "finish", 0.0),
                    layer("material-002", 0.115, "core", 1.0),
                    layer("material-004", 0.01, "finish", 2.0),
                ])
            ),
            set("useWith.wall", ParameterValue::Switch(true)),
            set("useWith.slab", ParameterValue::Switch(true)),
            set("useWith.roof", ParameterValue::Switch(true)),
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
fn a_building_material_gets_environmental_values_and_loses_them_when_left_empty() {
    let fixture = new_project();

    let outcome = apply_change(
        fixture.path(),
        &change(
            "material-001",
            vec![
                set("environmental.embodiedEnergy", number(1.2)),
                set("environmental.embodiedCarbon", number(0.15)),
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
    let beton = entry(
        fixture.path(),
        "cad/building-materials.json",
        "material-001",
    );
    assert_eq!(
        beton["environmental"],
        json!({ "embodiedEnergy": 1.2, "embodiedCarbon": 0.15 })
    );

    let outcome = apply_change(
        fixture.path(),
        &change(
            "material-001",
            vec![
                none("environmental.embodiedEnergy"),
                none("environmental.embodiedCarbon"),
            ],
        ),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    let beton = entry(
        fixture.path(),
        "cad/building-materials.json",
        "material-001",
    );
    assert_eq!(beton.get("environmental"), None, "{beton}");
}

#[test]
fn a_negative_environmental_value_is_blocked_with_the_kernels_message() {
    let fixture = new_project();

    let outcome = apply_change(
        fixture.path(),
        &change(
            "material-001",
            vec![set("environmental.embodiedCarbon", number(-0.5))],
        ),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert_eq!(
        messages(&outcome),
        [
            "Building Material material-001 environmental.embodiedCarbon must be a number of at least 0"
        ]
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
                        set("kind", text("core")),
                    ],
                    vec![
                        set("materialRef", text("material-004")),
                        set("thickness", number(0.015)),
                        set("kind", text("finish")),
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
            { "materialRef": "material-002", "thickness": 0.24, "kind": "core" },
            { "materialRef": "material-004", "thickness": 0.015, "kind": "finish" }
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

/// The value of the parameter `key` among `values`.
fn value_of<'v>(values: &'v [ParameterSetting], key: &str) -> Option<&'v ParameterValue> {
    values
        .iter()
        .find(|setting| setting.key == key)
        .and_then(|setting| setting.value.as_ref())
}

#[test]
fn a_surface_glows_and_takes_its_transparency_from_a_texture_with_alpha() {
    let list = cad_attribute_parameter_list(CadAttributeKind::Surface);
    let texture_alpha = list
        .iter()
        .find(|parameter| parameter.key == "textureAlpha")
        .unwrap();
    assert_eq!(texture_alpha.label, "Transparenz aus der Textur");
    assert_eq!(texture_alpha.kind, ParameterKind::Switch);
    let condition = texture_alpha.condition.as_ref().unwrap();
    assert_eq!(condition.key, "texture");
    assert!(
        !condition.holds(None) && condition.holds(Some(&text("builtin:lochblech"))),
        "the switch applies only with a texture"
    );
    let labels: Vec<(&str, &ParameterKind)> = list
        .iter()
        .filter(|parameter| parameter.key.starts_with("emission."))
        .map(|parameter| (parameter.label.as_str(), &parameter.kind))
        .collect();
    assert_eq!(
        labels,
        [
            ("Leuchtfarbe", &ParameterKind::Color),
            ("Leuchtstärke", &ParameterKind::Number)
        ]
    );
    let fixture = new_project();
    let snapshot = load_project(fixture.path()).unwrap();
    let beton = snapshot
        .cad_attributes()
        .iter()
        .find(|entry| entry.id() == "surface-001")
        .unwrap();
    let values = cad_attribute_values(beton);
    assert_eq!(
        value_of(&values, "textureAlpha"),
        Some(&ParameterValue::Switch(false)),
        "without the field the texture gives no transparency"
    );
    assert_eq!(value_of(&values, "emission.color"), None);
    assert_eq!(value_of(&values, "emission.strength"), None);

    let outcome = apply_change(
        fixture.path(),
        &change(
            "surface-001",
            vec![
                set("texture", text("builtin:lochblech")),
                set("textureAlpha", ParameterValue::Switch(true)),
                set("emission.color", text("#ffcc00")),
                set("emission.strength", number(2.5)),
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
        entry(fixture.path(), "cad/surfaces.json", "surface-001"),
        json!({
            "id": "surface-001", "name": "Beton", "color": "#a6a6a6",
            "texture": "builtin:lochblech", "textureSize": [1.0, 1.0], "roughness": 0.9,
            "metalness": 0.0, "transparency": 0.0, "textureAlpha": true,
            "emission": { "color": "#ffcc00", "strength": 2.5 }
        })
    );
    let snapshot = load_project(fixture.path()).unwrap();
    let values = cad_attribute_values(
        snapshot
            .cad_attributes()
            .iter()
            .find(|entry| entry.id() == "surface-001")
            .unwrap(),
    );
    assert_eq!(
        value_of(&values, "textureAlpha"),
        Some(&ParameterValue::Switch(true))
    );
    assert_eq!(value_of(&values, "emission.color"), Some(&text("#ffcc00")));
    assert_eq!(value_of(&values, "emission.strength"), Some(&number(2.5)));

    let dark = apply_change(
        fixture.path(),
        &change(
            "surface-001",
            vec![none("emission.color"), none("emission.strength")],
        ),
    )
    .unwrap();
    assert_eq!(
        dark.status(),
        ChangeStatus::Accepted,
        "{:?}",
        messages(&dark)
    );
    assert!(
        entry(fixture.path(), "cad/surfaces.json", "surface-001")
            .get("emission")
            .is_none(),
        "without colour and strength the Surface has no emission"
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

/// Changes the file `path` of the project at `root` with `edit`, as a newer Formwerk or a
/// text editor might, and gives back its JSON as written.
fn edit_file(root: &Path, path: &str, edit: impl FnOnce(&mut Value)) -> Value {
    let file = root.join(path);
    let mut json: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    edit(&mut json);
    std::fs::write(&file, record_text(&json)).unwrap();
    json
}

/// `json` in the format of a Project Record, with its fields in their order.
fn record_text(json: &Value) -> String {
    format!("{}\n", serde_json::to_string_pretty(json).unwrap())
}

/// The rows of the table `key` of the entry `id` of the project at `root`, as „Attribute
/// ändern“ gives them to an editor.
fn table(root: &Path, id: &str, key: &str) -> Vec<Vec<ParameterSetting>> {
    let snapshot = load_project(root).unwrap();
    let entry = snapshot
        .cad_attributes()
        .iter()
        .find(|entry| entry.id() == id)
        .unwrap();
    let value = cad_attribute_values(entry)
        .into_iter()
        .find(|setting| setting.key == key)
        .and_then(|setting| setting.value);
    let Some(ParameterValue::Rows(rows)) = value else {
        panic!("{key} of {id} should be rows: {value:?}");
    };
    rows
}

/// `row` with the cell `key` set to `value`, as an editor sends it.
fn with_cell(row: &[ParameterSetting], key: &str, value: ParameterValue) -> Vec<ParameterSetting> {
    row.iter()
        .map(|cell| {
            if cell.key == key {
                set(key, value.clone())
            } else {
                cell.clone()
            }
        })
        .collect()
}

#[test]
fn a_pen_keeps_a_field_that_is_no_column_when_its_colour_changes() {
    let fixture = new_project();
    let path = "cad/pen-sets.json";
    let before = edit_file(fixture.path(), path, |json| {
        json["entries"][0]["pens"][2] = json!({
            "number": 3, "future": { "pen": 3 }, "color": "#000000", "width": 0.25
        });
    });
    let mut pens = table(fixture.path(), "pen-set-001", "pens");
    pens[2] = with_cell(&pens[2], "color", text("#ff0000"));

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
    let mut expected = before;
    expected["entries"][0]["pens"][2]["color"] = json!("#ff0000");
    let written = std::fs::read_to_string(fixture.path().join(path)).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&written).unwrap(), expected);
    // Each pen on its line (#184), the fields in their order.
    assert!(
        written.contains(
            "\n        { \"number\": 3, \"future\": { \"pen\": 3 }, \"color\": \"#ff0000\", \"width\": 0.25 },\n"
        ),
        "{}",
        &written[..800]
    );
}

#[test]
fn a_layer_of_an_assembly_and_a_line_family_keep_their_fields_that_are_no_column() {
    let fixture = new_project();
    let assemblies = "cad/assemblies.json";
    let hatch_patterns = "cad/hatch-patterns.json";
    let assemblies_before = edit_file(fixture.path(), assemblies, |json| {
        json["entries"][1]["layers"][1] = json!({
            "materialRef": "material-002", "future": [1, 2], "thickness": 0.115, "kind": "core"
        });
    });
    let hatch_patterns_before = edit_file(fixture.path(), hatch_patterns, |json| {
        json["entries"][2]["lines"][0] = json!({
            "future": "Strichpunkt", "angle": 45.0, "spacing": 2.0, "offset": 0.0
        });
    });
    let mut layers = table(fixture.path(), "assembly-002", "layers");
    layers[1] = with_cell(&layers[1], "thickness", number(0.175));
    let mut lines = table(fixture.path(), "hatch-003", "lines");
    lines[0] = with_cell(&lines[0], "angle", number(30.0));

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::ChangeCadAttributes(vec![
            CadAttributeEdit::Change {
                id: "assembly-002".to_string(),
                settings: vec![set("layers", rows(layers))],
            },
            CadAttributeEdit::Change {
                id: "hatch-003".to_string(),
                settings: vec![set("lines", rows(lines))],
            },
        ]),
    )
    .unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        messages(&outcome)
    );
    let mut expected = assemblies_before;
    expected["entries"][1]["layers"][1]["thickness"] = json!(0.175);
    assert_eq!(
        std::fs::read_to_string(fixture.path().join(assemblies)).unwrap(),
        record_text(&expected)
    );
    let mut expected = hatch_patterns_before;
    expected["entries"][2]["lines"][0]["angle"] = json!(30.0);
    assert_eq!(
        std::fs::read_to_string(fixture.path().join(hatch_patterns)).unwrap(),
        record_text(&expected)
    );
}

#[test]
fn a_moved_row_takes_its_fields_along_a_new_one_has_none_and_a_removed_one_takes_them_away() {
    let fixture = new_project();
    let path = "cad/assemblies.json";
    let before = edit_file(fixture.path(), path, |json| {
        let layers = &mut json["entries"][0]["layers"];
        layers[0] = json!({
            "materialRef": "material-004", "thickness": 0.015, "kind": "finish",
            "future": { "pen": 3 }
        });
        layers[3] = json!({
            "materialRef": "material-004", "thickness": 0.01, "kind": "finish", "future": "weg"
        });
    });
    let mut layers = table(fixture.path(), "assembly-001", "layers");
    layers.swap(0, 1);
    layers.pop();
    layers.push(vec![
        set("materialRef", text("material-005")),
        set("thickness", number(0.02)),
        set("kind", text("other")),
    ]);

    let outcome = apply_change(
        fixture.path(),
        &change("assembly-001", vec![set("layers", rows(layers))]),
    )
    .unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        messages(&outcome)
    );
    let mut expected = before.clone();
    let layers = &before["entries"][0]["layers"];
    expected["entries"][0]["layers"] = json!([
        layers[1],
        layers[0],
        layers[2],
        { "materialRef": "material-005", "thickness": 0.02, "kind": "other" }
    ]);
    assert_eq!(
        std::fs::read_to_string(fixture.path().join(path)).unwrap(),
        record_text(&expected)
    );
}

#[test]
fn the_position_of_a_row_is_a_whole_number_from_0() {
    let fixture = new_project();
    let mut pens = table(fixture.path(), "pen-set-001", "pens");
    pens[0] = with_cell(&pens[0], "row", text("erste"));

    let error = apply_change(
        fixture.path(),
        &change("pen-set-001", vec![set("pens", rows(pens))]),
    )
    .unwrap_err();

    match error {
        project_kernel::ProjectKernelError::InvalidChange { reason } => assert_eq!(
            reason,
            "row of pens of a Pen Set takes the position of a row, a whole number from 0"
        ),
        other => panic!("expected an invalid change, got {other:?}"),
    }
}

// --- 255 pens with a description and the supplied Pen Sets (#184) ----------------------

#[test]
fn a_pen_has_a_description_that_may_stay_empty() {
    let pen_set = cad_attribute_parameter_list(CadAttributeKind::PenSet);
    let ParameterKind::Table(columns) = &pen_set[1].kind else {
        panic!("the pens of a Pen Set are a table: {:?}", pen_set[1].kind);
    };
    let columns: Vec<(&str, &ParameterKind, bool)> = columns
        .iter()
        .map(|column| (column.key.as_str(), &column.kind, column.optional))
        .collect();
    assert_eq!(
        columns,
        [
            ("number", &ParameterKind::Integer, false),
            ("color", &ParameterKind::Color, false),
            ("width", &ParameterKind::Number, false),
            ("description", &ParameterKind::Text, true),
        ]
    );
    let fixture = new_project();
    let mut pens = table(fixture.path(), "pen-set-001", "pens");
    assert_eq!(
        pens[4],
        [
            set("number", number(5.0)),
            set("color", text("#000000")),
            set("width", number(0.5)),
            set("description", text("Schnitt dick")),
            set("row", number(4.0)),
        ]
    );
    pens[4] = pens[4]
        .iter()
        .map(|cell| {
            if cell.key == "description" {
                none("description")
            } else {
                cell.clone()
            }
        })
        .collect();
    pens[5] = with_cell(&pens[5], "description", text("Schnitt Tragwerk"));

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
    let written = entry(fixture.path(), "cad/pen-sets.json", "pen-set-001");
    assert_eq!(
        written["pens"][4],
        json!({ "number": 5, "color": "#000000", "width": 0.5 })
    );
    assert_eq!(written["pens"][5]["description"], "Schnitt Tragwerk");
}

#[test]
fn a_new_pen_set_starts_from_one_of_the_supplied_ones() {
    let fixture = new_project();
    let supplied = project_kernel::supplied_cad_attribute_values(CadAttributeKind::PenSet);
    let names = supplied
        .iter()
        .map(|settings| settings[0].clone())
        .collect::<Vec<_>>();
    assert_eq!(
        names,
        [
            set("name", text("Standard")),
            set("name", text("Graustufen")),
            set("name", text("Entwurf")),
            set("name", text("Umbau")),
        ]
    );
    assert_eq!(
        project_kernel::supplied_cad_attribute_values(CadAttributeKind::Layer),
        Vec::<Vec<ParameterSetting>>::new()
    );

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::ChangeCadAttributes(
            supplied
                .into_iter()
                .map(|settings| CadAttributeEdit::Create {
                    kind: CadAttributeKind::PenSet,
                    settings,
                })
                .collect(),
        ),
    )
    .unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        messages(&outcome)
    );
    // Like the Pen Sets the new project got.
    for (new, supplied) in [
        ("pen-set-005", "pen-set-001"),
        ("pen-set-006", "pen-set-002"),
        ("pen-set-007", "pen-set-003"),
        ("pen-set-008", "pen-set-004"),
    ] {
        let new = entry(fixture.path(), "cad/pen-sets.json", new);
        let supplied = entry(fixture.path(), "cad/pen-sets.json", supplied);
        assert_eq!(new["name"], supplied["name"]);
        assert_eq!(new["pens"], supplied["pens"]);
    }
    // Only name and pens are copied: a Pen Set made from „Umbau“ colours by its pens (#327).
    let umbau = entry(fixture.path(), "cad/pen-sets.json", "pen-set-004");
    assert_eq!(umbau["colorBy"], "renovationStatus");
    let copy = entry(fixture.path(), "cad/pen-sets.json", "pen-set-008");
    assert_eq!(copy.get("colorBy"), None);
}

#[test]
fn the_last_pen_set_cannot_be_deleted() {
    let fixture = new_project();
    let delete = |id: &str| CadAttributeEdit::Delete { id: id.to_string() };

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::ChangeCadAttributes(vec![
            delete("pen-set-001"),
            delete("pen-set-002"),
            delete("pen-set-003"),
            delete("pen-set-004"),
        ]),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert_eq!(
        messages(&outcome),
        ["cad/pen-sets.json must contain at least one Pen Set"]
    );
}

// --- The grid of pens (#185) -------------------------------------------------------------

#[test]
fn the_pens_of_a_pen_set_are_fixed_rows_shown_as_a_grid() {
    let pen_set = cad_attribute_parameter_list(CadAttributeKind::PenSet);
    let pens = pen_set
        .iter()
        .find(|parameter| parameter.key == "pens")
        .unwrap();

    assert_eq!(
        pens.grid,
        Some(TableGrid {
            label: "number".to_string(),
            color: "color".to_string(),
            title: "description".to_string(),
        })
    );
    // Every other table keeps its rows to add, remove and move.
    for kind in CadAttributeKind::ALL {
        for parameter in cad_attribute_parameter_list(kind) {
            if parameter.key != "pens" {
                assert_eq!(parameter.grid, None, "{kind:?} {}", parameter.key);
            }
        }
    }
}

// --- The detail columns of the layers (#275) ---------------------------------------------

#[test]
fn the_line_and_hatch_columns_of_the_layers_are_detail_of_a_row_called_schicht() {
    let assembly = cad_attribute_parameter_list(CadAttributeKind::Assembly);
    let layers = assembly
        .iter()
        .find(|parameter| parameter.key == "layers")
        .unwrap();
    let ParameterKind::Table(columns) = &layers.kind else {
        panic!("layers is no table");
    };

    let detail: Vec<&str> = columns
        .iter()
        .filter(|column| column.detail)
        .map(|column| column.key.as_str())
        .collect();
    assert_eq!(
        detail,
        [
            "boundaryPen",
            "boundaryLineTypeRef",
            "endPen",
            "endLineTypeRef",
            "hatchOrientation",
        ]
    );
    assert_eq!(layers.row_label.as_deref(), Some("Schicht"));
    // No other parameter or column is detail, and no other table names its rows; a Window or
    // Door Type has the fields of the window or door, with their tables (#344).
    let types = [CadAttributeKind::WindowType, CadAttributeKind::DoorType];
    for kind in CadAttributeKind::ALL
        .into_iter()
        .filter(|kind| !types.contains(kind))
    {
        for parameter in cad_attribute_parameter_list(kind) {
            assert!(!parameter.detail, "{kind:?} {}", parameter.key);
            if let ParameterKind::Table(columns) = &parameter.kind {
                if parameter.key == "layers" && kind == CadAttributeKind::Assembly {
                    continue;
                }
                assert_eq!(parameter.row_label, None, "{kind:?} {}", parameter.key);
                for column in columns {
                    assert!(!column.detail, "{kind:?} {} {}", parameter.key, column.key);
                }
            } else {
                assert_eq!(parameter.row_label, None, "{kind:?} {}", parameter.key);
            }
        }
    }
}
