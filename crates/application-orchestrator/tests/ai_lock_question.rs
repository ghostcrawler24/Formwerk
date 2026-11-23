//! Nachfrage bei Sperren (#226) at Seam B (ADR 0001): an entry of an AI Change Set that
//! would change a component locked for the AI (AI Access or a locked Layer) is blocked
//! without an AI Repair Attempt and asks the user, in Approval as in Full Access. *Einmalig
//! erlauben* checks it again with the permission, which holds for this order only; *Sperre
//! aufheben* frees the components as a change of the user (its own Undo Step) and checks it
//! again. A locked Layer offers only *Einmalig erlauben*. In Full Access an entry the user
//! allows is applied at once; in Approval it becomes acceptable.

use std::sync::{Arc, Mutex};

use ai_provider::{AiMessage, AiRequest, ScriptedProvider};
use application_orchestrator::ai::{
    AiCancel, AiDecision, AiEntryStatus, AiLockAnswer, AiLockQuestion, AiMode, AiOpenSet, AiOrder,
    AiOrderEnd, AiOrderStatus, AiProposed, run_ai_order,
};
use application_orchestrator::{AiAccess, ChangeStatus, Orchestrator};
use project_kernel::{ProvenanceDecision, load_project};

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, orchestrator_with};

/// The record of wall-001 in `project`.
fn wall(project: &ProjectFixture) -> String {
    std::fs::read_to_string(project.path().join("objects/wall-001/object.json")).unwrap()
}

/// The fixture `valid-wall-hosted-opening` (wall-001 with a window and a door) open in a new
/// orchestrator whose only AI provider plays `script`; with `locked_layer`, the Layer of
/// wall-001 is locked.
fn open_with(
    user_data: &UserDataFolder,
    script: &str,
    locked_layer: bool,
) -> (Mutex<Orchestrator>, ProjectFixture, Arc<ScriptedProvider>) {
    let project = support::fixture_project("valid-wall-hosted-opening");
    if locked_layer {
        project.write(
            "cad/layers.json",
            r#"{
  "recordSchemaVersion": 1,
  "entries": [
    { "id": "layer-001", "name": "Wand", "visible": true, "locked": true }
  ]
}
"#,
        );
    }
    let provider = Arc::new(ScriptedProvider::from_json(script).unwrap());
    let mut orchestrator = orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator.add_ai_provider("fake", "Fake", provider.clone());
    (Mutex::new(orchestrator), project, provider)
}

/// Locks wall-001 for the AI, the Schloss of the Bauteil-Liste.
fn lock_wall(orchestrator: &Mutex<Orchestrator>) {
    orchestrator
        .lock()
        .unwrap()
        .change_ai_access(&["wall-001".to_string()], AiAccess::Locked)
        .unwrap();
}

/// The script of an AI that proposes to move wall-001 by 1 m in one round and then answers,
/// `orders` times in a row.
fn moving_wall(orders: usize) -> String {
    let order = r#"
        { "toolCalls": [ { "name": "propose_change", "arguments": { "change": {
            "type": "moveObjects", "entityIds": ["wall-001"], "offset": [1, 0]
        } } } ] },
        { "text": "Verschoben." }"#;
    format!("[{}]", vec![order; orders].join(","))
}

fn run(orchestrator: &Mutex<Orchestrator>, mode: AiMode) -> AiOrderEnd {
    let order = AiOrder {
        max_rounds: None,
        text: "Verschiebe die Wand".to_string(),
        mode,
        provider: None,
        model: None,
    };
    let end = run_ai_order(orchestrator, &order, &AiCancel::new());
    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    end
}

fn open_set(orchestrator: &Mutex<Orchestrator>) -> Option<AiOpenSet> {
    orchestrator.lock().unwrap().ai_open_set()
}

fn answer(
    orchestrator: &Mutex<Orchestrator>,
    number: u32,
    answer: AiLockAnswer,
) -> application_orchestrator::ChangeResult {
    orchestrator
        .lock()
        .unwrap()
        .answer_ai_lock(number, answer)
        .unwrap()
}

/// The question of the only entry of the open set, which must be blocked.
fn question(orchestrator: &Mutex<Orchestrator>) -> AiLockQuestion {
    let set = open_set(orchestrator).expect("the set stays open for the question");
    assert_eq!(set.entries.len(), 1, "{:?}", set.entries);
    let entry = &set.entries[0];
    assert_eq!(
        (entry.number, entry.status, entry.acceptable),
        (1, AiEntryStatus::Blocked, false)
    );
    entry.question.clone().expect("a question to the user")
}

