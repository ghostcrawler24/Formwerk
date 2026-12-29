//! The Freiform for the AI (#554) at Seam B (ADR 0001): `overview`, `read_component`,
//! `select_by_criteria` and `describe_type` know `freeform` as a kind of its own, apart from
//! the Objekt (`genericObject`). It has no tool yet, so there is no command that creates one.
//! The order goes to a scripted fake provider ([`ScriptedProvider`]), which keeps what it got.

use std::sync::{Arc, Mutex};

use ai_provider::{AiMessage, AiToolResult, ScriptedProvider};
use application_orchestrator::ai::{
    AiCancel, AiMode, AiOrder, AiOrderEnd, AiOrderStatus, run_ai_order,
};
use project_kernel::ComponentKind;
use serde_json::{Value, json};

mod support;
use support::{
    FakeEngine, UserDataFolder, fixture_project, hide_machine_git_configuration, orchestrator_with,
};

/// Runs `calls` (name and arguments of a tool each) in one round of an order in Ask Mode on
/// the project `old-freeform`, whose Freiform `generic-001` is `freeform-001` once it is open
/// (#553), beside the Objekt `generic-002` and `wall-001`. Gives the results, one per call, the
/// end of the order and the provider with what it got.
fn run(calls: &[(&str, Value)]) -> (Vec<AiToolResult>, AiOrderEnd, Arc<ScriptedProvider>) {
    hide_machine_git_configuration();
    let calls: Vec<Value> = calls
        .iter()
        .map(|(name, arguments)| json!({ "name": name, "arguments": arguments }))
        .collect();
    let script = json!([{ "toolCalls": calls }, { "text": "Fertig." }]).to_string();
    let provider = Arc::new(ScriptedProvider::from_json(&script).unwrap());
    let user_data = UserDataFolder::new();
    let project = fixture_project("old-freeform");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator.add_ai_provider("fake", "Fake", provider.clone());
    let order = AiOrder {
        max_rounds: None,
        text: "Was steht im Garten?".to_string(),
        mode: AiMode::Ask,
        provider: None,
        model: None,
    };

    let end = run_ai_order(&Mutex::new(orchestrator), &order, &AiCancel::new());

    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    let results = match provider.requests()[1].messages.last() {
        Some(AiMessage::ToolResults { results }) => results.clone(),
        other => panic!("the last message should hold tool results, is {other:?}"),
    };
    for result in &results {
        assert!(!result.is_error, "{}", result.content);
    }
    (results, end, provider)
}

fn json_of(result: &AiToolResult) -> Value {
    serde_json::from_str(&result.content).unwrap()
}

#[test]
fn the_overview_names_the_freeform_with_its_size_and_the_object_as_another_kind() {
    let (results, _, _) = run(&[("overview", json!({}))]);

    let overview = json_of(&results[0]);
    let component = |id: &str| {
        overview["components"]
            .as_array()
            .unwrap()
            .iter()
            .find(|component| component["id"] == id)
            .unwrap_or_else(|| panic!("no {id} in {overview}"))
    };
    assert_eq!(
        *component("freeform-001"),
        json!({
            "id": "freeform-001",
            "type": "freeform",
            "name": "Pflanzentrog",
            "keyValues": { "size": [2.0, 0.5, 0.75] },
            "storeys": ["storey-ground"],
        })
    );
    let object = component("generic-002");
    assert_eq!(object["type"], "genericObject");
    assert!(object.get("keyValues").is_none(), "{object}");
}

/// The ID the Freiform had as an Objekt (#553) reaches it as well.
#[test]
fn read_component_reads_the_freeform_by_its_new_and_its_old_id() {
    let (results, _, _) = run(&[
        ("read_component", json!({ "id": "freeform-001" })),
        ("read_component", json!({ "id": "generic-001" })),
        ("read_component", json!({ "id": "generic-002" })),
    ]);

    let freeform = json_of(&results[0]);
    assert_eq!(freeform["id"], "freeform-001");
    assert_eq!(freeform["type"], "freeform");
    assert_eq!(freeform["parameters"]["renovationStatus"], "new");
    assert_eq!(json_of(&results[1]), freeform);
    assert_eq!(json_of(&results[2])["type"], "genericObject");
}

#[test]
fn select_by_criteria_finds_the_freeform_and_the_object_by_their_kinds() {
    let of_kind = |kind: &str| {
        let criterion = json!({ "field": "type", "operator": "is", "value": kind });
        ("select_by_criteria", json!({ "criteria": [criterion] }))
    };

    let (results, end, provider) = run(&[of_kind("genericObject"), of_kind("freeform")]);

    assert_eq!(json_of(&results[0])["ids"], json!(["generic-002"]));
    assert_eq!(json_of(&results[1])["ids"], json!(["freeform-001"]));
    assert_eq!(end.select, ["freeform-001"]);
    // The tool says which kinds there are, so that the AI need not guess the name.
    let requests = provider.requests();
    let tool = requests[0]
        .tools
        .iter()
        .find(|tool| tool.name == "select_by_criteria")
        .unwrap();
    for kind in ComponentKind::KNOWN {
        let kind = kind.record_text();
        assert!(
            tool.description.contains(kind),
            "{kind}: {}",
            tool.description
        );
    }
}

#[test]
fn describe_type_describes_the_freeform_apart_from_the_object_and_names_no_command_for_it() {
    let (results, _, _) = run(&[
        ("describe_type", json!({ "name": "freeform" })),
        ("describe_type", json!({ "name": "genericObject" })),
        ("describe_type", json!({ "name": "createFreeform" })),
    ]);

    let [freeform, object, command] = results.as_slice() else {
        panic!("three results: {results:?}");
    };
    let freeform = &freeform.content;
    assert!(
        freeform.starts_with("# Bauteilart `freeform` (Freiform)\n"),
        "{freeform}"
    );
    assert!(freeform.contains("parameters.size"), "{freeform}");
    assert!(
        freeform.contains("Kein Befehl legt eine Freiform an"),
        "{freeform}"
    );
    assert!(!freeform.contains("assetRef"), "{freeform}");
    let object = &object.content;
    assert!(
        object.starts_with("# Bauteilart `genericObject`\n"),
        "{object}"
    );
    assert!(object.contains("parameters.assetRef"), "{object}");
    assert!(!object.contains("parameters.size"), "{object}");
    let command = &command.content;
    assert!(command.contains("kein bekannter Name"), "{command}");
}
