//! Provenance Log der KI (#227) at Seam B (ADR 0001): every order in Approval and Full
//! Access that proposed something leaves one file under `provenance/ai/` of the project
//! with the order, the decision over each of its entries and the tokens it used; Approval
//! writes it once every entry is decided (rejected ones included), Full Access once the
//! entries are applied, and an open set that lapses with its open entries rejected as
//! „verfallen“ (E3). Ask writes nothing, and Rückgängig does not take the file back. The
//! tests read the files back through the Project Kernel.

use std::path::Path;
use std::sync::{Arc, Mutex};

use ai_provider::ScriptedProvider;
use application_orchestrator::ai::{
    AiCancel, AiDecision, AiMode, AiOrder, AiOrderStatus, run_ai_order,
};
use application_orchestrator::{AiAccess, ChangeStatus, Orchestrator};
use project_kernel::{
    ChangeOperation, ProvenanceDecision, ProvenanceEntry, ProvenanceMode, ProvenanceResultEntry,
    ProvenanceTokens, load_project,
};

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, folder_contents, orchestrator_with};

/// The fixture `valid-wall-hosted-opening` (wall-001 with a window) open in a new
/// orchestrator whose only AI provider plays `script`.
fn open_with(user_data: &UserDataFolder, script: &str) -> (Mutex<Orchestrator>, ProjectFixture) {
    let project = support::fixture_project("valid-wall-hosted-opening");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator.add_ai_provider(
        "fake",
        "Fake",
        Arc::new(ScriptedProvider::from_json(script).unwrap()),
    );
    (Mutex::new(orchestrator), project)
}

fn order(mode: AiMode, text: &str) -> AiOrder {
    AiOrder {
        max_rounds: None,
        text: text.to_string(),
        mode,
        provider: None,
        model: Some("modell-x".to_string()),
    }
}

/// Runs the order `text` in `mode`; it must come to an answer.
fn run(orchestrator: &Mutex<Orchestrator>, mode: AiMode, text: &str) {
    let end = run_ai_order(orchestrator, &order(mode, text), &AiCancel::new());
    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
}

/// „Änderung vorschlagen“ of a straight wall from `start` to `end` on the Storey „Ground
/// Storey“, `thickness` thick, as JSON for the script.
fn propose_wall(start: [f64; 2], end: [f64; 2], thickness: f64) -> String {
    format!(
        r#"{{ "name": "propose_change", "arguments": {{ "change": {{
            "type": "createWall", "baseStorey": "storey-ground",
            "start": [{}, {}], "end": [{}, {}],
            "parameters": [
                {{ "key": "height", "value": 2.8 }},
                {{ "key": "thickness", "value": {thickness} }}
            ]
        }} }} }}"#,
        start[0], start[1], end[0], end[1]
    )
}

/// The script of an AI that proposes `calls` in one round, then answers.
fn proposing(calls: &[String]) -> String {
    format!(
        r#"[ {{ "toolCalls": [{}], "tokens": {{ "input": 100, "output": 10 }} }},
             {{ "text": "Fertig.", "tokens": {{ "input": 50, "output": 5 }} }} ]"#,
        calls.join(", ")
    )
}

/// The Provenance Logs of the project in `folder`: each file name with its entries; every
/// line in them must be valid.
fn logs(folder: &Path) -> Vec<(String, Vec<ProvenanceEntry>)> {
    load_project(folder)
        .unwrap()
        .provenance_logs()
        .iter()
        .map(|log| {
            assert_eq!(log.invalid_lines(), [], "{:?}", log.record_path());
            (
                project_kernel::format_project_record_path(log.record_path()),
                log.entries().to_vec(),
            )
        })
        .collect()
}

/// The one Provenance Log of the project in `folder`, with its one entry.
fn the_entry(folder: &Path) -> ProvenanceEntry {
    let mut logs = logs(folder);
    assert_eq!(logs.len(), 1, "one file per order: {logs:?}");
    let (path, mut entries) = logs.remove(0);
    assert!(path.starts_with("provenance/ai/"), "{path}");
    assert_eq!(entries.len(), 1, "one line per file: {entries:?}");
    entries.remove(0)
}

