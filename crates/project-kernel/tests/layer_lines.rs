//! Schichtlinien und Endlinien (#180): the pens and Line Types an Assembly gives the
//! boundaries between its layers and the ends of its layers, the override of the boundaries
//! at the wall, their validation and use counts, and the typed wall parameters that carry
//! them resolved, at Seam A (ADR 0001).

use project_kernel::{
    CadAttributeEdit, CadAttributeKind, ChangeStatus, ParameterGroup, ParameterKind,
    ParameterSetting, ParameterValue, ProjectChange, apply_change, cad_attribute_parameter_list,
    cad_attribute_usages, cad_attribute_values, create_project, derive_wall_parameters,
    load_project, object_parameters, parameter_list,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// A new project in a fresh folder, with the standard set.
fn new_project() -> ProjectFixture {
    let fixture = ProjectFixture::empty_folder("Musterhaus");
    create_project(fixture.path()).unwrap();
    // The supplied Umbau-Filters name „Gestrichelt“ too (#587); these tests count the uses of
    // the other records alone, as in a project without their file.
    std::fs::remove_file(fixture.path().join("cad/renovation-filters.json")).unwrap();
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

fn number(number: f64) -> ParameterValue {
    ParameterValue::Number(number)
}

/// The `layers` of the Assembly `id` of `cad/assemblies.json` as written.
fn assembly_layers(fixture: &ProjectFixture, id: &str) -> Value {
    read_json(fixture, "cad/assemblies.json")["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["id"] == id)
        .map(|entry| entry["layers"].clone())
        .unwrap_or(Value::Null)
}

// --- The table „Schichten“ --------------------------------------------------------------

#[test]
fn a_layer_of_an_assembly_has_pen_and_line_type_of_its_boundary_and_of_its_end_lines() {
    let assembly = cad_attribute_parameter_list(CadAttributeKind::Assembly);
    let ParameterKind::Table(columns) = &assembly[1].kind else {
        panic!("the layers of an Assembly are a table");
    };
    let columns: Vec<(&str, &str, &ParameterKind, bool)> = columns
        .iter()
        .map(|column| {
            (
                column.key.as_str(),
                column.label.as_str(),
                &column.kind,
                column.optional,
            )
        })
        .collect();
    let line_type = ParameterKind::CadAttribute(CadAttributeKind::LineType);
    assert_eq!(
        columns[3..7],
        [
            (
                "boundaryPen",
                "Stift der Schichtlinie",
                &ParameterKind::Pen,
                true
            ),
            (
                "boundaryLineTypeRef",
                "Linientyp der Schichtlinie",
                &line_type,
                true
            ),
            ("endPen", "Stift der Endlinie", &ParameterKind::Pen, true),
            ("endLineTypeRef", "Linientyp der Endlinie", &line_type, true),
        ],
        "after material, thickness and Schichtart, each optional"
    );
    let fixture = new_project();
    let layer = |material: &str, thickness: f64, kind: &str| {
        vec![
            set("materialRef", text(material)),
            set("thickness", number(thickness)),
            set("kind", text(kind)),
        ]
    };
    let mut plaster = layer("material-004", 0.01, "finish");
    plaster.extend([
        set("boundaryPen", number(3.0)),
        set("boundaryLineTypeRef", text("line-type-002")),
        set("endPen", number(4.0)),
        set("endLineTypeRef", text("line-type-003")),
    ]);
    let mut masonry = layer("material-002", 0.115, "core");
    masonry.extend([empty("boundaryPen"), empty("boundaryLineTypeRef")]);

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::ChangeCadAttributes(vec![CadAttributeEdit::Change {
            id: "assembly-002".to_string(),
            settings: vec![set(
                "layers",
                ParameterValue::Rows(vec![
                    plaster,
                    masonry,
                    layer("material-004", 0.01, "finish"),
                ]),
            )],
        }]),
    )
    .unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    assert_eq!(
        assembly_layers(&fixture, "assembly-002"),
        json!([
            {
                "materialRef": "material-004", "thickness": 0.01, "kind": "finish",
                "boundaryPen": 3, "boundaryLineTypeRef": "line-type-002",
                "endPen": 4, "endLineTypeRef": "line-type-003"
            },
            { "materialRef": "material-002", "thickness": 0.115, "kind": "core" },
            { "materialRef": "material-004", "thickness": 0.01, "kind": "finish" }
        ]),
        "pens as whole numbers; an empty cell writes no field"
    );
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
    assert_eq!(
        rows[0][3..],
        [
            set("boundaryPen", number(3.0)),
            set("boundaryLineTypeRef", text("line-type-002")),
            set("endPen", number(4.0)),
            set("endLineTypeRef", text("line-type-003")),
            empty("hatchOrientation"),
            set("row", number(0.0)),
        ]
    );
    assert_eq!(
        rows[1][3..],
        [
            empty("boundaryPen"),
            empty("boundaryLineTypeRef"),
            empty("endPen"),
            empty("endLineTypeRef"),
            empty("hatchOrientation"),
            set("row", number(1.0)),
        ],
        "an old layer has none: the wall's contour pen and solid"
    );
}

// --- Validation -------------------------------------------------------------------------

/// The messages of the Validation Errors of the project in `fixture`.
fn errors(fixture: &ProjectFixture) -> Vec<String> {
    project_kernel::validate_project(&load_project(fixture.path()).unwrap())
        .diagnostics_of(project_kernel::ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect()
}

/// Rewrites the record at `path` of `fixture` with `edit` applied to its JSON.
fn edit(fixture: &ProjectFixture, path: &str, edit: impl FnOnce(&mut Value)) {
    let mut json = read_json(fixture, path);
    edit(&mut json);
    fixture.write(path, serde_json::to_string_pretty(&json).unwrap() + "\n");
}

/// Applies `edit` to the layers of the Assembly `id` in `fixture`.
fn edit_layers(fixture: &ProjectFixture, id: &str, edit_layers: impl FnOnce(&mut Vec<Value>)) {
    edit(fixture, "cad/assemblies.json", |json| {
        let entry = json["entries"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|entry| entry["id"] == id)
            .unwrap();
        edit_layers(entry["layers"].as_array_mut().unwrap());
    });
}

/// `objects/wall-001/object.json`: a wall 4 m along x on the Layer `layer-001` with
/// `parameters`.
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
            "axis": [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]]
        },
        "parameters": parameters
    });
    fixture.write(
        "objects/wall-001/object.json",
        serde_json::to_string_pretty(&record).unwrap() + "\n",
    );
}

