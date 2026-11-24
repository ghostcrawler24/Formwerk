//! The check of a merge result and its repairs (#369, ADR 0016) at Seam A: the case
//! `fixtures/merge/einzeln-passend-zusammen-nicht/`, a window the target moves to the end of
//! its 6 m wall (centre 5.2, width 1.2) while the incoming branch shortens the wall to 4.5 m.
//! Each side alone is valid, together the window no longer touches its wall (ADR 0018): a
//! Validation Error that blocks the finish until „Einpassen“, „Verschieben…“ or „Weglassen“
//! repairs it. A window that only reaches beyond its wall is no error of the result.

use std::path::{Path, PathBuf};

use project_kernel::{
    MergeAnswer, MergeError, MergeFix, MergeInfo, MergeOutcome, MergeResultOperation, MergeSession,
    ProjectSnapshot, ValidationSeverity, load_project,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

#[test]
fn a_window_that_fits_on_each_side_but_does_not_touch_its_wall_together_is_an_error() {
    let session = answered();

    let state = session.state();
    let result = state.result().expect("both steps are done");
    assert_eq!(
        errors(&state),
        [(
            "window-001".to_string(),
            Some("subblockDetached".to_string())
        )]
    );
    assert_eq!(result.fixable(), ["window-001".to_string()]);
    assert_eq!(
        session.finish(TIME, "k3f9").unwrap_err(),
        MergeError::ResultHasErrors { error_count: 1 }
    );
}

#[test]
fn fitting_the_window_into_its_wall_repairs_the_result() {
    let mut session = answered();

    session.fix("window-001", MergeFix::Fit).unwrap();
    let state = session.state();
    let result = state.result().unwrap();
    assert!(result.report().is_success(), "{:?}", result.report());
    assert!(result.fixable().is_empty());
    assert_eq!(result.fixes(), [("window-001".to_string(), MergeFix::Fit)]);

    let outcome = session.finish(TIME, "k3f9").expect("the error is repaired");
    assert_eq!(centre(&outcome), Some(3.9));
    assert_eq!(
        fixes(&outcome),
        json!([{ "entityId": "window-001", "fix": "fit" }])
    );
    assert_eq!(
        outcome.commit_message(),
        "Merge variante in main\n\n- window-001: eingepasst\n"
    );
}

#[test]
fn moving_the_window_along_its_wall_repairs_the_result() {
    let mut session = answered();

    // Still off the wall: the error stays, and the next repair replaces this one.
    session
        .fix(
            "window-001",
            MergeFix::Move {
                center_distance: 5.4,
            },
        )
        .unwrap();
    assert_eq!(errors(&session.state()).len(), 1);
    session
        .fix(
            "window-001",
            MergeFix::Move {
                center_distance: 3.0,
            },
        )
        .unwrap();
    assert!(session.state().result().unwrap().report().is_success());

    let outcome = session.finish(TIME, "k3f9").unwrap();
    assert_eq!(centre(&outcome), Some(3.0));
    assert_eq!(
        fixes(&outcome),
        json!([{ "entityId": "window-001", "fix": "move", "centerDistanceAlongHost": 3.0 }])
    );
    assert_eq!(
        outcome.commit_message(),
        "Merge variante in main\n\n- window-001: verschoben\n"
    );
}

#[test]
fn omitting_the_window_repairs_the_result() {
    let mut session = answered();

    session.fix("window-001", MergeFix::Omit).unwrap();
    let state = session.state();
    let result = state.result().unwrap();
    assert!(result.report().is_success(), "{:?}", result.report());
    assert_eq!(
        result
            .entries()
            .iter()
            .map(|entry| (entry.entity_id().to_string(), entry.operation()))
            .collect::<Vec<_>>(),
        [
            ("wall-001".to_string(), MergeResultOperation::Updated),
            ("window-001".to_string(), MergeResultOperation::Deleted),
        ]
    );

    let outcome = session.finish(TIME, "k3f9").unwrap();
    assert!(
        outcome
            .records()
            .iter()
            .any(|record| path_text(record.path()) == WINDOW && record.after().is_none()),
        "the window is deleted"
    );
    assert_eq!(
        fixes(&outcome),
        json!([{ "entityId": "window-001", "fix": "omit" }])
    );
}

#[test]
fn a_repair_drops_with_a_note_once_a_changed_answer_takes_the_error_away() {
    let mut session = answered();
    session.fix("window-001", MergeFix::Fit).unwrap();

    // The window back where the common state has it: it fits the shortened wall.
    session
        .answer("chg:window-001", MergeAnswer::Revert)
        .unwrap();
    let state = session.state();
    let result = state.result().expect("step 2 keeps its answer");
    assert!(result.report().is_success());
    assert!(result.fixes().is_empty());
    assert_eq!(
        state.notes(),
        ["„Einpassen“ an window-001 entfällt: window-001 hat im Ergebnis keinen Fehler mehr."]
    );

    let outcome = session.finish(TIME, "k3f9").unwrap();
    assert_eq!(
        centre(&outcome),
        Some(2.0),
        "as in the common state, not fitted"
    );
    assert_eq!(fixes(&outcome), json!([]));
}

#[test]
fn a_repair_waits_for_the_result_and_needs_an_error() {
    let mut session = start();
    assert_eq!(
        session.fix("window-001", MergeFix::Fit).unwrap_err(),
        MergeError::NotDone
    );

    let mut session = answered();
    assert_eq!(
        session.fix("wall-001", MergeFix::Omit).unwrap_err(),
        MergeError::NoErrorToFix {
            entity_id: "wall-001".to_string()
        }
    );
}

#[test]
fn a_window_that_only_reaches_beyond_its_wall_together_is_no_error_of_the_result() {
    // The incoming branch shortens the wall to 5 m only: the window from 4.6 to 5.8 m reaches
    // beyond it and still touches it.
    let incoming = side_copy("incoming");
    let wall = "objects/wall-001/object.json";
    let mut record: Value =
        serde_json::from_str(&std::fs::read_to_string(incoming.path().join(wall)).unwrap())
            .unwrap();
    record["placement"]["axis"][1][0] = Value::from(5.0);
    incoming.write(wall, serde_json::to_string_pretty(&record).unwrap());
    let mut session = start_with(load_project(incoming.path()).unwrap());
    session.keep_all();
    session.take_all_without_conflict();

    let state = session.state();
    let result = state.result().expect("both steps are done");
    assert!(result.report().is_success(), "{:?}", result.report());
    assert!(result.fixable().is_empty());
    let outcome = session.finish(TIME, "k3f9").expect("nothing to repair");
    // The target keeps its window at 5.2 m as it is, so the finish writes no window.
    assert_eq!(centre(&outcome), None);
    assert_eq!(fixes(&outcome), json!([]));
}

const TIME: &str = "2026-11-19T10:12:00Z";
const WINDOW: &str = "objects/wall-001/window-001.json";

/// The merge with both steps done: the moved window kept, the shorter wall taken.
fn answered() -> MergeSession {
    let mut session = start();
    session.keep_all();
    session.take_all_without_conflict();
    session
}

fn start() -> MergeSession {
    start_with(load_project(folder().join("incoming")).expect("fixture should load"))
}

fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/merge/einzeln-passend-zusammen-nicht")
}

