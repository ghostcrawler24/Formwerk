//! A deletion against a change in the merge (#366, ADR 0016) at Seam A: three project states
//! from `fixtures/merge/<case>/`. One branch deletes the wall `wall-001` with its window, the
//! other moves the window and sets a second one into the wall. Step 2 asks once, at the
//! topmost deleted component (the wall, not every window), and the answer holds for everything
//! in it, the new window of the other branch too: „gelöscht lassen“ or „wiederherstellen wie
//! hereinkommend“ if the target deleted it, „löschen“ or „behalten“ if the incoming branch did.
//! A wall kept or restored gets its joins from the common state back.

use std::fs;
use std::path::{Path, PathBuf};

use project_kernel::{
    MergeAnswer, MergeInfo, MergeItem, MergeItemKind, MergeItemStatus, MergeResultOperation,
    MergeSession, load_project,
};
use serde_json::json;

#[test]
fn a_wall_the_target_deleted_and_the_incoming_branch_changed_inside_is_one_question() {
    let mut session = start("geloescht-gegen-geaendert");
    session.keep_all();
    session.take_all_without_conflict();

    let state = session.state();
    assert_eq!(
        rows(state.step2()),
        [Row {
            key: "res:wall-001".to_string(),
            kind: MergeItemKind::Restore,
            shown: strings(&["wall-001", "window-001", "window-002"]),
            against: strings(&["window-001", "window-002"]),
            status: MergeItemStatus::Open,
        }],
        "one question at the wall, not one per window; „Alle ohne Widerspruch übernehmen“ \
         leaves it open"
    );
    assert!(state.result().is_none());

    session.answer("res:wall-001", MergeAnswer::Take).unwrap();
    let state = session.state();
    let result = state.result().expect("both steps are done");
    assert_eq!(
        result_entries(result.entries()),
        [
            ("wall-001".to_string(), MergeResultOperation::Unchanged),
            ("wall-002".to_string(), MergeResultOperation::Unchanged),
            ("window-001".to_string(), MergeResultOperation::Updated),
            ("window-002".to_string(), MergeResultOperation::Created),
        ],
        "the wall with both windows as incoming, the join of wall-002 as in the common state"
    );
    assert!(result.report().is_success(), "{:?}", result.report());

    let outcome = session.finish("2026-11-19T10:12:00Z", "k3f9").unwrap();
    assert_eq!(
        written(&outcome),
        [
            (
                "id-counters.json".to_string(),
                Some(fixture_text(
                    "geloescht-gegen-geaendert",
                    "incoming/id-counters.json"
                ))
            ),
            (
                "objects/wall-001/object.json".to_string(),
                Some(fixture_text(
                    "geloescht-gegen-geaendert",
                    "incoming/objects/wall-001/object.json"
                ))
            ),
            (
                "objects/wall-001/window-001.json".to_string(),
                Some(fixture_text(
                    "geloescht-gegen-geaendert",
                    "incoming/objects/wall-001/window-001.json"
                ))
            ),
            (
                "objects/wall-001/window-002.json".to_string(),
                Some(fixture_text(
                    "geloescht-gegen-geaendert",
                    "incoming/objects/wall-001/window-002.json"
                ))
            ),
            (
                "objects/wall-002/object.json".to_string(),
                Some(fixture_text(
                    "geloescht-gegen-geaendert",
                    "base/objects/wall-002/object.json"
                ))
            ),
            (
                "provenance/merge/2026-11-19T10-12-00Z-k3f9.json".to_string(),
                Some(provenance_text(
                    json!([{ "entityId": "wall-001", "decision": "keep" }]),
                    json!([{ "entityId": "wall-001", "decision": "restore" }]),
                ))
            ),
        ]
    );
    assert_eq!(
        outcome.commit_message(),
        "Merge variante in main\n\n- wall-001: wiederhergestellt\n"
    );
}

#[test]
fn a_wall_the_target_deleted_left_deleted_drops_everything_the_incoming_branch_did_in_it() {
    let mut session = start("geloescht-gegen-geaendert");
    session.keep_all();
    session.answer("res:wall-001", MergeAnswer::Skip).unwrap();

    let state = session.state();
    let result = state.result().expect("both steps are done");
    assert_eq!(
        result_entries(result.entries()),
        [
            ("wall-001".to_string(), MergeResultOperation::Deleted),
            ("wall-002".to_string(), MergeResultOperation::Updated),
            ("window-001".to_string(), MergeResultOperation::Deleted),
        ],
        "the new window of the incoming branch is not in the result"
    );
    let outcome = session.finish("2026-11-19T10:12:00Z", "k3f9").unwrap();
    assert_eq!(
        written(&outcome)
            .into_iter()
            .map(|(path, _)| path)
            .collect::<Vec<_>>(),
        [
            "id-counters.json",
            "provenance/merge/2026-11-19T10-12-00Z-k3f9.json"
        ],
        "nothing of the wall is written"
    );
    assert_eq!(
        written(&outcome)[1].1,
        Some(provenance_text(
            json!([{ "entityId": "wall-001", "decision": "keep" }]),
            json!([{ "entityId": "wall-001", "decision": "keepDeleted" }]),
        ))
    );
    assert_eq!(
        outcome.commit_message(),
        "Merge variante in main

- wall-001: gelöscht gelassen
"
    );
}

