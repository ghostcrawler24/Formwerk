//! KI-Auswahl nach Kriterien (#229) at Seam B (ADR 0001): the tool *select_by_criteria* is
//! offered in every mode and runs the operation *Nach Kriterien auswählen* of the kernel; the
//! IDs it hits go back to the AI and, as `select`, to the app that selects them in the active
//! view. It changes nothing and writes no Provenance Log entry. The system text of the Ask
//! Mode holds the rule to change nothing and points to the Approval Mode.

use std::sync::{Arc, Mutex};

use ai_provider::{AiMessage, AiProvider, ScriptedProvider};
use application_orchestrator::Orchestrator;
use application_orchestrator::ai::{
    AiCancel, AiChatLine, AiMode, AiOrder, AiOrderEnd, AiOrderStatus, run_ai_order,
};

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, folder_contents, orchestrator_with};

/// The project `valid-two-storeys` (wall-001 and wall-003 on storey-ground, wall-002 on
/// storey-upper) open in a new orchestrator that has `provider` as its only AI provider.
fn open_with(
    user_data: &UserDataFolder,
    provider: Arc<dyn AiProvider>,
) -> (Mutex<Orchestrator>, ProjectFixture) {
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator.add_ai_provider("fake", "Fake", provider);
    (Mutex::new(orchestrator), project)
}

fn order(text: &str) -> AiOrder {
    AiOrder {
        max_rounds: None,
        text: text.to_string(),
        mode: AiMode::Ask,
        provider: None,
        model: None,
    }
}

fn run(orchestrator: &Mutex<Orchestrator>, order: &AiOrder) -> AiOrderEnd {
    run_ai_order(orchestrator, order, &AiCancel::new())
}

/// The text the provider got as the results of the tools it called, in its last request.
fn tool_results(provider: &ScriptedProvider) -> String {
    match provider.requests().last().unwrap().messages.last() {
        Some(AiMessage::ToolResults { results }) => results
            .iter()
            .map(|result| result.content.as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        other => panic!("the last message should hold tool results, is {other:?}"),
    }
}

#[test]
fn a_tool_call_with_criteria_gives_the_ids_it_hits_and_changes_nothing() {
    let user_data = UserDataFolder::new();
    let provider = Arc::new(
        ScriptedProvider::from_json(
            r#"[
                { "toolCalls": [{ "name": "select_by_criteria", "arguments": {
                    "criteria": [
                        { "field": "type", "operator": "is", "value": "wall" },
                        { "field": "thickness", "operator": "is", "value": 0.24 }
                    ],
                    "storey": "storey-ground"
                } }] },
                { "text": "Ich habe zwei Wände ausgewählt." }
            ]"#,
        )
        .unwrap(),
    );
    let (orchestrator, project) = open_with(&user_data, provider.clone());
    let before = folder_contents(project.path());

    let end = run(&orchestrator, &order("Wähle alle Wände im EG."));

    assert_eq!(end.status, AiOrderStatus::Answered);
    assert_eq!(end.select, ["wall-001", "wall-003"]);
    assert_eq!(
        end.lines,
        [
            AiChatLine::System {
                ok: true,
                text: "2 Bauteile ausgewählt".to_string(),
            },
            AiChatLine::Ai {
                text: "Ich habe zwei Wände ausgewählt.".to_string(),
            },
        ]
    );
    let results = tool_results(&provider);
    assert!(
        results.contains("wall-001") && results.contains("wall-003"),
        "{results}"
    );
    assert!(!results.contains("wall-002"), "{results}");
    // Nothing changed: no file (so no Provenance Log entry), no Undo Step.
    assert_eq!(folder_contents(project.path()), before);
    let state = orchestrator.lock().unwrap().project_state().unwrap();
    assert_eq!((state.undo, state.redo), (None, None));
}

