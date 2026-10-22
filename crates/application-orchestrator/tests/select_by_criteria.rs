//! „Nach Kriterien auswählen“ (#142) in the open project, at Seam B (ADR 0001): the
//! orchestrator hands the criteria to the Project Kernel and gives the IDs it hits; it
//! changes nothing, is no Undo Step and writes no Provenance Log entry.

use application_orchestrator::{Criterion, CriterionValue, OrchestratorError};

mod support;
use support::{FakeEngine, UserDataFolder, orchestrator_with};

fn criterion(field: &str, operator: &str, value: Option<CriterionValue>) -> Criterion {
    Criterion {
        field: field.to_string(),
        operator: operator.to_string(),
        value,
    }
}

fn text(text: &str) -> Option<CriterionValue> {
    Some(CriterionValue::Text(text.to_string()))
}

/// The files of the project folder, the repository included.
fn files(folder: &std::path::Path) -> Vec<(String, Vec<u8>)> {
    support::folder_contents(folder)
}

#[test]
fn the_criteria_select_the_ids_the_kernel_hits_without_changing_anything() {
    let user_data = UserDataFolder::new();
    // wall-001 and wall-003 on storey-ground, wall-002 on storey-upper.
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    assert_eq!(
        orchestrator.select_by_criteria(&[], None),
        Err(OrchestratorError::NoOpenProject)
    );
    orchestrator.open_project(project.path()).unwrap();
    let files_before = files(project.path());

    let all = orchestrator.select_by_criteria(&[], None).unwrap();
    let ground = orchestrator
        .select_by_criteria(
            &[
                criterion("type", "is", text("wall")),
                criterion("thickness", "is", Some(CriterionValue::Number(0.24))),
                criterion("assembly", "is", None),
            ],
            Some("storey-ground"),
        )
        .unwrap();

    assert_eq!(all, ["wall-001", "wall-002", "wall-003"]);
    assert_eq!(ground, ["wall-001", "wall-003"]);
    let state = orchestrator.project_state().unwrap();
    assert_eq!((state.undo, state.redo), (None, None));
    assert!(state.undo_steps.is_empty());
    assert_eq!(files(project.path()), files_before);
}

#[test]
fn invalid_criteria_are_an_error_with_the_reason_of_the_kernel() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();

    let error = orchestrator
        .select_by_criteria(&[criterion("height", "contains", text("hoch"))], None)
        .unwrap_err();

    assert_eq!(
        error,
        OrchestratorError::ProjectKernel {
            message: "invalid criteria: criterion 1: the field \"height\" has no operator \
                      \"contains\"; it has is, isNot, lessThan, greaterThan"
                .to_string()
        }
    );
}
