//! Linientypen (#178): the CAD Attribute `cad/line-types.json` with its standard set, its
//! completion when an old project opens, its validation and „Attribute ändern“ with it, and
//! the line type of the contour of a wall and of a slab (#471), at Seam A (ADR 0001).

use project_kernel::{
    CadAttributeEdit, CadAttributeKind, ChangeStatus, LineTypeScale, NewSlab, OutlinePoint,
    ParameterGroup, ParameterKind, ParameterOption, ParameterSetting, ParameterValue,
    ProjectChange, apply_change, cad_attribute_parameter_list, cad_attribute_usages,
    cad_attribute_values, create_project, derive_line_types, derive_slab_parameters,
    derive_wall_parameters, load_project, new_cad_attribute_values, object_parameters,
    parameter_list,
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

/// The four line types of the standard set with the IDs `line-type-001` to `-004`.
fn standard_line_types() -> Value {
    json!([
        { "id": "line-type-001", "name": "Durchgezogen", "kind": "solid", "scale": "paper" },
        {
            "id": "line-type-002", "name": "Gestrichelt", "kind": "dashed",
            "dashes": [{ "dash": 3.0, "gap": 1.5 }], "scale": "paper"
        },
        {
            "id": "line-type-003", "name": "Fein gestrichelt", "kind": "dashed",
            "dashes": [{ "dash": 1.0, "gap": 1.0 }], "scale": "paper"
        },
        {
            "id": "line-type-004", "name": "Strichpunkt", "kind": "dashed",
            "dashes": [{ "dash": 6.0, "gap": 1.5 }, { "dash": 0.5, "gap": 1.5 }],
            "scale": "paper"
        },
    ])
}

#[test]
fn a_new_project_brings_four_line_types_after_the_other_entries_of_the_standard_set() {
    let fixture = new_project();

    assert_eq!(
        read_json(&fixture, "cad/line-types.json"),
        json!({ "recordSchemaVersion": 1, "entries": standard_line_types() })
    );
    let counters = &read_json(&fixture, "id-counters.json")["counters"];
    assert_eq!(counters["line-type"], 4);
    assert_eq!(counters["assembly"], 2, "the other IDs stay as they were");
    let report = project_kernel::validate_project(&load_project(fixture.path()).unwrap());
    assert!(
        report.diagnostics().is_empty(),
        "{:?}",
        report.diagnostics()
    );
}

#[test]
fn opening_a_project_from_m3_adds_only_the_file_of_line_types() {
    // A project from M3: the six files of the standard set, no line types.
    let fixture = new_project();
    std::fs::remove_file(fixture.path().join("cad/line-types.json")).unwrap();
    let mut counters = read_json(&fixture, "id-counters.json");
    counters["counters"]
        .as_object_mut()
        .unwrap()
        .shift_remove("line-type");
    fixture.write(
        "id-counters.json",
        serde_json::to_string_pretty(&counters).unwrap() + "\n",
    );
    let before = fixture.files();

    let outcome = apply_change(fixture.path(), &ProjectChange::CompleteCadAttributes).unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    assert_eq!(
        read_json(&fixture, "cad/line-types.json")["entries"],
        standard_line_types()
    );
    assert_eq!(
        read_json(&fixture, "id-counters.json")["counters"]["line-type"],
        4
    );
    let unchanged = |files: Vec<(String, String)>| {
        files
            .into_iter()
            .filter(|(path, _)| path != "cad/line-types.json" && path != "id-counters.json")
            .collect::<Vec<_>>()
    };
    assert_eq!(unchanged(fixture.files()), unchanged(before));
}

#[test]
fn opening_a_project_from_m2_writes_the_line_types_once_with_the_standard_set() {
    let fixture = ProjectFixture::empty_folder("Altbau");
    fixture.write(
        "project.json",
        include_str!("../../../fixtures/minimal-valid-project/project.json"),
    );
    fixture.write(
        "storeys.json",
        include_str!("../../../fixtures/minimal-valid-project/storeys.json"),
    );

    let outcome = apply_change(fixture.path(), &ProjectChange::CompleteCadAttributes).unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    let written = outcome
        .changed_records()
        .iter()
        .filter(|record| record.path().ends_with("cad/line-types.json"))
        .count();
    assert_eq!(written, 1);
    assert_eq!(
        read_json(&fixture, "cad/line-types.json")["entries"],
        standard_line_types()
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
fn a_line_type_needs_solid_or_dashes_greater_than_zero_and_paper_or_model() {
    let fixture = new_project();
    edit(&fixture, "cad/line-types.json", |json| {
        let entries = json["entries"].as_array_mut().unwrap();
        entries.extend([
            json!({ "id": "line-type-005", "name": "Symbol", "kind": "symbol", "scale": "paper" }),
            json!({
                "id": "line-type-006", "name": "Ohne Striche", "kind": "dashed", "dashes": [],
                "scale": "paper"
            }),
            json!({
                "id": "line-type-007", "name": "Ohne Lücke", "kind": "dashed",
                "dashes": [{ "dash": 2.0, "gap": 0.0 }], "scale": "model"
            }),
            json!({ "id": "line-type-008", "name": "Bildschirm", "kind": "solid", "scale": "screen" }),
            // Dashes beside `solid` are no error; they do nothing.
            json!({
                "id": "line-type-009", "name": "Modell", "kind": "solid",
                "dashes": [{ "dash": 0.5, "gap": 0.25 }], "scale": "model"
            }),
        ]);
    });

    assert_eq!(
        errors(&fixture),
        [
            "Line Type line-type-005 kind must be solid or dashed",
            "Line Type line-type-006 dashes must be a non-empty list of dashes with dash and gap greater than zero",
            "Line Type line-type-007 dashes must be a non-empty list of dashes with dash and gap greater than zero",
            "Line Type line-type-008 scale must be paper or model",
        ]
    );
}

#[test]
fn a_line_type_without_scale_is_bound_to_paper() {
    let fixture = new_project();
    edit(&fixture, "cad/line-types.json", |json| {
        json["entries"].as_array_mut().unwrap().push(json!({
            "id": "line-type-005", "name": "Ohne Maßstab", "kind": "dashed",
            "dashes": [{ "dash": 2.0, "gap": 1.0 }]
        }));
    });

    assert_eq!(errors(&fixture), Vec::<String>::new());
    let snapshot = load_project(fixture.path()).unwrap();
    let entry = snapshot
        .cad_attributes()
        .iter()
        .find(|entry| entry.id() == "line-type-005")
        .unwrap();
    assert!(
        cad_attribute_values(entry).contains(&set("scale", text("paper"))),
        "the editor shows the standard"
    );
    let line_type = derive_line_types(&snapshot)
        .into_iter()
        .find(|line_type| line_type.id() == "line-type-005")
        .unwrap();
    assert_eq!(line_type.scale(), LineTypeScale::Paper);
}

#[test]
fn the_contour_of_a_wall_references_a_line_type() {
    let fixture = new_project();
    write_wall(
        &fixture,
        json!({ "height": 2.8, "thickness": 0.24, "cutContourLineTypeRef": "line-type-002" }),
    );
    assert_eq!(errors(&fixture), Vec::<String>::new());

    write_wall(
        &fixture,
        json!({ "height": 2.8, "thickness": 0.24, "cutContourLineTypeRef": "line-type-042" }),
    );
    assert_eq!(
        errors(&fixture),
        [
            "wall wall-001 parameters.cutContourLineTypeRef references missing Line Type line-type-042"
        ]
    );

    write_wall(
        &fixture,
        json!({ "height": 2.8, "thickness": 0.24, "cutContourLineTypeRef": "layer-001" }),
    );
    assert_eq!(
        errors(&fixture),
        ["wall wall-001 parameters.cutContourLineTypeRef references missing Line Type layer-001"]
    );

    write_wall(
        &fixture,
        json!({ "height": 2.8, "thickness": 0.24, "cutContourLineTypeRef": 2 }),
    );
    assert_eq!(
        errors(&fixture),
        ["wall wall-001 parameters.cutContourLineTypeRef must be the ID of a Line Type"]
    );
}

// --- Attribute ändern -------------------------------------------------------------------

fn set(key: &str, value: ParameterValue) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(value),
    }
}

fn text(text: &str) -> ParameterValue {
    ParameterValue::Text(text.to_string())
}

fn number(number: f64) -> ParameterValue {
    ParameterValue::Number(number)
}

/// The entry `id` of `cad/line-types.json` as written, in its order of fields.
fn line_type(fixture: &ProjectFixture, id: &str) -> String {
    let json = read_json(fixture, "cad/line-types.json");
    let entry = json["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["id"] == id)
        .cloned()
        .unwrap_or(Value::Null);
    serde_json::to_string(&entry).unwrap()
}

#[test]
fn a_line_type_has_name_kind_dashes_and_scale_and_solid_drops_the_dashes() {
    let keys: Vec<String> = cad_attribute_parameter_list(CadAttributeKind::LineType)
        .into_iter()
        .map(|parameter| parameter.key)
        .collect();
    assert_eq!(keys, ["name", "kind", "dashes", "scale"]);
    let fixture = new_project();
    let snapshot = load_project(fixture.path()).unwrap();
    assert_eq!(
        new_cad_attribute_values(&snapshot, CadAttributeKind::LineType),
        [
            set("name", text("Neuer Linientyp")),
            set("kind", text("solid")),
            ParameterSetting {
                key: "dashes".to_string(),
                value: None
            },
            set("scale", text("paper")),
        ]
    );
    let dash = |dash: f64, gap: f64| vec![set("dash", number(dash)), set("gap", number(gap))];

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::ChangeCadAttributes(vec![CadAttributeEdit::Create {
            kind: CadAttributeKind::LineType,
            settings: vec![
                set("name", text("Achse")),
                set("kind", text("dashed")),
                set(
                    "dashes",
                    ParameterValue::Rows(vec![dash(0.5, 0.1), dash(0.05, 0.1)]),
                ),
                set("scale", text("model")),
            ],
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
        line_type(&fixture, "line-type-005"),
        r#"{"id":"line-type-005","name":"Achse","kind":"dashed","dashes":[{"dash":0.5,"gap":0.1},{"dash":0.05,"gap":0.1}],"scale":"model"}"#
    );

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::ChangeCadAttributes(vec![CadAttributeEdit::Change {
            id: "line-type-005".to_string(),
            settings: vec![set("kind", text("solid"))],
        }]),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(
        line_type(&fixture, "line-type-005"),
        r#"{"id":"line-type-005","name":"Achse","kind":"solid","scale":"model"}"#
    );
}

#[test]
fn a_line_type_a_wall_uses_is_counted_and_cannot_be_deleted() {
    let fixture = new_project();
    write_wall(
        &fixture,
        json!({ "height": 2.8, "thickness": 0.24, "cutContourLineTypeRef": "line-type-002" }),
    );

    let usages = cad_attribute_usages(&load_project(fixture.path()).unwrap());

    assert_eq!(usages.get("line-type-002"), Some(&1));
    assert_eq!(usages.get("line-type-001"), None);

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::ChangeCadAttributes(vec![CadAttributeEdit::Delete {
            id: "line-type-002".to_string(),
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
        [
            "wall wall-001 parameters.cutContourLineTypeRef references missing Line Type line-type-002"
        ]
    );
}

// --- The wall ---------------------------------------------------------------------------

#[test]
fn the_wall_sets_pen_and_line_type_of_its_contour_under_darstellung() {
    let display: Vec<(String, ParameterKind, bool)> = parameter_list("wall")
        .unwrap()
        .into_iter()
        .filter(|parameter| parameter.group == ParameterGroup::Display)
        .map(|parameter| (parameter.key, parameter.kind, parameter.optional))
        .collect();
    // Then those of the boundaries (#180).
    assert_eq!(
        display[..4],
        [
            (
                "layerRef".to_string(),
                ParameterKind::CadAttribute(CadAttributeKind::Layer),
                false
            ),
            // The orientation of the cut hatch (#182) between them.
            (
                "hatchOrientation".to_string(),
                ParameterKind::Choice(vec![
                    ParameterOption::new("global", "Global"),
                    ParameterOption::new("element", "Am Element"),
                ]),
                // Only with thickness, global without the field (#195, correction of 23.10.2026).
                false
            ),
            ("cutContourPen".to_string(), ParameterKind::Pen, true),
            (
                "cutContourLineTypeRef".to_string(),
                ParameterKind::CadAttribute(CadAttributeKind::LineType),
                true
            ),
        ]
    );
    let fixture = new_project();
    write_wall(&fixture, json!({ "height": 2.8, "thickness": 0.24 }));
    let contour = |fixture: &ProjectFixture| {
        object_parameters(&load_project(fixture.path()).unwrap(), "wall-001")
            .unwrap()
            .into_iter()
            .filter(|setting| setting.key.starts_with("cutContour"))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        contour(&fixture),
        [
            set("cutContourPen", number(1.0)),
            ParameterSetting {
                key: "cutContourLineTypeRef".to_string(),
                value: None
            },
        ],
        "pen 1 and solid without a field"
    );

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::ChangeObjectParameters {
            entity_ids: vec!["wall-001".to_string()],
            settings: vec![
                set("cutContourPen", number(5.0)),
                set("cutContourLineTypeRef", text("line-type-002")),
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
        read_json(&fixture, "objects/wall-001/object.json")["parameters"],
        json!({
            "height": 2.8, "thickness": 0.24, "cutContourPen": 5,
            "cutContourLineTypeRef": "line-type-002"
        })
    );
    assert_eq!(
        contour(&fixture),
        [
            set("cutContourPen", number(5.0)),
            set("cutContourLineTypeRef", text("line-type-002")),
        ]
    );
    let walls = derive_wall_parameters(&load_project(fixture.path()).unwrap());
    assert_eq!(walls[0].cut_contour_pen(), 5);
    assert_eq!(walls[0].cut_contour_line_type(), Some("line-type-002"));

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::ChangeObjectParameters {
            entity_ids: vec!["wall-001".to_string()],
            settings: vec![ParameterSetting {
                key: "cutContourLineTypeRef".to_string(),
                value: None,
            }],
        },
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    let walls = derive_wall_parameters(&load_project(fixture.path()).unwrap());
    assert_eq!(walls[0].cut_contour_line_type(), None, "solid again");
}

// --- The slab (#471) ---------------------------------------------------------------------

/// Writes the slab `slab-001` with `parameters`, as an older project has it.
fn write_slab(fixture: &ProjectFixture, parameters: Value) {
    let record = json!({
        "id": "slab-001", "recordSchemaVersion": 1, "type": "slab", "role": "block",
        "layerRef": "layer-001", "references": { "baseStorey": "storey-ground" },
        "placement": { "coordinateFrame": "project", "outline": [
            { "point": [0.0, 0.0], "bulge": 0.0 },
            { "point": [4.0, 0.0], "bulge": 0.0 },
            { "point": [4.0, 3.0], "bulge": 0.0 }
        ] },
        "parameters": parameters
    });
    fixture.write("objects/slab-001/object.json", record.to_string());
}

/// The values of the contour of `slab-001`: pen, then Line Type.
fn slab_contour(fixture: &ProjectFixture) -> Vec<Option<ParameterValue>> {
    object_parameters(&load_project(fixture.path()).unwrap(), "slab-001")
        .unwrap()
        .into_iter()
        .filter(|setting| setting.key.starts_with("cutContour"))
        .map(|setting| setting.value)
        .collect()
}

/// „Decke anlegen“ of a triangle 0.25 m thick with the further `settings`, accepted.
fn create_slab(fixture: &ProjectFixture, settings: Vec<ParameterSetting>) {
    let outline = [[0.0, 0.0], [4.0, 0.0], [4.0, 3.0]].map(|point| OutlinePoint {
        point,
        bulge: 0.0,
        edge_angle: None,
    });
    let mut parameters = vec![set("thickness", number(0.25))];
    parameters.extend(settings);
    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::CreateSlab(NewSlab {
            base_storey: "storey-ground".to_string(),
            outline: outline.to_vec(),
            parameters,
        }),
    )
    .unwrap();
    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
}

#[test]
fn the_contour_of_the_slab_has_the_fields_of_the_wall_in_its_order() {
    let contour = |kind: &str| {
        parameter_list(kind)
            .unwrap()
            .into_iter()
            .filter(|parameter| parameter.key.starts_with("cutContour"))
            .collect::<Vec<_>>()
    };

    let slab = contour("slab");

    assert_eq!(
        slab.iter()
            .map(|parameter| (parameter.label.as_str(), parameter.group))
            .collect::<Vec<_>>(),
        [
            ("Konturstift", ParameterGroup::Display),
            ("Linientyp der Kontur", ParameterGroup::Display),
        ]
    );
    assert_eq!(slab, contour("wall"));
}

#[test]
fn an_older_slab_without_the_fields_is_valid_reads_pen_1_and_solid_and_is_not_rewritten() {
    let fixture = new_project();
    write_slab(&fixture, json!({ "thickness": 0.25 }));
    let before = fixture.files();

    assert_eq!(errors(&fixture), Vec::<String>::new());
    assert_eq!(slab_contour(&fixture), [Some(number(1.0)), None]);
    let slabs = derive_slab_parameters(&load_project(fixture.path()).unwrap());
    assert_eq!(slabs[0].cut_contour_pen(), 1);
    assert_eq!(slabs[0].cut_contour_line_type(), None, "solid");
    // What opening the project writes.
    apply_change(fixture.path(), &ProjectChange::CompleteCadAttributes).unwrap();
    assert_eq!(fixture.files(), before);

    // Another setting leaves them out, too.
    apply_change(
        fixture.path(),
        &ProjectChange::ChangeObjectParameters {
            entity_ids: vec!["slab-001".to_string()],
            settings: vec![set("thickness", number(0.3))],
        },
    )
    .unwrap();
    assert_eq!(
        read_json(&fixture, "objects/slab-001/object.json")["parameters"],
        json!({ "thickness": 0.3 })
    );
}

#[test]
fn a_new_slab_gets_pen_1_and_the_first_solid_line_type_unless_its_settings_name_them() {
    let fixture = new_project();
    // The first Line Type of the file is dashed: the standard is the first solid one.
    edit(&fixture, "cad/line-types.json", |json| {
        json["entries"].as_array_mut().unwrap().rotate_left(1);
    });

    create_slab(&fixture, Vec::new());
    create_slab(
        &fixture,
        vec![
            set("cutContourPen", number(5.0)),
            set("cutContourLineTypeRef", text("line-type-002")),
        ],
    );

    assert_eq!(
        read_json(&fixture, "objects/slab-001/object.json")["parameters"],
        json!({
            "thickness": 0.25, "cutContourPen": 1, "cutContourLineTypeRef": "line-type-001"
        })
    );
    assert_eq!(
        read_json(&fixture, "objects/slab-002/object.json")["parameters"],
        json!({
            "thickness": 0.25, "cutContourPen": 5, "cutContourLineTypeRef": "line-type-002"
        })
    );
    let slabs = derive_slab_parameters(&load_project(fixture.path()).unwrap());
    assert_eq!(slabs[1].cut_contour_pen(), 5);
    assert_eq!(slabs[1].cut_contour_line_type(), Some("line-type-002"));
}

#[test]
fn an_unknown_pen_or_line_type_of_a_slab_is_a_message() {
    let fixture = new_project();
    write_slab(
        &fixture,
        json!({ "thickness": 0.25, "cutContourPen": 256, "cutContourLineTypeRef": "line-type-042" }),
    );

    assert_eq!(
        errors(&fixture),
        [
            "slab slab-001 parameters.cutContourPen must be a pen number",
            "slab slab-001 parameters.cutContourLineTypeRef references missing Line Type line-type-042"
        ]
    );
}

#[test]
fn a_line_type_a_slab_uses_is_counted_with_those_of_the_walls_and_cannot_be_deleted() {
    let fixture = new_project();
    write_wall(
        &fixture,
        json!({ "height": 2.8, "thickness": 0.24, "cutContourLineTypeRef": "line-type-002" }),
    );
    write_slab(
        &fixture,
        json!({ "thickness": 0.25, "cutContourLineTypeRef": "line-type-002" }),
    );

    let usages = cad_attribute_usages(&load_project(fixture.path()).unwrap());

    assert_eq!(usages.get("line-type-002"), Some(&2));
    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::ChangeCadAttributes(vec![CadAttributeEdit::Delete {
            id: "line-type-002".to_string(),
        }]),
    )
    .unwrap();
    assert_eq!(outcome.status(), ChangeStatus::Blocked);
}
