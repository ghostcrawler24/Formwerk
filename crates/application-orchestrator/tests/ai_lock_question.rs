//! Nachfrage bei Sperren (#226) at Seam B (ADR 0001): an entry of an AI Change Set that
//! would change a component locked for the AI (AI Access or a locked Layer) is blocked and
//! asks the user, in Approval as in Full Access; its only AI Repair Attempt is the same
//! change without the locked components (#512), after which nothing is asked. *Einmalig
//! erlauben* checks it again with the permission, which holds for this order only; *Sperre
//! aufheben* frees the components as a change of the user (its own Undo Step) and checks it
//! again. A locked Layer offers only *Einmalig erlauben*. In Full Access an entry the user
//! allows is applied at once; in Approval it becomes acceptable.

use std::sync::{Arc, Mutex};

use ai_provider::{AiMessage, AiRequest, ScriptedProvider};
use application_orchestrator::ai::{
    AiCancel, AiChatLine, AiDecision, AiEntryStatus, AiLockAnswer, AiLockQuestion, AiMode,
    AiOpenSet, AiOrder, AiOrderEnd, AiOrderStatus, AiProposed, run_ai_order,
};
use application_orchestrator::{AiAccess, ChangeStatus, Orchestrator};
use project_kernel::{ProvenanceDecision, load_project};
use serde_json::{Value, json};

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
    // Without the locked wall nothing is left: the AI is not asked for a replacement.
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

/// The tool call „Änderung vorschlagen“ of `change`, as the AI Repair Attempt of the entry
/// `replaces` if one is given.
fn propose(change: &Value, replaces: Option<u32>) -> Value {
    let mut arguments = json!({ "change": change });
    if let Some(number) = replaces {
        arguments["replaces"] = json!(number);
    }
    json!({ "name": "propose_change", "arguments": arguments })
}

/// The script of an AI that makes each of `calls` in a round of its own and then answers.
fn rounds(calls: &[Value]) -> String {
    let mut answers: Vec<Value> = calls
        .iter()
        .map(|call| json!({ "toolCalls": [call] }))
        .collect();
    answers.push(json!({ "text": "Fertig." }));
    Value::Array(answers).to_string()
}

fn delete(ids: &[&str]) -> Value {
    json!({ "type": "deleteObjects", "entityIds": ids })
}

fn move_openings(moves: &[(&str, f64)]) -> Value {
    let moves: Vec<Value> = moves
        .iter()
        .map(|(id, centre)| json!({ "entityId": id, "centerDistance": centre }))
        .collect();
    json!({ "type": "moveOpenings", "moves": moves })
}

/// Locks window-001 for the AI.
fn lock_window(orchestrator: &Mutex<Orchestrator>) {
    orchestrator
        .lock()
        .unwrap()
        .change_ai_access(&["window-001".to_string()], AiAccess::Locked)
        .unwrap();
}

fn opening(project: &ProjectFixture, id: &str) -> Option<String> {
    std::fs::read_to_string(project.path().join(format!("objects/wall-001/{id}.json"))).ok()
}

/// The AI Repair Attempts in the Provenance Logs of `project`.
fn repair_attempts(project: &ProjectFixture) -> u32 {
    load_project(project.path())
        .unwrap()
        .provenance_logs()
        .iter()
        .flat_map(|log| log.entries())
        .map(|entry| entry.repair_attempts)
        .sum()
}

/// Whether one of `warnings` says that window-001 was left out.
fn leaves_out_the_window(warnings: &[String]) -> bool {
    warnings
        .iter()
        .any(|warning| warning.contains("Ausgelassen") && warning.contains("window-001"))
}

