//! Notes in the merge (#384, ADR 0016) at Seam A: three project states from
//! `fixtures/merge/<case>/`. A note is a Project Record without host like a Comment Thread:
//! the merge takes it per field, so a title changed in one branch and the text in the other
//! both come through; a new note both branches gave the same ID stops the merge (ADR 0019).

use std::path::{Path, PathBuf};

use project_kernel::{
    EntityKind, MergeError, MergeInfo, MergeItem, MergeOutcome, MergePart, MergeResultOperation,
    MergeSession, ParameterState, load_project,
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
fn a_new_note_on_each_side_with_the_same_id_stops_the_merge() {
    let folder = case("notiz-gleiche-neue-id");
    let load = |side: &str| load_project(folder.join(side)).expect("fixture should load");

    let error =
        MergeSession::start(load("base"), load("target"), load("incoming"), info()).unwrap_err();

    assert_eq!(
        error,
        MergeError::SameNewId {
            entity_id: "note-001".to_string()
        },
        "no renumbering since the Main ID (ADR 0019)"
    );
}

fn start(name: &str) -> MergeSession {
    let folder = case(name);
    let load = |side: &str| load_project(folder.join(side)).expect("fixture should load");
    MergeSession::start(load("base"), load("target"), load("incoming"), info()).unwrap()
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
