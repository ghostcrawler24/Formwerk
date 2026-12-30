//! The Override-Regeln (#590): the entries of `cad/override-rules.json`, a kind of CAD
//! Attribute of „Attribute ändern“, each a Criteria Set with a look for what it hits, at Seam A
//! (ADR 0001). A rule only draws: a field of the geometry is an error; one without a Criteria
//! Set that exists is a warning and hits nothing.

use project_kernel::{
    Appearance, CadAttributeEdit, CadAttributeKind, ChangeOutcome, ChangeStatus, Criterion,
    MergeInfo, MergeSession, OverrideRule, ParameterSetting, ParameterValue, ProjectChange,
    ProjectSnapshot, SavedViewSettings, ValidationSeverity, apply_change, cad_attribute_usages,
    create_project, load_project, validate_project,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const FILE: &str = "cad/override-rules.json";
/// The supplied Line Type „Gestrichelt“.
const DASHED: &str = "line-type-002";

fn text(key: &str, value: &str) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Text(value.to_string())),
    }
}

/// A new Criteria Set `name` for the components of the type `object_type`.
fn set_of(name: &str, object_type: &str) -> CadAttributeEdit {
    CadAttributeEdit::Create {
        kind: CadAttributeKind::CriteriaSet,
        settings: vec![
            text("name", name),
            ParameterSetting {
                key: "criteria".to_string(),
                value: Some(ParameterValue::Rows(vec![vec![
                    text("field", "type"),
                    text("operator", "is"),
                    text("value", object_type),
                ]])),
            },
        ],
    }
}

/// A new rule `name` that draws the Criteria Set `set` in `color`.
fn rule(name: &str, set: &str, color: &str) -> CadAttributeEdit {
    CadAttributeEdit::Create {
        kind: CadAttributeKind::OverrideRule,
        settings: vec![
            text("name", name),
            text("criteriaSetRef", set),
            text("color", color),
        ],
    }
}

fn change(fixture: &ProjectFixture, edits: Vec<CadAttributeEdit>) -> ChangeOutcome {
    apply_change(fixture.path(), &ProjectChange::ChangeCadAttributes(edits)).unwrap()
}

/// A new project with the Criteria Sets `criteria-001` (walls) and `criteria-002` (slabs).
fn project() -> ProjectFixture {
    let fixture = ProjectFixture::empty_folder("Musterhaus");
    create_project(fixture.path()).unwrap();
    change(
        &fixture,
        vec![set_of("Wände", "wall"), set_of("Decken", "slab")],
    );
    fixture
}

fn write_rules(fixture: &ProjectFixture, entries: Value) {
    fixture.write(
        FILE,
        json!({ "recordSchemaVersion": 1, "entries": entries }).to_string(),
    );
}

fn messages(fixture: &ProjectFixture, severity: ValidationSeverity) -> Vec<String> {
    validate_project(&load_project(fixture.path()).unwrap())
        .diagnostics_of(severity)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect()
}

/// The rules that draw a Saved View that names those with `ids`.
fn rules_drawn(snapshot: &ProjectSnapshot, ids: &[&str]) -> Vec<OverrideRule> {
    let view = SavedViewSettings {
        override_rules: ids.iter().map(|id| id.to_string()).collect(),
        ..SavedViewSettings::default()
    };
    view.applied_rules(snapshot)
}

/// The criteria „Typ ist `object_type`“.
fn criteria(object_type: &str) -> Vec<Criterion> {
    vec![Criterion {
        field: "type".to_string(),
        operator: "is".to_string(),
        value: json!(object_type),
    }]
}