#[test]
fn a_locked_entry_is_replaced_by_the_same_change_without_the_locked_component() {
    let user_data = UserDataFolder::new();
    let script = rounds(&[
        propose(&delete(&["window-001", "door-001"]), None),
        propose(&delete(&["door-001"]), Some(1)),
    ]);
    let (orchestrator, project, provider) = open_with(&user_data, &script, false);
    lock_window(&orchestrator);
    let locked = opening(&project, "window-001");

    let end = run(&orchestrator, AiMode::FullAccess);

    let requests = provider.requests();
    let offer = tool_results(&requests[1]);
    assert!(
        offer.contains("window-001 ist für die KI gesperrt"),
        "{offer}"
    );
    assert!(offer.contains("replaces = 1"), "{offer}");
    assert!(offer.contains("ohne window-001"), "{offer}");
    let replaced = tool_results(&requests[2]);
    assert!(replaced.contains("Eintrag 1 gültig"), "{replaced}");
    assert!(end.changed);
    assert_eq!(opening(&project, "door-001"), None);
    assert_eq!(opening(&project, "window-001"), locked);
    assert_eq!(open_set(&orchestrator), None, "nothing is left to ask");
    let entries = end
        .lines
        .iter()
        .find_map(|line| match line {
            AiChatLine::ChangeSet { entries } => Some(entries),
            _ => None,
        })
        .expect("a summary");
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].status, AiEntryStatus::Accepted);
    assert!(
        leaves_out_the_window(&entries[0].warnings),
        "{:?}",
        entries[0].warnings
    );
    assert_eq!(repair_attempts(&project), 1);
}

#[test]
fn in_approval_the_replacement_is_acceptable_and_names_the_component_left_out() {
    let user_data = UserDataFolder::new();
    let script = rounds(&[
        propose(
            &move_openings(&[("window-001", 2.2), ("door-001", 3.4)]),
            None,
        ),
        propose(&move_openings(&[("door-001", 3.4)]), Some(1)),
    ]);
    let (orchestrator, _project, _) = open_with(&user_data, &script, false);
    lock_window(&orchestrator);

    run(&orchestrator, AiMode::Approval);

    let set = open_set(&orchestrator).expect("the replacement is open");
    let entry = &set.entries[0];
    assert_eq!(
        (entry.status, entry.acceptable, entry.question.clone()),
        (AiEntryStatus::Open, true, None),
        "{:?}",
        entry.message
    );
    assert_eq!(entry.changes.len(), 1);
    assert_eq!(entry.changes[0].entity_id, "door-001");
    assert!(
        leaves_out_the_window(&entry.warnings),
        "{:?}",
        entry.warnings
    );
}

#[test]
fn a_component_on_a_locked_layer_is_left_out_the_same_way() {
    let user_data = UserDataFolder::new();
    let script = rounds(&[
        propose(&delete(&["door-001", "window-001"]), None),
        propose(&delete(&["door-001"]), Some(1)),
    ]);
    let (orchestrator, project, _) = open_with(&user_data, &script, false);
    project.write(
        "cad/layers.json",
        r#"{
  "recordSchemaVersion": 1,
  "entries": [
    { "id": "layer-001", "name": "Wand", "visible": true, "locked": false },
    { "id": "layer-002", "name": "Fenster", "visible": true, "locked": true }
  ]
}
"#,
    );
    let window = opening(&project, "window-001")
        .unwrap()
        .replace("layer-001", "layer-002");
    project.write("objects/wall-001/window-001.json", &window);
    orchestrator
        .lock()
        .unwrap()
        .open_project(project.path())
        .unwrap();

    let end = run(&orchestrator, AiMode::FullAccess);

    assert!(end.changed);
    assert_eq!(opening(&project, "door-001"), None);
    assert_eq!(opening(&project, "window-001"), Some(window));
    assert_eq!(open_set(&orchestrator), None);
}

