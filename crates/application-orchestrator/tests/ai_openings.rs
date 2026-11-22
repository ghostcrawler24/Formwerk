//! KI legt Fenster an (#433) at Seam B (ADR 0001): the AI proposes „Fenster anlegen“ with
//! `propose_change` (`createWindow`, the input the UI sends) to a scripted fake provider's
//! script ([`ScriptedProvider`]) on the project `ai-example-projects/raum`, a room of four
//! walls counter-clockwise (wall-001 south from (0, 0) to (8, 0), wall-002 east, wall-003
//! north, wall-004 west). In Approval the window shows in the preview, marked created, and
//! accepting it is one Undo Step „KI: …“; one over another opening is blocked with an AI
//! Repair Attempt; a locked Layer blocks it. The overview names a window under its wall with
//! the direction of its exterior side, its type and how many values of the type it overrides;
//! `describe_type` names `createWindow` and the rule of inside and outside.
//!
//! KI legt Türen an und bearbeitet Fenster, Türen und ihre Typen (#434), on the project
//! `ai-example-projects/raum-mit-oeffnungen`, the same room with the Window Type F01 (frame
//! 8 cm deep), the windows window-001 (overriding the depth with 7 cm) and window-002 of it
//! in the south wall and the door door-001 of the Door Type T01 in the east wall, opening
//! outwards: `changeOpeningTypes` changes a type and so all its windows, and refuses another
//! kind of CAD Attribute; AI Access and a locked Layer block the commands that edit windows
//! and doors; the overview names a door with its wall, place, swing and DIN handing;
//! `read_component` names the values of the type and those overridden; a window created with
//! a type takes every value of the type.
//!
//! KI kennt die neuen Formen (#445), on `ai-example-projects/raum`: in Approval the AI creates
//! a corner window at the south-east corner, a round-arched window, a pocket door and a door
//! with a panelled leaf, through `createWindow` and `createDoor`; the overview names their key
//! values and `describe_type` their fields, rules and terms.
//!
//! Außenseite und Aufschlag der Tür (#449): `exteriorDirection` of a door is the exterior side
//! of its wall, as with a window, and `swingDirection` the side its leaf opens to.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use ai_provider::{AiMessage, AiProvider, AiRequest, ScriptedProvider};
use application_orchestrator::ai::{
    AiCancel, AiChatLine, AiDecision, AiEntryStatus, AiMode, AiOpenSet, AiOrder, AiOrderEnd,
    AiOrderStatus, AiProposed, AiSetEntry, run_ai_order,
};
use application_orchestrator::{
    AiAccess, CadAttributeEdit, CadAttributeKind, ChangeOperation, ChangeStatus, NewWindow,
    OpeningAnchor, Orchestrator, ParameterSetting, ParameterValue, ValueOrigin, WallSide,
};
use serde_json::{Value, json};

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, folder_contents, orchestrator_with};

/// The room of four walls counter-clockwise, without openings.
const ROOM: &str = "ai-example-projects/raum";

/// The room with two windows of the Window Type F01 and a door of the Door Type T01.
const ROOM_WITH_OPENINGS: &str = "ai-example-projects/raum-mit-oeffnungen";

/// The project [`ROOM`] open in a new orchestrator whose only AI provider is `provider`.
fn open_with(
    user_data: &UserDataFolder,
    provider: Arc<dyn AiProvider>,
) -> (Mutex<Orchestrator>, ProjectFixture) {
    open_fixture_with(ROOM, user_data, provider)
}

/// The project `fixture` open in a new orchestrator whose only AI provider is `provider`.
fn open_fixture_with(
    fixture: &str,
    user_data: &UserDataFolder,
    provider: Arc<dyn AiProvider>,
) -> (Mutex<Orchestrator>, ProjectFixture) {
    let project = support::fixture_project(fixture);
    let mut orchestrator = orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator.add_ai_provider("fake", "Fake", provider);
    (Mutex::new(orchestrator), project)
}