#[test]
fn a_new_rule_stands_in_its_file_with_only_the_fields_it_was_given() {
    let fixture = project();
    assert!(
        !fixture.path().join(FILE).exists(),
        "a new project has no rules"
    );

    let outcome = change(
        &fixture,
        vec![rule("Wände schwarz", "criteria-001", "#000000")],
    );

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(outcome.new_entity_ids(), ["override-rule-001"]);
    let file: Value =
        serde_json::from_str(&std::fs::read_to_string(fixture.path().join(FILE)).unwrap()).unwrap();
    assert_eq!(
        file["entries"],
        json!([{
            "id": "override-rule-001",
            "name": "Wände schwarz",
            "criteriaSetRef": "criteria-001",
            "color": "#000000"
        }])
    );
    // The Criteria Set is used now, so the editor does not delete it.
    let usages = cad_attribute_usages(&load_project(fixture.path()).unwrap());
    assert_eq!(usages.get("criteria-001"), Some(&1));
    assert_eq!(usages.get("criteria-002"), None);
}

#[test]
fn the_chosen_rules_come_in_the_order_of_the_choice_with_all_they_say() {
    let fixture = project();
    write_rules(
        &fixture,
        json!([
            { "id": "override-rule-001", "name": "Alles", "criteriaSetRef": "criteria-001",
              "visibility": "visible", "pen": 3, "color": "#112233", "fill": "#445566",
              "lineTypeRef": DASHED },
            { "id": "override-rule-002", "name": "Weg", "criteriaSetRef": "criteria-002",
              "visibility": "hidden" },
        ]),
    );
    assert_eq!(messages(&fixture, ValidationSeverity::Error), [""; 0]);
    let snapshot = load_project(fixture.path()).unwrap();

    let rules = rules_drawn(
        &snapshot,
        &[
            "override-rule-002",
            "override-rule-099",
            "override-rule-001",
        ],
    );

    assert_eq!(
        rules,
        [
            OverrideRule {
                criteria: criteria("slab"),
                appearance: Appearance {
                    visible: Some(false),
                    ..Appearance::default()
                },
            },
            OverrideRule {
                criteria: criteria("wall"),
                appearance: Appearance {
                    pen: Some(3),
                    color: Some("#112233".to_string()),
                    line_type: Some(DASHED.to_string()),
                    fill: Some("#445566".to_string()),
                    visible: Some(true),
                },
            },
        ]
    );
    assert_eq!(rules_drawn(&snapshot, &[]), []);
}

#[test]
fn a_field_of_the_geometry_is_an_error_and_blocks() {
    let fixture = project();
    write_rules(
        &fixture,
        json!([{
            "id": "override-rule-001", "name": "Dicker", "criteriaSetRef": "criteria-001",
            "color": "#000000", "thickness": 0.5, "parameters": { "height": 3.0 }
        }]),
    );

    assert_eq!(
        messages(&fixture, ValidationSeverity::Error),
        [
            "Override Rule override-rule-001 thickness is no field of a rule, which changes only \
             how components are drawn",
            "Override Rule override-rule-001 parameters is no field of a rule, which changes \
             only how components are drawn",
        ]
    );
}

#[test]
fn a_missing_criteria_set_is_a_warning_and_the_rule_hits_nothing() {
    let fixture = project();
    write_rules(
        &fixture,
        json!([
            { "id": "override-rule-001", "name": "Verwaist", "criteriaSetRef": "criteria-009",
              "color": "#000000" },
            { "id": "override-rule-002", "name": "Ohne", "color": "#000000" },
        ]),
    );

    assert_eq!(messages(&fixture, ValidationSeverity::Error), [""; 0]);
    assert_eq!(
        messages(&fixture, ValidationSeverity::Warning),
        [
            "Override Rule override-rule-001 criteriaSetRef references missing Criteria Set \
             criteria-009, so it hits no component",
            "Override Rule override-rule-002 has no criteriaSetRef, so it hits no component",
        ]
    );
    let snapshot = load_project(fixture.path()).unwrap();
    let both = ["override-rule-001", "override-rule-002"];
    assert_eq!(rules_drawn(&snapshot, &both), []);
}