#[test]
fn a_wall_the_incoming_branch_deleted_and_the_target_changed_inside_is_deleted_with_all_in_it() {
    let mut session = start("geaendert-gegen-geloescht");
    session.keep_all();
    session.take_all_without_conflict();

    let state = session.state();
    assert_eq!(
        rows(state.step2()),
        [Row {
            key: "del:wall-001".to_string(),
            kind: MergeItemKind::Deleted,
            shown: strings(&["wall-001", "window-001"]),
            against: strings(&["window-001", "window-002"]),
            status: MergeItemStatus::Open,
        }],
        "one question at the wall; „Alle ohne Widerspruch übernehmen“ leaves it open"
    );

    session.answer("del:wall-001", MergeAnswer::Take).unwrap();
    let state = session.state();
    let result = state.result().expect("both steps are done");
    assert_eq!(
        result_entries(result.entries()),
        [
            ("wall-001".to_string(), MergeResultOperation::Deleted),
            ("wall-002".to_string(), MergeResultOperation::Updated),
            ("window-001".to_string(), MergeResultOperation::Deleted),
        ],
        "the new window of the target goes with the wall"
    );
    let outcome = session.finish("2026-11-19T10:12:00Z", "k3f9").unwrap();
    assert_eq!(
        written(&outcome),
        [
            ("objects/wall-001/object.json".to_string(), None),
            ("objects/wall-001/window-001.json".to_string(), None),
            ("objects/wall-001/window-002.json".to_string(), None),
            (
                "objects/wall-002/object.json".to_string(),
                Some(fixture_text(
                    "geaendert-gegen-geloescht",
                    "incoming/objects/wall-002/object.json"
                ))
            ),
            (
                "provenance/merge/2026-11-19T10-12-00Z-k3f9.json".to_string(),
                Some(provenance_text(
                    json!([
                        { "entityId": "window-001", "decision": "keep" },
                        { "entityId": "window-002", "decision": "keep" },
                    ]),
                    json!([{ "entityId": "wall-001", "decision": "delete" }]),
                ))
            ),
        ]
    );
    assert_eq!(
        outcome.commit_message(),
        "Merge variante in main

- wall-001: gelöscht
"
    );
}

#[test]
fn a_wall_the_incoming_branch_deleted_kept_stays_as_the_target_has_it_with_its_join() {
    let mut session = start("geaendert-gegen-geloescht");
    session.keep_all();
    session.answer("del:wall-001", MergeAnswer::Skip).unwrap();

    let state = session.state();
    let result = state.result().expect("both steps are done");
    assert_eq!(
        result_entries(result.entries()),
        [
            ("wall-001".to_string(), MergeResultOperation::Unchanged),
            ("wall-002".to_string(), MergeResultOperation::Unchanged),
            ("window-001".to_string(), MergeResultOperation::Updated),
            ("window-002".to_string(), MergeResultOperation::Created),
        ]
    );
    let outcome = session.finish("2026-11-19T10:12:00Z", "k3f9").unwrap();
    assert_eq!(
        written(&outcome),
        [(
            "provenance/merge/2026-11-19T10-12-00Z-k3f9.json".to_string(),
            Some(provenance_text(
                json!([
                    { "entityId": "window-001", "decision": "keep" },
                    { "entityId": "window-002", "decision": "keep" },
                ]),
                json!([{ "entityId": "wall-001", "decision": "keep" }]),
            ))
        )],
        "the target stays as it is"
    );
    assert_eq!(
        outcome.commit_message(),
        "Merge variante in main

- wall-001: behalten
"
    );
}

/// A merge of `variante` into `main` of `fixtures/merge/geloescht-gegen-geaendert` or another
/// case.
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

/// The text of a file of the case `name`, e.g. `incoming/id-counters.json`.
fn fixture_text(name: &str, path: &str) -> String {
    fs::read_to_string(case(name).join(path)).expect("fixture file")
}

#[derive(Debug, PartialEq)]
struct Row {
    key: String,
    kind: MergeItemKind,
    shown: Vec<String>,
    against: Vec<String>,
    status: MergeItemStatus,
}

fn rows(items: &[MergeItem]) -> Vec<Row> {
    items
        .iter()
        .map(|item| Row {
            key: item.key().to_string(),
            kind: item.kind(),
            shown: item.shown().to_vec(),
            against: item.against().to_vec(),
            status: item.status().clone(),
        })
        .collect()
}

fn strings(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| id.to_string()).collect()
}

fn result_entries(
    entries: &[project_kernel::MergeResultEntry],
) -> Vec<(String, MergeResultOperation)> {
    entries
        .iter()
        .map(|entry| (entry.entity_id().to_string(), entry.operation()))
        .collect()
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
