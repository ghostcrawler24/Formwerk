//! Kriterien-Sets (#161): the criteria of *Suchen & Auswählen* saved under a name as the
//! entries of `cad/criteria.json`, a kind of CAD Attribute of „Attribute ändern“, and
//! their validation, at Seam A (ADR 0001).

use project_kernel::{
    CadAttributeEdit, CadAttributeKind, ChangeStatus, Criterion, ParameterSetting, ParameterValue,
    ProjectChange, ProjectSnapshot, ValidationReport, ValidationSeverity, apply_change,
    create_project, load_project, select_by_criteria, validate_project,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// A new project with the standard set (Assemblies `assembly-001` „Außenwand verputzt“ and
/// `assembly-002` „Innenwand“) and four walls on `storey-ground`: `wall-001` and `wall-002`
/// of the exterior Assembly, `wall-003` of the interior one and `wall-004` with a direct
/// thickness of 0.24 m.
fn project_with_walls() -> ProjectFixture {
    let fixture = ProjectFixture::empty_folder("Musterhaus");
    create_project(fixture.path()).unwrap();
    let parameters = [
        json!({ "height": 2.8, "assemblyRef": "assembly-001" }),
        json!({ "height": 2.8, "assemblyRef": "assembly-001" }),
        json!({ "height": 2.8, "assemblyRef": "assembly-002" }),
        json!({ "height": 2.8, "thickness": 0.24 }),
    ];
    for (index, parameters) in parameters.into_iter().enumerate() {
        let id = format!("wall-{:03}", index + 1);
        let y = index as f64 * 3.0;
        let record = json!({
            "id": id,
            "recordSchemaVersion": 1,
            "type": "wall",
            "role": "block",
            "name": "Wand",
            "layerRef": "layer-001",
            "references": { "baseStorey": "storey-ground" },
            "placement": {
                "coordinateFrame": "project",
                "axis": [[0.0, y, 0.0], [4.0, y, 0.0]]
            },
            "parameters": parameters
        });
        fixture.write(
            &format!("objects/{id}/object.json"),
            serde_json::to_string_pretty(&record).unwrap(),
        );
    }
    fixture
}

fn read(fixture: &ProjectFixture, path: &str) -> String {
    std::fs::read_to_string(fixture.path().join(path)).unwrap()
}

fn text(text: &str) -> Option<ParameterValue> {
    Some(ParameterValue::Text(text.to_string()))
}

fn name(name: &str) -> ParameterSetting {
    ParameterSetting {
        key: "name".to_string(),
        value: text(name),
    }
}

/// The parameter `criteria` of a Criteria Set: a row of field, operator and value per
/// criterion.
fn criteria(criteria: &[(&str, &str, Option<ParameterValue>)]) -> ParameterSetting {
    let cell = |key: &str, value| ParameterSetting {
        key: key.to_string(),
        value,
    };
    ParameterSetting {
        key: "criteria".to_string(),
        value: Some(ParameterValue::Rows(
            criteria
                .iter()
                .map(|(field, operator, value)| {
                    vec![
                        cell("field", text(field)),
                        cell("operator", text(operator)),
                        cell("value", value.clone()),
                    ]
                })
                .collect(),
        )),
    }
}

fn change(fixture: &ProjectFixture, edits: Vec<CadAttributeEdit>) -> ChangeStatus {
    apply_change(fixture.path(), &ProjectChange::ChangeCadAttributes(edits))
        .unwrap()
        .status()
}

/// A new Criteria Set `set_name` with `set_criteria`.
fn new_set(
    set_name: &str,
    set_criteria: &[(&str, &str, Option<ParameterValue>)],
) -> CadAttributeEdit {
    CadAttributeEdit::Create {
        kind: CadAttributeKind::CriteriaSet,
        settings: vec![name(set_name), criteria(set_criteria)],
    }
}

/// The Criteria Sets of the project in `fixture`, as `(id, name)`.
fn criteria_sets(fixture: &ProjectFixture) -> Vec<(String, String)> {
    load_project(fixture.path())
        .unwrap()
        .cad_attributes()
        .iter()
        .filter(|entry| entry.kind() == CadAttributeKind::CriteriaSet)
        .map(|entry| (entry.id().to_string(), entry.name().to_string()))
        .collect()
}

/// The messages of the diagnostics of level `severity` in `report`.
fn messages(report: &ValidationReport, severity: ValidationSeverity) -> Vec<String> {
    report
        .diagnostics_of(severity)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect()
}

fn report(fixture: &ProjectFixture) -> ValidationReport {
    validate_project(&load_project(fixture.path()).unwrap())
}

/// The criteria of the Criteria Set `id` of `snapshot`, as they stand in its file.
fn criteria_of(snapshot: &ProjectSnapshot, id: &str) -> Vec<Criterion> {
    let entry = snapshot
        .cad_attributes()
        .iter()
        .find(|entry| entry.id() == id)
        .expect("the Criteria Set should exist");
    assert_eq!(entry.kind(), CadAttributeKind::CriteriaSet);
    serde_json::from_value(entry.json()["criteria"].clone()).unwrap()
}

#[test]
fn a_saved_criteria_set_stands_in_cad_criteria_json_and_selects_exactly_its_walls() {
    let fixture = project_with_walls();

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::ChangeCadAttributes(vec![CadAttributeEdit::Create {
            kind: CadAttributeKind::CriteriaSet,
            settings: vec![
                name("Aufbau Außenwand"),
                criteria(&[
                    ("type", "is", text("wall")),
                    ("assembly", "is", text("assembly-001")),
                ]),
            ],
        }]),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(outcome.new_entity_ids(), ["criteria-001"]);
    assert_eq!(
        read(&fixture, "cad/criteria.json"),
        r#"{
  "recordSchemaVersion": 1,
  "entries": [
    {
      "id": "criteria-001",
      "name": "Aufbau Außenwand",
      "criteria": [
        {
          "field": "type",
          "operator": "is",
          "value": "wall"
        },
        {
          "field": "assembly",
          "operator": "is",
          "value": "assembly-001"
        }
      ]
    }
  ]
}
"#
    );
    assert!(read(&fixture, "id-counters.json").contains(r#""criteria": 1"#));
    let snapshot = load_project(fixture.path()).unwrap();
    assert_eq!(
        select_by_criteria(&snapshot, &criteria_of(&snapshot, "criteria-001"), None).unwrap(),
        ["wall-001", "wall-002"]
    );
}

#[test]
fn renaming_keeps_the_criteria_and_deleting_takes_the_set_out_for_good() {
    let fixture = project_with_walls();
    // No value is none: the walls without Assembly.
    let status = change(
        &fixture,
        vec![new_set("Direkte Dicke", &[("assembly", "is", None)])],
    );
    assert_eq!(status, ChangeStatus::Accepted);
    let snapshot = load_project(fixture.path()).unwrap();
    assert_eq!(
        criteria_of(&snapshot, "criteria-001"),
        [Criterion {
            field: "assembly".to_string(),
            operator: "is".to_string(),
            value: Value::Null,
        }]
    );
    assert_eq!(
        select_by_criteria(&snapshot, &criteria_of(&snapshot, "criteria-001"), None).unwrap(),
        ["wall-004"]
    );

    let renamed = change(
        &fixture,
        vec![CadAttributeEdit::Change {
            id: "criteria-001".to_string(),
            settings: vec![name("Ohne Aufbau")],
        }],
    );

    assert_eq!(renamed, ChangeStatus::Accepted);
    assert_eq!(
        criteria_sets(&fixture),
        [("criteria-001".to_string(), "Ohne Aufbau".to_string())]
    );
    let snapshot = load_project(fixture.path()).unwrap();
    assert_eq!(criteria_of(&snapshot, "criteria-001")[0].field, "assembly");

    let deleted = change(
        &fixture,
        vec![CadAttributeEdit::Delete {
            id: "criteria-001".to_string(),
        }],
    );

    assert_eq!(deleted, ChangeStatus::Accepted);
    assert_eq!(criteria_sets(&fixture), []);
    // Its ID never comes back.
    change(&fixture, vec![new_set("Neu", &[])]);
    assert_eq!(
        criteria_sets(&fixture),
        [("criteria-002".to_string(), "Neu".to_string())]
    );
}

#[test]
fn a_project_without_cad_criteria_json_has_no_criteria_set_and_stays_valid() {
    let fixture = project_with_walls();

    assert!(!fixture.path().join("cad/criteria.json").exists());
    assert_eq!(criteria_sets(&fixture), []);
    assert!(report(&fixture).diagnostics().is_empty());
}

#[test]
fn an_unknown_field_or_operator_or_a_value_of_the_wrong_kind_is_a_validation_error() {
    let fixture = project_with_walls();
    fixture.write(
        "cad/criteria.json",
        r#"{
  "recordSchemaVersion": 1,
  "entries": [
    {
      "id": "criteria-001",
      "name": "Fehler",
      "criteria": [
        { "field": "colour", "operator": "is", "value": "red" },
        { "field": "height", "operator": "contains", "value": "hoch" },
        { "field": "thickness", "operator": "lessThan", "value": "dick" },
        { "field": "type", "operator": "is" },
        { "field": "name", "operator": "matches", "value": "Süd" },
        { "field": "layer", "operator": "is", "value": 7 },
        { "field": "type", "operator": "is", "value": "wall" }
      ]
    },
    { "id": "criteria-002", "name": "Ohne Kriterien" },
    { "id": "criteria-003", "criteria": [] }
  ]
}
"#,
    );

    let report = report(&fixture);

    assert_eq!(
        messages(&report, ValidationSeverity::Error),
        [
            "Criteria Set criteria-001 criterion 1: unknown field \"colour\"; the fields are \
             type, layer, assembly, buildingMaterial, storey, height, thickness, name, renovationStatus, function, windowType, doorType, typeRef, host, block, id, part",
            "Criteria Set criteria-001 criterion 2: the field \"height\" has no operator \
             \"contains\"; it has is, isNot, lessThan, greaterThan",
            "Criteria Set criteria-001 criterion 3: the value of \"thickness\" needs to be a \
             number in metres, not \"dick\"",
            "Criteria Set criteria-001 criterion 4 must be an object with field, operator and \
             value",
            "Criteria Set criteria-001 criterion 5: unknown operator \"matches\"; the operators \
             are is, isNot, lessThan, greaterThan, contains",
            "Criteria Set criteria-001 criterion 6: the value of \"layer\" needs to be an ID or \
             null, not 7",
            "Criteria Set criteria-002 criteria must be a list of criteria",
            "Criteria Set criteria-003 name must be a string",
        ]
    );
    let first = report
        .diagnostics_of(ValidationSeverity::Error)
        .next()
        .unwrap();
    assert_eq!(first.project_entity_id(), Some("criteria-001"));
}

#[test]
fn saving_a_criterion_with_a_value_of_the_wrong_kind_is_blocked_and_writes_nothing() {
    let fixture = project_with_walls();

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::ChangeCadAttributes(vec![new_set(
            "Hoch",
            &[("height", "is", text("hoch"))],
        )]),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert_eq!(
        messages(outcome.report(), ValidationSeverity::Error),
        [
            "Criteria Set criteria-001 criterion 1: the value of \"height\" needs to be a number \
             in metres, not \"hoch\""
        ]
    );
    assert!(!fixture.path().join("cad/criteria.json").exists());
}

#[test]
fn a_set_naming_a_missing_layer_assembly_material_or_storey_is_valid_with_warnings_and_hits_nothing()
 {
    let fixture = project_with_walls();
    let missing = [
        ("layer", "is", text("layer-009")),
        ("assembly", "is", text("assembly-009")),
        ("buildingMaterial", "is", text("material-009")),
        ("storey", "is", text("storey-roof")),
    ];

    let status = change(&fixture, vec![new_set("Veraltet", &missing)]);

    assert_eq!(status, ChangeStatus::Accepted);
    let report = report(&fixture);
    assert!(report.is_success(), "{:?}", report.diagnostics());
    assert_eq!(
        messages(&report, ValidationSeverity::Warning),
        [
            "Criteria Set criteria-001 criterion 1 references missing Layer layer-009",
            "Criteria Set criteria-001 criterion 2 references missing Assembly assembly-009",
            "Criteria Set criteria-001 criterion 3 references missing Building Material \
             material-009",
            "Criteria Set criteria-001 criterion 4 references missing Storey storey-roof",
        ]
    );
    let warning = report
        .diagnostics_of(ValidationSeverity::Warning)
        .next()
        .unwrap();
    assert_eq!(warning.project_entity_id(), Some("criteria-001"));
    let snapshot = load_project(fixture.path()).unwrap();
    for criterion in criteria_of(&snapshot, "criteria-001") {
        assert_eq!(
            select_by_criteria(&snapshot, &[criterion], None).unwrap(),
            Vec::<String>::new()
        );
    }
}

#[test]
fn deleting_a_layer_a_set_names_is_not_blocked_by_the_set() {
    let fixture = project_with_walls();
    change(
        &fixture,
        vec![CadAttributeEdit::Create {
            kind: CadAttributeKind::Layer,
            settings: vec![
                name("Möbel"),
                ParameterSetting {
                    key: "visible".to_string(),
                    value: Some(ParameterValue::Switch(true)),
                },
            ],
        }],
    );
    change(
        &fixture,
        vec![new_set("Möbel", &[("layer", "is", text("layer-002"))])],
    );

    let status = change(
        &fixture,
        vec![CadAttributeEdit::Delete {
            id: "layer-002".to_string(),
        }],
    );

    assert_eq!(status, ChangeStatus::Accepted);
    assert_eq!(
        messages(&report(&fixture), ValidationSeverity::Warning),
        ["Criteria Set criteria-001 criterion 1 references missing Layer layer-002"]
    );
}

#[test]
fn a_set_naming_a_missing_opening_type_is_valid_with_a_warning() {
    let fixture = project_with_walls();

    let status = change(
        &fixture,
        vec![new_set(
            "Typ weg",
            &[
                ("typeRef", "is", text("window-type-009")),
                ("host", "is", text("wall-001")),
            ],
        )],
    );

    assert_eq!(status, ChangeStatus::Accepted);
    assert_eq!(
        messages(&report(&fixture), ValidationSeverity::Warning),
        [
            "Criteria Set criteria-001 criterion 1 references missing Window or Door Type window-type-009"
        ]
    );
}