/// A result entry; `operation` as the file writes it: `created`, `updated` or `deleted`.
fn result(
    entity_id: Option<&str>,
    operation: Option<&str>,
    decision: ProvenanceDecision,
    title: &str,
    message: Option<&str>,
) -> ProvenanceResultEntry {
    ProvenanceResultEntry {
        entity_id: entity_id.map(str::to_string),
        operation: operation.map(|operation| match operation {
            "created" => ChangeOperation::Created,
            "updated" => ChangeOperation::Updated,
            "deleted" => ChangeOperation::Deleted,
            other => panic!("no operation {other}"),
        }),
        decision,
        title: title.to_string(),
        message: message.map(str::to_string),
        patch: None,
    }
}

#[test]
fn an_approval_order_with_one_wall_accepted_and_one_rejected_leaves_one_file_once_decided() {
    let user_data = UserDataFolder::new();
    let (orchestrator, project) = open_with(
        &user_data,
        &proposing(&[
            propose_wall([0.0, 5.0], [4.0, 5.0], 0.24),
            propose_wall([0.0, 8.0], [4.0, 8.0], 0.24),
        ]),
    );

    run(
        &orchestrator,
        AiMode::Approval,
        "Lege zwei Wände an, neben #wall-001",
    );
    assert_eq!(logs(project.path()), [], "nothing is decided yet");
    orchestrator
        .lock()
        .unwrap()
        .decide_ai_entries(&[1], AiDecision::Accept)
        .unwrap();
    assert_eq!(logs(project.path()), [], "entry 2 is still open");
    orchestrator
        .lock()
        .unwrap()
        .decide_ai_entries(&[2], AiDecision::Reject)
        .unwrap();

    let entry = the_entry(project.path());
    assert_eq!(entry.provider, "fake");
    assert_eq!(entry.model.as_deref(), Some("modell-x"));
    assert_eq!(entry.mode, ProvenanceMode::Approval);
    assert_eq!(entry.request, "Lege zwei Wände an, neben #wall-001");
    assert_eq!(
        entry.result.entries,
        [
            result(
                Some("wall-002"),
                Some("created"),
                ProvenanceDecision::Accepted,
                "Wand anlegen",
                None
            ),
            result(
                Some("wall-003"),
                Some("created"),
                ProvenanceDecision::Rejected,
                "Wand anlegen",
                None
            ),
        ]
    );
    assert_eq!(entry.repair_attempts, 0);
    assert_eq!(
        entry.tokens,
        ProvenanceTokens {
            input: 150,
            output: 15
        }
    );
    assert!(
        entry.time.ends_with('Z') && entry.time.len() == 20,
        "{}",
        entry.time
    );
}

#[test]
fn an_approval_order_with_everything_rejected_leaves_a_file_too() {
    let user_data = UserDataFolder::new();
    let (orchestrator, project) = open_with(
        &user_data,
        &proposing(&[propose_wall([0.0, 5.0], [4.0, 5.0], 0.24)]),
    );
    run(&orchestrator, AiMode::Approval, "Lege eine Wand an");

    orchestrator
        .lock()
        .unwrap()
        .decide_ai_entries(&[1], AiDecision::Reject)
        .unwrap();

    let entry = the_entry(project.path());
    assert_eq!(
        entry.result.entries,
        [result(
            Some("wall-002"),
            Some("created"),
            ProvenanceDecision::Rejected,
            "Wand anlegen",
            None
        )]
    );
}

#[test]
fn an_approval_order_that_proposes_nothing_leaves_no_file() {
    let user_data = UserDataFolder::new();
    let (orchestrator, project) = open_with(
        &user_data,
        r#"[
            { "toolCalls": [] },
            { "text": "Nur eine Antwort." }
        ]"#,
    );
    run(&orchestrator, AiMode::Approval, "Sag etwas");

    assert_eq!(
        logs(project.path()),
        [],
        "an order without a proposal changes nothing"
    );
}