fn scripted(script: &str) -> Arc<ScriptedProvider> {
    Arc::new(ScriptedProvider::from_json(script).unwrap())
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

/// The script of an AI that proposes `calls` in one round, then answers.
fn proposing(calls: &[String]) -> String {
    format!(
        r#"[ {{ "toolCalls": [{}] }}, {{ "text": "Vorschlag fertig." }} ]"#,
        calls.join(", ")
    )
}

/// „Änderung vorschlagen“ of „Fenster anlegen“: a window 1.25 m wide and high with a sill
/// height of 0.9 m, its centre `distance` metres along the wall `host_ref`, its exterior side
/// right (outside in a room counter-clockwise), with the further `parameters`; as JSON for
/// the script.
fn propose_window(host_ref: &str, distance: f64, parameters: &[(&str, Value)]) -> String {
    let mut settings = vec![
        json!({ "key": "width", "value": 1.25 }),
        json!({ "key": "height", "value": 1.25 }),
        json!({ "key": "sillHeight", "value": 0.9 }),
    ];
    settings.extend(
        parameters
            .iter()
            .map(|(key, value)| json!({ "key": key, "value": value })),
    );
    json!({
        "name": "propose_change",
        "arguments": { "change": {
            "type": "createWindow",
            "hostRef": host_ref,
            "distance": distance,
            "anchor": "center",
            "exteriorSide": "right",
            "parameters": settings,
        } }
    })
    .to_string()
}

/// `call` as the AI Repair Attempt of the entry `number`.
fn replacing(number: u32, call: &str) -> String {
    call.replacen(
        r#""arguments":{"#,
        &format!(r#""arguments":{{"replaces":{number},"#),
        1,
    )
}

fn open_set(orchestrator: &Mutex<Orchestrator>) -> Option<AiOpenSet> {
    orchestrator.lock().unwrap().ai_open_set()
}

/// The AI Change Set the summary in `end` shows.
fn summary(end: &AiOrderEnd) -> Vec<AiSetEntry> {
    end.lines
        .iter()
        .find_map(|line| match line {
            AiChatLine::ChangeSet { entries } => Some(entries.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("a summary of the AI Change Set: {:?}", end.lines))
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

/// The records of the windows of the wall `wall` in the folder `project`.
fn windows_of(project: &Path, wall: &str) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(project.join("objects").join(wall))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with("window-"))
        .collect();
    names.sort();
    names
}

#[test]
fn a_proposed_window_shows_in_the_preview_marked_created_and_accepting_it_is_one_undo_step() {
    let user_data = UserDataFolder::new();
    let provider = scripted(&proposing(&[propose_window("wall-001", 2.0, &[])]));
    let (orchestrator, project) = open_with(&user_data, provider);
    let before = folder_contents(project.path());

    run(
        &orchestrator,
        &order("Setz ein Fenster in die Südwand", AiMode::Approval),
    );

    assert_eq!(
        folder_contents(project.path()),
        before,
        "the proposal is no Working Change"
    );
    let set = open_set(&orchestrator).expect("an open AI Change Set");
    assert_eq!(set.entries[0].title, "Fenster anlegen");
    assert_eq!(set.entries[0].changes[0].entity_id, "window-001");
    assert_eq!(
        set.entries[0].changes[0].operation,
        ChangeOperation::Created
    );
    // In plan: the outline of its hole and its wall as it would be, with the new hole in it
    // (Story 32), nothing else of the Storey.
    let plan = &set.preview.scenes[0];
    let mut outlined: Vec<&str> = plan
        .outlines
        .iter()
        .map(|outline| outline.entity_id.as_str())
        .collect();
    outlined.sort();
    outlined.dedup();
    assert_eq!(outlined, ["wall-001", "window-001"]);
    assert_eq!(
        plan.walls
            .iter()
            .map(|wall| (wall.entity_id.as_str(), wall.proposed))
            .collect::<Vec<_>>(),
        [("wall-001", Some(AiProposed::Updated))]
    );
    let outline_of = |outlines: &[application_orchestrator::SceneOutline]| -> Vec<Vec<[f64; 2]>> {
        outlines
            .iter()
            .filter(|outline| outline.entity_id == "wall-001")
            .map(|outline| outline.points.clone())
            .collect()
    };
    let now = orchestrator.lock().unwrap().project_state().unwrap();
    assert_ne!(
        outline_of(&plan.outlines),
        outline_of(&now.scenes[0].outlines),
        "the wall of the preview has the hole of the window"
    );
    // In 3D: its body, marked created, and its wall, marked changed.
    let mut marked: Vec<(&str, Option<AiProposed>)> = set
        .preview
        .all_storeys_scene
        .meshes
        .iter()
        .map(|mesh| (mesh.entity_id.as_str(), mesh.proposed))
        .collect();
    marked.sort_by_key(|mark| mark.0);
    marked.dedup();
    assert_eq!(
        marked,
        [
            ("wall-001", Some(AiProposed::Updated)),
            ("window-001", Some(AiProposed::Created))
        ]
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
    assert_eq!(
        accepted.state.undo_steps,
        ["KI: Setz ein Fenster in die Südwand"]
    );
    assert_eq!(windows_of(project.path(), "wall-001"), ["window-001.json"]);
    orchestrator.lock().unwrap().undo().unwrap();
    assert!(windows_of(project.path(), "wall-001").is_empty());
}

#[test]
fn a_window_in_a_proposed_wall_depends_on_the_entry_of_that_wall() {
    let user_data = UserDataFolder::new();
    let wall = json!({
        "name": "propose_change",
        "arguments": { "change": {
            "type": "createWall", "baseStorey": "storey-ground",
            "start": [8.0, 6.0], "end": [12.0, 6.0],
            "parameters": [
                { "key": "height", "value": 2.8 },
                { "key": "thickness", "value": 0.24 }
            ]
        } }
    })
    .to_string();
    let provider = scripted(&proposing(&[wall, propose_window("wall-005", 2.0, &[])]));
    let (orchestrator, _project) = open_with(&user_data, provider);

    run(
        &orchestrator,
        &order("Bau einen Anbau mit Fenster", AiMode::Approval),
    );

    let set = open_set(&orchestrator).expect("an open AI Change Set");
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
    assert_eq!(
        entries,
        [
            (1, "Wand anlegen", true, vec![]),
            (2, "Fenster anlegen", false, vec![1])
        ]
    );
}

#[test]
fn a_window_over_another_opening_is_invalid_and_its_replacement_beside_it_is_applied() {
    let user_data = UserDataFolder::new();
    let provider = scripted(&format!(
        r#"[
            {{ "toolCalls": [{}, {}] }},
            {{ "toolCalls": [{}] }},
            {{ "text": "Zwei Fenster gesetzt." }}
        ]"#,
        propose_window("wall-001", 2.0, &[]),
        propose_window("wall-001", 2.5, &[]),
        replacing(2, &propose_window("wall-001", 6.0, &[])),
    ));
    let (orchestrator, project) = open_with(&user_data, provider.clone());

    let end = run(
        &orchestrator,
        &order("Setz zwei Fenster in die Südwand", AiMode::FullAccess),
    );

    let requests = provider.requests();
    assert_eq!(requests.len(), 3);
    let report = tool_results(&requests[1]);
    assert!(report.contains("Eintrag 1 gültig"), "{report}");
    assert!(report.contains("Eintrag 2 ist ungültig"), "{report}");
    assert!(
        report.contains("overlaps window opening window-001"),
        "the kernel's message: {report}"
    );
    let replaced = tool_results(&requests[2]);
    assert!(replaced.contains("Eintrag 2 gültig"), "{replaced}");
    assert_eq!(
        summary(&end)
            .iter()
            .map(|entry| entry.status)
            .collect::<Vec<_>>(),
        [AiEntryStatus::Accepted, AiEntryStatus::Accepted]
    );
    assert_eq!(
        windows_of(project.path(), "wall-001"),
        ["window-001.json", "window-002.json"]
    );
}

#[test]
fn a_window_on_a_locked_layer_is_blocked_without_a_repair() {
    let user_data = UserDataFolder::new();
    let provider = scripted(&format!(
        r#"[
            {{ "toolCalls": [{}] }},
            {{ "text": "Der Layer ist gesperrt." }}
        ]"#,
        propose_window("wall-001", 2.0, &[("layerRef", json!("layer-001"))]),
    ));
    let (orchestrator, project) = open_with(&user_data, provider.clone());
    let locked = orchestrator
        .lock()
        .unwrap()
        .change_cad_attributes(&[CadAttributeEdit::Change {
            id: "layer-001".to_string(),
            settings: vec![ParameterSetting {
                key: "locked".to_string(),
                value: Some(ParameterValue::Switch(true)),
            }],
        }])
        .unwrap();
    assert_eq!(
        locked.status,
        ChangeStatus::Accepted,
        "{:?}",
        locked.message
    );

    let end = run(
        &orchestrator,
        &order("Setz ein Fenster in die Südwand", AiMode::FullAccess),
    );

    let requests = provider.requests();
    assert_eq!(requests.len(), 2, "the lock is no case for a repair");
    let result = tool_results(&requests[1]);
    assert!(!result.contains("replaces"), "{result}");
    let entries = summary(&end);
    assert_eq!(entries[0].status, AiEntryStatus::Blocked);
    assert_eq!(
        entries[0].message.as_deref(),
        Some("Das Fenster window-001 liegt auf dem gesperrten Layer „Wand“")
    );
    assert!(windows_of(project.path(), "wall-001").is_empty());
}

/// The Kennwerte of the Subblock `id` of the wall `wall` in the overview of the system text
/// of `request`.
fn key_values_in_overview(request: &AiRequest, wall: &str, id: &str) -> Value {
    let (_, overview) = request
        .system
        .split_once("Übersicht des Modells (JSON):\n")
        .expect("the overview");
    let overview: Value = serde_json::from_str(overview).unwrap();
    let host = overview["components"]
        .as_array()
        .unwrap()
        .iter()
        .find(|component| component["id"] == wall)
        .unwrap_or_else(|| panic!("{wall} in {overview}"));
    host["subblocks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|subblock| subblock["id"] == id)
        .unwrap_or_else(|| panic!("{id} is a subblock of {wall}: {host}"))["keyValues"]
        .clone()
}

#[test]
fn the_overview_names_a_window_under_its_wall_with_its_exterior_direction_type_and_overrides() {
    let user_data = UserDataFolder::new();
    let provider = scripted(r#"[{ "text": "Ok." }]"#);
    let (orchestrator, _project) = open_with(&user_data, provider.clone());
    let text = |text: &str| Some(ParameterValue::Text(text.to_string()));
    let number = |number: f64| Some(ParameterValue::Number(number));
    let set = |key: &str, value: Option<ParameterValue>| ParameterSetting {
        key: key.to_string(),
        value,
    };
    let type_id = {
        let mut orchestrator = orchestrator.lock().unwrap();
        let created = orchestrator
            .change_cad_attributes(&[CadAttributeEdit::Create {
                kind: CadAttributeKind::WindowType,
                settings: vec![
                    set("code", text("F04")),
                    set("name", text("Holz-Metall")),
                    set("frame.depth", number(0.09)),
                ],
            }])
            .unwrap();
        assert_eq!(
            created.status,
            ChangeStatus::Accepted,
            "{:?}",
            created.message
        );
        let type_id = created.entries[0].entity_id.clone();
        // In the south wall, outside to the right: south; its frame overrides the type.
        let south = orchestrator
            .create_window(&NewWindow {
                host_ref: "wall-001".to_string(),
                distance: 2.0,
                anchor: OpeningAnchor::Center,
                exterior_side: WallSide::Right,
                parameters: vec![set("typeRef", text(&type_id))],
            })
            .unwrap();
        assert_eq!(south.status, ChangeStatus::Accepted, "{:?}", south.message);
        let overridden = orchestrator
            .change_object_parameters(
                &["window-001".to_string()],
                &[set("frame.depth", number(0.07))],
            )
            .unwrap();
        assert_eq!(
            overridden.status,
            ChangeStatus::Accepted,
            "{:?}",
            overridden.message
        );
        // In the east wall, from (8, 0) to (8, 6), the wrong way round: left is west.
        let east = orchestrator
            .create_window(&NewWindow {
                host_ref: "wall-002".to_string(),
                distance: 3.0,
                anchor: OpeningAnchor::Center,
                exterior_side: WallSide::Left,
                parameters: vec![],
            })
            .unwrap();
        assert_eq!(east.status, ChangeStatus::Accepted, "{:?}", east.message);
        type_id
    };

    run(&orchestrator, &order("Wo sind die Fenster?", AiMode::Ask));

    let request = &provider.requests()[0];
    let south = key_values_in_overview(request, "wall-001", "window-001");
    assert_eq!(south["exteriorDirection"], json!([0.0, -1.0]), "{south}");
    assert_eq!(
        south["type"],
        json!({ "id": type_id, "code": "F04" }),
        "{south}"
    );
    assert_eq!(south["overrides"], 1, "{south}");
    assert!(south.get("shape").is_none(), "a rectangle: {south}");
    let east = key_values_in_overview(request, "wall-002", "window-002");
    assert_eq!(east["exteriorDirection"], json!([-1.0, 0.0]), "{east}");
    assert!(east.get("type").is_none(), "{east}");
    assert!(east.get("overrides").is_none(), "{east}");
}

#[test]
fn on_an_arc_wall_the_exterior_direction_is_square_to_the_arc_at_the_centre_of_the_window() {
    let user_data = UserDataFolder::new();
    let provider = scripted(r#"[{ "text": "Ok." }]"#);
    let (orchestrator, project) = open_with(&user_data, provider.clone());
    // The south wall bulges to its right, to the south, on a quarter circle round (4, 4).
    let wall = std::fs::read_to_string(project.path().join("objects/wall-001/object.json"))
        .unwrap()
        .replacen(
            r#""coordinateFrame": "project","#,
            r#""coordinateFrame": "project", "arcAngle": -90.0,"#,
            1,
        );
    project.write("objects/wall-001/object.json", wall);
    let mut opened = orchestrator.lock().unwrap();
    opened.open_project(project.path()).unwrap();
    // A quarter along the arc of 8.886 m: 22.5° on from its start at -135°.
    let window = opened
        .create_window(&NewWindow {
            host_ref: "wall-001".to_string(),
            distance: 2.221,
            anchor: OpeningAnchor::Center,
            exterior_side: WallSide::Right,
            parameters: vec![],
        })
        .unwrap();
    assert_eq!(
        window.status,
        ChangeStatus::Accepted,
        "{:?}",
        window.message
    );
    drop(opened);

    run(
        &orchestrator,
        &order("Wohin zeigt das Fenster?", AiMode::Ask),
    );

    let window = key_values_in_overview(&provider.requests()[0], "wall-001", "window-001");
    // Away from the centre at -112.5°: (cos, sin).
    assert_eq!(
        window["exteriorDirection"],
        json!([-0.383, -0.924]),
        "{window}"
    );
}

/// What `describe_type` gives for each of `names`, asked in one round in Ask Mode.
fn describe(names: &[&str]) -> Vec<String> {
    let calls: Vec<Value> = names
        .iter()
        .map(|name| json!({ "name": "describe_type", "arguments": { "name": name } }))
        .collect();
    let provider = scripted(&json!([{ "toolCalls": calls }, { "text": "Fertig." }]).to_string());
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open_with(&user_data, provider.clone());

    run(&orchestrator, &order("Wie geht das?", AiMode::Ask));

    match provider.requests()[1].messages.last() {
        Some(AiMessage::ToolResults { results }) => results
            .iter()
            .map(|result| {
                assert!(!result.is_error, "{}", result.content);
                result.content.clone()
            })
            .collect(),
        other => panic!("the last message should hold tool results, is {other:?}"),
    }
}

#[test]
fn describe_type_names_create_window_with_its_fields_and_the_rule_of_inside_and_outside() {
    let results = describe(&["createWindow", "wall", "window"]);
    let [command, wall, window] = results.as_slice() else {
        panic!("three results: {results:?}");
    };

    assert!(command.contains("„Fenster anlegen“"), "{command}");
    for field in [
        "hostRef",
        "distance",
        "anchor",
        "exteriorSide",
        "parameters",
    ] {
        assert!(
            command.contains(&format!("`{field}`")),
            "{field}:\n{command}"
        );
    }
    assert!(command.contains("counter-clockwise"), "{command}");
    for rules in [wall, window] {
        assert!(rules.contains("gegen den Uhrzeigersinn"), "{rules}");
        assert!(rules.contains("exteriorDirection"), "{rules}");
    }
}

/// „Änderung vorschlagen“ of `change`, as JSON for the script.
fn propose(change: Value) -> String {
    json!({ "name": "propose_change", "arguments": { "change": change } }).to_string()
}

/// The value of `key` of the window or door `id` and where it comes from.
fn value_of(
    orchestrator: &Mutex<Orchestrator>,
    id: &str,
    key: &str,
) -> (Option<ParameterValue>, Option<ValueOrigin>) {
    let parameters = orchestrator
        .lock()
        .unwrap()
        .object_parameters(&[id.to_string()])
        .unwrap();
    let parameter = parameters
        .into_iter()
        .find(|parameter| parameter.key == key)
        .unwrap_or_else(|| panic!("{key} is a parameter of {id}"));
    (parameter.value, parameter.origin)
}

/// The files of the project outside its repository and Provenance Log.
fn model_files(project: &Path) -> BTreeMap<String, Vec<u8>> {
    folder_contents(project)
        .into_iter()
        .filter(|(path, _)| !path.starts_with(".git/") && !path.starts_with("provenance/"))
        .collect()
}

#[test]
fn change_opening_types_changes_a_window_type_all_its_windows_and_only_the_file_of_the_types() {
    let user_data = UserDataFolder::new();
    let provider = scripted(&proposing(&[propose(json!({
        "type": "changeOpeningTypes",
        "edits": [{
            "action": "change",
            "id": "window-type-001",
            "settings": [{ "key": "frame.width", "value": 0.1 }]
        }]
    }))]));
    let (orchestrator, project) = open_fixture_with(ROOM_WITH_OPENINGS, &user_data, provider);
    for window in ["window-001", "window-002"] {
        assert_ne!(
            value_of(&orchestrator, window, "frame.width").0,
            Some(ParameterValue::Number(0.1))
        );
    }
    let before = model_files(project.path());

    let end = run(
        &orchestrator,
        &order("Mach die Rahmen von F01 10 cm breit", AiMode::FullAccess),
    );

    let entries = summary(&end);
    assert_eq!(entries[0].title, "Attribute ändern");
    assert_eq!(entries[0].status, AiEntryStatus::Accepted, "{entries:?}");
    for window in ["window-001", "window-002"] {
        assert_eq!(
            value_of(&orchestrator, window, "frame.width"),
            (Some(ParameterValue::Number(0.1)), Some(ValueOrigin::Type)),
            "{window}"
        );
    }
    let after = model_files(project.path());
    let changed: Vec<&String> = after
        .iter()
        .filter(|(path, text)| before.get(*path) != Some(*text))
        .map(|(path, _)| path)
        .collect();
    assert_eq!(changed, ["cad/window-types.json"]);
}

#[test]
fn change_opening_types_with_an_entry_of_another_kind_is_blocked_with_the_reason() {
    let user_data = UserDataFolder::new();
    let provider = scripted(&proposing(&[propose(json!({
        "type": "changeOpeningTypes",
        "edits": [
            {
                "action": "change",
                "id": "window-type-001",
                "settings": [{ "key": "frame.width", "value": 0.1 }]
            },
            {
                "action": "change",
                "id": "layer-001",
                "settings": [{ "key": "name", "value": "Öffnungen" }]
            }
        ]
    }))]));
    let (orchestrator, project) =
        open_fixture_with(ROOM_WITH_OPENINGS, &user_data, provider.clone());
    let before = model_files(project.path());

    let end = run(
        &orchestrator,
        &order("Benenn den Layer um", AiMode::FullAccess),
    );

    let result = tool_results(&provider.requests()[1]);
    assert!(result.contains("Eintrag 1 ist ungültig"), "{result}");
    assert!(
        result.contains("layer-001 is of the kind Layer, not a Window Type or Door Type"),
        "{result}"
    );
    assert_eq!(summary(&end)[0].status, AiEntryStatus::Blocked);
    assert_eq!(model_files(project.path()), before);
}

#[test]
fn the_overview_names_a_door_with_its_wall_place_swing_hinge_and_din_handing() {
    let user_data = UserDataFolder::new();
    let provider = scripted(r#"[{ "text": "Ok." }]"#);
    let (orchestrator, _project) =
        open_fixture_with(ROOM_WITH_OPENINGS, &user_data, provider.clone());

    run(&orchestrator, &order("Wie geht die Tür auf?", AiMode::Ask));

    let door = key_values_in_overview(&provider.requests()[0], "wall-002", "door-001");
    assert_eq!(door["centerDistanceFromWallStart"], 3.0, "{door}");
    assert_eq!(door["center"], json!([8.0, 3.0]), "{door}");
    assert_eq!(door["thresholdHeight"], 0.0, "{door}");
    assert_eq!(door["doorKind"], "single", "{door}");
    // The east wall runs north, from (8, 0) to (8, 6): its right side is the east, outside.
    assert_eq!(door["swingSide"], "right", "{door}");
    assert_eq!(door["exteriorDirection"], json!([1.0, 0.0]), "{door}");
    assert_eq!(door["hingeSide"], "left", "{door}");
    // Hinge and swing on different sides: DIN links.
    assert_eq!(door["handing"], "dinLeft", "{door}");
    assert_eq!(door["type"]["code"], "T01", "{door}");
}

#[test]
fn the_overview_names_the_exterior_of_the_wall_of_a_door_opening_inwards_and_its_swing_apart() {
    let user_data = UserDataFolder::new();
    let provider = scripted(r#"[{ "text": "Ok." }]"#);
    let (orchestrator, _project) =
        open_fixture_with(ROOM_WITH_OPENINGS, &user_data, provider.clone());
    // The door in the east wall, from (8, 0) to (8, 6), now opens to the left: inwards.
    let inwards = orchestrator
        .lock()
        .unwrap()
        .change_object_parameters(
            &["door-001".to_string()],
            &[ParameterSetting {
                key: "swingSide".to_string(),
                value: Some(ParameterValue::Text("left".to_string())),
            }],
        )
        .unwrap();
    assert_eq!(
        inwards.status,
        ChangeStatus::Accepted,
        "{:?}",
        inwards.message
    );

    run(&orchestrator, &order("Wo ist außen?", AiMode::Ask));

    let door = key_values_in_overview(&provider.requests()[0], "wall-002", "door-001");
    assert_eq!(door["swingSide"], "left", "{door}");
    // Outside of the room, as with a window in the east wall.
    assert_eq!(door["exteriorDirection"], json!([1.0, 0.0]), "{door}");
    // The leaf opens to the west, into the room.
    assert_eq!(door["swingDirection"], json!([-1.0, 0.0]), "{door}");
}

#[test]
fn proposals_that_edit_a_door_locked_for_the_ai_are_blocked() {
    let user_data = UserDataFolder::new();
    let provider = scripted(&proposing(&[
        propose(json!({
            "type": "moveOpenings",
            "moves": [{ "entityId": "door-001", "centerDistance": 4.5 }]
        })),
        propose(json!({ "type": "flipOpenings", "entityIds": ["door-001"], "flip": "swing" })),
        propose(json!({
            "type": "multiplyOpening", "entityId": "door-001", "count": 1, "distance": 1.5
        })),
        propose(json!({
            "type": "rehostOpening", "entityId": "door-001",
            "hostRef": "wall-004", "centerDistance": 3.0
        })),
        propose(json!({ "type": "saveAsType", "entityId": "door-001", "name": "Haustür" })),
    ]));
    let (orchestrator, project) = open_fixture_with(ROOM_WITH_OPENINGS, &user_data, provider);
    let locked = orchestrator
        .lock()
        .unwrap()
        .change_ai_access(&["door-001".to_string()], AiAccess::Locked)
        .unwrap();
    assert_eq!(
        locked.status,
        ChangeStatus::Accepted,
        "{:?}",
        locked.message
    );
    let before = model_files(project.path());

    let end = run(&orchestrator, &order("Ändere die Tür", AiMode::FullAccess));

    let entries = summary(&end);
    assert_eq!(entries.len(), 5, "{entries:?}");
    for entry in &entries {
        assert_eq!(entry.status, AiEntryStatus::Blocked, "{entry:?}");
    }
    let messages: Vec<Option<&str>> = entries
        .iter()
        .map(|entry| entry.message.as_deref())
        .collect();
    let locked = Some("Die Tür door-001 ist für die KI gesperrt");
    // The copy is locked as its original is.
    let copy = Some("Die Tür door-002 ist für die KI gesperrt");
    assert_eq!(messages, [locked, locked, copy, locked, locked]);
    assert_eq!(model_files(project.path()), before);
}

#[test]
fn on_a_locked_layer_the_type_commands_that_change_a_window_are_blocked_a_change_of_a_type_not() {
    let user_data = UserDataFolder::new();
    let provider = scripted(&proposing(&[
        propose(json!({ "type": "resetToType", "entityId": "window-001", "key": "frame.depth" })),
        propose(json!({ "type": "takeIntoType", "entityId": "window-001", "key": "frame.depth" })),
        // Deleting the type gives its values to its windows.
        propose(json!({
            "type": "changeOpeningTypes",
            "edits": [{ "action": "delete", "id": "window-type-001" }]
        })),
        propose(json!({
            "type": "changeOpeningTypes",
            "edits": [{
                "action": "change",
                "id": "window-type-001",
                "settings": [{ "key": "frame.width", "value": 0.1 }]
            }]
        })),
    ]));
    let (orchestrator, _project) = open_fixture_with(ROOM_WITH_OPENINGS, &user_data, provider);
    let locked = orchestrator
        .lock()
        .unwrap()
        .change_cad_attributes(&[CadAttributeEdit::Change {
            id: "layer-001".to_string(),
            settings: vec![ParameterSetting {
                key: "locked".to_string(),
                value: Some(ParameterValue::Switch(true)),
            }],
        }])
        .unwrap();
    assert_eq!(
        locked.status,
        ChangeStatus::Accepted,
        "{:?}",
        locked.message
    );

    let end = run(
        &orchestrator,
        &order("Arbeite mit dem Typ F01", AiMode::FullAccess),
    );

    let entries: Vec<(AiEntryStatus, Option<String>)> = summary(&end)
        .into_iter()
        .map(|entry| (entry.status, entry.message))
        .collect();
    let locked = |message: &str| (AiEntryStatus::Blocked, Some(message.to_string()));
    let first = "Das Fenster window-001 liegt auf dem gesperrten Layer „Wand“";
    let second = "Das Fenster window-002 liegt auf dem gesperrten Layer „Wand“";
    assert_eq!(
        entries[..3],
        [
            locked(first),
            locked(first),
            locked(&format!("{first}; {second}"))
        ]
    );
    assert_eq!(entries[3].0, AiEntryStatus::Accepted, "{entries:?}");
}

/// What `read_component` gives for `id` on the project `fixture`, as JSON.
fn read_component(fixture: &str, id: &str) -> Value {
    let provider = scripted(
        &json!([
            { "toolCalls": [{ "name": "read_component", "arguments": { "id": id } }] },
            { "text": "Gelesen." }
        ])
        .to_string(),
    );
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open_fixture_with(fixture, &user_data, provider.clone());

    run(&orchestrator, &order("Lies das Bauteil", AiMode::Ask));

    serde_json::from_str(&tool_results(&provider.requests()[1])).unwrap()
}

#[test]
fn read_component_names_the_values_of_the_type_and_those_the_window_overrides() {
    let overriding = read_component(ROOM_WITH_OPENINGS, "window-001");
    let of_the_type = read_component(ROOM_WITH_OPENINGS, "window-002");
    let wall = read_component(ROOM_WITH_OPENINGS, "wall-001");

    assert_eq!(
        overriding["parameters"]["frame.depth"], 0.07,
        "{overriding}"
    );
    assert_eq!(
        overriding["overridden"],
        json!(["frame.depth"]),
        "{overriding}"
    );
    let from_type = overriding["fromType"].as_array().unwrap();
    assert!(from_type.contains(&json!("frame.width")), "{overriding}");
    assert!(!from_type.contains(&json!("frame.depth")), "{overriding}");
    assert!(
        !from_type.contains(&json!("width")),
        "its own: {overriding}"
    );
    assert_eq!(
        of_the_type["parameters"]["frame.depth"], 0.08,
        "{of_the_type}"
    );
    assert_eq!(of_the_type["overridden"], json!([]), "{of_the_type}");
    assert!(
        of_the_type["fromType"]
            .as_array()
            .unwrap()
            .contains(&json!("frame.depth")),
        "{of_the_type}"
    );
    assert!(wall.get("overridden").is_none(), "{wall}");
    assert!(wall.get("fromType").is_none(), "{wall}");
}

#[test]
fn a_window_created_with_a_type_takes_every_value_of_the_type_also_one_given_beside_it() {
    let user_data = UserDataFolder::new();
    let provider = scripted(&proposing(&[propose_window(
        "wall-003",
        4.0,
        &[
            ("typeRef", json!("window-type-001")),
            ("frame.depth", json!(0.05)),
        ],
    )]));
    let (orchestrator, _project) = open_fixture_with(ROOM_WITH_OPENINGS, &user_data, provider);

    let end = run(
        &orchestrator,
        &order("Setz ein F01 in die Nordwand", AiMode::FullAccess),
    );

    assert_eq!(summary(&end)[0].status, AiEntryStatus::Accepted);
    assert_eq!(
        value_of(&orchestrator, "window-003", "frame.depth"),
        (Some(ParameterValue::Number(0.08)), Some(ValueOrigin::Type))
    );
}

#[test]
fn describe_type_names_the_new_commands_the_door_and_the_types_with_fields_rules_and_examples() {
    let commands = [
        "createDoor",
        "moveOpenings",
        "multiplyOpening",
        "rehostOpening",
        "fitOpenings",
        "flipOpenings",
        "resetToType",
        "takeIntoType",
        "saveAsType",
        "changeOpeningTypes",
    ];
    let mut names = commands.to_vec();
    names.extend(["door", "windowType", "doorType", "changeObjectParameters"]);
    let results = describe(&names);

    for (name, text) in commands.iter().zip(&results) {
        assert!(text.contains("## Felder"), "{name}:\n{text}");
        assert!(text.contains("## Beispiel"), "{name}:\n{text}");
    }
    let [door, window_type, door_type, change_parameters] = &results[commands.len()..] else {
        panic!("four more results: {results:?}");
    };
    for field in ["thresholdHeight", "hingeSide", "swingSide"] {
        assert!(door.contains(&format!("`{field}`")), "{field}:\n{door}");
    }
    assert!(door.contains("## Regeln"), "{door}");
    assert!(door.contains("exteriorDirection"), "{door}");
    // The side the leaf opens to apart from the outside of the wall (#449).
    assert!(door.contains("swingDirection"), "{door}");
    for (types, label, value) in [
        (window_type, "Window Type", "`frame.depth`"),
        (door_type, "Door Type", "`leaf.thickness`"),
    ] {
        assert!(types.contains(&format!("({label})")), "{types}");
        assert!(types.contains(value), "{value}:\n{types}");
        // What a type holds, and overriding, resetting and taking over, from the glossary.
        for word in ["überschreibt", "Auf Typ zurücksetzen", "In Typ übernehmen"] {
            assert!(types.contains(word), "{word}:\n{types}");
        }
    }
    assert!(
        change_parameters.contains("`typeRef`"),
        "{change_parameters}"
    );
    assert!(
        change_parameters.contains("`baseStorey`"),
        "{change_parameters}"
    );
}

/// „Änderung vorschlagen“ of „Tür anlegen“: a door 1.0 m wide and 2.1 m high, its centre
/// `distance` metres along the wall `host_ref`, its hinge (for a sliding door the direction it
/// runs to) and its swing on the right, outside in a room counter-clockwise, with the further
/// `parameters`; as JSON for the script.
fn propose_door(host_ref: &str, distance: f64, parameters: &[(&str, Value)]) -> String {
    let mut settings = vec![
        json!({ "key": "width", "value": 1.0 }),
        json!({ "key": "height", "value": 2.1 }),
    ];
    settings.extend(
        parameters
            .iter()
            .map(|(key, value)| json!({ "key": key, "value": value })),
    );
    json!({
        "name": "propose_change",
        "arguments": { "change": {
            "type": "createDoor",
            "hostRef": host_ref,
            "distance": distance,
            "anchor": "center",
            "hingeSide": "right",
            "swingSide": "right",
            "parameters": settings,
        } }
    })
    .to_string()
}

#[test]
fn the_ai_creates_the_new_shapes_in_approval_and_the_overview_names_their_key_values() {
    let user_data = UserDataFolder::new();
    let shapes = [
        // At the end of the south wall, its leg of 1 m ending at the corner with the east wall.
        propose_window(
            "wall-001",
            7.5,
            &[
                ("width", json!(1.0)),
                ("corner", json!(true)),
                ("corner.legWidth", json!(1.2)),
            ],
        ),
        propose_window(
            "wall-002",
            3.5,
            &[
                ("width", json!(1.0)),
                ("height", json!(1.5)),
                ("shape", json!("roundArch")),
            ],
        ),
        propose_door(
            "wall-003",
            4.0,
            &[
                ("doorKind", json!("sliding")),
                ("slidingKind", json!("pocket")),
            ],
        ),
        propose_door("wall-004", 3.0, &[("leaf.kind", json!("panelled"))]),
    ];
    let script = format!(
        r#"[ {{ "toolCalls": [{}] }}, {{ "text": "Vorschlag fertig." }},
            {{ "toolCalls": [{{ "name": "read_component", "arguments": {{ "id": "door-001" }} }}] }},
            {{ "text": "Gelesen." }} ]"#,
        shapes.join(", ")
    );
    let provider = scripted(&script);
    let (orchestrator, _project) = open_with(&user_data, provider.clone());

    let end = run(
        &orchestrator,
        &order(
            "Setz ein Eckfenster, ein Rundbogenfenster, eine Taschentür und eine Kassettentür",
            AiMode::Approval,
        ),
    );
    let set = open_set(&orchestrator).expect("an open AI Change Set");
    assert_eq!(
        set.entries
            .iter()
            .map(|entry| entry.title.as_str())
            .collect::<Vec<_>>(),
        [
            "Fenster anlegen",
            "Fenster anlegen",
            "Tür anlegen",
            "Tür anlegen"
        ],
        "{:?}",
        end.lines
    );
    let accepted = orchestrator
        .lock()
        .unwrap()
        .decide_ai_entries(&[1, 2, 3, 4], AiDecision::Accept)
        .unwrap();
    assert_eq!(
        accepted.status,
        ChangeStatus::Accepted,
        "{:?}",
        accepted.message
    );
    run(&orchestrator, &order("Was steht im Haus?", AiMode::Ask));

    let request = &provider.requests()[2];
    let corner = key_values_in_overview(request, "wall-001", "window-001");
    assert_eq!(corner["cornerPartner"], "wall-002", "{corner}");
    assert_eq!(corner["cornerLegWidth"], 1.2, "{corner}");
    let arched = key_values_in_overview(request, "wall-002", "window-002");
    assert_eq!(arched["shape"], "roundArch", "{arched}");
    assert!(arched.get("cornerPartner").is_none(), "{arched}");
    let pocket = key_values_in_overview(request, "wall-003", "door-001");
    assert_eq!(pocket["doorKind"], "sliding", "{pocket}");
    assert_eq!(pocket["slidingKind"], "pocket", "{pocket}");
    assert_eq!(pocket["slideTo"], "right", "{pocket}");
    // A sliding door has neither hinge nor DIN handing.
    assert!(pocket.get("hingeSide").is_none(), "{pocket}");
    assert!(pocket.get("handing").is_none(), "{pocket}");
    // A door into the wall opens to no side of it: no swing side and no swing direction, but
    // its wall, the north wall, has its exterior to the north (#449).
    assert!(pocket.get("swingSide").is_none(), "{pocket}");
    assert!(pocket.get("swingDirection").is_none(), "{pocket}");
    assert_eq!(pocket["exteriorDirection"], json!([0.0, 1.0]), "{pocket}");
    let panelled = key_values_in_overview(request, "wall-004", "door-002");
    assert_eq!(panelled["leafKind"], "panelled", "{panelled}");
    // Hinge and swing on the same side: DIN rechts.
    assert_eq!(panelled["handing"], "dinRight", "{panelled}");
    assert!(panelled.get("slideTo").is_none(), "{panelled}");
    // `read_component` names the fields of the shape.
    let door: Value = serde_json::from_str(&tool_results(&provider.requests()[3])).unwrap();
    assert_eq!(door["parameters"]["slidingKind"], "pocket", "{door}");
    assert_eq!(door["parameters"]["slideTo"], "right", "{door}");
}

#[test]
fn describe_type_names_the_fields_rules_and_terms_of_the_new_shapes() {
    let terms = [
        ("Eckfenster", "**Corner Window (Eckfenster)**"),
        ("Arch", "**Arch (Stichbogen, Rundbogen)**"),
        ("Schiebetür", "**Sliding Door (Schiebetür)**"),
        ("Wandtasche", "**Wall Pocket (Wandtasche)**"),
        ("Kassettentürblatt", "**Panelled Leaf (Kassettentürblatt)**"),
    ];
    let mut names = vec!["window", "door", "createWindow", "createDoor"];
    names.extend(terms.iter().map(|(name, _)| *name));
    let results = describe(&names);
    let [window, door, create_window, create_door] = &results[..4] else {
        panic!("four results: {results:?}");
    };

    for field in [
        "shape",
        "archRise",
        "corner",
        "corner.end",
        "corner.legWidth",
    ] {
        assert!(window.contains(&format!("`{field}`")), "{field}:\n{window}");
    }
    for code in [
        "shapeInvalid",
        "cornerWithoutConnection",
        "cornerWindowNotAtCorner",
    ] {
        assert!(window.contains(code), "{code}:\n{window}");
    }
    for key_value in ["cornerPartner", "cornerLegWidth"] {
        assert!(window.contains(key_value), "{key_value}:\n{window}");
    }
    for field in [
        "slidingKind",
        "slideTo",
        "overlap",
        "leaf.panels.rows",
        "leaf.panels.stileWidth",
    ] {
        assert!(door.contains(&format!("`{field}`")), "{field}:\n{door}");
    }
    for code in [
        "slideBeyondWall",
        "pocketOverlap",
        "wallTooThinForPocket",
        "panelsDoNotFit",
    ] {
        assert!(door.contains(code), "{code}:\n{door}");
    }
    let (_, overview_rule) = door
        .split_once("Die Übersicht nennt bei der Tür")
        .expect("the rule of the overview");
    for key_value in ["slideTo", "slidingKind", "leafKind"] {
        assert!(
            overview_rule.contains(key_value),
            "{key_value} in the rule of the overview:\n{door}"
        );
    }
    for word in ["corner", "roundArch"] {
        assert!(create_window.contains(word), "{word}:\n{create_window}");
    }
    for word in ["sliding", "slideTo", "panelled"] {
        assert!(create_door.contains(word), "{word}:\n{create_door}");
    }
    for ((name, heading), text) in terms.iter().zip(&results[4..]) {
        assert!(text.starts_with(heading), "{name}:\n{text}");
    }
}

#[test]
fn a_layer_the_project_lacks_falls_back_and_the_result_of_the_proposal_says_so_like_the_ui() {
    let user_data = UserDataFolder::new();
    let provider = scripted(&proposing(&[propose_window(
        "wall-001",
        2.0,
        &[("layerRef", json!("layer-fehlt"))],
    )]));
    let (orchestrator, _project) = open_with(&user_data, provider.clone());

    run(
        &orchestrator,
        &order("Setz ein Fenster in die Südwand", AiMode::Approval),
    );

    let result = tool_results(&provider.requests()[1]);
    assert!(
        result.starts_with("Eintrag 1 gültig: Fenster anlegen"),
        "{result}"
    );
    assert!(
        result.contains("\nHinweis: Den Layer „layer-fehlt“ der Voreinstellung gibt es im Projekt nicht; das Fenster liegt auf"),
        "{result}"
    );
}
