//! Notes in the merge (#384, ADR 0016) at Seam A: three project states from
//! `fixtures/merge/<case>/`. A note is a Project Record without host like a Comment Thread:
//! the merge takes it per field, so a title changed in one branch and the text in the other
//! both come through; a new note both branches gave the same ID is renumbered in the
//! incoming branch, so neither note is lost.

use std::path::{Path, PathBuf};

use project_kernel::{
    EntityKind, MergeInfo, MergeItem, MergeOutcome, MergePart, MergeResultOperation, MergeSession,
    ParameterState, load_project,
};
use serde_json::{Value, json};

#[test]
fn title_in_one_branch_and_text_in_the_other_both_come_through() {
    let mut session = start("notiz-titel-und-text");

    let state = session.state();
    assert_eq!(
        rows(state.step1()),
        [(
            "chg:note-001".to_string(),
            vec![(
                "title".to_string(),
                set(json!("Besprechung")),
                set(json!("Besprechung 20.11.")),
            )]
        )]
    );
    assert_eq!(state.step1()[0].host_id(), None, "a note has no host");
    assert_eq!(
        session.part("note-001"),
        Some(MergePart::RecordWithoutHost {
            kind: EntityKind::Note
        })
    );

    session.keep_all();
    let state = session.state();
    assert_eq!(
        rows(state.step2()),
        [(
            "chg:note-001".to_string(),
            vec![(
                "text".to_string(),
                set(json!("Brüstung mit Bauherr klären")),
                set(json!("Brüstung mit Bauherr klären, Höhe 0,9 m")),
            )]
        )]
    );
    assert!(
        state.step2()[0].conflicts().is_empty(),
        "title and text are no contradiction"
    );
    session.take_all_without_conflict();
    let state = session.state();
    let result = state.result().expect("both steps are done");
    assert!(result.report().is_success());
    assert_eq!(
        result
            .entries()
            .iter()
            .map(|entry| (entry.entity_id(), entry.operation()))
            .collect::<Vec<_>>(),
        [("note-001", MergeResultOperation::Updated)]
    );

    let outcome = session.finish("2026-11-19T10:30:00Z", "k3f9").unwrap();
    assert_eq!(
        written_json(&outcome, "notes/note-001.json"),
        json!({
            "id": "note-001",
            "recordSchemaVersion": 1,
            "type": "note",
            "title": "Besprechung 20.11.",
            "text": "Brüstung mit Bauherr klären, Höhe 0,9 m",
            "author": "Anna",
            "created": "2026-11-19T10:00:00Z",
        })
    );
}

#[test]
fn a_new_note_on_each_side_with_the_same_id_keeps_both_notes() {
    let mut session = start("notiz-gleiche-neue-id");
    session.keep_all();
    session.take_all_without_conflict();

    let state = session.state();
    assert_eq!(keys(state.step1()), ["new:note-001"]);
    assert_eq!(keys(state.step2()), ["new:note-002"]);
    assert_eq!(state.step2()[0].renamed_from(), Some("note-001"));
    let result = state.result().expect("both steps are done");
    assert!(result.report().is_success());

    let outcome = session.finish("2026-11-19T10:30:00Z", "k3f9").unwrap();
    assert_eq!(
        written_json(&outcome, "notes/note-002.json"),
        json!({
            "id": "note-002",
            "recordSchemaVersion": 1,
            "type": "note",
            "title": "Ortstermin",
            "text": "Zufahrt vermessen",
            "author": "Clara",
            "created": "2026-11-19T10:20:00Z",
        }),
        "the note of the incoming branch is renumbered"
    );
    assert!(
        !written_paths(&outcome).contains(&"notes/note-001.json".to_string()),
        "the target's note stays as it is"
    );
    assert_eq!(
        written_json(&outcome, "id-counters.json")["counters"],
        json!({ "note": 2, "wall": 1 })
    );
    assert_eq!(
        written_json(&outcome, "provenance/merge/2026-11-19T10-30-00Z-k3f9.json")["renumbered"],
        json!([{ "from": "note-001", "to": "note-002", "branch": "variante" }])
    );
}

fn start(name: &str) -> MergeSession {
    let folder = case(name);
    let load = |side: &str| load_project(folder.join(side)).expect("fixture should load");
    MergeSession::start(load("base"), load("target"), load("incoming"), info())
}

fn info() -> MergeInfo {
    MergeInfo {
        target: "main".to_string(),
        source: "variante".to_string(),
        base_commit: "b".repeat(40),
        target_commit: "t".repeat(40),
        source_commit: "s".repeat(40),
    }
}

fn case(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/merge")
        .join(name)
}

fn set(value: Value) -> ParameterState {
    ParameterState::Set(value)
}

fn keys(items: &[MergeItem]) -> Vec<&str> {
    items.iter().map(MergeItem::key).collect()
}

type ParameterView = (String, ParameterState, ParameterState);

/// Key and changed parameters of each entry.
fn rows(items: &[MergeItem]) -> Vec<(String, Vec<ParameterView>)> {
    items
        .iter()
        .map(|item| {
            (
                item.key().to_string(),
                item.parameter_changes()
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

/// The paths of the records the finish writes, in order.
fn written_paths(outcome: &MergeOutcome) -> Vec<String> {
    outcome
        .records()
        .iter()
        .map(|record| path_text(record.path()))
        .collect()
}

/// The JSON the finish writes to `path`.
fn written_json(outcome: &MergeOutcome, path: &str) -> Value {
    let record = outcome
        .records()
        .iter()
        .find(|record| path_text(record.path()) == path)
        .unwrap_or_else(|| panic!("{path} is written"));
    serde_json::from_str(record.after().expect("written, not deleted")).unwrap()
}

fn path_text(path: &Path) -> String {
    path.components()
        .map(|component| component.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}