#[test]
fn a_full_access_order_leaves_one_file_after_applying_that_undo_does_not_take_back() {
    let user_data = UserDataFolder::new();
    let (orchestrator, project) = open_with(
        &user_data,
        &proposing(&[
            propose_wall([0.0, 5.0], [4.0, 5.0], 0.24),
            propose_wall([0.0, 8.0], [4.0, 8.0], 0.24),
        ]),
    );

    run(&orchestrator, AiMode::FullAccess, "Lege zwei Wände an");

    let entry = the_entry(project.path());
    assert_eq!(entry.mode, ProvenanceMode::FullAccess);
    assert_eq!(entry.request, "Lege zwei Wände an");
    assert_eq!(
        entry.result.entries,
        [
            result(
                Some("wall-002"),
                Some("created"),
                ProvenanceDecision::Accepted,
                "Wand anlegen",
                None
            ),
            result(
                Some("wall-003"),
                Some("created"),
                ProvenanceDecision::Accepted,
                "Wand anlegen",
                None
            ),
        ]
    );
    let file = logs(project.path())[0].0.clone();

    let undone = orchestrator.lock().unwrap().undo().unwrap();

    assert_eq!(undone.state.undo_steps, Vec::<String>::new());
    assert!(!project.path().join("objects/wall-002").exists());
    assert!(
        project.path().join(&file).is_file(),
        "Rückgängig leaves the Provenance Log"
    );
    let redone = orchestrator.lock().unwrap().redo().unwrap();
    assert_eq!(redone.state.undo_steps, ["KI: Lege zwei Wände an"]);
    assert_eq!(logs(project.path()).len(), 1);
}

#[test]
fn blocked_entries_are_recorded_with_their_reason_and_the_repair_attempt_is_counted() {
    let user_data = UserDataFolder::new();
    let replacement = propose_wall([0.0, 5.0], [4.0, 5.0], 0.0).replacen(
        r#""arguments": {"#,
        r#""arguments": { "replaces": 1,"#,
        1,
    );
    let (orchestrator, project) = open_with(
        &user_data,
        &format!(
            r#"[
                {{ "toolCalls": [{}, {}, {}], "tokens": {{ "input": 100, "output": 10 }} }},
                {{ "toolCalls": [{replacement}], "tokens": {{ "input": 200, "output": 20 }} }},
                {{ "text": "Zwei gingen nicht.", "tokens": {{ "input": 50, "output": 5 }} }}
            ]"#,
            propose_wall([0.0, 5.0], [4.0, 5.0], 0.0),
            propose_wall([0.0, 8.0], [4.0, 8.0], 0.24),
            r#"{ "name": "propose_change", "arguments": { "change": {
                "type": "moveObjects", "entityIds": ["wall-001"], "offset": [1, 0]
            } } }"#,
        ),
    );
    orchestrator
        .lock()
        .unwrap()
        .change_ai_access(&["wall-001".to_string()], AiAccess::Locked)
        .unwrap();

    run(&orchestrator, AiMode::FullAccess, "Drei Dinge");

    let entry = the_entry(project.path());
    assert_eq!(entry.repair_attempts, 1);
    assert_eq!(
        entry.tokens,
        ProvenanceTokens {
            input: 350,
            output: 35
        }
    );
    let entries = entry.result.entries;
    assert_eq!(entries.len(), 3, "{entries:?}");
    // Invalid also after its repair: it names no 3D Object, only the kernel's reason.
    assert_eq!(entries[0].entity_id, None);
    assert_eq!(entries[0].operation, None);
    assert_eq!(entries[0].decision, ProvenanceDecision::Blocked);
    assert_eq!(entries[0].title, "Wand anlegen");
    assert!(
        entries[0]
            .message
            .as_deref()
            .is_some_and(|message| message.contains("thickness")),
        "{:?}",
        entries[0].message
    );
    assert_eq!(
        entries[1],
        result(
            Some("wall-002"),
            Some("created"),
            ProvenanceDecision::Accepted,
            "Wand anlegen",
            None
        )
    );
    // Locked for the AI: the locked 3D Object is named.
    assert_eq!(
        entries[2],
        result(
            Some("wall-001"),
            None,
            ProvenanceDecision::Blocked,
            "Verschieben",
            Some("Die Wand wall-001 ist für die KI gesperrt")
        )
    );
}

