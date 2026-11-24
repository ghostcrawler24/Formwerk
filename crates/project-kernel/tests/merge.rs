//! The merge of two Model Branches per component (#363, ADR 0016) at Seam A: three project
//! states from `fixtures/merge/<case>/` (the common state, the target, the incoming branch),
//! the entries of both steps, the answers „Alle behalten“ and „Alle ohne Widerspruch
//! übernehmen“, the result against the common state and the records the finish writes.

use std::fs;
use std::path::{Path, PathBuf};

use project_kernel::{
    MergeAnswer, MergeError, MergeInfo, MergeItem, MergeItemKind, MergeItemStatus,
    MergeResultOperation, MergeSession, ParameterState, load_project,
};
use serde_json::json;

#[test]
fn different_parameters_of_the_same_wall_come_together_without_a_question() {
    let mut session = start("verschiedene-parameter");

    let state = session.state();
    assert_eq!(
        items(state.step1()),
        [(
            "chg:wall-001".to_string(),
            MergeItemKind::Updated,
            "wall-001".to_string(),
            vec![("parameters.height".to_string(), set(2.8), set(3.0))],
            MergeItemStatus::Open,
        )]
    );
    assert_eq!(
        items(state.step2()),
        [(
            "chg:wall-001".to_string(),
            MergeItemKind::Updated,
            "wall-001".to_string(),
            vec![("parameters.thickness".to_string(), set(0.3), set(0.36))],
            MergeItemStatus::Open,
        )]
    );
    assert!(state.step2()[0].conflicts().is_empty());
    assert!(!state.step1_done());
    assert!(state.result().is_none());

    session.keep_all();
    let state = session.state();
    assert_eq!(
        state.step1()[0].status(),
        &MergeItemStatus::Decided(MergeAnswer::Keep)
    );
    assert!(state.step1_done());
    assert_eq!(state.step2()[0].status(), &MergeItemStatus::Open);
    assert!(state.result().is_none(), "the result waits for both steps");

    session.take_all_without_conflict();
    let state = session.state();
    assert_eq!(
        state.step2()[0].status(),
        &MergeItemStatus::Decided(MergeAnswer::Take)
    );
    assert!(state.step2_done());
    let result = state.result().expect("both steps are done");
    assert_eq!(
        result
            .entries()
            .iter()
            .map(|entry| (
                entry.entity_id().to_string(),
                entry.operation(),
                parameters(entry.parameter_changes())
            ))
            .collect::<Vec<_>>(),
        [(
            "wall-001".to_string(),
            MergeResultOperation::Updated,
            vec![
                ("parameters.height".to_string(), set(2.8), set(3.0)),
                ("parameters.thickness".to_string(), set(0.3), set(0.36)),
            ]
        )]
    );
    assert!(result.report().is_success(), "{:?}", result.report());

    let outcome = session
        .finish("2026-11-19T10:12:00Z", "k3f9")
        .expect("the result has no errors");
    assert_eq!(
        written(&outcome),
        [
            (
                "objects/wall-001/object.json".to_string(),
                Some(wall_text(
                    "Aussenwand Süd",
                    [0.0, 0.0],
                    [6.0, 0.0],
                    "3.0",
                    "0.36"
                ))
            ),
            (
                "provenance/merge/2026-11-19T10-12-00Z-k3f9.json".to_string(),
                Some(provenance_text(
                    &[("wall-001", "keep")],
                    &[("wall-001", "take")]
                ))
            ),
        ]
    );
    assert_eq!(outcome.commit_message(), "Merge variante in main\n");
}

#[test]
fn a_new_wall_on_each_side_both_stay_and_the_counters_take_the_highest() {
    let mut session = start("neue-wand-auf-jeder-seite");

    let state = session.state();
    let created = |id: &str| {
        (
            format!("new:{id}"),
            MergeItemKind::Created,
            id.to_string(),
            Vec::new(),
            MergeItemStatus::Open,
        )
    };
    assert_eq!(items(state.step1()), [created("wall-002")]);
    assert_eq!(items(state.step2()), [created("wall-003")]);

    session.keep_all();
    session.take_all_without_conflict();
    let state = session.state();
    let result = state.result().expect("both steps are done");
    assert_eq!(
        result
            .entries()
            .iter()
            .map(|entry| (entry.entity_id().to_string(), entry.operation()))
            .collect::<Vec<_>>(),
        [
            ("wall-002".to_string(), MergeResultOperation::Created),
            ("wall-003".to_string(), MergeResultOperation::Created),
        ]
    );
    assert!(result.report().is_success(), "{:?}", result.report());

    let outcome = session.finish("2026-11-19T10:12:00Z", "k3f9").unwrap();
    assert_eq!(
        written(&outcome),
        [
            (
                "id-counters.json".to_string(),
                Some(
                    "{\n  \"recordSchemaVersion\": 1,\n  \"type\": \"idCounters\",\n  \
                     \"counters\": {\n    \"wall\": 3\n  }\n}\n"
                        .to_string()
                )
            ),
            // Word for word as the incoming branch has it.
            (
                "objects/wall-003/object.json".to_string(),
                Some(
                    fs::read_to_string(
                        case("neue-wand-auf-jeder-seite")
                            .join("incoming/objects/wall-003/object.json")
                    )
                    .unwrap()
                    .replace("\r\n", "\n")
                )
            ),
            (
                "provenance/merge/2026-11-19T10-12-00Z-k3f9.json".to_string(),
                Some(provenance_text(
                    &[("wall-002", "keep")],
                    &[("wall-003", "take")]
                ))
            ),
        ]
    );
}

