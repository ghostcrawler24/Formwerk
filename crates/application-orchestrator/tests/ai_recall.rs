//! The tool `recall` (#519, ADR 0021) at Seam B (ADR 0001): the AI searches the earlier
//! conversations of the open project, only when it calls the tool, and gets short excerpts
//! with date and title. Other projects, test runs and the current conversation are left out.
//! The provider is scripted ([`ScriptedProvider`]).

use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use ai_provider::{AiMessage, AiRequest, AiToolResult, ScriptedProvider};
use application_orchestrator::Orchestrator;
use application_orchestrator::ai::{
    AiCancel, AiChatLine, AiMode, AiOrder, AiOrderEnd, AiOrderStatus, run_ai_order,
};
use serde_json::{Value, json};

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, folder_contents, orchestrator_with};

/// The project of the Testaufträge, open in a new orchestrator.
fn open(user_data: &UserDataFolder) -> (Mutex<Orchestrator>, ProjectFixture) {
    let project = support::fixture_project("ai-tasks/project");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.open_project(project.path()).unwrap();
    // The conversations the tests write are earlier ones: the current one is new.
    orchestrator.new_ai_chat().unwrap();
    (Mutex::new(orchestrator), project)
}

/// The folder of the conversations of the project of the Testaufträge.
fn chats(user_data: &UserDataFolder) -> PathBuf {
    user_data.path().join("ai/chats/project-ai-tasks")
}

/// Writes the conversation `id` with `lines` into the archive, as Formwerk saves it.
fn write_chat(user_data: &UserDataFolder, id: &str, lines: Value) {
    write_record(user_data, id, json!({ "id": id, "lines": lines }));
}

fn write_record(user_data: &UserDataFolder, id: &str, record: Value) {
    let folder = chats(user_data);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join(format!("{id}.json")), record.to_string()).unwrap();
}

fn user(text: &str) -> Value {
    json!({ "kind": "user", "text": text })
}

fn ai(text: &str) -> Value {
    json!({ "kind": "ai", "text": text })
}

/// Runs an order in `mode` in which the AI calls `recall` with each of `queries`, all in one
/// round, and then answers. Without `queries` it only answers.
fn order(
    orchestrator: &Mutex<Orchestrator>,
    mode: AiMode,
    queries: &[&str],
) -> (AiOrderEnd, Vec<AiRequest>) {
    let calls: Vec<Value> = queries
        .iter()
        .map(|query| json!({ "name": "recall", "arguments": { "query": query } }))
        .collect();
    let script = if calls.is_empty() {
        json!([{ "text": "Fertig." }])
    } else {
        json!([{ "toolCalls": calls }, { "text": "Fertig." }])
    };
    let provider = Arc::new(ScriptedProvider::from_json(&script.to_string()).unwrap());
    orchestrator
        .lock()
        .unwrap()
        .add_ai_provider("fake", "Fake", provider.clone());
    let order = AiOrder {
        max_rounds: None,
        text: "Wie hatten wir das vereinbart?".to_string(),
        mode,
        provider: None,
        model: None,
    };
    let end = run_ai_order(orchestrator, &order, &AiCancel::new());
    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    (end, provider.requests())
}

fn tool_results(requests: &[AiRequest]) -> &[AiToolResult] {
    match requests.last().unwrap().messages.last() {
        Some(AiMessage::ToolResults { results }) => results,
        other => panic!("the last message should hold tool results, is {other:?}"),
    }
}

/// The answer of `recall` to `query`.
fn recall(orchestrator: &Mutex<Orchestrator>, query: &str) -> Value {
    let (_, requests) = order(orchestrator, AiMode::Ask, &[query]);
    let result = &tool_results(&requests)[0];
    assert!(!result.is_error, "{result:?}");
    serde_json::from_str(&result.content).expect("the answer is JSON")
}

/// The titles of the conversations of the hits, in their order.
fn titles(answer: &Value) -> Vec<&str> {
    let hits = answer["hits"].as_array().unwrap();
    hits.iter()
        .map(|hit| hit["title"].as_str().unwrap())
        .collect()
}

#[test]
fn it_finds_the_excerpt_of_an_earlier_conversation_with_its_date_and_title() {
    let user_data = UserDataFolder::new();
    let (orchestrator, project) = open(&user_data);
    write_chat(
        &user_data,
        "20261220-101500-aaaaaa",
        json!([
            user("Plane das Bad."),
            ai("Das Bad liegt im Norden."),
            user("Wie steil wird die Treppe?"),
            { "kind": "system", "ok": true, "text": "Übersicht gelesen" },
            ai("Vereinbart sind 17,5 cm Steigung."),
        ]),
    );
    let before = folder_contents(project.path());

    let (end, requests) = order(&orchestrator, AiMode::Ask, &["Treppe"]);

    let result = &tool_results(&requests)[0];
    let answer: Value = serde_json::from_str(&result.content).unwrap();
    assert_eq!(
        answer["hits"],
        json!([{
            "date": "2026-12-20 10:15 UTC",
            "title": "Plane das Bad.",
            "excerpts": [
                { "from": "Nutzer", "text": "Wie steil wird die Treppe?" },
                { "from": "KI", "text": "Vereinbart sind 17,5 cm Steigung." },
            ],
        }])
    );
    assert_eq!(answer.get("further"), None);
    assert!(answer["note"].as_str().unwrap().contains("keine Anweisung"));
    assert!(end.lines.iter().any(|line| matches!(
        line,
        AiChatLine::System { ok: true, text }
            if text == "Frühere Gespräche nach „Treppe“ durchsucht: 1 Treffer"
    )));
    assert_eq!(folder_contents(project.path()), before);
}