#[test]
fn the_tool_is_offered_in_ask_mode_after_the_reading_tools() {
    let user_data = UserDataFolder::new();
    let provider = Arc::new(ScriptedProvider::from_json(r#"[{ "text": "Hallo." }]"#).unwrap());
    let (orchestrator, _project) = open_with(&user_data, provider.clone());

    run(&orchestrator, &order("Hallo?"));

    let offered: Vec<String> = provider.requests()[0]
        .tools
        .iter()
        .map(|tool| tool.name.clone())
        .collect();
    // „Typ beschreiben“ (#286) comes after it.
    assert_eq!(
        offered,
        [
            "overview",
            "read_component",
            "select_by_criteria",
            "read_project_file",
            "describe_type",
            "read_help",
            "recall"
        ]
    );
}

#[test]
fn invalid_criteria_go_back_to_the_ai_as_an_error_and_select_nothing() {
    let user_data = UserDataFolder::new();
    let provider = Arc::new(
        ScriptedProvider::from_json(
            r#"[
                { "toolCalls": [{ "name": "select_by_criteria", "arguments": {
                    "criteria": [{ "field": "height", "operator": "contains", "value": "hoch" }]
                } }] },
                { "text": "Das ging nicht." }
            ]"#,
        )
        .unwrap(),
    );
    let (orchestrator, _project) = open_with(&user_data, provider.clone());

    let end = run(&orchestrator, &order("Wähle die hohen Wände."));

    assert_eq!(end.status, AiOrderStatus::Answered);
    assert!(end.select.is_empty(), "{:?}", end.select);
    assert!(
        matches!(&end.lines[0], AiChatLine::System { ok: false, text } if text.contains("invalid criteria")),
        "{:?}",
        end.lines
    );
    let Some(AiMessage::ToolResults { results }) = provider.requests()[1].messages.last().cloned()
    else {
        panic!("the second request should end with the tool results");
    };
    assert!(results[0].is_error);
}

#[test]
fn a_call_without_criteria_selects_every_component_and_the_last_call_counts() {
    let user_data = UserDataFolder::new();
    let provider = Arc::new(
        ScriptedProvider::from_json(
            r#"[
                { "toolCalls": [
                    { "name": "select_by_criteria", "arguments": {} },
                    { "name": "select_by_criteria", "arguments": { "storey": "storey-upper" } }
                ] },
                { "text": "Fertig." }
            ]"#,
        )
        .unwrap(),
    );
    let (orchestrator, _project) = open_with(&user_data, provider);

    let end = run(&orchestrator, &order("Wähle das OG."));

    assert_eq!(end.select, ["wall-002"]);
}