#[test]
fn the_lines_of_a_layer_have_pen_numbers_and_existing_line_types() {
    let fixture = new_project();
    edit_layers(&fixture, "assembly-002", |layers| {
        layers[0]["boundaryPen"] = json!(3);
        layers[0]["boundaryLineTypeRef"] = json!("line-type-002");
        layers[1]["endPen"] = json!(255);
        layers[1]["endLineTypeRef"] = json!("line-type-004");
    });
    assert_eq!(errors(&fixture), Vec::<String>::new());

    edit_layers(&fixture, "assembly-002", |layers| {
        layers[0]["boundaryPen"] = json!(0);
        layers[0]["boundaryLineTypeRef"] = json!("line-type-042");
        layers[1]["endPen"] = json!(2.5);
        layers[1]["endLineTypeRef"] = json!(4);
        // In the last layer the boundary does nothing, but it is checked all the same.
        layers[2]["boundaryPen"] = json!(256);
    });

    assert_eq!(
        errors(&fixture),
        [
            "Assembly assembly-002 layer 1 boundaryPen must be a pen number",
            "Assembly assembly-002 layer 1 boundaryLineTypeRef references missing Line Type line-type-042",
            "Assembly assembly-002 layer 2 endPen must be a pen number",
            "Assembly assembly-002 layer 2 endLineTypeRef must be the ID of a Line Type",
            "Assembly assembly-002 layer 3 boundaryPen must be a pen number",
        ]
    );
}

#[test]
fn the_wall_overrides_the_boundaries_with_a_pen_number_and_an_existing_line_type() {
    let fixture = new_project();
    write_wall(
        &fixture,
        json!({
            "height": 2.8, "assemblyRef": "assembly-002",
            "boundaryPen": 7, "boundaryLineTypeRef": "line-type-003"
        }),
    );
    assert_eq!(errors(&fixture), Vec::<String>::new());

    write_wall(
        &fixture,
        json!({
            "height": 2.8, "assemblyRef": "assembly-002",
            "boundaryPen": "7", "boundaryLineTypeRef": "line-type-042"
        }),
    );

    assert_eq!(
        errors(&fixture),
        [
            "wall wall-001 parameters.boundaryPen must be a pen number",
            "wall wall-001 parameters.boundaryLineTypeRef references missing Line Type line-type-042",
        ]
    );
}

