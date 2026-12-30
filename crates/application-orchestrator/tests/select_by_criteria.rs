//! „Nach Kriterien auswählen“ (#142) in the open project, at Seam B (ADR 0001): the
//! orchestrator hands the criteria to the Project Kernel and gives the IDs it hits; it
//! changes nothing, is no Undo Step and writes no Provenance Log entry.

use application_orchestrator::{Criterion, OrchestratorError};
use serde_json::json;

mod support;
use support::{FakeEngine, UserDataFolder, orchestrator_with};

fn criterion(field: &str, operator: &str, value: serde_json::Value) -> Criterion {
    Criterion {
        field: field.to_string(),
        operator: operator.to_string(),
        value,
    }
}

fn text(text: &str) -> serde_json::Value {
    json!(text)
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
        orchestrator.select_by_criteria(&[], None, None),
        Err(OrchestratorError::NoOpenProject)
    );
    orchestrator.open_project(project.path()).unwrap();
    let files_before = files(project.path());

    let all = orchestrator.select_by_criteria(&[], None, None).unwrap();
    let ground = orchestrator
        .select_by_criteria(
            &[
                criterion("type", "is", text("wall")),
                criterion("thickness", "is", json!(0.24)),
                criterion("assembly", "is", json!(null)),
            ],
            Some("storey-ground"),
            None,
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
        .select_by_criteria(&[criterion("height", "contains", text("hoch"))], None, None)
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

#[test]
fn a_value_of_any_json_kind_reaches_the_kernel_which_names_a_wrong_one() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();

    // A truth value, a list and an object, as the AI of M10 may write them: the orchestrator
    // takes every JSON value and leaves the reason to the kernel.
    let reason = |value: serde_json::Value| {
        orchestrator
            .select_by_criteria(
                &[
                    criterion("type", "is", text("wall")),
                    criterion("thickness", "lessThan", value),
                ],
                None,
                None,
            )
            .unwrap_err()
    };

    assert_eq!(
        [
            reason(json!(true)),
            reason(json!([0.24])),
            reason(json!({ "metres": 0.24 })),
        ],
        [
            "invalid criteria: criterion 2: the value of \"thickness\" needs to be a number \
             in metres, not true",
            "invalid criteria: criterion 2: the value of \"thickness\" needs to be a number \
             in metres, not [0.24]",
            "invalid criteria: criterion 2: the value of \"thickness\" needs to be a number \
             in metres, not {\"metres\":0.24}",
        ]
        .map(|message| OrchestratorError::ProjectKernel {
            message: message.to_string()
        })
    );
}
