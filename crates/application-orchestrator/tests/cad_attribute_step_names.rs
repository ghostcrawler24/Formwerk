//! Eigene Namen der Undo-Schritte von „Attribute ändern“ (#174) at Seam B (ADR 0001): the
//! Ebenen-Panel, the right-click menu, the Layer Combinations and the surface catalogue
//! change CAD Attributes under a name of their own, e.g. „Layer ändern“, which Rückgängig
//! and Wiederholen show; without one the step is „Attribute ändern“.

use application_orchestrator::{CadAttributeEdit, ChangeStatus, ParameterSetting, ParameterValue};

mod support;
use support::{FakeEngine, UserDataFolder, orchestrator_with};

fn hidden(id: &str) -> CadAttributeEdit {
    CadAttributeEdit::Change {
        id: id.to_string(),
        settings: vec![ParameterSetting {
            key: "visible".to_string(),
            value: Some(ParameterValue::Switch(false)),
        }],
    }
}

#[test]
fn attribute_aendern_with_a_name_of_its_own_is_the_undo_step_of_that_name() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();

    let changed = orchestrator
        .change_cad_attributes_named(&[hidden("layer-001")], "Layer ausblenden")
        .unwrap();

    assert_eq!(
        changed.status,
        ChangeStatus::Accepted,
        "{:?}",
        changed.message
    );
    assert_eq!(changed.state.undo.as_deref(), Some("Layer ausblenden"));
    assert_eq!(changed.state.undo_steps, ["Layer ausblenden"]);

    let undone = orchestrator.undo().unwrap();

    assert_eq!(undone.status, ChangeStatus::Accepted);
    assert_eq!(undone.state.undo, None);
    assert_eq!(undone.state.redo.as_deref(), Some("Layer ausblenden"));

    let unnamed = orchestrator
        .change_cad_attributes(&[hidden("layer-001")])
        .unwrap();

    assert_eq!(unnamed.state.undo.as_deref(), Some("Attribute ändern"));
}
