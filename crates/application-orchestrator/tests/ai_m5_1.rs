//! „Fertig, wenn“ of M5.1 (#446) at Seam B (ADR 0001): on the project
//! `ai-example-projects/raum`, a room of four walls counter-clockwise (wall-001 south from
//! (0, 0) to (8, 0), wall-002 east from (8, 0) to (8, 6), wall-003 north, wall-004 west), the
//! AI of a scripted fake provider ([`ScriptedProvider`]) proposes in Approval a slab from the
//! walls, a window in the south wall, a door in the east wall, the window wider and the door
//! moved. Window and door depend as entries on nothing but what created them, not on each
//! other; a window over the first is invalid and its AI Repair Attempt beside it valid. Once
//! all are accepted, the overview names window and door under their wall with the new width
//! and place and their exterior direction to the south and to the east.

use std::sync::{Arc, Mutex};

use ai_provider::{AiMessage, AiProvider, AiRequest, ScriptedProvider};
use application_orchestrator::ai::{AiCancel, AiDecision, AiMode, AiOrder, AiOrderStatus};
use application_orchestrator::ai::{AiOrderEnd, run_ai_order};
use application_orchestrator::{ChangeStatus, Orchestrator};
use serde_json::{Value, json};

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, orchestrator_with};

/// The room of four walls counter-clockwise, without slab or openings.
const ROOM: &str = "ai-example-projects/raum";

/// The project [`ROOM`] open in a new orchestrator whose only AI provider is `provider`.
fn open_with(
    user_data: &UserDataFolder,
    provider: Arc<dyn AiProvider>,
) -> (Mutex<Orchestrator>, ProjectFixture) {
    let project = support::fixture_project(ROOM);
    let mut orchestrator = orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator.add_ai_provider("fake", "Fake", provider);
    (Mutex::new(orchestrator), project)
}

fn order(text: &str, mode: AiMode) -> AiOrder {
    AiOrder {
        max_rounds: None,
        text: text.to_string(),
        mode,
        provider: None,
        model: None,
    }
}

/// Runs `order`; it must come to an answer.
fn run(orchestrator: &Mutex<Orchestrator>, order: &AiOrder) -> AiOrderEnd {
    let end = run_ai_order(orchestrator, order, &AiCancel::new());
    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    end
}

/// „Änderung vorschlagen“ of `change`, as JSON for the script.
fn propose(change: Value) -> String {
    json!({ "name": "propose_change", "arguments": { "change": change } }).to_string()
}

/// „Fenster anlegen“: a window 1.25 m wide and high with a sill height of 0.9 m, its centre
/// `distance` metres along the south wall, its exterior side right, outside in a room
/// counter-clockwise.
fn window_in_the_south_wall(distance: f64) -> Value {
    json!({
        "type": "createWindow",
        "hostRef": "wall-001",
        "distance": distance,
        "anchor": "center",
        "exteriorSide": "right",
        "parameters": [
            { "key": "width", "value": 1.25 },
            { "key": "height", "value": 1.25 },
            { "key": "sillHeight", "value": 0.9 }
        ],
    })
}

/// The results of the tools the provider called, in `request`, one after the other.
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

/// The overview in the system text of `request`.
fn overview(request: &AiRequest) -> Value {
    let (_, overview) = request
        .system
        .split_once("Übersicht des Modells (JSON):\n")
        .expect("the overview");
    serde_json::from_str(overview).unwrap()
}

/// The component `id` in `overview`.
fn component<'a>(overview: &'a Value, id: &str) -> &'a Value {
    overview["components"]
        .as_array()
        .unwrap()
        .iter()
        .find(|component| component["id"] == id)
        .unwrap_or_else(|| panic!("{id} in {overview}"))
}

/// The IDs of the Subblocks of the wall `wall` in `overview`.
fn subblocks_of(overview: &Value, wall: &str) -> Vec<String> {
    component(overview, wall)["subblocks"]
        .as_array()
        .map(|subblocks| {
            subblocks
                .iter()
                .map(|subblock| subblock["id"].as_str().unwrap().to_string())
                .collect()
        })
        .unwrap_or_default()
}