#[test]
fn every_value_of_a_rule_is_checked() {
    let fixture = project();
    write_rules(
        &fixture,
        json!([{
            "id": "override-rule-001", "name": "Kaputt", "criteriaSetRef": 7,
            "visibility": true, "pen": 256, "color": "schwarz", "fill": "#12",
            "lineTypeRef": "line-type-099"
        }]),
    );

    assert_eq!(
        messages(&fixture, ValidationSeverity::Error),
        [
            "Override Rule override-rule-001 criteriaSetRef must be the ID of a Criteria Set",
            r#"Override Rule override-rule-001 visibility must be "visible" or "hidden""#,
            "Override Rule override-rule-001 pen must be a pen number",
            "Override Rule override-rule-001 color must be #rrggbb",
            "Override Rule override-rule-001 fill must be #rrggbb",
            "Override Rule override-rule-001 lineTypeRef references missing Line Type line-type-099",
        ]
    );
}

#[test]
fn a_new_rule_starts_with_the_first_criteria_set_of_the_project() {
    let fixture = project();
    let initial = |fixture: &ProjectFixture| {
        project_kernel::new_cad_attribute_values(
            &load_project(fixture.path()).unwrap(),
            CadAttributeKind::OverrideRule,
        )
        .into_iter()
        .filter_map(|setting| Some((setting.key, setting.value?)))
        .collect::<Vec<_>>()
    };
    let name = (
        "name".to_string(),
        ParameterValue::Text("Neue Override-Regel".to_string()),
    );

    assert_eq!(
        initial(&fixture),
        [
            name.clone(),
            (
                "criteriaSetRef".to_string(),
                ParameterValue::Text("criteria-001".to_string())
            ),
        ]
    );

    let without_sets = ProjectFixture::empty_folder("Leer");
    create_project(without_sets.path()).unwrap();
    assert_eq!(initial(&without_sets), [name]);
}

#[test]
fn two_branches_with_one_new_rule_each_merge_without_a_conflict() {
    // From a project without rules, whose branches both get the file, and from one with one.
    let with_rule = project();
    change(
        &with_rule,
        vec![rule("Gemeinsam", "criteria-001", "#111111")],
    );
    for base in [project(), with_rule] {
        let target = copy(&base);
        change(&target, vec![rule("Ziel", "criteria-001", "#222222")]);
        let incoming = copy(&base);
        let added = change(&incoming, vec![rule("Variante", "criteria-002", "#333333")]);
        // A branch gives its own IDs: not the one `main` gave.
        let own = std::fs::read_to_string(incoming.path().join(FILE))
            .unwrap()
            .replace(&added.new_entity_ids()[0], "override-rule~AB-7f3k9q");
        incoming.write(FILE, own);
        let load = |fixture: &ProjectFixture| load_project(fixture.path()).unwrap();

        let mut session = MergeSession::start(
            load(&base),
            load(&target),
            load(&incoming),
            MergeInfo {
                target: "main".to_string(),
                source: "variante".to_string(),
                base_commit: "b".repeat(40),
                target_commit: "t".repeat(40),
                source_commit: "s".repeat(40),
            },
        )
        .unwrap();
        session.keep_all();
        session.take_all_without_conflict();

        assert!(session.state().result().is_some(), "no contradiction");
        let outcome = session.finish("2026-12-30T10:00:00Z", "k3f9").unwrap();
        let merged = outcome
            .records()
            .iter()
            .find(|record| record.path().ends_with("override-rules.json"))
            .and_then(|record| record.after())
            .expect("the merge writes the file");
        for name in ["Ziel", "Variante"] {
            assert!(merged.contains(name), "{name} in {merged}");
        }
    }
}

/// A copy of the project in `fixture`.
fn copy(fixture: &ProjectFixture) -> ProjectFixture {
    let copy = ProjectFixture::empty_folder("Kopie");
    for (path, text) in fixture.files() {
        copy.write(&path, text);
    }
    copy
}
