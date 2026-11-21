//! Comment Threads in the merge (#395, Stories 47, 49, ADR 0016) at Seam A: three project
//! states from `fixtures/merge/<case>/`. A thread is an entry without host, merged per field:
//! the replies of both branches (`entries` by key) come together without a contradiction,
//! „erledigt“ in one branch and a reply in the other go per field. A new thread both branches
//! gave the same ID is renumbered in the incoming branch like a component, and its
//! `objectRefs` follow a renumbered component.

use std::path::{Path, PathBuf};

use project_kernel::{
    EntityKind, MergeAnswer, MergeInfo, MergeItem, MergeOutcome, MergePart, MergeResultOperation,
    MergeSession, ParameterState, load_project,
};
use serde_json::{Value, json};

#[test]
fn replies_of_both_branches_come_together_and_resolved_goes_per_field() {
    let mut session = start("antworten-auf-beiden-seiten");

    let state = session.state();
    assert_eq!(
        rows(state.step1()),
        [(
            "chg:comment-001".to_string(),
            vec![(
                "entries.20261119T101500Z-t001".to_string(),
                ParameterState::Missing,
                set(reply(
                    "Bernd",
                    "2026-11-19T10:15:00Z",
                    "Brüstung ist 0,9 m hoch"
                )),
            )]
        )]
    );
    assert_eq!(state.step1()[0].host_id(), None, "a thread has no host");
    assert_eq!(
        session.part("comment-001"),
        Some(MergePart::RecordWithoutHost {
            kind: EntityKind::CommentThread
        })
    );

    session.keep_all();
    let state = session.state();
    assert_eq!(
        rows(state.step2()),
        [(
            "chg:comment-001".to_string(),
            // In the order of the fields of the record.
            vec![
                ("resolved".to_string(), set(json!(false)), set(json!(true))),
                (
                    "entries.20261119T102000Z-i001".to_string(),
                    ParameterState::Missing,
                    set(reply(
                        "Clara",
                        "2026-11-19T10:20:00Z",
                        "In variante geprüft"
                    )),
                ),
            ]
        )]
    );
    assert!(
        state.step2()[0].conflicts().is_empty(),
        "a reply on each side is no contradiction"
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
        [("comment-001", MergeResultOperation::Updated)]
    );

    let outcome = session.finish("2026-11-19T10:30:00Z", "k3f9").unwrap();
    assert_eq!(
        written_json(&outcome, "comments/comment-001.json"),
        json!({
            "id": "comment-001",
            "recordSchemaVersion": 1,
            "type": "commentThread",
            "references": { "objectRefs": ["wall-001"] },
            "resolved": true,
            "entries": {
                "20261119T100000Z-b001": reply("Anna", "2026-11-19T10:00:00Z", "Brüstung prüfen"),
                "20261119T101500Z-t001":
                    reply("Bernd", "2026-11-19T10:15:00Z", "Brüstung ist 0,9 m hoch"),
                "20261119T102000Z-i001":
                    reply("Clara", "2026-11-19T10:20:00Z", "In variante geprüft"),
            }
        })
    );
    assert_eq!(
        written_paths(&outcome),
        [
            "comments/comment-001.json",
            "provenance/merge/2026-11-19T10-30-00Z-k3f9.json"
        ]
    );
}

#[test]
fn a_new_thread_on_each_side_is_renumbered_and_its_object_refs_follow_the_wall() {
    let mut session = start("kommentar-umnummeriert");
    session.keep_all();
    session.take_all_without_conflict();

    let state = session.state();
    assert_eq!(keys(state.step1()), ["new:wall-003", "new:comment-002"]);
    assert_eq!(keys(state.step2()), ["new:wall-004", "new:comment-003"]);
    assert_eq!(state.step2()[1].renamed_from(), Some("comment-002"));
    let result = state.result().expect("both steps are done");
    assert!(result.report().is_success());

    let outcome = session.finish("2026-11-19T10:30:00Z", "k3f9").unwrap();
    assert_eq!(
        written_json(&outcome, "comments/comment-003.json"),
        json!({
            "id": "comment-003",
            "recordSchemaVersion": 1,
            "type": "commentThread",
            "references": { "objectRefs": ["wall-001", "wall-004"] },
            "resolved": false,
            "entries": {
                "20261119T102000Z-i001": reply(
                    "Clara",
                    "2026-11-19T10:20:00Z",
                    "Trennwand an die Aussenwand anschliessen"
                ),
            }
        }),
        "the thread of the incoming branch keeps pointing at its own wall"
    );
    assert!(
        !written_paths(&outcome).contains(&"comments/comment-002.json".to_string()),
        "the target's thread stays as it is"
    );
    assert_eq!(
        written_json(&outcome, "id-counters.json")["counters"],
        json!({ "comment": 3, "wall": 4 })
    );
    assert_eq!(
        written_json(&outcome, "provenance/merge/2026-11-19T10-30-00Z-k3f9.json")["renumbered"],
        json!([
            { "from": "wall-003", "to": "wall-004", "branch": "variante" },
            { "from": "comment-002", "to": "comment-003", "branch": "variante" },
        ])
    );
    assert_eq!(
        outcome.commit_message(),
        "Merge variante in main\n\n\
         - wall-003 aus variante heißt jetzt wall-004\n\
         - comment-002 aus variante heißt jetzt comment-003\n"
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

fn reply(author: &str, time: &str, text: &str) -> Value {
    json!({ "author": author, "time": time, "text": text })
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

#[test]
fn two_different_links_to_an_issue_contradict_in_the_one_field_issue() {
    let mut session = start("kommentar-verschieden-verknuepft");
    session.keep_all();

    let state = session.state();
    assert_eq!(
        rows(state.step2()),
        [(
            "chg:comment-001".to_string(),
            vec![(
                "issue".to_string(),
                ParameterState::Missing,
                set(json!("https://github.com/anna/haus/issues/13")),
            )]
        )]
    );
    let conflicts = state.step2()[0].conflicts();
    assert_eq!(
        conflicts
            .iter()
            .map(|conflict| (conflict.path(), conflict.target(), conflict.incoming()))
            .collect::<Vec<_>>(),
        [(
            "issue",
            &set(json!("https://github.com/anna/haus/issues/12")),
            &set(json!("https://github.com/anna/haus/issues/13")),
        )],
        "one contradiction for the whole link"
    );
    assert!(
        session.state().result().is_none(),
        "the contradiction is not decided yet"
    );

    session
        .answer("chg:comment-001|issue", MergeAnswer::Incoming)
        .expect("the contradiction exists");
    assert!(session.state().result().is_some());
    let outcome = session.finish("2026-11-19T10:30:00Z", "k3f9").unwrap();
    assert_eq!(
        written_json(&outcome, "comments/comment-001.json")["issue"],
        "https://github.com/anna/haus/issues/13"
    );
}