/// The Kennwerte of the Subblock `id` of the wall `wall` in `overview`.
fn key_values_under(overview: &Value, wall: &str, id: &str) -> Value {
    let host = component(overview, wall);
    host["subblocks"]
        .as_array()
        .unwrap_or_else(|| panic!("{wall} has subblocks: {host}"))
        .iter()
        .find(|subblock| subblock["id"] == id)
        .unwrap_or_else(|| panic!("{id} is a subblock of {wall}: {host}"))["keyValues"]
        .clone()
}

#[test]
fn the_ai_builds_slab_window_and_door_in_approval_and_the_overview_names_them_under_their_walls() {
    let user_data = UserDataFolder::new();
    let first_round = [
        propose(json!({
            "type": "createSlabFromWalls", "baseStorey": "storey-ground",
            "point": [4.0, 3.0], "edge": "inside", "slabId": null,
            "parameters": [{ "key": "thickness", "value": 0.2 }]
        })),
        propose(window_in_the_south_wall(2.0)),
        propose(json!({
            "type": "createDoor",
            "hostRef": "wall-002",
            "distance": 3.0,
            "anchor": "center",
            "hingeSide": "right",
            "swingSide": "right",
            "parameters": [
                { "key": "width", "value": 1.0 },
                { "key": "height", "value": 2.1 }
            ],
        })),
        propose(json!({
            "type": "changeObjectParameters",
            "entityIds": ["window-001"],
            "settings": [{ "key": "width", "value": 1.5 }]
        })),
        propose(json!({
            "type": "moveOpenings",
            "moves": [{ "entityId": "door-001", "centerDistance": 4.0 }]
        })),
        // Over the wider window, from 1.875 m to 3.125 m against 1.25 m to 2.75 m.
        propose(window_in_the_south_wall(2.5)),
    ];
    let repair = json!({
        "name": "propose_change",
        "arguments": { "replaces": 6, "change": window_in_the_south_wall(6.0) }
    })
    .to_string();
    let script = format!(
        r#"[
            {{ "toolCalls": [{}] }},
            {{ "toolCalls": [{}] }},
            {{ "text": "Vorschlag fertig." }},
            {{ "text": "Ok." }}
        ]"#,
        first_round.join(", "),
        repair
    );
    let provider = Arc::new(ScriptedProvider::from_json(&script).unwrap());
    let (orchestrator, _project) = open_with(&user_data, provider.clone());

    run(
        &orchestrator,
        &order(
            "Leg eine Decke auf den Raum, setz ein Fenster in die Südwand und eine Tür in die \
             Ostwand, mach das Fenster breiter und schieb die Tür nach Norden",
            AiMode::Approval,
        ),
    );

    // The window over the first is invalid with the kernel's reason; its repair beside it is valid.
    let requests = provider.requests();
    let report = tool_results(&requests[1]);
    for number in 1..=5 {
        assert!(
            report.contains(&format!("Eintrag {number} gültig")),
            "{report}"
        );
    }
    assert!(report.contains("Eintrag 6 ist ungültig"), "{report}");
    assert!(
        report.contains("overlaps window opening window-001"),
        "the kernel's message: {report}"
    );
    let repaired = tool_results(&requests[2]);
    assert!(repaired.contains("Eintrag 6 gültig"), "{repaired}");

    let set = orchestrator
        .lock()
        .unwrap()
        .ai_open_set()
        .expect("an open AI Change Set");
    let entries: Vec<(u32, &str, bool, Vec<u32>)> = set
        .entries
        .iter()
        .map(|entry| {
            (
                entry.number,
                entry.title.as_str(),
                entry.acceptable,
                entry.depends_on.clone(),
            )
        })
        .collect();
    // The walls are there already: window and door depend on nothing but the entry that
    // created them, not on the slab and not on each other.
    assert_eq!(
        entries,
        [
            (1, "Decke aus Wänden", true, vec![]),
            (2, "Fenster anlegen", true, vec![]),
            (3, "Tür anlegen", true, vec![]),
            (4, "Einstellungen ändern", false, vec![2]),
            (5, "Öffnung verschieben", false, vec![3]),
            (6, "Fenster anlegen", true, vec![]),
        ]
    );

    let accepted = orchestrator
        .lock()
        .unwrap()
        .decide_ai_entries(&[1, 2, 3, 4, 5, 6], AiDecision::Accept)
        .unwrap();
    assert_eq!(
        accepted.status,
        ChangeStatus::Accepted,
        "{:?}",
        accepted.message
    );
    assert_eq!(accepted.state.undo_steps.len(), 1, "{:?}", accepted.state);

    run(&orchestrator, &order("Was steht im Raum?", AiMode::Ask));

    let overview = overview(&provider.requests()[3]);
    assert_eq!(component(&overview, "slab-001")["type"], "slab");
    assert_eq!(subblocks_of(&overview, "wall-001").len(), 2, "{overview}");
    let window = key_values_under(&overview, "wall-001", "window-001");
    assert_eq!(window["width"], 1.5, "{window}");
    assert_eq!(window["center"], json!([2.0, 0.0]), "{window}");
    assert_eq!(window["exteriorDirection"], json!([0.0, -1.0]), "{window}");
    assert_eq!(subblocks_of(&overview, "wall-002"), ["door-001"]);
    let door = key_values_under(&overview, "wall-002", "door-001");
    assert_eq!(door["width"], 1.0, "{door}");
    assert_eq!(door["centerDistanceFromWallStart"], 4.0, "{door}");
    assert_eq!(door["center"], json!([8.0, 4.0]), "{door}");
    assert_eq!(door["exteriorDirection"], json!([1.0, 0.0]), "{door}");
    // It opens outwards (swingSide right in the room counter-clockwise): to the east too (#449).
    assert_eq!(door["swingDirection"], json!([1.0, 0.0]), "{door}");
}