#[test]
fn every_order_has_a_file_of_its_own() {
    let user_data = UserDataFolder::new();
    let (orchestrator, project) = open_with(
        &user_data,
        &format!(
            r#"[
                {{ "toolCalls": [{}] }}, {{ "text": "Eins." }},
                {{ "toolCalls": [{}] }}, {{ "text": "Zwei." }}
            ]"#,
            propose_wall([0.0, 5.0], [4.0, 5.0], 0.24),
            propose_wall([0.0, 8.0], [4.0, 8.0], 0.24),
        ),
    );

    run(&orchestrator, AiMode::FullAccess, "Erste Wand");
    run(&orchestrator, AiMode::FullAccess, "Zweite Wand");

    let logs = logs(project.path());
    assert_eq!(logs.len(), 2);
    assert_ne!(logs[0].0, logs[1].0);
    let mut requests: Vec<&str> = logs
        .iter()
        .map(|(_, entries)| entries[0].request.as_str())
        .collect();
    requests.sort_unstable();
    assert_eq!(requests, ["Erste Wand", "Zweite Wand"]);
    for (path, _) in &logs {
        // provenance/ai/<yyyymmdd>-<hhmmss>-<six hex digits>.jsonl
        let name = path.strip_prefix("provenance/ai/").unwrap();
        let stem = name.strip_suffix(".jsonl").expect(path);
        let parts: Vec<&str> = stem.split('-').collect();
        assert_eq!(parts.len(), 3, "{path}");
        assert!(
            parts[0].len() == 8 && parts[0].bytes().all(|b| b.is_ascii_digit()),
            "{path}"
        );
        assert!(
            parts[1].len() == 6 && parts[1].bytes().all(|b| b.is_ascii_digit()),
            "{path}"
        );
        assert!(
            parts[2].len() == 6 && parts[2].bytes().all(|b| b.is_ascii_hexdigit()),
            "{path}"
        );
    }
}

#[test]
fn an_ask_order_writes_no_file() {
    let user_data = UserDataFolder::new();
    let (orchestrator, project) = open_with(
        &user_data,
        r#"[
            { "toolCalls": [{ "name": "overview" }] },
            { "text": "Es gibt eine Wand." }
        ]"#,
    );
    let before = folder_contents(project.path());

    run(&orchestrator, AiMode::Ask, "Was gibt es?");

    assert_eq!(folder_contents(project.path()), before);
}

#[test]
fn the_log_names_the_standard_model_of_the_user_when_the_order_names_none() {
    let user_data = UserDataFolder::new();
    let (orchestrator, project) = open_with(
        &user_data,
        &proposing(&[propose_wall([0.0, 5.0], [4.0, 5.0], 0.24)]),
    );
    orchestrator
        .lock()
        .unwrap()
        .set_default_model("fake", Some("modell-standard"))
        .unwrap();
    let order = AiOrder {
        max_rounds: None,
        model: None,
        ..order(AiMode::FullAccess, "Lege eine Wand an")
    };

    let end = run_ai_order(&orchestrator, &order, &AiCancel::new());

    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    assert_eq!(
        the_entry(project.path()).model.as_deref(),
        Some("modell-standard")
    );
}