#[test]
fn the_merge_finishes_only_after_both_steps() {
    let mut session = start("verschiedene-parameter");

    assert_eq!(
        session.finish("2026-11-19T10:12:00Z", "k3f9").unwrap_err(),
        MergeError::NotDone
    );
    // An answer of step 2 waits for step 1.
    assert_eq!(
        session
            .answer("chg:wall-001", MergeAnswer::Take)
            .unwrap_err(),
        MergeError::StepOneFirst
    );
    session.keep_all();
    assert_eq!(
        session.finish("2026-11-19T10:12:00Z", "k3f9").unwrap_err(),
        MergeError::NotDone
    );
}

#[test]
fn a_change_taken_back_in_step_one_and_one_not_taken_in_step_two_stay_out_of_the_result() {
    let mut session = start("verschiedene-parameter");

    session.answer("chg:wall-001", MergeAnswer::Revert).unwrap();
    session.answer("chg:wall-001", MergeAnswer::Skip).unwrap();
    let state = session.state();
    let result = state.result().expect("both steps are done");
    assert_eq!(
        result
            .entries()
            .iter()
            .map(|entry| (entry.entity_id().to_string(), entry.operation()))
            .collect::<Vec<_>>(),
        [("wall-001".to_string(), MergeResultOperation::Unchanged)]
    );

    let outcome = session.finish("2026-11-19T10:12:00Z", "k3f9").unwrap();
    // The wall of the common state, word for word.
    assert_eq!(
        written(&outcome)[0],
        (
            "objects/wall-001/object.json".to_string(),
            Some(
                fs::read_to_string(
                    case("verschiedene-parameter").join("base/objects/wall-001/object.json")
                )
                .unwrap()
                .replace("\r\n", "\n")
            )
        )
    );
    assert_eq!(
        outcome.commit_message(),
        "Merge variante in main\n\n- wall-001: zurückgenommen\n- wall-001: nicht übernommen\n"
    );
}

#[test]
fn a_height_taken_back_stands_as_in_the_common_state_and_step_two_is_counted_again() {
    let mut session = start("hoehe-auf-beiden-seiten");

    // Both sides changed the height: a contradiction in step 2.
    let state = session.state();
    assert_eq!(state.step2()[0].conflicts().len(), 1);

    session.answer("chg:wall-001", MergeAnswer::Revert).unwrap();
    let state = session.state();
    assert_eq!(
        state.step1()[0].status(),
        &MergeItemStatus::Decided(MergeAnswer::Revert)
    );
    // The target stands as in the common state, so only the incoming change is left.
    assert!(state.step2()[0].conflicts().is_empty());
    assert_eq!(
        parameters(state.step2()[0].parameter_changes()),
        [("parameters.height".to_string(), set(2.8), set(3.2))]
    );

    // An answer is changeable until the finish; the contradiction is back.
    session.answer("chg:wall-001", MergeAnswer::Keep).unwrap();
    assert_eq!(session.state().step2()[0].conflicts().len(), 1);
}

#[test]
fn a_new_wall_taken_back_takes_its_new_window_with_it() {
    let mut session = start("neue-wand-mit-fenster");

    let state = session.state();
    let keys: Vec<(&str, &MergeItemStatus)> = state
        .step1()
        .iter()
        .map(|item| (item.key(), item.status()))
        .collect();
    assert_eq!(
        keys,
        [
            ("new:wall-002", &MergeItemStatus::Open),
            (
                "new:window-001",
                &MergeItemStatus::Locked {
                    blocker: "wall-002".to_string()
                }
            ),
        ],
        "the join of wall-001 to the new wall is no row of its own"
    );

    session.answer("new:wall-002", MergeAnswer::Revert).unwrap();
    let state = session.state();
    assert_eq!(
        state.step1()[1].status(),
        &MergeItemStatus::Dropped {
            host: "wall-002".to_string()
        }
    );
    assert!(state.step1_done());

    session.take_all_without_conflict();
    let outcome = session.finish("2026-11-19T10:12:00Z", "k3f9").unwrap();
    let written = written(&outcome);
    let paths: Vec<(&str, bool)> = written
        .iter()
        .map(|(path, text)| (path.as_str(), text.is_some()))
        .collect();
    assert_eq!(
        paths,
        [
            ("objects/wall-001/object.json", true),
            ("objects/wall-002/object.json", false),
            ("objects/wall-002/window-001.json", false),
            ("provenance/merge/2026-11-19T10-12-00Z-k3f9.json", true),
        ],
        "new wall and new window of the target are removed again"
    );
    // The wall-001 has the join of the target no more: the common state plus the incoming change.
    assert!(
        !written[0].1.as_ref().unwrap().contains("connections"),
        "{:?}",
        written[0]
    );
    assert!(written[0].1.as_ref().unwrap().contains("0.36"));
}

