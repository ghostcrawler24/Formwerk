//! The stair for the AI (#603) at Seam B (ADR 0001): `overview`, `read_component`,
//! `select_by_criteria` and `describe_type` know `stair`, and the AI creates and changes one with
//! `propose_change` (#604). The order goes to a scripted fake provider ([`ScriptedProvider`]), which keeps what it got.

use std::sync::{Arc, Mutex};

use ai_provider::{AiMessage, AiToolResult, ScriptedProvider};
use application_orchestrator::ai::{
    AiCancel, AiMode, AiOrder, AiOrderEnd, AiOrderStatus, run_ai_order,
};
use serde_json::{Value, json};

mod support;
use support::{
    FakeEngine, UserDataFolder, fixture_project, hide_machine_git_configuration, orchestrator_with,
};

/// Runs `calls` (name and arguments of a tool each) in one round of an order in Ask Mode on
/// the project `valid-stair`, whose `stair-001` leads from the ground storey 2.8 m up. Gives
/// the results, one per call, and the end of the order.
fn run(calls: &[(&str, Value)]) -> (Vec<Value>, AiOrderEnd) {
    hide_machine_git_configuration();
    let calls: Vec<Value> = calls
        .iter()
        .map(|(name, arguments)| json!({ "name": name, "arguments": arguments }))
        .collect();
    let script = json!([{ "toolCalls": calls }, { "text": "Fertig." }]).to_string();
    let provider = Arc::new(ScriptedProvider::from_json(&script).unwrap());
    let user_data = UserDataFolder::new();
    let project = fixture_project("valid-stair");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator.add_ai_provider("fake", "Fake", provider.clone());
    let order = AiOrder {
        max_rounds: None,
        text: "Wie steil ist die Treppe?".to_string(),
        mode: AiMode::Ask,
        provider: None,
        model: None,
    };

    let end = run_ai_order(&Mutex::new(orchestrator), &order, &AiCancel::new());

    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    let results: Vec<AiToolResult> = match provider.requests()[1].messages.last() {
        Some(AiMessage::ToolResults { results }) => results.clone(),
        other => panic!("the last message should hold tool results, is {other:?}"),
    };
    let contents = results
        .into_iter()
        .map(|result| {
            assert!(!result.is_error, "{}", result.content);
            serde_json::from_str(&result.content).unwrap_or(Value::String(result.content))
        })
        .collect();
    (contents, end)
}

#[test]
fn the_overview_names_storeys_walking_line_and_riser_ratio_of_the_stair() {
    let (results, _) = run(&[("overview", json!({}))]);

    let components = results[0]["components"].as_array().unwrap();
    let [stair] = components.as_slice() else {
        panic!("one component: {components:?}");
    };
    assert_eq!(stair["id"], "stair-001");
    assert_eq!(stair["type"], "stair");
    assert_eq!(stair["storeys"], json!(["storey-ground", "storey-upper"]));
    let values = &stair["keyValues"];
    assert_eq!(values["baseStorey"], "storey-ground");
    assert_eq!(values["topStorey"], "storey-upper");
    assert_eq!(values["walkingLine"], json!([[1.0, 2.0], [5.2, 2.0]]));
    assert_eq!(values["riserCount"], 16);
    assert_eq!(values["riserHeight"], 0.175);
    assert_eq!(values["going"], 0.28);
}

#[test]
fn read_component_gives_the_computed_values_beside_those_of_the_record() {
    let (results, _) = run(&[("read_component", json!({ "id": "stair-001" }))]);

    let parameters = &results[0]["parameters"];
    assert_eq!(parameters["width"], 1.0);
    assert_eq!(parameters["riserCount"], 16.0);
    assert_eq!(parameters["totalHeight"], 2.8);
    assert_eq!(parameters["waist.thickness"], 0.18);
}

#[test]
fn select_by_criteria_finds_the_stair_by_its_kind() {
    let criterion = json!({ "field": "type", "operator": "is", "value": "stair" });
    let (results, end) = run(&[("select_by_criteria", json!({ "criteria": [criterion] }))]);

    assert_eq!(results[0]["ids"], json!(["stair-001"]));
    assert_eq!(end.select, ["stair-001"]);
}