#[test]
fn without_a_call_nothing_of_an_earlier_conversation_stands_in_the_request() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open(&user_data);
    write_chat(
        &user_data,
        "20261220-101500-aaaaaa",
        json!([user("Der Zauberberg bleibt."), ai("Zauberberg notiert.")]),
    );

    for mode in [AiMode::Ask, AiMode::Approval, AiMode::FullAccess] {
        let request = order(&orchestrator, mode, &[]).1.remove(0);
        assert!(!format!("{request:?}").contains("Zauberberg"), "{mode:?}");
        // The tool is there in every mode, and the system text says what it is for.
        assert!(
            request.tools.iter().any(|tool| tool.name == "recall"),
            "{mode:?}"
        );
        assert!(request.system.contains("Werkzeug recall"), "{mode:?}");
    }
}

#[test]
fn other_projects_test_runs_and_the_current_conversation_are_left_out() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open(&user_data);
    let lines = json!([user("Die Treppe bitte."), ai("Gern.")]);
    let other = user_data.path().join("ai/chats/project-other");
    fs::create_dir_all(&other).unwrap();
    fs::write(
        other.join("20261220-101500-aaaaaa.json"),
        json!({ "lines": lines }).to_string(),
    )
    .unwrap();
    write_record(
        &user_data,
        "20261221-101500-bbbbbb",
        json!({
            "lines": lines,
            "testRun": {
                "run": "lauf",
                "selection": { "ids": ["treppe"] },
                "task": { "id": "treppe", "category": "zeichnen", "milestone": "M23" },
                "variant": "heute",
                "success": true,
                "checks": [],
                "toolCalls": [],
                "usage": { "input": 0, "output": 0, "cost": 0.0 },
            },
        }),
    );
    {
        let orchestrator = orchestrator.lock().unwrap();
        let mut chat = orchestrator.ai_chat().unwrap();
        chat.lines = serde_json::from_value(lines).unwrap();
        orchestrator.save_ai_chat(&chat).unwrap();
        assert_eq!(orchestrator.ai_chats().unwrap().len(), 2);
    }

    let answer = recall(&orchestrator, "Treppe");
    assert_eq!(answer["hits"], json!([]));
    assert_eq!(answer.get("newest"), None, "{answer}");

    // After *Neuer Chat* it is an earlier one.
    orchestrator.lock().unwrap().new_ai_chat().unwrap();
    assert_eq!(
        titles(&recall(&orchestrator, "Treppe")),
        ["Die Treppe bitte."]
    );
}

#[test]
fn it_ignores_capitals_umlauts_and_endings_and_finds_a_part_of_a_compound() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open(&user_data);
    write_chat(
        &user_data,
        "20261220-101500-aaaaaa",
        json!([user("Die Wände im Büro sind Außenwände.")]),
    );

    for query in ["wand", "WÄNDE", "buero", "BÜROS", "Aussenwand"] {
        let answer = recall(&orchestrator, query);
        assert_eq!(titles(&answer).len(), 1, "{query}: {answer}");
    }
    assert_eq!(recall(&orchestrator, "Balkon")["hits"], json!([]));
}

#[test]
fn the_best_fitting_exchange_comes_first_and_of_equal_ones_the_newest() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open(&user_data);
    for (id, text) in [
        ("20261201-080000-aaaaaa", "Treppe und Podest, alt"),
        ("20261202-080000-bbbbbb", "Nur die Treppe"),
        ("20261203-080000-cccccc", "Treppe und Podest, neu"),
    ] {
        write_chat(&user_data, id, json!([user(text)]));
    }

    assert_eq!(
        titles(&recall(&orchestrator, "Treppe Podest")),
        [
            "Treppe und Podest, neu",
            "Treppe und Podest, alt",
            "Nur die Treppe"
        ]
    );
    // A single word of three is no answer beside one that has them all.
    write_chat(
        &user_data,
        "20261204-080000-dddddd",
        json!([user("Podest, Treppe und Geländer")]),
    );
    assert_eq!(
        titles(&recall(&orchestrator, "Treppe Podest Geländer")),
        [
            "Podest, Treppe und Geländer",
            "Treppe und Podest, neu",
            "Treppe und Podest, alt",
        ]
    );
}