/// The merge of the case with `incoming` as the incoming branch.
fn start_with(incoming: ProjectSnapshot) -> MergeSession {
    let load = |side: &str| load_project(folder().join(side)).expect("fixture should load");
    MergeSession::start(
        load("base"),
        load("target"),
        incoming,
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

/// The Validation Errors of the result: component and code.
fn errors(state: &project_kernel::MergeState) -> Vec<(String, Option<String>)> {
    state
        .result()
        .unwrap()
        .report()
        .diagnostics_of(ValidationSeverity::Error)
        .map(|error| {
            (
                error.project_entity_id().unwrap_or_default().to_string(),
                error.code().map(str::to_string),
            )
        })
        .collect()
}

/// The centre of the window the finish writes, `None` if it does not write the window.
fn centre(outcome: &MergeOutcome) -> Option<f64> {
    let record = outcome
        .records()
        .iter()
        .find(|record| path_text(record.path()) == WINDOW)?;
    let json: Value = serde_json::from_str(record.after()?).unwrap();
    json.pointer("/parameters/opening/centerDistanceAlongHost")?
        .as_f64()
}

/// `answers.fixes` of the Provenance file of the merge.
fn fixes(outcome: &MergeOutcome) -> Value {
    let record = outcome
        .records()
        .iter()
        .find(|record| path_text(record.path()).starts_with("provenance/merge/"))
        .expect("the finish writes a Provenance file");
    let json: Value = serde_json::from_str(record.after().unwrap()).unwrap();
    json["answers"]["fixes"].clone()
}

/// A copy of the side `side` of the case in a folder of its own.
fn side_copy(side: &str) -> ProjectFixture {
    fn copy(fixture: &ProjectFixture, root: &Path, folder: &Path) {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                copy(fixture, root, &path);
            } else {
                let relative = path_text(path.strip_prefix(root).unwrap());
                fixture.write(&relative, std::fs::read(&path).unwrap());
            }
        }
    }
    let fixture = ProjectFixture::empty_folder("projekt");
    let root = folder().join(side);
    copy(&fixture, &root, &root);
    fixture
}

fn path_text(path: &Path) -> String {
    path.components()
        .map(|component| component.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}