// --- The wall ---------------------------------------------------------------------------

#[test]
fn the_wall_overrides_pen_and_line_type_of_all_boundaries_under_darstellung() {
    let display: Vec<(String, String, ParameterKind, bool)> = parameter_list("wall")
        .unwrap()
        .into_iter()
        .filter(|parameter| parameter.group == ParameterGroup::Display)
        .map(|parameter| {
            (
                parameter.key,
                parameter.label,
                parameter.kind,
                parameter.optional,
            )
        })
        .collect();
    assert_eq!(
        display[display.len() - 2..],
        [
            (
                "boundaryPen".to_string(),
                "Stift der Schichtlinien".to_string(),
                ParameterKind::Pen,
                true
            ),
            (
                "boundaryLineTypeRef".to_string(),
                "Linientyp der Schichtlinien".to_string(),
                ParameterKind::CadAttribute(CadAttributeKind::LineType),
                true
            ),
        ],
        "after the contour"
    );
    let fixture = new_project();
    write_wall(
        &fixture,
        json!({ "height": 2.8, "assemblyRef": "assembly-002" }),
    );
    let boundaries = |fixture: &ProjectFixture| {
        object_parameters(&load_project(fixture.path()).unwrap(), "wall-001")
            .unwrap()
            .into_iter()
            .filter(|setting| setting.key.starts_with("boundary"))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        boundaries(&fixture),
        [empty("boundaryPen"), empty("boundaryLineTypeRef")],
        "empty: from the Assembly"
    );

    let change = |settings: Vec<ParameterSetting>| {
        apply_change(
            fixture.path(),
            &ProjectChange::ChangeObjectParameters {
                entity_ids: vec!["wall-001".to_string()],
                settings,
            },
        )
        .unwrap()
    };
    let outcome = change(vec![
        set("boundaryPen", number(7.0)),
        set("boundaryLineTypeRef", text("line-type-003")),
    ]);

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    assert_eq!(
        read_json(&fixture, "objects/wall-001/object.json")["parameters"],
        json!({
            "height": 2.8, "assemblyRef": "assembly-002", "boundaryPen": 7,
            "boundaryLineTypeRef": "line-type-003"
        })
    );
    assert_eq!(
        boundaries(&fixture),
        [
            set("boundaryPen", number(7.0)),
            set("boundaryLineTypeRef", text("line-type-003"))
        ]
    );

    let outcome = change(vec![empty("boundaryPen"), empty("boundaryLineTypeRef")]);

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(
        read_json(&fixture, "objects/wall-001/object.json")["parameters"],
        json!({ "height": 2.8, "assemblyRef": "assembly-002" }),
        "empty again: from the Assembly"
    );
}

// --- The typed wall parameters ----------------------------------------------------------

/// Per layer of wall-001 its boundary to the next layer and its end lines, each pen and
/// Line Type, as the typed wall parameters resolve them.
#[allow(clippy::type_complexity)]
fn layer_lines(fixture: &ProjectFixture) -> Vec<((u32, Option<String>), (u32, Option<String>))> {
    let walls = derive_wall_parameters(&load_project(fixture.path()).unwrap());
    let wall = walls
        .iter()
        .find(|wall| wall.entity_id() == "wall-001")
        .unwrap();
    wall.layers()
        .iter()
        .map(|layer| {
            (
                (
                    layer.boundary_pen(),
                    layer.boundary_line_type().map(str::to_string),
                ),
                (layer.end_pen(), layer.end_line_type().map(str::to_string)),
            )
        })
        .collect()
}

fn line(pen: u32, line_type: Option<&str>) -> (u32, Option<String>) {
    (pen, line_type.map(str::to_string))
}