#[test]
fn describe_type_explains_the_rules_and_the_terms_of_the_stair() {
    let (results, _) = run(&[
        ("describe_type", json!({ "name": "stair" })),
        ("describe_type", json!({ "name": "Walking Line" })),
        ("describe_type", json!({ "name": "Treppe" })),
    ]);

    let stair = results[0].as_str().unwrap();
    assert!(
        stair.starts_with("# Bauteilart `stair` (Treppe)\n"),
        "{stair}"
    );
    for said in [
        "placement.walkingLine",
        "references.topStorey",
        "parameters.targetRiser",
        "2 Steigungen + 1 Auftritt",
        "riserCountOverride (ganze Zahl ab 2) gewinnt",
        "An jedem Knick der Lauflinie liegt ein Podest",
        "createStair legt eine Treppe",
        "editWalkingLine ändert die Lauflinie",
    ] {
        assert!(stair.contains(said), "{said}\n{stair}");
    }
    assert!(results[1].as_str().unwrap().contains("Antritt"));
    assert!(results[2].as_str().unwrap().contains("Walking Line"));
}

/// An order without a network connection in Full Access: a stair from the ground Storey (EG) up to
/// the upper one (OG), then wider, both in one Undo Step.
#[test]
fn the_ai_creates_a_stair_and_makes_it_wider_in_one_undo_step() {
    hide_machine_git_configuration();
    let script = json!([
        { "toolCalls": [{ "name": "propose_change", "arguments": { "change": {
            "type": "createStair",
            "baseStorey": "storey-ground",
            "topStorey": "storey-upper",
            "walkingLine": [[1.0, 1.0], [5.2, 1.0]],
            "parameters": [{ "key": "width", "value": 1.0 }]
        } } }] },
        { "toolCalls": [{ "name": "propose_change", "arguments": { "change": {
            "type": "changeObjectParameters",
            "entityIds": ["stair-001"],
            "settings": [{ "key": "width", "value": 1.3 }]
        } } }] },
        { "text": "Die Treppe führt vom EG ins OG und ist 1,30 m breit." }
    ])
    .to_string();
    let user_data = UserDataFolder::new();
    let project = fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    let provider = Arc::new(ScriptedProvider::from_json(&script).unwrap());
    orchestrator.add_ai_provider("fake", "Fake", provider);
    let orchestrator = Mutex::new(orchestrator);
    let order = AiOrder {
        max_rounds: None,
        text: "Baue eine Treppe vom EG ins OG und mach sie breiter".to_string(),
        mode: AiMode::FullAccess,
        provider: None,
        model: None,
    };

    let end = run_ai_order(&orchestrator, &order, &AiCancel::new());

    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    let mut orchestrator = orchestrator.into_inner().unwrap();
    let path = project.path().join("objects/stair-001/object.json");
    let stair: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(
        stair["references"],
        json!({ "baseStorey": "storey-ground", "topStorey": "storey-upper" })
    );
    assert_eq!(stair["parameters"]["width"], json!(1.3));

    let undone = orchestrator.undo().unwrap();
    assert_eq!(undone.state.undo_steps, Vec::<String>::new());
    assert!(!path.exists());
}

/// An order without a network connection in Full Access: a corner in the straight Walking Line of
/// `stair-001`, then its end moved, so that the stair has a landing.
#[test]
fn the_ai_gives_a_stair_a_corner_in_one_undo_step() {
    hide_machine_git_configuration();
    let edit = |operation: Value| {
        json!({ "name": "propose_change", "arguments": { "change": {
            "type": "editWalkingLine",
            "stairId": "stair-001",
            "operation": operation
        } } })
    };
    let script = json!([
        { "toolCalls": [edit(json!({
            "kind": "insertPoint", "segment": 0, "point": [3.5, 2.0]
        }))] },
        { "toolCalls": [edit(json!({ "kind": "movePoint", "index": 2, "to": [3.5, 5.0] }))] },
        { "text": "Die Treppe hat jetzt ein Podest an der Ecke." }
    ])
    .to_string();
    let user_data = UserDataFolder::new();
    let project = fixture_project("valid-stair");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    let provider = Arc::new(ScriptedProvider::from_json(&script).unwrap());
    orchestrator.add_ai_provider("fake", "Fake", provider);
    let orchestrator = Mutex::new(orchestrator);
    let order = AiOrder {
        max_rounds: None,
        text: "Führe die Treppe um die Ecke".to_string(),
        mode: AiMode::FullAccess,
        provider: None,
        model: None,
    };
    let path = project.path().join("objects/stair-001/object.json");
    let walking_line = || -> Value {
        let stair: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        stair["placement"]["walkingLine"].clone()
    };

    let end = run_ai_order(&orchestrator, &order, &AiCancel::new());

    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    assert_eq!(walking_line(), json!([[1.0, 2.0], [3.5, 2.0], [3.5, 5.0]]));
    let mut orchestrator = orchestrator.into_inner().unwrap();
    let undone = orchestrator.undo().unwrap();
    assert_eq!(undone.state.undo_steps, Vec::<String>::new());
    assert_eq!(walking_line(), json!([[1.0, 2.0], [5.2, 2.0]]));
}