/// E3: an open AI Change Set that lapses leaves its file too, the entries still open in it
/// rejected as lapsed, with the reason.
#[test]
fn an_open_set_a_new_order_discards_leaves_a_file_with_its_open_entries_lapsed() {
    let user_data = UserDataFolder::new();
    let (orchestrator, project) = open_with(
        &user_data,
        &format!(
            r#"[ {{ "toolCalls": [{}, {}] }}, {{ "text": "Fertig." }},
                 {{ "text": "Eine Wand mehr." }} ]"#,
            propose_wall([0.0, 5.0], [4.0, 5.0], 0.24),
            propose_wall([0.0, 8.0], [4.0, 8.0], 0.24),
        ),
    );
    run(&orchestrator, AiMode::Approval, "Lege zwei Wände an");
    orchestrator
        .lock()
        .unwrap()
        .decide_ai_entries(&[1], AiDecision::Accept)
        .unwrap();

    run(&orchestrator, AiMode::Ask, "Was hat sich getan?");

    let entry = the_entry(project.path());
    assert_eq!(entry.request, "Lege zwei Wände an");
    assert_eq!(
        entry.result.entries,
        [
            result(
                Some("wall-002"),
                Some("created"),
                ProvenanceDecision::Accepted,
                "Wand anlegen",
                None
            ),
            result(
                Some("wall-003"),
                Some("created"),
                ProvenanceDecision::Rejected,
                "Wand anlegen",
                Some("verfallen: neuer Auftrag")
            ),
        ]
    );
}

#[test]
fn closing_the_project_lets_the_open_set_lapse_into_a_file() {
    let user_data = UserDataFolder::new();
    let (orchestrator, project) = open_with(
        &user_data,
        &proposing(&[propose_wall([0.0, 5.0], [4.0, 5.0], 0.24)]),
    );
    run(&orchestrator, AiMode::Approval, "Lege eine Wand an");

    orchestrator.lock().unwrap().close_project();

    assert_eq!(
        the_entry(project.path()).result.entries,
        [result(
            Some("wall-002"),
            Some("created"),
            ProvenanceDecision::Rejected,
            "Wand anlegen",
            Some("verfallen: Projekt geschlossen")
        )]
    );
}

#[test]
fn an_open_set_a_change_of_the_user_makes_invalid_lapses_into_a_file() {
    let user_data = UserDataFolder::new();
    let (orchestrator, project) = open_with(
        &user_data,
        r#"[
            { "toolCalls": [ { "name": "propose_change", "arguments": { "change": {
                "type": "moveObjects", "entityIds": ["wall-001"], "offset": [1, 0]
            } } } ] },
            { "text": "Verschoben." }
        ]"#,
    );
    run(&orchestrator, AiMode::Approval, "Verschiebe die Wand");

    orchestrator
        .lock()
        .unwrap()
        .delete_objects(&["wall-001".to_string()])
        .unwrap();

    assert_eq!(orchestrator.lock().unwrap().ai_open_set(), None);
    let entries = the_entry(project.path()).result.entries;
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert_eq!(
        (entries[0].decision, entries[0].title.as_str()),
        (ProvenanceDecision::Rejected, "Verschieben")
    );
    let message = entries[0].message.clone().unwrap_or_default();
    assert!(
        message.starts_with("verfallen: durch eine Änderung ungültig: ")
            && message.contains("wall-001"),
        "{message}"
    );
}

#[test]
fn a_log_that_cannot_be_written_in_approval_is_told_with_the_decision() {
    let user_data = UserDataFolder::new();
    let (orchestrator, project) = open_with(
        &user_data,
        &proposing(&[propose_wall([0.0, 5.0], [4.0, 5.0], 0.24)]),
    );
    run(&orchestrator, AiMode::Approval, "Lege eine Wand an");
    // A file where the folder of the logs belongs: no log can be written there.
    std::fs::create_dir_all(project.path().join("provenance")).unwrap();
    std::fs::write(project.path().join("provenance/ai"), "").unwrap();

    let rejected = orchestrator
        .lock()
        .unwrap()
        .decide_ai_entries(&[1], AiDecision::Reject)
        .unwrap();

    assert_eq!(rejected.status, ChangeStatus::Accepted);
    assert!(
        rejected.notice.as_deref().is_some_and(
            |notice| notice.starts_with("Der Provenance Log konnte nicht geschrieben werden")
        ),
        "{:?}",
        rejected.notice
    );
}
