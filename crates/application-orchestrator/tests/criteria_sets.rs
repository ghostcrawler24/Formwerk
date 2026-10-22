//! Kriterien-Sets (#161) in the open project, at Seam B (ADR 0001): saving, renaming and
//! deleting a Criteria Set in `cad/criteria.json` is one Undo Step „Attribute ändern“ each,
//! the sets come with the CAD Attributes, and a saved set selects through „nach Kriterien
//! auswählen“.

use application_orchestrator::{
    CadAttributeEdit, CadAttributeEntry, CadAttributeKind, ChangeEntry, ChangeOperation,
    ChangeStatus, Criterion, CriterionValue, Orchestrator, ParameterKind, ParameterSetting,
    ParameterValue,
};

mod support;
use support::{FakeEngine, UserDataFolder, orchestrator_with};

fn text(text: &str) -> Option<ParameterValue> {
    Some(ParameterValue::Text(text.to_string()))
}

fn name(name: &str) -> ParameterSetting {
    ParameterSetting {
        key: "name".to_string(),
        value: text(name),
    }
}

/// The parameter `criteria`: a row of field, operator and value per criterion.
fn criteria(criteria: &[(&str, &str, &str)]) -> ParameterSetting {
    let cell = |key: &str, value: &str| ParameterSetting {
        key: key.to_string(),
        value: text(value),
    };
    ParameterSetting {
        key: "criteria".to_string(),
        value: Some(ParameterValue::Rows(
            criteria
                .iter()
                .map(|(field, operator, value)| {
                    vec![
                        cell("field", field),
                        cell("operator", operator),
                        cell("value", value),
                    ]
                })
                .collect(),
        )),
    }
}

/// The Criteria Sets of the open project.
fn criteria_sets(orchestrator: &Orchestrator) -> Vec<CadAttributeEntry> {
    orchestrator
        .cad_attributes()
        .unwrap()
        .into_iter()
        .find(|list| list.kind == CadAttributeKind::CriteriaSet)
        .expect("the CAD Attributes should have a list of Criteria Sets")
        .entries
}

/// The criteria of `set`, from the rows of its parameter `criteria`.
fn criteria_of(set: &CadAttributeEntry) -> Vec<Criterion> {
    let rows = set
        .values
        .iter()
        .find(|value| value.key == "criteria")
        .and_then(|value| value.value.clone());
    let Some(ParameterValue::Rows(rows)) = rows else {
        panic!("a Criteria Set should have rows of criteria");
    };
    rows.iter()
        .map(|row| {
            let cell = |key: &str| {
                row.iter()
                    .find(|cell| cell.key == key)
                    .and_then(|cell| cell.value.clone())
            };
            let text = |key: &str| match cell(key) {
                Some(ParameterValue::Text(text)) => text,
                other => panic!("{key} should be a text, not {other:?}"),
            };
            Criterion {
                field: text("field"),
                operator: text("operator"),
                value: match cell("value") {
                    Some(ParameterValue::Text(text)) => Some(CriterionValue::Text(text)),
                    Some(ParameterValue::Number(number)) => Some(CriterionValue::Number(number)),
                    _ => None,
                },
            }
        })
        .collect()
}

#[test]
fn saving_renaming_and_deleting_a_criteria_set_are_one_undo_step_each() {
    let user_data = UserDataFolder::new();
    // wall-assembly-001 has the Assembly „Außenwand“, wall-direct-001 a direct thickness.
    let project = support::fixture_project("valid-thickness-rules");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    let list = orchestrator
        .cad_attributes()
        .unwrap()
        .into_iter()
        .find(|list| list.kind == CadAttributeKind::CriteriaSet)
        .unwrap();
    assert!(
        list.entries.is_empty(),
        "the fixture has no cad/criteria.json"
    );
    let columns = &list
        .parameters
        .iter()
        .find(|parameter| parameter.key == "criteria")
        .unwrap()
        .columns;
    assert_eq!(
        columns
            .iter()
            .map(|column| (column.key.as_str(), column.kind))
            .collect::<Vec<_>>(),
        [
            ("field", ParameterKind::Choice),
            ("operator", ParameterKind::Choice),
            ("value", ParameterKind::CriterionValue),
        ]
    );

    let saved = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Create {
            kind: CadAttributeKind::CriteriaSet,
            settings: vec![
                name("Aufbau Außenwand"),
                criteria(&[
                    ("type", "is", "wall"),
                    ("assembly", "is", "assembly-exterior-wall"),
                ]),
            ],
        }])
        .unwrap();

    assert_eq!(saved.status, ChangeStatus::Accepted);
    assert_eq!(saved.state.undo.as_deref(), Some("Attribute ändern"));
    assert!(saved.entries.contains(&ChangeEntry {
        entity_id: "criteria-001".to_string(),
        operation: ChangeOperation::Created,
        record_path: "cad/criteria.json".to_string(),
    }));
    let sets = criteria_sets(&orchestrator);
    assert_eq!(sets.len(), 1);
    assert_eq!(
        (sets[0].id.as_str(), sets[0].name.as_str()),
        ("criteria-001", "Aufbau Außenwand")
    );
    assert_eq!(
        orchestrator
            .select_by_criteria(&criteria_of(&sets[0]), None)
            .unwrap(),
        ["wall-assembly-001"]
    );

    let renamed = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Change {
            id: "criteria-001".to_string(),
            settings: vec![name("Außenwände")],
        }])
        .unwrap();
    let deleted = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Delete {
            id: "criteria-001".to_string(),
        }])
        .unwrap();

    assert_eq!(renamed.status, ChangeStatus::Accepted);
    assert_eq!(deleted.status, ChangeStatus::Accepted);
    assert_eq!(
        deleted.state.undo_steps,
        ["Attribute ändern", "Attribute ändern", "Attribute ändern"]
    );
    assert!(criteria_sets(&orchestrator).is_empty());

    orchestrator.undo().unwrap();

    let sets = criteria_sets(&orchestrator);
    assert_eq!(sets.len(), 1);
    assert_eq!(sets[0].name, "Außenwände");
    assert_eq!(criteria_of(&sets[0]).len(), 2);
}

#[test]
fn a_criterion_with_a_value_of_the_wrong_kind_is_blocked_and_no_undo_step() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-thickness-rules");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();

    let result = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Create {
            kind: CadAttributeKind::CriteriaSet,
            settings: vec![name("Hoch"), criteria(&[("height", "greaterThan", "hoch")])],
        }])
        .unwrap();

    assert_eq!(result.status, ChangeStatus::Blocked);
    assert_eq!(
        result.message.as_deref(),
        Some(
            "Die Attribute wurden nicht geändert: Criteria Set criteria-001 criterion 1: the \
             value of \"height\" needs to be a number in metres, not \"hoch\"."
        )
    );
    assert!(result.state.undo_steps.is_empty());
    assert!(criteria_sets(&orchestrator).is_empty());
}