#[test]
fn a_deleted_wall_with_its_join_to_a_partner_wall_is_one_row() {
    let mut session = start("wand-loeschen-mit-anschluss");

    let state = session.state();
    assert_eq!(
        state
            .step1()
            .iter()
            .map(|item| (item.key(), item.kind()))
            .collect::<Vec<_>>(),
        [("del:wall-002", MergeItemKind::Deleted)],
        "the join lost on wall-001 belongs to the row of wall-002"
    );

    session.answer("del:wall-002", MergeAnswer::Revert).unwrap();
    session.take_all_without_conflict();
    let state = session.state();
    let result = state.result().expect("both steps are done");
    assert_eq!(
        result
            .entries()
            .iter()
            .map(|entry| (entry.entity_id().to_string(), entry.operation()))
            .collect::<Vec<_>>(),
        [
            ("wall-001".to_string(), MergeResultOperation::Updated),
            ("wall-002".to_string(), MergeResultOperation::Unchanged),
        ]
    );
    let result_wall = &result.entries()[0];
    assert_eq!(
        parameters(result_wall.parameter_changes()),
        [("parameters.thickness".to_string(), set(0.3), set(0.36))],
        "the join stands as in the common state again"
    );
}

/// A merge of `variante` into `main` of the case `name`.
fn start(name: &str) -> MergeSession {
    let folder = case(name);
    let load = |side: &str| load_project(folder.join(side)).expect("fixture should load");
    MergeSession::start(
        load("base"),
        load("target"),
        load("incoming"),
        MergeInfo {
            target: "main".to_string(),
            source: "variante".to_string(),
            base_commit: "b".repeat(40),
            target_commit: "t".repeat(40),
            source_commit: "s".repeat(40),
        },
    )
    .unwrap()
}

fn case(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/merge")
        .join(name)
}

type ItemView = (
    String,
    MergeItemKind,
    String,
    Vec<(String, ParameterState, ParameterState)>,
    MergeItemStatus,
);

fn items(items: &[MergeItem]) -> Vec<ItemView> {
    items
        .iter()
        .map(|item| {
            (
                item.key().to_string(),
                item.kind(),
                item.entity_id().to_string(),
                parameters(item.parameter_changes()),
                item.status().clone(),
            )
        })
        .collect()
}

fn parameters(
    changes: &[project_kernel::ParameterChange],
) -> Vec<(String, ParameterState, ParameterState)> {
    changes
        .iter()
        .map(|change| {
            (
                change.path().to_string(),
                change.before().clone(),
                change.after().clone(),
            )
        })
        .collect()
}

fn set(value: f64) -> ParameterState {
    ParameterState::Set(json!(value))
}

/// The records the finish writes: path and text, `None` for one it deletes.
fn written(outcome: &project_kernel::MergeOutcome) -> Vec<(String, Option<String>)> {
    outcome
        .records()
        .iter()
        .map(|record| (path_text(record.path()), record.after().map(str::to_string)))
        .collect()
}

fn path_text(path: &Path) -> String {
    path.components()
        .map(|component| component.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

/// A wall record as the kernel writes it.
fn wall_text(name: &str, start: [f64; 2], end: [f64; 2], height: &str, thickness: &str) -> String {
    format!(
        "{{\n  \"id\": \"wall-001\",\n  \"recordSchemaVersion\": 1,\n  \"type\": \"wall\",\n  \
         \"role\": \"block\",\n  \"name\": \"{name}\",\n  \"layerRef\": \"layer-001\",\n  \
         \"references\": {{\n    \"baseStorey\": \"storey-ground\"\n  }},\n  \"placement\": {{\n    \
         \"coordinateFrame\": \"project\",\n    \"axis\": [\n      [\n        {:?},\n        {:?},\n        \
         0.0\n      ],\n      [\n        {:?},\n        {:?},\n        0.0\n      ]\n    ]\n  }},\n  \
         \"parameters\": {{\n    \"height\": {height},\n    \"thickness\": {thickness}\n  }}\n}}\n",
        start[0], start[1], end[0], end[1]
    )
}

/// The Provenance file of a merge of `variante` into `main` with the answers of both steps.
fn provenance_text(step1: &[(&str, &str)], step2: &[(&str, &str)]) -> String {
    let answers = |answers: &[(&str, &str)]| {
        answers
            .iter()
            .map(|(entity_id, decision)| json!({ "entityId": entity_id, "decision": decision }))
            .collect::<Vec<_>>()
    };
    let mut text = serde_json::to_string_pretty(&json!({
        "time": "2026-11-19T10:12:00Z",
        "target": "main",
        "source": "variante",
        "baseCommit": "b".repeat(40),
        "targetCommit": "t".repeat(40),
        "sourceCommit": "s".repeat(40),
        "mainIds": [],
        "answers": { "step1": answers(step1), "step2": answers(step2), "fixes": [] },
    }))
    .unwrap();
    text.push('\n');
    text
}