#[test]
fn without_pens_and_line_types_every_line_of_a_layer_is_solid_in_the_contour_pen() {
    let fixture = new_project();
    write_wall(
        &fixture,
        json!({ "height": 2.8, "assemblyRef": "assembly-002", "cutContourPen": 5 }),
    );

    assert_eq!(
        layer_lines(&fixture),
        vec![(line(5, None), line(5, None)); 3],
        "an Assembly from before looks as it did"
    );

    write_wall(&fixture, json!({ "height": 2.8, "thickness": 0.24 }));

    assert_eq!(
        layer_lines(&fixture),
        [(line(1, None), line(1, None))],
        "pen 1 without a contour pen; a wall with direct thickness has one layer"
    );
}

#[test]
fn each_layer_takes_the_pens_and_line_types_of_its_assembly_and_the_wall_overrides_the_boundaries()
{
    let fixture = new_project();
    edit_layers(&fixture, "assembly-002", |layers| {
        layers[0]["boundaryPen"] = json!(3);
        layers[0]["boundaryLineTypeRef"] = json!("line-type-002");
        layers[1]["endPen"] = json!(4);
        layers[1]["endLineTypeRef"] = json!("line-type-003");
        layers[2]["endLineTypeRef"] = json!("line-type-004");
    });
    write_wall(
        &fixture,
        json!({ "height": 2.8, "assemblyRef": "assembly-002", "cutContourPen": 5 }),
    );

    assert_eq!(
        layer_lines(&fixture),
        [
            (line(3, Some("line-type-002")), line(5, None)),
            (line(5, None), line(4, Some("line-type-003"))),
            (line(5, None), line(5, Some("line-type-004"))),
        ],
        "a missing pen is the contour pen, a missing Line Type solid"
    );

    write_wall(
        &fixture,
        json!({
            "height": 2.8, "assemblyRef": "assembly-002", "cutContourPen": 5,
            "boundaryPen": 7, "boundaryLineTypeRef": "line-type-004"
        }),
    );

    assert_eq!(
        layer_lines(&fixture),
        [
            (line(7, Some("line-type-004")), line(5, None)),
            (
                line(7, Some("line-type-004")),
                line(4, Some("line-type-003"))
            ),
            (
                line(7, Some("line-type-004")),
                line(5, Some("line-type-004"))
            ),
        ],
        "the wall's pen and Line Type for every boundary; the end lines stay"
    );

    write_wall(
        &fixture,
        json!({
            "height": 2.8, "assemblyRef": "assembly-002", "cutContourPen": 5, "boundaryPen": 7
        }),
    );

    assert_eq!(
        layer_lines(&fixture)
            .into_iter()
            .map(|(boundary, _)| boundary)
            .collect::<Vec<_>>(),
        [line(7, Some("line-type-002")), line(7, None), line(7, None)],
        "pen and Line Type override each on its own"
    );
}

// --- Use ----------------------------------------------------------------------------------

#[test]
fn a_line_type_of_an_assembly_or_of_the_boundaries_of_a_wall_is_counted_and_stays() {
    let fixture = new_project();
    edit_layers(&fixture, "assembly-001", |layers| {
        layers[0]["boundaryLineTypeRef"] = json!("line-type-002");
        layers[1]["boundaryLineTypeRef"] = json!("line-type-002");
        layers[1]["endLineTypeRef"] = json!("line-type-003");
    });
    edit_layers(&fixture, "assembly-002", |layers| {
        layers[2]["endLineTypeRef"] = json!("line-type-002");
    });
    write_wall(
        &fixture,
        json!({ "height": 2.8, "assemblyRef": "assembly-002", "boundaryLineTypeRef": "line-type-004" }),
    );

    let usages = cad_attribute_usages(&load_project(fixture.path()).unwrap());

    let count = |id: &str| usages.get(id).copied().unwrap_or(0);
    assert_eq!(
        [
            count("line-type-001"),
            count("line-type-002"),
            count("line-type-003"),
            count("line-type-004"),
        ],
        [0, 2, 1, 1],
        "each Assembly and each wall once"
    );

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::ChangeCadAttributes(vec![CadAttributeEdit::Delete {
            id: "line-type-003".to_string(),
        }]),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    let messages: Vec<&str> = outcome
        .report()
        .diagnostics()
        .iter()
        .map(|diagnostic| diagnostic.message())
        .collect();
    assert_eq!(
        messages,
        ["Assembly assembly-001 layer 2 endLineTypeRef references missing Line Type line-type-003"]
    );
}