#[test]
fn a_replacement_that_is_not_the_same_change_without_the_locked_one_uses_up_the_attempt() {
    let fitting = move_openings(&[("door-001", 3.4)]);
    for other in [
        // Still the locked window.
        move_openings(&[("window-001", 2.2), ("door-001", 3.4)]),
        // Another value, another component, another command.
        move_openings(&[("door-001", 3.3)]),
        delete(&["wall-001"]),
        delete(&["door-001"]),
    ] {
        let user_data = UserDataFolder::new();
        let script = rounds(&[
            propose(
                &move_openings(&[("window-001", 2.2), ("door-001", 3.4)]),
                None,
            ),
            propose(&other, Some(1)),
            propose(&fitting, Some(1)),
        ]);
        let (orchestrator, project, provider) = open_with(&user_data, &script, false);
        lock_window(&orchestrator);
        let door = opening(&project, "door-001");

        let end = run(&orchestrator, AiMode::FullAccess);

        let requests = provider.requests();
        let refused = tool_results(&requests[2]);
        assert!(refused.contains("bleibt blockiert"), "{other}: {refused}");
        let second = tool_results(&requests[3]);
        assert!(
            second.contains("kann nicht ersetzt werden"),
            "{other}: {second}"
        );
        assert!(!end.changed, "{other}");
        assert_eq!(opening(&project, "door-001"), door, "{other}");
        assert_eq!(question(&orchestrator).entity_ids, ["window-001"]);
        assert_eq!(repair_attempts(&project), 1, "{other}");

        // The entry the user is asked about is the original one.
        let allowed = answer(&orchestrator, 1, AiLockAnswer::AllowOnce);
        assert_eq!(allowed.status, ChangeStatus::Accepted, "{other}");
        let changed: Vec<&str> = allowed
            .entries
            .iter()
            .map(|entry| entry.entity_id.as_str())
            .collect();
        assert_eq!(changed.len(), 2, "{other}: {changed:?}");
        assert!(changed.contains(&"window-001"), "{other}: {changed:?}");
    }
}

#[test]
fn a_replacement_invalid_itself_is_not_offered_and_leaves_the_question() {
    let user_data = UserDataFolder::new();
    // Without the window making room, the door would overlap it.
    let script = rounds(&[
        propose(
            &move_openings(&[("window-001", 3.4), ("door-001", 2.0)]),
            None,
        ),
        propose(&move_openings(&[("door-001", 2.0)]), Some(1)),
    ]);
    let (orchestrator, _project, provider) = open_with(&user_data, &script, false);
    lock_window(&orchestrator);

    let end = run(&orchestrator, AiMode::FullAccess);

    let requests = provider.requests();
    let blocked = tool_results(&requests[1]);
    assert!(!blocked.contains("replaces"), "{blocked}");
    let refused = tool_results(&requests[2]);
    assert!(refused.contains("bleibt blockiert"), "{refused}");
    assert!(!end.changed);
    assert_eq!(question(&orchestrator).entity_ids, ["window-001"]);
}

#[test]
fn a_locked_component_the_change_only_takes_along_allows_no_replacement() {
    let user_data = UserDataFolder::new();
    // The window goes with its wall; the change does not name it.
    let script = rounds(&[
        propose(&delete(&["wall-001"]), None),
        propose(&delete(&["door-001"]), Some(1)),
    ]);
    let (orchestrator, project, provider) = open_with(&user_data, &script, false);
    lock_window(&orchestrator);

    let end = run(&orchestrator, AiMode::FullAccess);

    let requests = provider.requests();
    let blocked = tool_results(&requests[1]);
    assert!(!blocked.contains("replaces"), "{blocked}");
    let refused = tool_results(&requests[2]);
    assert!(refused.contains("kann nicht ersetzt werden"), "{refused}");
    assert!(!end.changed);
    assert_eq!(question(&orchestrator).entity_ids, ["window-001"]);
    assert_eq!(repair_attempts(&project), 0);
}

#[test]
fn the_system_text_and_the_tool_name_the_rule_of_the_replacement_without_locked_components() {
    for mode in [AiMode::Approval, AiMode::FullAccess] {
        let user_data = UserDataFolder::new();
        let (orchestrator, _project, provider) = open_with(&user_data, &rounds(&[]), false);

        run(&orchestrator, mode);

        let request = &provider.requests()[0];
        assert!(
            request.system.contains("ohne die gesperrten"),
            "{mode:?}: {}",
            request.system
        );
        let tool = request
            .tools
            .iter()
            .find(|tool| tool.name == "propose_change")
            .unwrap();
        assert!(
            tool.description.contains("ohne die gesperrten"),
            "{mode:?}: {}",
            tool.description
        );
    }
}