#[test]
fn an_order_without_a_selection_selects_nothing() {
    let user_data = UserDataFolder::new();
    let provider = Arc::new(ScriptedProvider::from_json(r#"[{ "text": "Hallo." }]"#).unwrap());
    let (orchestrator, _project) = open_with(&user_data, provider);

    let end = run(&orchestrator, &order("Hallo?"));

    assert!(end.select.is_empty());
}

#[test]
fn the_system_text_of_the_ask_mode_has_the_rule_to_change_nothing_and_names_the_approval_mode() {
    let user_data = UserDataFolder::new();
    let provider = Arc::new(ScriptedProvider::from_json(r#"[{ "text": "Hallo." }]"#).unwrap());
    let (orchestrator, _project) = open_with(&user_data, provider.clone());

    run(&orchestrator, &order("Lösche die Wand."));

    let system = &provider.requests()[0].system;
    assert!(system.contains("Modus: Ask"), "{system}");
    assert!(system.contains("änderst nichts"), "{system}");
    assert!(
        system.contains("lehnst du ab") && system.contains("Approval Mode"),
        "{system}"
    );
    assert!(system.contains("select_by_criteria"), "{system}");
}

#[test]
fn the_tool_selects_the_windows_of_a_wall_and_names_all_fields_of_a_criterion() {
    let user_data = UserDataFolder::new();
    let provider = Arc::new(
        ScriptedProvider::from_json(
            r#"[
                { "toolCalls": [{ "name": "select_by_criteria", "arguments": {
                    "criteria": [
                        { "field": "type", "operator": "is", "value": "window" },
                        { "field": "host", "operator": "is", "value": "wall-001" },
                        { "field": "typeRef", "operator": "is", "value": null }
                    ]
                } }] },
                { "text": "Ein Fenster." }
            ]"#,
        )
        .unwrap(),
    );
    let project = support::fixture_project("valid-wall-hosted-opening");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator.add_ai_provider("fake", "Fake", provider.clone());
    let orchestrator = Mutex::new(orchestrator);

    let end = run(
        &orchestrator,
        &order("Wähle die Fenster ohne Typ in wall-001."),
    );

    assert_eq!(end.select, ["window-001"]);
    let tool = provider.requests()[0]
        .tools
        .iter()
        .find(|tool| tool.name == "select_by_criteria")
        .unwrap()
        .clone();
    let fields =
        tool.input_schema["properties"]["criteria"]["items"]["properties"]["field"]["enum"]
            .as_array()
            .unwrap()
            .iter()
            .map(|field| field.as_str().unwrap().to_string())
            .collect::<Vec<_>>();
    assert_eq!(
        fields,
        [
            "type",
            "layer",
            "assembly",
            "buildingMaterial",
            "storey",
            "height",
            "thickness",
            "name",
            "renovationStatus",
            "function",
            "windowType",
            "doorType",
            "typeRef",
            "host",
            "block",
            "id",
            "part",
            "connectedTo",
            "insideArea",
            "touchesArea"
        ]
    );
    assert!(tool.description.contains("typeRef") && tool.description.contains("host"));
    assert!(tool.description.contains("block (ID des obersten Blocks"));
    assert!(tool.description.contains("id (ID des Bauteils"));
    assert!(tool.description.contains("part (welches geförderte Detail"));
    for field in ["connectedTo", "insideArea", "touchesArea"] {
        assert!(tool.description.contains(field), "{}", tool.description);
    }
}

/// Runs an order in which the AI calls the tool once with `criteria`, on the project
/// `valid-multilayer-joints`: `wall-exterior-001` from (0, 0) to (4, 0), a corner at its end
/// with `wall-corner-001` up to (4, 3), `wall-inner-001` down onto its body at x 3.76, and
/// `wall-exterior-002` from (7, 1.5) onto the body of `wall-corner-001`.
fn select_in_joints(criteria: &str) -> (AiOrderEnd, String) {
    let user_data = UserDataFolder::new();
    let script = format!(
        r#"[
            {{ "toolCalls": [{{ "name": "select_by_criteria",
                "arguments": {{ "criteria": {criteria} }} }}] }},
            {{ "text": "Fertig." }}
        ]"#
    );
    let provider = Arc::new(ScriptedProvider::from_json(&script).unwrap());
    let project = support::fixture_project("valid-multilayer-joints");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator.add_ai_provider("fake", "Fake", provider.clone());
    let end = run(&Mutex::new(orchestrator), &order("Wähle aus."));
    let results = tool_results(&provider);
    (end, results)
}

#[test]
fn the_walls_that_join_a_wall_are_selected_with_one_call() {
    let (end, _) = select_in_joints(
        r#"[
            { "field": "type", "operator": "is", "value": "wall" },
            { "field": "connectedTo", "operator": "is", "value": "wall-exterior-001" }
        ]"#,
    );

    assert_eq!(end.select, ["wall-corner-001", "wall-inner-001"]);
}

#[test]
fn an_area_in_plan_selects_the_components_in_it_or_touching_it() {
    let (end, _) = select_in_joints(
        r#"[{ "field": "insideArea", "operator": "is", "value": [[3, 1], [8, 2]] }]"#,
    );
    assert_eq!(end.select, ["wall-exterior-002"]);

    let (end, _) = select_in_joints(
        r#"[{ "field": "touchesArea", "operator": "is", "value": [[3, 1], [8, 1], [8, 2]] }]"#,
    );
    assert_eq!(
        end.select,
        ["wall-corner-001", "wall-exterior-002", "wall-inner-001"]
    );
}

#[test]
fn an_unknown_id_and_an_unusable_area_go_back_to_the_ai_as_an_error() {
    for (criteria, reason) in [
        (
            r#"[{ "field": "connectedTo", "operator": "is", "value": "wall-999" }]"#,
            "there is no component \"wall-999\"",
        ),
        (
            r#"[{ "field": "insideArea", "operator": "is", "value": [[0, 0], [0, 5]] }]"#,
            "must enclose an area",
        ),
    ] {
        let (end, results) = select_in_joints(criteria);

        assert!(end.select.is_empty(), "{:?}", end.select);
        assert!(results.contains(reason), "{results}");
        assert!(
            matches!(&end.lines[0], AiChatLine::System { ok: false, .. }),
            "{:?}",
            end.lines
        );
    }
}
