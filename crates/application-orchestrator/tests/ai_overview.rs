//! Die Übersicht der KI mit Kennwerten und Beschreibung (#284) at Seam B (ADR 0001): der
//! Systemtext, den der [`ScriptedProvider`] bekommt, nennt je Bauteil die Beschreibung und
//! die Kennwerte (Länge, Höhe, Dicke oder Aufbau, verbundene Wände, bei Fenstern Breite,
//! Höhe und Abstand), und das Werkzeug `overview` liefert dieselbe Übersicht.

use std::sync::{Arc, Mutex};

use ai_provider::{AiMessage, ScriptedProvider};
use application_orchestrator::Orchestrator;
use application_orchestrator::ai::{AiCancel, AiMode, AiOrder, AiOrderStatus, run_ai_order};

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, orchestrator_with};

const WALL: &str = "objects/wall-001/object.json";

/// A second wall that starts where `wall-001` ends, 3 m long, with a thickness.
const SECOND_WALL: &str = r#"{
  "id": "wall-002",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Second Wall",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground",
    "connections": { "start": [{ "wallRef": "wall-001", "end": "end" }] }
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [[4.0, 0.0, 0.0], [4.0, 3.0, 0.0]]
  },
  "parameters": { "height": 2.8, "thickness": 0.2 }
}
"#;

/// The project `valid-wall-hosted-opening` with a description on `wall-001` (4 m long, 2.8 m
/// high, 0.24 m thick) and `wall-002` connected at its end, open in a new orchestrator that
/// has `provider` as its only AI provider.
fn open_with(
    user_data: &UserDataFolder,
    provider: Arc<ScriptedProvider>,
) -> (Mutex<Orchestrator>, ProjectFixture) {
    let project = support::fixture_project("valid-wall-hosted-opening");
    let record = std::fs::read_to_string(project.path().join(WALL)).unwrap();
    let described = record
        .replacen(
            r#""name": "Wall With Hosted Openings","#,
            "\"name\": \"Wall With Hosted Openings\",\n  \"description\": \"Südwand mit Putz\",",
            1,
        )
        .replacen(
            r#""baseStorey": "storey-ground""#,
            "\"baseStorey\": \"storey-ground\",\n    \"connections\": \
             { \"end\": [{ \"wallRef\": \"wall-002\", \"end\": \"start\" }] }",
            1,
        );
    assert_ne!(record, described, "the wall should get a description");
    project.write(WALL, described);
    project.write("objects/wall-002/object.json", SECOND_WALL);
    let mut orchestrator = orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator.add_ai_provider("fake", "Fake", provider);
    (Mutex::new(orchestrator), project)
}

fn ask(text: &str) -> AiOrder {
    AiOrder {
        text: text.to_string(),
        mode: AiMode::Ask,
        provider: None,
        model: None,
    }
}

