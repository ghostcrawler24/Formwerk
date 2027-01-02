//! Promotion for the AI (#650, ADR 0022) at Seam B (ADR 0001): with `promotePart` the AI gives a
//! detail of a window or door an ID of its own, names its chain of hosts, changes it or puts
//! something into it in the same AI Change Set, and with `demotePart` it takes it back. The lock
//! of the window holds for its details. The order goes to a scripted fake provider
//! ([`ScriptedProvider`]), which keeps what it got.

use std::fs;
use std::sync::{Arc, Mutex};

use ai_provider::{AiMessage, AiToolResult, ScriptedProvider};
use application_orchestrator::ai::{
    AiCancel, AiDecision, AiLockAnswer, AiMode, AiOpenSet, AiOrder, AiOrderStatus, AiProposed,
    run_ai_order,
};
use application_orchestrator::{AiAccess, ChangeStatus, Orchestrator};
use serde_json::{Value, json};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, fixture_project, orchestrator_with,
};

/// `window-001` in `wall-001` and, standing alone, `freeform-001` with `freeform-002` in it.
const WINDOW: &str = "ai-example-projects/freiform-und-fenster";
/// `freeform-001` in `part-001`, the frame of `window-001` in `wall-001`.
const PART: &str = "valid-part";
/// The same without the Freiform.
const EMPTY_PART: &str = "ai-examples/demotePart/before";

const PART_FILE: &str = "objects/wall-001/part-001.json";
const WINDOW_FILE: &str = "objects/wall-001/window-001.json";

/// The project `fixture`, opened, whose only AI provider makes `calls` (name and arguments of
/// a tool each) in one round and then answers.
fn open_with(
    user_data: &UserDataFolder,
    fixture: &str,
    calls: &[(&str, Value)],
) -> (Mutex<Orchestrator>, ProjectFixture, Arc<ScriptedProvider>) {
    let calls: Vec<Value> = calls
        .iter()
        .map(|(name, arguments)| json!({ "name": name, "arguments": arguments }))
        .collect();
    let script = json!([{ "toolCalls": calls }, { "text": "Fertig." }]).to_string();
    let provider = Arc::new(ScriptedProvider::from_json(&script).unwrap());
    let project = fixture_project(fixture);
    let mut orchestrator = orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator.add_ai_provider("fake", "Fake", provider.clone());
    (Mutex::new(orchestrator), project, provider)
}

/// Runs an order in `mode` to its answer and gives the results of its calls.
fn order(
    orchestrator: &Mutex<Orchestrator>,
    provider: &ScriptedProvider,
    mode: AiMode,
) -> Vec<AiToolResult> {
    let order = AiOrder {
        max_rounds: None,
        text: "Der Rahmen".to_string(),
        mode,
        provider: None,
        model: None,
    };
    let end = run_ai_order(orchestrator, &order, &AiCancel::new());
    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    match provider.requests()[1].messages.last() {
        Some(AiMessage::ToolResults { results }) => results.clone(),
        other => panic!("the last message should hold tool results, is {other:?}"),
    }
}

/// „Änderung vorschlagen“ of `change`.
fn propose(change: Value) -> (&'static str, Value) {
    ("propose_change", json!({ "change": change }))
}

fn promote(part: &str) -> (&'static str, Value) {
    propose(json!({ "type": "promotePart", "entityId": "window-001", "part": part }))
}

fn demote() -> (&'static str, Value) {
    propose(json!({ "type": "demotePart", "entityId": "part-001" }))
}

fn set_value(id: &str, key: &str, value: f64) -> (&'static str, Value) {
    propose(json!({
        "type": "changeObjectParameters",
        "entityIds": [id],
        "settings": [{ "key": key, "value": value }],
    }))
}

fn into_block(id: &str, host: Option<&str>) -> (&'static str, Value) {
    propose(json!({ "type": "moveIntoBlock", "entityIds": [id], "hostRef": host }))
}

fn open_set(orchestrator: &Mutex<Orchestrator>) -> AiOpenSet {
    let set = orchestrator.lock().unwrap().ai_open_set();
    set.expect("the set is open")
}

/// The entries each entry of the open set depends on.
fn dependencies(orchestrator: &Mutex<Orchestrator>) -> Vec<Vec<u32>> {
    let entries = open_set(orchestrator).entries;
    entries.into_iter().map(|entry| entry.depends_on).collect()
}