/// The run `lauf-1795369458` of the order `decke-fenster-tuer` (#448): the AI first lays a
/// slab over the room, its top at 3.0 m above the walls of 2.8 m, then a door in the east
/// wall. The door stands from the top of the slab below it (`slabTop`), and a slab over the
/// room is none, so it stands on the foot of the wall and is valid without a repair.
#[test]
fn a_door_after_a_slab_over_the_room_stands_on_the_foot_of_the_wall_without_a_repair() {
    let user_data = UserDataFolder::new();
    let script = format!(
        r#"[
            {{ "toolCalls": [{}, {}] }},
            {{ "text": "Vorschlag fertig." }}
        ]"#,
        propose(json!({
            "type": "createSlab",
            "baseStorey": "storey-ground",
            "outline": [
                { "point": [-0.12, -0.12], "bulge": 0 },
                { "point": [8.12, -0.12], "bulge": 0 },
                { "point": [8.12, 6.12], "bulge": 0 },
                { "point": [-0.12, 6.12], "bulge": 0 }
            ],
            "parameters": [
                { "key": "thickness", "value": 0.2 },
                { "key": "baseOffset", "value": 3.0 }
            ]
        })),
        propose(json!({
            "type": "createDoor",
            "hostRef": "wall-002",
            "distance": 3.0,
            "anchor": "center",
            "hingeSide": "right",
            "swingSide": "left",
            "parameters": [
                { "key": "width", "value": 1.0 },
                { "key": "height", "value": 2.1 }
            ],
        })),
    );
    let provider = Arc::new(ScriptedProvider::from_json(&script).unwrap());
    let (orchestrator, _project) = open_with(&user_data, provider.clone());

    run(
        &orchestrator,
        &order(
            "Leg eine Decke auf den Raum und setz eine Tür in die Ostwand",
            AiMode::Approval,
        ),
    );

    let report = tool_results(&provider.requests()[1]);
    assert!(report.contains("Eintrag 1 gültig"), "{report}");
    assert!(report.contains("Eintrag 2 gültig"), "{report}");
    let accepted = orchestrator
        .lock()
        .unwrap()
        .decide_ai_entries(&[1, 2], AiDecision::Accept)
        .unwrap();
    assert_eq!(
        accepted.status,
        ChangeStatus::Accepted,
        "{:?}",
        accepted.message
    );
    let door = accepted
        .state
        .scenes
        .iter()
        .flat_map(|scene| scene.openings.iter().flatten())
        .find(|opening| opening.entity_id == "door-001")
        .expect("the door in the scene");
    assert_eq!(door.bottom, 0.0, "{door:?}");
    assert!(door.protrudes.is_none(), "{door:?}");
}
