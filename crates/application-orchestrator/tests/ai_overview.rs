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
        max_rounds: None,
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
            "connections": { "end": { "corner": ["wall-002"] } },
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

/// Ecke und T-Anschluss (#520): each wall names the walls connected to it with the kind of the
/// connection and where on itself it is, a T joint on both walls; a wall without connections
/// has no such field.
#[test]
fn the_overview_names_corners_and_t_joints_with_the_other_wall_on_both_walls() {
    let user_data = UserDataFolder::new();
    let provider = Arc::new(ScriptedProvider::from_json(r#"[{ "text": "Ok." }]"#).unwrap());
    let project = support::fixture_project("valid-multilayer-joints");
    project.write(
        "objects/wall-002/object.json",
        SECOND_WALL.replace(
            r#""connections": { "start": [{ "wallRef": "wall-001", "end": "end" }] }"#,
            r#""connections": {}"#,
        ),
    );
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator.add_ai_provider("fake", "Fake", provider.clone());
    let orchestrator = Mutex::new(orchestrator);

    run_ai_order(&orchestrator, &ask("Was hängt zusammen?"), &AiCancel::new());

    let context = &provider.requests()[0].system;
    let (rules, overview) = context
        .split_once("Übersicht des Modells (JSON):\n")
        .expect("the overview");
    let overview: serde_json::Value = serde_json::from_str(overview).unwrap();
    let connections = |id: &str| {
        let components = overview["components"].as_array().unwrap();
        let wall = components.iter().find(|component| component["id"] == id);
        wall.unwrap()["keyValues"].get("connections").cloned()
    };
    assert_eq!(
        connections("wall-exterior-001"),
        Some(serde_json::json!({
            "end": { "corner": ["wall-corner-001"] },
            "body": { "tJoint": ["wall-inner-001"] },
        }))
    );
    assert_eq!(
        connections("wall-corner-001"),
        Some(serde_json::json!({
            "start": { "corner": ["wall-exterior-001"] },
            "body": { "tJoint": ["wall-exterior-002"] },
        }))
    );
    assert_eq!(
        connections("wall-inner-001"),
        Some(serde_json::json!({ "end": { "tJoint": ["wall-exterior-001"] } }))
    );
    assert_eq!(connections("wall-002"), None);
    // The rules say what the field means.
    for word in ["connections", "corner", "tJoint", "body"] {
        assert!(rules.contains(word), "{word}: {rules}");
    }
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
fn the_overview_names_where_a_window_reaches_beyond_its_wall_and_nothing_for_one_within_it() {
    let user_data = UserDataFolder::new();
    let provider =
        Arc::new(ScriptedProvider::from_json(r#"[{ "text": "Ok." }, { "text": "Ok." }]"#).unwrap());
    let (orchestrator, _project) = open_with(&user_data, provider.clone());
    let window_of = |request: usize| {
        let context = &provider.requests()[request].system;
        let (_, overview) = context
            .split_once(
                "Übersicht des Modells (JSON):
",
            )
            .expect("the overview");
        let overview: serde_json::Value = serde_json::from_str(overview).unwrap();
        overview["components"]
            .as_array()
            .unwrap()
            .iter()
            .find(|component| component["id"] == "wall-001")
            .and_then(|wall| {
                wall["subblocks"]
                    .as_array()?
                    .iter()
                    .find(|subblock| subblock["id"] == "window-001")
                    .cloned()
            })
            .expect("the window is a subblock of the wall")
    };
    run_ai_order(&orchestrator, &ask("Hallo"), &AiCancel::new());
    assert!(
        window_of(0)["keyValues"].get("protrudes").is_none(),
        "{}",
        window_of(0)
    );

    // Its head at 3.2 m above the floor of the 2.8 m wall: allowed, a key value (ADR 0018).
    let raised = orchestrator
        .lock()
        .unwrap()
        .change_object_parameters(
            &["window-001".to_string()],
            &[application_orchestrator::ParameterSetting::number(
                "sillHeight",
                2.0,
            )],
        )
        .unwrap();
    assert_eq!(
        raised.status,
        application_orchestrator::ChangeStatus::Accepted
    );
    run_ai_order(&orchestrator, &ask("Hallo"), &AiCancel::new());

    assert_eq!(
        window_of(1)["keyValues"]["protrudes"],
        serde_json::json!(["top"])
    );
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

/// The overview of the project `valid-wall-hosted-opening` as the tool `overview` gives it,
/// after `change` on the project folder.
fn overview_after(change: impl FnOnce(&ProjectFixture)) -> serde_json::Value {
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
    let project = support::fixture_project("valid-wall-hosted-opening");
    change(&project);
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator.add_ai_provider("fake", "Fake", provider.clone());
    let orchestrator = Mutex::new(orchestrator);

    run_ai_order(&orchestrator, &ask("Übersicht?"), &AiCancel::new());

    let requests = provider.requests();
    let AiMessage::ToolResults { results } = requests[1].messages.last().unwrap() else {
        panic!("the last message should hold tool results");
    };
    serde_json::from_str(&results[0].content).unwrap()
}

fn find<'a>(overview: &'a serde_json::Value, id: &str) -> &'a serde_json::Value {
    let wall = &overview["components"][0];
    std::iter::once(wall)
        .chain(wall["subblocks"].as_array().unwrap())
        .find(|component| component["id"] == id)
        .unwrap_or_else(|| panic!("no {id} in {overview}"))
}

#[test]
fn the_overview_names_the_findings_of_the_panel_check_on_the_component_with_them() {
    let overview = overview_after(|project| {
        // A door narrower than the minimum clear width: a warning with a code.
        let door =
            std::fs::read_to_string(project.path().join("objects/wall-001/door-001.json")).unwrap();
        project.write(
            "objects/wall-001/door-001.json",
            door.replacen("\"width\": 0.9", "\"width\": 0.7", 1),
        );
        // A second window on the first one: an error on both.
        let window =
            std::fs::read_to_string(project.path().join("objects/wall-001/window-001.json"))
                .unwrap();
        project.write(
            "objects/wall-001/window-002.json",
            window.replace("window-001", "window-002"),
        );
    });

    let door = &find(&overview, "door-001")["findings"];
    assert_eq!(door[0]["severity"], "warning", "{overview}");
    assert_eq!(door[0]["code"], "narrowDoor", "{overview}");
    assert!(
        !door[0]["message"].as_str().unwrap().is_empty(),
        "{overview}"
    );
    let window = &find(&overview, "window-002")["findings"];
    assert_eq!(window[0]["severity"], "error", "{overview}");
    assert_eq!(window[0]["code"], "openingsOverlap", "{overview}");
    assert!(
        !window[0]["message"].as_str().unwrap().is_empty(),
        "{overview}"
    );
    assert!(
        find(&overview, "wall-001").get("findings").is_none(),
        "{overview}"
    );
}

#[test]
fn the_overview_has_no_findings_field_on_components_without_a_message() {
    let overview = overview_after(|project| {
        // The door of the fixture is just below the minimum clear width; a wider one is fine.
        let door =
            std::fs::read_to_string(project.path().join("objects/wall-001/door-001.json")).unwrap();
        project.write(
            "objects/wall-001/door-001.json",
            door.replacen("\"width\": 0.9", "\"width\": 1.0", 1),
        );
    });

    assert!(
        find(&overview, "door-001").get("findings").is_none(),
        "{overview}"
    );
    assert!(
        find(&overview, "window-001").get("findings").is_none(),
        "{overview}"
    );
}

#[test]
fn the_tool_and_the_system_text_name_the_findings() {
    let user_data = UserDataFolder::new();
    let provider = Arc::new(ScriptedProvider::from_json(r#"[{ "text": "Ok." }]"#).unwrap());
    let (orchestrator, _project) = open_with(&user_data, provider.clone());

    run_ai_order(&orchestrator, &ask("Übersicht?"), &AiCancel::new());

    let request = &provider.requests()[0];
    assert!(request.system.contains("findings"), "{}", request.system);
    let tool = request
        .tools
        .iter()
        .find(|tool| tool.name == "overview")
        .unwrap();
    assert!(
        tool.description.contains("findings"),
        "{}",
        tool.description
    );
}

/// Every component of the overview entries `entries` and of their `subblocks`, at any depth.
fn all_components(entries: &serde_json::Value) -> Vec<&serde_json::Value> {
    entries
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|entry| std::iter::once(entry).chain(all_components(&entry["subblocks"])))
        .collect()
}

/// Every host of a circle has a host itself, so none is a root of the tree of hosts (#637).
#[test]
fn the_overview_shows_each_component_of_a_circle_of_hosts_once_with_the_error() {
    let user_data = UserDataFolder::new();
    let provider = Arc::new(ScriptedProvider::from_json(r#"[{ "text": "Ok." }]"#).unwrap());
    let project = support::fixture_project("invalid-host-cycle");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.add_ai_provider("fake", "Fake", provider.clone());
    orchestrator.open_project(project.path()).unwrap();

    run_ai_order(
        &Mutex::new(orchestrator),
        &ask("Was ist falsch?"),
        &AiCancel::new(),
    );

    let context = &provider.requests()[0].system;
    let (_, overview) = context
        .split_once("Übersicht des Modells (JSON):\n")
        .expect("the overview");
    let overview: serde_json::Value = serde_json::from_str(overview).unwrap();
    let mut shown: Vec<(&str, Option<&str>)> = all_components(&overview["components"])
        .into_iter()
        .map(|entry| {
            (
                entry["id"].as_str().unwrap(),
                entry["findings"][0]["code"].as_str(),
            )
        })
        .collect();
    shown.sort();
    assert_eq!(
        shown,
        [
            ("freeform-001", Some("hostCycle")),
            ("freeform-002", Some("hostCycle")),
            ("freeform-003", None),
            ("freeform-004", Some("hostCycle")),
            ("wall-001", None),
        ],
        "{overview}"
    );
}
