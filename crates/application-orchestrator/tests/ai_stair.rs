//! The stair for the AI (#603) at Seam B (ADR 0001): `overview`, `read_component`,
//! `select_by_criteria` and `describe_type` know `stair`, and the AI creates and changes one with
//! `propose_change` (#604, #612): wider, another rise and an L instead of a straight line, in the
//! preview first and back in one Undo Step. The order goes to a scripted fake provider
//! ([`ScriptedProvider`]), which keeps what it got.

use std::sync::{Arc, Mutex};

use ai_provider::{AiMessage, AiToolResult, ScriptedProvider};
use application_orchestrator::ai::{
    AiCancel, AiDecision, AiEntryStatus, AiMode, AiOrder, AiOrderEnd, AiOrderStatus, run_ai_order,
};
use application_orchestrator::{
    ChangeOperation, ChangeStatus, Orchestrator, ParameterState, SceneStair,
};
use serde_json::{Value, json};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, fixture_project, hide_machine_git_configuration,
    orchestrator_with, set_test_author,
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
    for (key, value) in [("riserHeight", 0.175), ("going", 0.28)] {
        let read = parameters[key].as_f64().unwrap();
        assert!((read - value).abs() < 1e-9, "{key} {read}");
    }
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
fn select_by_criteria_finds_the_stair_by_its_total_height() {
    let stair = json!({ "field": "type", "operator": "is", "value": "stair" });
    let higher = |than: f64| json!({ "field": "height", "operator": "greaterThan", "value": than });
    let (results, _) = run(&[
        (
            "select_by_criteria",
            json!({ "criteria": [stair.clone(), higher(2.5)] }),
        ),
        (
            "select_by_criteria",
            json!({ "criteria": [stair, higher(3.0)] }),
        ),
    ]);

    assert_eq!(results[0]["ids"], json!(["stair-001"]));
    assert_eq!(results[1]["ids"], json!([]));
}