fn accept(orchestrator: &Mutex<Orchestrator>, numbers: &[u32]) {
    let mut orchestrator = orchestrator.lock().unwrap();
    assert_accepted(
        &orchestrator
            .decide_ai_entries(numbers, AiDecision::Accept)
            .unwrap(),
    );
}

/// The record at `path` of `project`.
fn record(project: &ProjectFixture, path: &str) -> Value {
    serde_json::from_str(&fs::read_to_string(project.path().join(path)).unwrap()).unwrap()
}

fn assert_no_error(results: &[AiToolResult]) {
    for result in results {
        assert!(!result.is_error, "{}", result.content);
    }
}

#[test]
fn the_ai_promotes_a_frame_and_reads_its_id_and_its_chain_of_hosts() {
    let user_data = UserDataFolder::new();
    let calls = [
        promote("frame"),
        ("read_component", json!({ "id": "part-001" })),
    ];
    let (orchestrator, project, provider) = open_with(&user_data, WINDOW, &calls);

    let results = order(&orchestrator, &provider, AiMode::Approval);

    assert_no_error(&results);
    assert!(
        results[0].content.contains("part-001"),
        "{}",
        results[0].content
    );
    // A line before the JSON says that the proposal is in it.
    let (_, read) = results[1].content.split_once('\n').unwrap();
    let part: Value = serde_json::from_str(read).unwrap();
    assert_eq!(part["hostChain"], json!(["window-001", "wall-001"]));
    let set = open_set(&orchestrator);
    assert_eq!(set.entries[0].title, "Detail fördern");
    let mut marked: Vec<(&str, AiProposed)> = set
        .preview
        .all_storeys_scene
        .meshes
        .iter()
        .map(|mesh| (mesh.entity_id.as_str(), mesh.proposed.expect("marked")))
        .collect();
    marked.sort_by_key(|(id, _)| *id);
    marked.dedup();
    assert_eq!(
        marked,
        [
            ("wall-001", AiProposed::Updated),
            ("window-001", AiProposed::Updated),
        ]
    );

    accept(&orchestrator, &[1]);

    let part = record(&project, PART_FILE);
    assert_eq!(part["parameters"]["part"], "frame");
    assert_eq!(part["references"]["hostRef"], "window-001");
}

/// The entries after the promotion name the new `part` by the ID the answer gave, like that of
/// a new wall, and the window writes into it.
#[test]
fn entries_that_change_the_new_part_or_put_something_into_it_need_the_promotion() {
    let user_data = UserDataFolder::new();
    let calls = [
        promote("frame"),
        set_value("part-001", "frame.width", 0.09),
        set_value("window-001", "frame.depth", 0.1),
        into_block("freeform-001", Some("part-001")),
        set_value("window-001", "sillHeight", 1.0),
    ];
    let (orchestrator, project, provider) = open_with(&user_data, WINDOW, &calls);

    let results = order(&orchestrator, &provider, AiMode::Approval);

    assert_no_error(&results);
    assert_eq!(
        dependencies(&orchestrator),
        [vec![], vec![1], vec![1], vec![1], vec![]]
    );

    accept(&orchestrator, &[1, 2, 3, 4, 5]);

    let frame = &record(&project, PART_FILE)["parameters"]["frame"];
    assert_eq!(*frame, json!({ "width": 0.09, "depth": 0.1 }));
    let window = &record(&project, WINDOW_FILE)["parameters"];
    assert_eq!(window["sillHeight"], 1.0);
    assert!(window.get("frame").is_none(), "{window}");
    let freeform = record(&project, "objects/wall-001/freeform-001.json");
    assert_eq!(freeform["references"]["hostRef"], "part-001");
}

#[test]
fn the_ai_takes_a_detail_back_and_its_values_go_into_the_window() {
    let user_data = UserDataFolder::new();
    let (orchestrator, project, provider) = open_with(&user_data, EMPTY_PART, &[demote()]);

    let results = order(&orchestrator, &provider, AiMode::Approval);

    assert_no_error(&results);
    assert_eq!(
        open_set(&orchestrator).entries[0].title,
        "Detail zurücknehmen"
    );
    accept(&orchestrator, &[1]);
    assert!(!project.path().join(PART_FILE).exists());
    assert_eq!(
        record(&project, WINDOW_FILE)["parameters"]["frame"],
        json!({ "width": 0.09, "depth": 0.1 })
    );
}