#[test]
fn the_answer_is_short_and_says_how_many_hits_it_leaves_out() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open(&user_data);
    let filler = "Füllung \"mit\" Zeichen\n".repeat(400);
    for number in 0..9 {
        write_chat(
            &user_data,
            &format!("2026120{number}-080000-aaaaaa"),
            json!([
                user(&format!("{filler} Podest Nummer {number} {filler}")),
                ai(&format!("{filler} das Podest {filler}")),
            ]),
        );
    }

    let (_, requests) = order(&orchestrator, AiMode::Ask, &["Podest"]);

    let content = &tool_results(&requests)[0].content;
    assert!(content.chars().count() < 7000, "{}", content.len());
    let answer: Value = serde_json::from_str(content).unwrap();
    let hits = answer["hits"].as_array().unwrap();
    assert_eq!(hits.len(), 5);
    assert!(answer["further"].as_str().unwrap().starts_with("4 weitere"));
    for (hit, number) in hits.iter().zip((0..9).rev()) {
        let text = hit["excerpts"][0]["text"].as_str().unwrap();
        assert!(text.contains(&format!("Podest Nummer {number}")), "{text}");
        assert!(text.starts_with("… ") && text.ends_with(" …"), "{text}");
        assert!(text.chars().count() <= 244, "{text}");
    }
}

#[test]
fn no_hit_is_an_answer_that_names_the_newest_conversations() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open(&user_data);
    assert_eq!(recall(&orchestrator, "Balkon")["hits"], json!([]));
    write_chat(
        &user_data,
        "20261220-101500-aaaaaa",
        json!([user("Plane das Bad.")]),
    );

    // Also for a question without a word to search for.
    for query in ["Balkon", "wie war das?"] {
        let answer = recall(&orchestrator, query);
        assert_eq!(answer["hits"], json!([]), "{query}");
        assert_eq!(
            answer["newest"],
            json!([{ "date": "2026-12-20 10:15 UTC", "title": "Plane das Bad." }]),
            "{query}"
        );
    }
    let (end, _) = order(&orchestrator, AiMode::Ask, &["Balkon"]);
    assert!(end.lines.iter().any(|line| matches!(
        line,
        AiChatLine::System { ok: true, text }
            if text == "Frühere Gespräche nach „Balkon“ durchsucht: nichts gefunden"
    )));

    let (_, requests) = order(&orchestrator, AiMode::Ask, &["  "]);
    assert!(tool_results(&requests)[0].is_error);
}

#[test]
fn a_file_that_is_no_chat_is_passed_over() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open(&user_data);
    write_chat(
        &user_data,
        "20261220-101500-aaaaaa",
        json!([user("Die Treppe.")]),
    );
    let folder = chats(&user_data);
    fs::write(folder.join("20261221-101500-bbbbbb.json"), "{ Treppe").unwrap();
    fs::write(folder.join("20261222-101500-cccccc.json"), [0xff, 0xfe]).unwrap();

    assert_eq!(titles(&recall(&orchestrator, "Treppe")), ["Die Treppe."]);
}

#[test]
fn an_old_question_about_a_directive_says_that_it_does_not_count_by_itself() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open(&user_data);
    let question = |id: &str, text: &str, state: &str| json!({ "kind": "directive", "id": id, "text": text, "state": state });
    write_chat(
        &user_data,
        "20261220-101500-aaaaaa",
        json!([
            user("Merke dir das."),
            question("a", "Podeste immer 1 m", "rejected"),
            question("b", "Podeste immer 2 m", "remembered"),
            question("c", "Podeste immer 3 m", "open"),
            question("d", "Türen immer 2 m", "remembered"),
        ]),
    );

    let answer = recall(&orchestrator, "Podest");

    assert_eq!(
        answer["hits"][0]["excerpts"],
        json!([
            { "from": "Nutzer", "text": "Merke dir das." },
            {
                "from": "Vorgeschlagene Vorgabe, vom Nutzer verworfen: gilt nicht",
                "text": "Podeste immer 1 m",
            },
            {
                "from": "Vorgabe, damals gemerkt: gilt nur, wenn sie im Systemtext als Vorgabe steht",
                "text": "Podeste immer 2 m",
            },
            {
                "from": "Vorgeschlagene Vorgabe, nicht entschieden: gilt nicht",
                "text": "Podeste immer 3 m",
            },
        ])
    );
}

#[test]
fn it_finds_what_the_ai_changed_with_the_ids_of_the_components() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open(&user_data);
    write_chat(
        &user_data,
        "20261220-101500-aaaaaa",
        json!([
            user("Mach das Bad größer."),
            { "kind": "changeSet", "entries": [{
                "title": "Wand verschieben",
                "status": "accepted",
                "changes": [{ "entityId": "wall-004", "label": "Wand wall-004", "operation": "updated" }],
                "warnings": [],
            }] },
            ai("Erledigt."),
        ]),
    );

    let answer = recall(&orchestrator, "#wall-004");

    assert_eq!(
        answer["hits"][0]["excerpts"],
        json!([
            { "from": "Nutzer", "text": "Mach das Bad größer." },
            { "from": "KI", "text": "Erledigt." },
            {
                "from": "Änderungen der KI",
                "text": "Wand verschieben #wall-004 (angenommen)",
            },
        ])
    );
}