#[test]
fn the_system_text_names_the_description_and_the_key_values_of_a_wall_with_its_connections() {
    let user_data = UserDataFolder::new();
    let provider = Arc::new(ScriptedProvider::from_json(r#"[{ "text": "Ok." }]"#).unwrap());
    let (orchestrator, _project) = open_with(&user_data, provider.clone());

    let end = run_ai_order(
        &orchestrator,
        &ask("Was ist die Südwand?"),
        &AiCancel::new(),
    );

    assert_eq!(end.status, AiOrderStatus::Answered);
    let context = &provider.requests()[0].system;
    let (_, overview) = context
        .split_once("Übersicht des Modells (JSON):\n")
        .expect("the overview");
    let overview: serde_json::Value = serde_json::from_str(overview).unwrap();
    let wall = overview["components"]
        .as_array()
        .unwrap()
        .iter()
        .find(|component| component["id"] == "wall-001")
        .expect("the wall is in the overview");
    assert_eq!(wall["description"], "Südwand mit Putz");
    assert_eq!(
        wall["keyValues"],
        serde_json::json!({
            "length": 4.0,
            "height": 2.8,
            "start": [0.0, 0.0],
            "end": [4.0, 0.0],
            "thickness": 0.24,
            "referenceSide": "center",
            "connectedAtEnd": ["wall-002"],
        })
    );
    // A wall with a thickness says it, and a component without a description has none.
    let corner = overview["components"]
        .as_array()
        .unwrap()
        .iter()
        .find(|component| component["id"] == "wall-002")
        .unwrap();
    assert_eq!(corner["keyValues"]["thickness"], 0.2);
    assert!(corner.get("description").is_none(), "{corner}");
}

#[test]
fn the_system_text_names_the_position_of_a_window_and_the_elevation_of_the_storeys() {
    let user_data = UserDataFolder::new();
    let provider = Arc::new(ScriptedProvider::from_json(r#"[{ "text": "Ok." }]"#).unwrap());
    let (orchestrator, _project) = open_with(&user_data, provider.clone());

    run_ai_order(&orchestrator, &ask("Wo ist das Fenster?"), &AiCancel::new());

    let context = &provider.requests()[0].system;
    let (_, overview) = context
        .split_once("Übersicht des Modells (JSON):\n")
        .expect("the overview");
    let overview: serde_json::Value = serde_json::from_str(overview).unwrap();
    let wall = overview["components"]
        .as_array()
        .unwrap()
        .iter()
        .find(|component| component["id"] == "wall-001")
        .unwrap();
    let window = wall["subblocks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|subblock| subblock["id"] == "window-001")
        .expect("the window is a subblock of the wall");
    assert_eq!(window["keyValues"]["center"], serde_json::json!([2.0, 0.0]));
    assert_eq!(window["keyValues"]["sillHeight"], 0.9);
    // A Storey says its height above the project zero point; its own height it says too.
    assert_eq!(overview["storeys"][0]["elevation"], 0.0);
    assert!(overview["storeys"][0].get("height").is_some(), "{overview}");
}

#[test]
fn the_system_text_explains_the_coordinate_system() {
    let user_data = UserDataFolder::new();
    let provider = Arc::new(ScriptedProvider::from_json(r#"[{ "text": "Ok." }]"#).unwrap());
    let (orchestrator, _project) = open_with(&user_data, provider.clone());

    run_ai_order(&orchestrator, &ask("Hallo"), &AiCancel::new());

    let context = &provider.requests()[0].system;
    let rules = context
        .split("Übersicht des Modells (JSON)")
        .next()
        .unwrap();
    for part in [
        "+x nach rechts (Osten)",
        "+y nach oben (Norden)",
        "z",
        "Projektnullpunkt",
    ] {
        assert!(
            rules.contains(part),
            "the rules should say {part}:\n{rules}"
        );
    }
}

#[test]
fn the_system_text_says_that_the_overview_names_the_key_values_and_read_component_all_parameters() {
    let user_data = UserDataFolder::new();
    let provider = Arc::new(ScriptedProvider::from_json(r#"[{ "text": "Ok." }]"#).unwrap());
    let (orchestrator, _project) = open_with(&user_data, provider.clone());

    run_ai_order(&orchestrator, &ask("Hallo"), &AiCancel::new());

    let context = &provider.requests()[0].system;
    let rules = context
        .split("Übersicht des Modells (JSON)")
        .next()
        .unwrap();
    assert!(rules.contains("Kennwerte"), "{rules}");
    assert!(rules.contains("read_component"), "{rules}");
    assert!(!rules.contains("keine\nParameter"), "{rules}");
    assert!(!rules.contains("aber keine Parameter"), "{rules}");
}

#[test]
fn the_tool_overview_gives_the_same_overview() {
    let user_data = UserDataFolder::new();
    let provider = Arc::new(
        ScriptedProvider::from_json(
            r#"[
                { "toolCalls": [{ "name": "overview", "arguments": {} }] },
                { "text": "Ok." }
            ]"#,
        )
        .unwrap(),
    );
    let (orchestrator, _project) = open_with(&user_data, provider.clone());

    run_ai_order(&orchestrator, &ask("Übersicht?"), &AiCancel::new());

    let requests = provider.requests();
    let system = &requests[0].system;
    let AiMessage::ToolResults { results } = requests[1].messages.last().unwrap() else {
        panic!("the last message should hold tool results");
    };
    let result = results[0].content.as_str();
    assert!(result.contains("Südwand mit Putz"), "{result}");
    assert!(result.contains("keyValues"), "{result}");
    assert!(system.contains("Südwand mit Putz"), "{system}");
}