/// The text the provider got as the results of the tools it called, in `request`.
fn tool_results(request: &AiRequest) -> String {
    match request.messages.last() {
        Some(AiMessage::ToolResults { results }) => results
            .iter()
            .map(|result| result.content.as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        other => panic!("the last message should hold tool results, is {other:?}"),
    }
}

fn undo_steps(orchestrator: &Mutex<Orchestrator>) -> Vec<String> {
    orchestrator
        .lock()
        .unwrap()
        .project_state()
        .unwrap()
        .undo_steps
}

#[test]
fn in_full_access_allowing_once_applies_the_entry_and_the_next_order_is_blocked_again() {
    let user_data = UserDataFolder::new();
    let (orchestrator, project, provider) = open_with(&user_data, &moving_wall(2), false);
    lock_wall(&orchestrator);
    let locked = wall(&project);

    let end = run(&orchestrator, AiMode::FullAccess);

    assert!(!end.changed);
    assert_eq!(wall(&project), locked);
    // A lock is no case for the AI Repair Attempt: the AI is not asked for a replacement.
    let result = tool_results(&provider.requests()[1]);
    assert!(result.contains("für die KI gesperrt"), "{result}");
    assert!(!result.contains("replaces"), "{result}");
    assert_eq!(
        question(&orchestrator),
        AiLockQuestion {
            entity_ids: vec!["wall-001".to_string()],
            unlockable: true,
        }
    );

    let allowed = answer(&orchestrator, 1, AiLockAnswer::AllowOnce);

    assert_eq!(
        allowed.status,
        ChangeStatus::Accepted,
        "{:?}",
        allowed.message
    );
    let moved = wall(&project);
    assert_ne!(moved, locked);
    assert!(moved.contains(r#""aiAccess": "locked""#), "{moved}");
    assert_eq!(
        allowed.state.undo_steps,
        ["KI: Verschiebe die Wand", "Für KI sperren"],
        "newest first"
    );
    assert_eq!(open_set(&orchestrator), None, "no question is left");

    run(&orchestrator, AiMode::FullAccess);

    assert_eq!(wall(&project), moved, "the permission held for one order");
    assert_eq!(question(&orchestrator).entity_ids, ["wall-001"]);
}

#[test]
fn in_approval_allowing_once_makes_the_entry_acceptable_for_this_order_only() {
    let user_data = UserDataFolder::new();
    let (orchestrator, project, provider) = open_with(&user_data, &moving_wall(2), false);
    lock_wall(&orchestrator);
    let locked = wall(&project);

    run(&orchestrator, AiMode::Approval);

    let result = tool_results(&provider.requests()[1]);
    assert!(!result.contains("replaces"), "{result}");
    assert!(question(&orchestrator).unlockable);
    let refused = orchestrator
        .lock()
        .unwrap()
        .decide_ai_entries(&[1], AiDecision::Accept)
        .unwrap();
    assert_eq!(refused.status, ChangeStatus::Blocked);

    let allowed = answer(&orchestrator, 1, AiLockAnswer::AllowOnce);

    assert_eq!(
        allowed.status,
        ChangeStatus::Accepted,
        "{:?}",
        allowed.message
    );
    assert_eq!(wall(&project), locked, "Approval applies nothing by itself");
    let set = open_set(&orchestrator).expect("the entry is open now");
    let entry = &set.entries[0];
    assert_eq!(
        (entry.status, entry.acceptable, entry.question.clone()),
        (AiEntryStatus::Open, true, None)
    );
    assert!(
        set.preview
            .scenes
            .iter()
            .flat_map(|scene| &scene.walls)
            .any(|wall| wall.entity_id == "wall-001" && wall.proposed == Some(AiProposed::Updated))
    );

    let accepted = orchestrator
        .lock()
        .unwrap()
        .decide_ai_entries(&[1], AiDecision::Accept)
        .unwrap();

    assert_eq!(
        accepted.status,
        ChangeStatus::Accepted,
        "{:?}",
        accepted.message
    );
    let moved = wall(&project);
    assert_ne!(moved, locked);
    assert!(moved.contains(r#""aiAccess": "locked""#), "{moved}");

    run(&orchestrator, AiMode::Approval);

    assert_eq!(question(&orchestrator).entity_ids, ["wall-001"]);
}

#[test]
fn an_entry_allowed_once_depends_on_the_entry_that_creates_a_component_it_changes() {
    let user_data = UserDataFolder::new();
    // Entry 1 creates wall-002, entry 2 moves it together with the locked wall-001.
    let (orchestrator, _project, _) = open_with(
        &user_data,
        r#"[
            { "toolCalls": [
                { "name": "propose_change", "arguments": { "change": {
                    "type": "createWall", "baseStorey": "storey-ground",
                    "start": [0, 5], "end": [4, 5],
                    "parameters": [
                        { "key": "height", "value": 2.8 },
                        { "key": "thickness", "value": 0.24 }
                    ]
                } } },
                { "name": "propose_change", "arguments": { "change": {
                    "type": "moveObjects", "entityIds": ["wall-002", "wall-001"], "offset": [1, 0]
                } } }
            ] },
            { "text": "Angelegt und verschoben." }
        ]"#,
        false,
    );
    lock_wall(&orchestrator);
    run(&orchestrator, AiMode::Approval);

    answer(&orchestrator, 2, AiLockAnswer::AllowOnce);

    let set = open_set(&orchestrator).expect("both entries are open");
    let second = &set.entries[1];
    assert_eq!(second.number, 2);
    assert_eq!(
        (second.status, second.depends_on.clone(), second.acceptable),
        (AiEntryStatus::Open, vec![1], false)
    );
    let refused = orchestrator
        .lock()
        .unwrap()
        .decide_ai_entries(&[1], AiDecision::Reject)
        .unwrap();
    assert_eq!(refused.status, ChangeStatus::Accepted);
    assert_eq!(
        open_set(&orchestrator),
        None,
        "rejecting entry 1 rejects entry 2, which depends on it"
    );
}

#[test]
fn lifting_the_lock_frees_the_wall_as_its_own_undo_step_and_applies_the_entry_in_full_access() {
    let user_data = UserDataFolder::new();
    let (orchestrator, project, _) = open_with(&user_data, &moving_wall(1), false);
    lock_wall(&orchestrator);
    let locked = wall(&project);
    run(&orchestrator, AiMode::FullAccess);

    let lifted = answer(&orchestrator, 1, AiLockAnswer::Unlock);

    assert_eq!(
        lifted.status,
        ChangeStatus::Accepted,
        "{:?}",
        lifted.message
    );
    let moved = wall(&project);
    assert_ne!(moved, locked);
    assert!(!moved.contains("aiAccess"), "{moved}");
    assert_eq!(
        undo_steps(&orchestrator),
        [
            "KI: Verschiebe die Wand",
            "Für KI freigeben",
            "Für KI sperren"
        ],
        "newest first"
    );
    assert_eq!(open_set(&orchestrator), None);
}

#[test]
fn on_a_locked_layer_only_allowing_once_is_offered_and_lifts_the_layer_lock_for_the_ai() {
    let user_data = UserDataFolder::new();
    let (orchestrator, project, _) = open_with(&user_data, &moving_wall(1), true);
    let before = wall(&project);

    run(&orchestrator, AiMode::Approval);

    assert_eq!(
        question(&orchestrator),
        AiLockQuestion {
            entity_ids: vec!["wall-001".to_string()],
            unlockable: false,
        }
    );
    let refused = answer(&orchestrator, 1, AiLockAnswer::Unlock);
    assert_eq!(refused.status, ChangeStatus::Blocked);
    assert!(
        refused
            .message
            .as_deref()
            .is_some_and(|message| message.contains("Ebenen")),
        "{:?}",
        refused.message
    );
    assert_eq!(wall(&project), before);

    answer(&orchestrator, 1, AiLockAnswer::AllowOnce);
    let accepted = orchestrator
        .lock()
        .unwrap()
        .decide_ai_entries(&[1], AiDecision::Accept)
        .unwrap();

    assert_eq!(
        accepted.status,
        ChangeStatus::Accepted,
        "{:?}",
        accepted.message
    );
    assert_ne!(wall(&project), before);
}

/// The decisions in the Provenance Logs of `project`, per file, each as (3D Object,
/// decision).
fn logged_decisions(project: &ProjectFixture) -> Vec<Vec<(Option<String>, ProvenanceDecision)>> {
    load_project(project.path())
        .unwrap()
        .provenance_logs()
        .iter()
        .map(|log| {
            log.entries()
                .iter()
                .flat_map(|entry| &entry.result.entries)
                .map(|result| (result.entity_id.clone(), result.decision))
                .collect()
        })
        .collect()
}

#[test]
fn in_approval_the_provenance_log_waits_for_the_answer_about_the_lock() {
    let user_data = UserDataFolder::new();
    let (orchestrator, project, _) = open_with(&user_data, &moving_wall(1), false);
    lock_wall(&orchestrator);

    run(&orchestrator, AiMode::Approval);
    answer(&orchestrator, 1, AiLockAnswer::AllowOnce);

    assert_eq!(logged_decisions(&project), Vec::<Vec<_>>::new());

    orchestrator
        .lock()
        .unwrap()
        .decide_ai_entries(&[1], AiDecision::Accept)
        .unwrap();

    assert_eq!(
        logged_decisions(&project),
        [[(Some("wall-001".to_string()), ProvenanceDecision::Accepted)]]
    );
}

#[test]
fn in_full_access_the_log_comes_after_applying_and_a_later_answer_gets_a_log_of_its_own() {
    let user_data = UserDataFolder::new();
    let (orchestrator, project, _) = open_with(&user_data, &moving_wall(1), false);
    lock_wall(&orchestrator);

    run(&orchestrator, AiMode::FullAccess);

    let blocked = vec![(Some("wall-001".to_string()), ProvenanceDecision::Blocked)];
    assert_eq!(logged_decisions(&project), std::slice::from_ref(&blocked));

    answer(&orchestrator, 1, AiLockAnswer::AllowOnce);

    let logs = logged_decisions(&project);
    assert_eq!(logs.len(), 2, "{logs:?}");
    assert!(logs.contains(&blocked), "{logs:?}");
    let accepted = vec![(Some("wall-001".to_string()), ProvenanceDecision::Accepted)];
    assert!(logs.contains(&accepted), "{logs:?}");
}