/// Promoting a detail again needs that it was taken back, and taking it back that what sat in it
/// is out; each alone would be invalid.
#[test]
fn an_entry_needs_the_one_that_frees_the_detail() {
    let delete = propose(json!({ "type": "deleteObjects", "entityIds": ["freeform-001"] }));
    let cases = [
        ("again", EMPTY_PART, [demote(), promote("frame")], true),
        ("another", EMPTY_PART, [demote(), promote("glazing")], false),
        (
            "out",
            PART,
            [into_block("freeform-001", None), demote()],
            true,
        ),
        ("deleted", PART, [delete, demote()], true),
    ];
    for (case, fixture, calls, needed) in cases {
        let user_data = UserDataFolder::new();
        let (orchestrator, _project, provider) = open_with(&user_data, fixture, &calls);

        let results = order(&orchestrator, &provider, AiMode::Approval);

        assert_no_error(&results);
        let second = if needed { vec![1] } else { vec![] };
        assert_eq!(dependencies(&orchestrator), [vec![], second], "{case}");
        let both: &[u32] = &[1, 2];
        accept(&orchestrator, both);
    }
}

/// The file of the window does not change with a value of the `part`, and not with the promotion
/// of a detail without values of its own, but its lock holds for both.
#[test]
fn a_window_locked_for_the_ai_keeps_its_details_until_the_user_allows_it() {
    let cases = [
        ("promote", promote("glazing")),
        ("take back", demote()),
        ("value", set_value("part-001", "frame.width", 0.08)),
    ];
    for (case, call) in cases {
        let user_data = UserDataFolder::new();
        let (orchestrator, _project, provider) = open_with(&user_data, EMPTY_PART, &[call]);
        orchestrator
            .lock()
            .unwrap()
            .change_ai_access(&["window-001".to_string()], AiAccess::Locked)
            .unwrap();

        let results = order(&orchestrator, &provider, AiMode::Approval);

        assert!(results[0].is_error, "{case}: {}", results[0].content);
        assert!(
            results[0].content.contains("für die KI gesperrt"),
            "{case}: {}",
            results[0].content
        );
        let set = open_set(&orchestrator);
        let question = set.entries[0].question.as_ref().expect("a question");
        assert_eq!(question.entity_ids, ["window-001"], "{case}");

        let answered = orchestrator
            .lock()
            .unwrap()
            .answer_ai_lock(1, AiLockAnswer::AllowOnce)
            .unwrap();

        assert_eq!(answered.status, ChangeStatus::Accepted, "{case}");
        assert!(open_set(&orchestrator).entries[0].acceptable, "{case}");
    }
}

#[test]
fn describe_type_explains_promotion_and_the_details_of_each_kind() {
    let cases: [(&str, &[&str]); 6] = [
        ("Promotion", &["promotePart", "demotePart"]),
        (
            "part",
            &["frame", "glazing", "sill-interior", "sill-exterior"],
        ),
        (
            "window",
            &["promotePart", "glazing (Verglasung)", "sill-exterior"],
        ),
        ("door", &["promotePart", "door-frame (Zarge)", "leaf"]),
        (
            "promotePart",
            &["Detail fördern", "door-frame", "Blocked when", "Beispiel"],
        ),
        (
            "demotePart",
            &["Detail zurücknehmen", "Blocked when", "Beispiel"],
        ),
    ];
    let calls = cases.map(|(name, _)| ("describe_type", json!({ "name": name })));
    let user_data = UserDataFolder::new();
    let (orchestrator, _project, provider) = open_with(&user_data, PART, &calls);

    let results = order(&orchestrator, &provider, AiMode::Ask);

    for ((name, texts), result) in cases.iter().zip(&results) {
        assert!(!result.is_error, "{name}: {}", result.content);
        for text in *texts {
            assert!(
                result.content.contains(text),
                "{name} should say {text}: {}",
                result.content
            );
        }
    }
}

#[test]
fn select_by_criteria_finds_every_promoted_frame() {
    let user_data = UserDataFolder::new();
    let criteria = json!({ "criteria": [{ "field": "part", "operator": "is", "value": "frame" }] });
    let calls = [promote("glazing"), ("select_by_criteria", criteria)];
    let (orchestrator, _project, provider) = open_with(&user_data, PART, &calls);

    let results = order(&orchestrator, &provider, AiMode::Approval);

    assert_no_error(&results);
    let found = &results[1].content;
    assert!(found.contains("part-001"), "{found}");
    assert!(!found.contains("part-002"), "{found}");
}