#[test]
fn describe_type_explains_the_riser_ratio() {
    let (results, _) = run(&[("describe_type", json!({ "name": "Steigungsverhältnis" }))]);

    let term = results[0].as_str().unwrap();
    for said in ["Riser Ratio", "`riserHeight`", "`going`"] {
        assert!(term.contains(said), "{said}\n{term}");
    }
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

/// The changes of „mach sie 1,20 m breit“, „Steigung höchstens 16,5 cm“ and „mach eine
/// L-Treppe daraus“ for `stair-001`, the corner as a new point and then its end moved.
fn wider_flatter_and_round_the_corner() -> Vec<Value> {
    let setting = |key: &str, value: f64| {
        json!({
            "type": "changeObjectParameters",
            "entityIds": ["stair-001"],
            "settings": [{ "key": key, "value": value }]
        })
    };
    let edit = |operation: Value| json!({ "type": "editWalkingLine", "stairId": "stair-001", "operation": operation });
    vec![
        setting("width", 1.2),
        setting("targetRiser", 0.165),
        edit(json!({ "kind": "insertPoint", "segment": 0, "point": [3.5, 2.0] })),
        edit(json!({ "kind": "movePoint", "index": 2, "to": [3.5, 5.0] })),
    ]
}

/// The project `valid-stair`, in its first Model Commit, after an order in `mode` whose AI
/// proposes `changes` in one round, then reads `stair-001` and answers; with `locked` the
/// stair is locked for the AI.
struct Proposed {
    orchestrator: Orchestrator,
    project: ProjectFixture,
    provider: Arc<ScriptedProvider>,
    _user_data: UserDataFolder,
}

impl Proposed {
    fn new(mode: AiMode, changes: &[Value], locked: bool) -> Self {
        hide_machine_git_configuration();
        let calls: Vec<Value> = changes
            .iter()
            .map(|change| json!({ "name": "propose_change", "arguments": { "change": change } }))
            .collect();
        let script = json!([
            { "toolCalls": calls },
            { "toolCalls": [{ "name": "read_component", "arguments": { "id": "stair-001" } }] },
            { "text": "Fertig." }
        ])
        .to_string();
        let provider = Arc::new(ScriptedProvider::from_json(&script).unwrap());
        let user_data = UserDataFolder::new();
        let project = fixture_project("valid-stair");
        if locked {
            let path = project.path().join("objects/stair-001/object.json");
            let mut stair: Value =
                serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
            stair["aiAccess"] = json!("locked");
            std::fs::write(&path, serde_json::to_string_pretty(&stair).unwrap() + "\n").unwrap();
        }
        let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
        orchestrator.open_project(project.path()).unwrap();
        set_test_author(project.path());
        orchestrator.model_commit("Ausgangsstand", "").unwrap();
        orchestrator.add_ai_provider("fake", "Fake", provider.clone());
        let orchestrator = Mutex::new(orchestrator);
        let order = AiOrder {
            max_rounds: None,
            text: "Mach die Treppe 1,20 m breit, flacher und zur L-Treppe.".to_string(),
            mode,
            provider: None,
            model: None,
        };
        let end = run_ai_order(&orchestrator, &order, &AiCancel::new());
        assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
        Self {
            orchestrator: orchestrator.into_inner().unwrap(),
            project,
            provider,
            _user_data: user_data,
        }
    }

    /// The record of `stair-001` as the file has it.
    fn record(&self) -> Value {
        let path = self.project.path().join("objects/stair-001/object.json");
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }
}

#[test]
fn the_preview_shows_the_changed_stair_and_the_project_the_old_one_until_accepted() {
    let mut proposed = Proposed::new(
        AiMode::Approval,
        &wider_flatter_and_round_the_corner(),
        false,
    );
    let before = proposed.record();
    assert_eq!(before["parameters"]["width"], json!(1.0));
    assert_eq!(
        before["placement"]["walkingLine"],
        json!([[1.0, 2.0], [5.2, 2.0]])
    );

    let set = proposed.orchestrator.ai_open_set().expect("an open set");
    assert_eq!(set.entries.len(), 4);
    for entry in &set.entries {
        assert_eq!(entry.status, AiEntryStatus::Open, "{:?}", entry.message);
        let [change] = entry.changes.as_slice() else {
            panic!("one component: {:?}", entry.changes);
        };
        assert_eq!(change.entity_id, "stair-001");
        assert_eq!(change.operation, ChangeOperation::Updated);
    }
    let shown: Vec<&SceneStair> = set
        .preview
        .scenes
        .iter()
        .flat_map(|scene| scene.stairs.iter().flatten())
        .collect();
    let [stair] = shown.as_slice() else {
        panic!("one stair: {shown:?}");
    };
    assert_eq!(stair.walking_line, [[1.0, 2.0], [3.5, 2.0], [3.5, 5.0]]);
    assert_eq!(stair.shape.width, 1.2);

    // Each entry names its fields with the value before and after, on the state after the
    // entries before it.
    let fields: Vec<Vec<(Option<&str>, &ParameterState, &ParameterState)>> = set
        .entries
        .iter()
        .map(|entry| {
            let changed = entry.changes[0].parameters.iter();
            changed
                .map(|field| (field.label.as_deref(), &field.before, &field.after))
                .collect()
        })
        .collect();
    let value = |value: Value| ParameterState::Set { value };
    let line = |points: Value| value(points);
    assert_eq!(
        fields[0],
        [(Some("Laufbreite"), &value(json!(1.0)), &value(json!(1.2)))]
    );
    assert_eq!(
        fields[1],
        [(
            Some("Zielsteigung"),
            &value(json!(0.175)),
            &value(json!(0.165))
        )]
    );
    assert_eq!(
        fields[3],
        [(
            Some("Lauflinie"),
            &line(json!([[1.0, 2.0], [3.5, 2.0], [5.2, 2.0]])),
            &line(json!([[1.0, 2.0], [3.5, 2.0], [3.5, 5.0]]))
        )]
    );

    // What the AI reads after its proposals is the stair as it would be. Its answers to them
    // name no fields.
    let requests = proposed.provider.requests();
    match requests[1].messages.last() {
        Some(AiMessage::ToolResults { results }) => {
            for result in results {
                assert!(!result.content.contains("Laufbreite"), "{}", result.content);
                assert!(
                    !result.content.contains("Lauflinie: "),
                    "{}",
                    result.content
                );
            }
        }
        other => panic!("the message should hold the tool results, is {other:?}"),
    }
    let read = match requests[2].messages.last() {
        Some(AiMessage::ToolResults { results }) => results[0].content.clone(),
        other => panic!("the last message should hold the tool result, is {other:?}"),
    };
    let json_start = read.find('{').expect("the component as JSON");
    let read: Value = serde_json::from_str(&read[json_start..]).unwrap();
    assert_eq!(read["parameters"]["riserCount"], 17.0);
    let riser_height = read["parameters"]["riserHeight"].as_f64().unwrap();
    assert!((riser_height - 2.8 / 17.0).abs() < 1e-3, "{riser_height}");

    let numbers: Vec<u32> = set.entries.iter().map(|entry| entry.number).collect();
    let accepted = proposed
        .orchestrator
        .decide_ai_entries(&numbers, AiDecision::Accept)
        .unwrap();
    assert_eq!(
        accepted.status,
        ChangeStatus::Accepted,
        "{:?}",
        accepted.message
    );
    assert_eq!(accepted.state.undo_steps.len(), 1);

    // Old and new values, each by the name of its field.
    let changes = proposed.orchestrator.working_changes().unwrap();
    let stair = changes
        .entries
        .iter()
        .find(|entry| entry.entity_id == "stair-001")
        .unwrap_or_else(|| panic!("the stair: {changes:?}"));
    let set_to = |value: Value| ParameterState::Set { value };
    for (path, label, before, after) in [
        ("parameters.width", "Laufbreite", json!(1.0), json!(1.2)),
        (
            "parameters.targetRiser",
            "Zielsteigung",
            json!(0.175),
            json!(0.165),
        ),
        (
            "placement.walkingLine",
            "Lauflinie",
            json!([[1.0, 2.0], [5.2, 2.0]]),
            json!([[1.0, 2.0], [3.5, 2.0], [3.5, 5.0]]),
        ),
    ] {
        let change = stair
            .parameters
            .iter()
            .find(|change| change.path == path)
            .unwrap_or_else(|| panic!("{path}: {:?}", stair.parameters));
        assert_eq!(change.label.as_deref(), Some(label), "{path}");
        assert_eq!(change.before, set_to(before), "{path}");
        assert_eq!(change.after, set_to(after), "{path}");
    }
    assert_eq!(stair.parameters.len(), 3, "{:?}", stair.parameters);

    let undone = proposed.orchestrator.undo().unwrap();
    assert_eq!(undone.state.undo_steps, Vec::<String>::new());
    assert_eq!(proposed.record(), before);
}

#[test]
fn a_stair_locked_for_the_ai_stays_as_it_is() {
    let wider = &wider_flatter_and_round_the_corner()[..1];

    let proposed = Proposed::new(AiMode::Approval, wider, true);

    let set = proposed.orchestrator.ai_open_set().expect("an open set");
    let [entry] = set.entries.as_slice() else {
        panic!("one entry: {:?}", set.entries);
    };
    assert_eq!(entry.status, AiEntryStatus::Blocked);
    assert!(entry.question.is_some(), "{:?}", entry.message);
    assert_eq!(proposed.record()["parameters"]["width"], json!(1.0));
}
