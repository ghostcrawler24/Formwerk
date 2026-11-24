//! Step 2 of the merge with contradictions per parameter (#365, ADR 0016) at Seam A: three
//! project states from `fixtures/merge/<case>/`, a parameter both branches changed answered
//! „wie Ziel“ or „wie hereinkommend“ while the other parameters come along, a parameter
//! missing on one side (the value of the type) against one set on the other, a new wall not
//! taken with its window, and a contradiction that goes when step 1 takes the parameter back.

use std::fs;
use std::path::{Path, PathBuf};

use project_kernel::{
    MergeAnswer, MergeError, MergeInfo, MergeItem, MergeItemStatus, MergeResultOperation,
    MergeSession, ParameterState, load_project,
};
use serde_json::json;

#[test]
fn the_same_parameter_changed_differently_is_a_contradiction_answered_like_the_incoming_branch() {
    let mut session = start("gleicher-parameter");
    session.keep_all();

    let state = session.state();
    assert_eq!(
        conflicts(&state.step2()[0]),
        [(
            "parameters.height".to_string(),
            set(2.8),
            set(3.0),
            set(3.2),
            None
        )]
    );
    assert_eq!(state.step2()[0].status(), &MergeItemStatus::Open);

    // „Alle ohne Widerspruch übernehmen“ leaves the contradiction open.
    session.take_all_without_conflict();
    let state = session.state();
    assert_eq!(state.step2()[0].status(), &MergeItemStatus::Open);
    assert!(state.result().is_none(), "the result waits for the answer");

    session
        .answer("chg:wall-001|parameters.height", MergeAnswer::Incoming)
        .unwrap();
    let state = session.state();
    assert_eq!(
        conflicts(&state.step2()[0])[0].4,
        Some(MergeAnswer::Incoming)
    );
    assert!(state.step2_done());
    let result = state.result().expect("every contradiction is answered");
    assert_eq!(
        result_entries(result.entries()),
        [(
            "wall-001".to_string(),
            MergeResultOperation::Updated,
            vec![
                ("parameters.height".to_string(), set(2.8), set(3.2)),
                // The parameter without a contradiction comes along.
                ("parameters.thickness".to_string(), set(0.3), set(0.36)),
            ]
        )]
    );

    let outcome = session.finish("2026-11-19T10:12:00Z", "k3f9").unwrap();
    assert_eq!(
        written(&outcome),
        [
            // Word for word as the incoming branch has it.
            (
                "objects/wall-001/object.json".to_string(),
                Some(fixture_text(
                    "gleicher-parameter/incoming/objects/wall-001/object.json"
                ))
            ),
            (
                "provenance/merge/2026-11-19T10-12-00Z-k3f9.json".to_string(),
                Some(provenance_text(
                    json!([{ "entityId": "wall-001", "decision": "keep" }]),
                    json!([{
                        "entityId": "wall-001",
                        "path": "parameters.height",
                        "decision": "incoming"
                    }])
                ))
            ),
        ]
    );
    assert_eq!(
        outcome.commit_message(),
        "Merge variante in main\n\n- wall-001 parameters.height: wie variante\n"
    );
}

#[test]
fn a_contradiction_answered_like_the_target_keeps_its_value_and_takes_the_other_parameters() {
    let mut session = start("gleicher-parameter");
    session.keep_all();
    session
        .answer("chg:wall-001|parameters.height", MergeAnswer::Target)
        .unwrap();

    let state = session.state();
    let result = state.result().expect("every contradiction is answered");
    assert_eq!(
        result_entries(result.entries()),
        [(
            "wall-001".to_string(),
            MergeResultOperation::Updated,
            vec![
                ("parameters.height".to_string(), set(2.8), set(3.0)),
                ("parameters.thickness".to_string(), set(0.3), set(0.36)),
            ]
        )]
    );

    let outcome = session.finish("2026-11-19T10:12:00Z", "k3f9").unwrap();
    assert_eq!(
        written(&outcome)[0],
        (
            "objects/wall-001/object.json".to_string(),
            Some(wall_text("3.0", "0.36"))
        )
    );
    assert_eq!(
        outcome.commit_message(),
        "Merge variante in main\n\n- wall-001 parameters.height: wie main\n"
    );
}

#[test]
fn a_contradiction_is_answered_per_parameter_not_as_a_whole() {
    let mut session = start("gleicher-parameter");
    session.keep_all();

    assert_eq!(
        session
            .answer("chg:wall-001", MergeAnswer::Take)
            .unwrap_err(),
        MergeError::AnswerPerParameter {
            entity_id: "wall-001".to_string()
        }
    );
    assert_eq!(
        session
            .answer("chg:wall-001|parameters.thickness", MergeAnswer::Incoming)
            .unwrap_err(),
        MergeError::UnknownEntry {
            key: "chg:wall-001|parameters.thickness".to_string()
        }
    );
}

#[test]
fn a_type_reset_against_a_changed_frame_width_is_a_contradiction_not_unchanged() {
    let mut session = start("typ-zuruecksetzen");
    session.keep_all();

    let state = session.state();
    assert_eq!(state.step2()[0].key(), "chg:window-001");
    assert_eq!(
        conflicts(&state.step2()[0]),
        [(
            "parameters.frame".to_string(),
            ParameterState::Set(json!({ "width": 0.08 })),
            ParameterState::Set(json!({ "width": 0.1 })),
            ParameterState::Missing,
            None
        )]
    );

    session
        .answer("chg:window-001|parameters.frame", MergeAnswer::Incoming)
        .unwrap();
    let outcome = session.finish("2026-11-19T10:12:00Z", "k3f9").unwrap();
    assert_eq!(
        written(&outcome)[0],
        (
            "objects/wall-001/window-001.json".to_string(),
            Some(fixture_text(
                "typ-zuruecksetzen/incoming/objects/wall-001/window-001.json"
            ))
        )
    );
}

#[test]
fn a_new_wall_not_taken_takes_its_new_window_with_it() {
    let mut session = start("neue-wand-mit-fenster-widerspruch");

    let state = session.state();
    assert!(state.step1().is_empty());
    assert_eq!(
        statuses(state.step2()),
        [
            ("new:wall-002".to_string(), MergeItemStatus::Open),
            (
                "new:window-001".to_string(),
                MergeItemStatus::Locked {
                    blocker: "wall-002".to_string()
                }
            ),
        ]
    );

    session.answer("new:wall-002", MergeAnswer::Skip).unwrap();
    let state = session.state();
    assert_eq!(
        statuses(state.step2()),
        [
            (
                "new:wall-002".to_string(),
                MergeItemStatus::Decided(MergeAnswer::Skip)
            ),
            (
                "new:window-001".to_string(),
                MergeItemStatus::Dropped {
                    host: "wall-002".to_string()
                }
            ),
        ]
    );
    let result = state.result().expect("both steps are done");
    assert!(result.entries().is_empty(), "{:?}", result.entries());

    let outcome = session.finish("2026-11-19T10:12:00Z", "k3f9").unwrap();
    assert!(
        written(&outcome)
            .iter()
            .all(|(path, _)| !path.starts_with("objects/")),
        "{:?}",
        written(&outcome)
    );
}

#[test]
fn a_contradiction_goes_when_step_one_takes_the_parameter_back() {
    let mut session = start("gleicher-parameter");
    session.keep_all();
    session
        .answer("chg:wall-001|parameters.height", MergeAnswer::Target)
        .unwrap();

    session.answer("chg:wall-001", MergeAnswer::Revert).unwrap();
    let state = session.state();
    let item = &state.step2()[0];
    assert!(item.conflicts().is_empty(), "{:?}", item.conflicts());
    // Only „übernehmen“ is left; the answer to the contradiction dropped.
    assert_eq!(item.status(), &MergeItemStatus::Open);
    assert!(state.result().is_none());

    session.answer("chg:wall-001", MergeAnswer::Take).unwrap();
    let outcome = session.finish("2026-11-19T10:12:00Z", "k3f9").unwrap();
    assert_eq!(
        written(&outcome)[0],
        (
            "objects/wall-001/object.json".to_string(),
            Some(fixture_text(
                "gleicher-parameter/incoming/objects/wall-001/object.json"
            ))
        )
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

fn fixture_text(path: &str) -> String {
    fs::read_to_string(case(path))
        .unwrap()
        .replace("\r\n", "\n")
}

type ConflictView = (
    String,
    ParameterState,
    ParameterState,
    ParameterState,
    Option<MergeAnswer>,
);

fn conflicts(item: &MergeItem) -> Vec<ConflictView> {
    item.conflicts()
        .iter()
        .map(|conflict| {
            (
                conflict.path().to_string(),
                conflict.base().clone(),
                conflict.target().clone(),
                conflict.incoming().clone(),
                conflict.answer(),
            )
        })
        .collect()
}

fn statuses(items: &[MergeItem]) -> Vec<(String, MergeItemStatus)> {
    items
        .iter()
        .map(|item| (item.key().to_string(), item.status().clone()))
        .collect()
}

type ResultView = (
    String,
    MergeResultOperation,
    Vec<(String, ParameterState, ParameterState)>,
);

fn result_entries(entries: &[project_kernel::MergeResultEntry]) -> Vec<ResultView> {
    entries
        .iter()
        .map(|entry| {
            (
                entry.entity_id().to_string(),
                entry.operation(),
                entry
                    .parameter_changes()
                    .iter()
                    .map(|change| {
                        (
                            change.path().to_string(),
                            change.before().clone(),
                            change.after().clone(),
                        )
                    })
                    .collect(),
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

/// The wall `wall-001` of the case `gleicher-parameter` as the kernel writes it.
fn wall_text(height: &str, thickness: &str) -> String {
    format!(
        "{{\n  \"id\": \"wall-001\",\n  \"recordSchemaVersion\": 1,\n  \"type\": \"wall\",\n  \
         \"role\": \"block\",\n  \"name\": \"Aussenwand Süd\",\n  \"layerRef\": \"layer-001\",\n  \
         \"references\": {{\n    \"baseStorey\": \"storey-ground\"\n  }},\n  \"placement\": {{\n    \
         \"coordinateFrame\": \"project\",\n    \"axis\": [\n      [\n        0.0,\n        0.0,\n        \
         0.0\n      ],\n      [\n        6.0,\n        0.0,\n        0.0\n      ]\n    ]\n  }},\n  \
         \"parameters\": {{\n    \"height\": {height},\n    \"thickness\": {thickness}\n  }}\n}}\n"
    )
}

/// The Provenance file of a merge of `variante` into `main` with the answers of both steps.
fn provenance_text(step1: serde_json::Value, step2: serde_json::Value) -> String {
    let mut text = serde_json::to_string_pretty(&json!({
        "time": "2026-11-19T10:12:00Z",
        "target": "main",
        "source": "variante",
        "baseCommit": "b".repeat(40),
        "targetCommit": "t".repeat(40),
        "sourceCommit": "s".repeat(40),
        "mainIds": [],
        "answers": { "step1": step1, "step2": step2, "fixes": [] },
    }))
    .unwrap();
    text.push('\n');
    text
}
