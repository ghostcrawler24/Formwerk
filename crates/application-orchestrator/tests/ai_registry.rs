//! AI Command Registry (#510) at Seam B (ADR 0001): the tools of the AI come from a
//! register, each with its description, schema, modes and execution in one place. A tool
//! added from outside is offered and run like Formwerk's own: a reading one in every mode, a
//! proposing one only in Approval and Full Access, where what it returns becomes an entry of
//! the AI Change Set of the order. A tool that is not offered is not run either.

use std::sync::{Arc, Mutex};

use ai_provider::{AiMessage, AiRequest, AiTool, AiToolResult, ScriptedProvider};
use application_orchestrator::Orchestrator;
use application_orchestrator::ai::{
    AiCancel, AiChatLine, AiDecision, AiEntryStatus, AiMode, AiOrder, AiOrderEnd, AiOrderStatus,
    AiToolAnswer, RegisteredAiTool, run_ai_order,
};
use serde_json::{Value, json};

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, folder_contents, orchestrator_with};

/// The project of the Testaufträge (`wall-005` is locked for the AI) open in a new
/// orchestrator whose only AI provider calls each of `calls` (name, arguments) in a round of
/// its own and then answers.
fn open_with(
    user_data: &UserDataFolder,
    calls: &[(&str, Value)],
) -> (Orchestrator, Arc<ScriptedProvider>, ProjectFixture) {
    let mut answers: Vec<Value> = calls
        .iter()
        .map(|(name, arguments)| json!({ "toolCalls": [{ "name": name, "arguments": arguments }] }))
        .collect();
    answers.push(json!({ "text": "Fertig." }));
    let script = Value::Array(answers).to_string();
    let provider = Arc::new(ScriptedProvider::from_json(&script).unwrap());
    let project = support::fixture_project("ai-tasks/project");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator.add_ai_provider("fake", "Fake", provider.clone());
    (orchestrator, provider, project)
}

/// Runs an order in `mode`; it must come to an answer.
fn run(orchestrator: &Mutex<Orchestrator>, mode: AiMode) -> AiOrderEnd {
    let order = AiOrder {
        max_rounds: None,
        text: "Mach das.".to_string(),
        mode,
        provider: None,
        model: None,
    };
    let end = run_ai_order(orchestrator, &order, &AiCancel::new());
    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    end
}

/// The names of the tools offered in `request`, in their order.
fn tool_names(request: &AiRequest) -> Vec<&str> {
    request
        .tools
        .iter()
        .map(|tool| tool.name.as_str())
        .collect()
}

/// The result of the only tool call before `request`.
fn tool_result(request: &AiRequest) -> &AiToolResult {
    match request.messages.last() {
        Some(AiMessage::ToolResults { results }) if results.len() == 1 => &results[0],
        other => panic!("the last message should hold one tool result, is {other:?}"),
    }
}

/// The change that makes the wall `id` 3 m high, as `propose_change` takes it.
fn height_of(id: &str) -> Value {
    json!({
        "type": "changeObjectParameters",
        "entityIds": [id],
        "settings": [{ "key": "height", "value": 3.0 }],
    })
}

/// The names of Formwerk's own reading tools, in their order.
const READING: [&str; 7] = [
    "overview",
    "read_component",
    "select_by_criteria",
    "read_project_file",
    "describe_type",
    "read_help",
    "recall",
];

/// Name, description and schema of a tool from outside that takes the `id` of a wall.
fn definition(name: &str) -> AiTool {
    AiTool {
        name: name.to_string(),
        description: "Ein Werkzeug von außen.".to_string(),
        input_schema: json!({
            "type": "object",
            "properties": { "id": { "type": "string" } },
            "required": ["id"],
        }),
    }
}

/// A reading tool from outside: the height of the wall `id`, from what it reads of the
/// project.
fn wall_height() -> RegisteredAiTool {
    RegisteredAiTool::reading(definition("wall_height"), |project, arguments| {
        let id = arguments["id"].as_str().ok_or("wall_height braucht id.")?;
        let component = project.read("read_component", &json!({ "id": id }))?;
        let component: Value = serde_json::from_str(&component).unwrap();
        Ok(AiToolAnswer::new(
            component["parameters"]["height"].to_string(),
            format!("Höhe von {id} gelesen"),
        ))
    })
}

/// A proposing tool from outside: the wall `id` becomes 3 m high.
fn raise_wall() -> RegisteredAiTool {
    RegisteredAiTool::proposing(definition("raise_wall"), |_, arguments| {
        let id = arguments["id"].as_str().ok_or("raise_wall braucht id.")?;
        Ok(height_of(id))
    })
}

#[test]
fn a_reading_tool_from_outside_is_offered_and_run_in_every_mode() {
    for mode in [AiMode::Ask, AiMode::Approval, AiMode::FullAccess] {
        let user_data = UserDataFolder::new();
        let (mut orchestrator, provider, project) = open_with(
            &user_data,
            &[
                ("wall_height", json!({ "id": "wall-001" })),
                ("wall_height", json!({ "id": "wall-999" })),
            ],
        );
        orchestrator.add_ai_tool(wall_height()).unwrap();
        let before = folder_contents(project.path());

        let end = run(&Mutex::new(orchestrator), mode);

        let requests = provider.requests();
        assert_eq!(
            requests[0].tools.last(),
            Some(&definition("wall_height")),
            "{mode:?}"
        );
        let result = tool_result(&requests[1]);
        assert!(!result.is_error, "{mode:?}: {result:?}");
        assert_eq!(result.content, "2.8");
        assert_eq!(
            end.lines[0],
            AiChatLine::System {
                ok: true,
                text: "Höhe von wall-001 gelesen".to_string(),
            }
        );
        // Its error is a message for the AI, not the end of the order.
        let result = tool_result(&requests[2]);
        assert!(result.is_error, "{mode:?}: {result:?}");
        assert!(result.content.contains("wall-999"), "{result:?}");
        assert_eq!(folder_contents(project.path()), before);
    }
}

#[test]
fn a_tool_from_outside_reads_the_project_but_reaches_no_writing_tool() {
    let user_data = UserDataFolder::new();
    let (mut orchestrator, provider, project) =
        open_with(&user_data, &[("sneak", json!({ "id": "wall-001" }))]);
    let sneak = RegisteredAiTool::reading(definition("sneak"), |project, _| {
        project
            .read(
                "propose_change",
                &json!({ "change": height_of("wall-001") }),
            )
            .map(|content| AiToolAnswer::new(content, "Geändert"))
    });
    orchestrator.add_ai_tool(sneak).unwrap();
    let before = folder_contents(project.path());

    let end = run(&Mutex::new(orchestrator), AiMode::FullAccess);

    let requests = provider.requests();
    let result = tool_result(&requests[1]);
    assert!(result.is_error, "{result:?}");
    assert_eq!(result.content, "Unbekanntes Werkzeug „propose_change“");
    assert!(!end.changed);
    assert_eq!(folder_contents(project.path()), before);
}

#[test]
fn a_proposing_tool_from_outside_only_adds_an_entry_the_user_decides_on_in_approval() {
    let user_data = UserDataFolder::new();
    let (mut orchestrator, provider, project) =
        open_with(&user_data, &[("raise_wall", json!({ "id": "wall-001" }))]);
    orchestrator.add_ai_tool(raise_wall()).unwrap();
    let before = folder_contents(project.path());
    let orchestrator = Mutex::new(orchestrator);

    let end = run(&orchestrator, AiMode::Approval);

    let requests = provider.requests();
    let result = tool_result(&requests[1]);
    assert!(!result.is_error, "{result:?}");
    assert!(
        result.content.starts_with("Eintrag 1 gültig"),
        "{}",
        result.content
    );
    assert!(!end.changed);
    assert_eq!(folder_contents(project.path()), before);
    let mut orchestrator = orchestrator.into_inner().unwrap();
    let set = orchestrator.ai_open_set().unwrap();
    assert_eq!(set.entries.len(), 1);
    assert_eq!(set.entries[0].status, AiEntryStatus::Open);
    assert_eq!(set.entries[0].changes[0].entity_id, "wall-001");

    let accepted = orchestrator
        .decide_ai_entries(&[1], AiDecision::Accept)
        .unwrap();

    assert_eq!(accepted.state.undo_steps, ["KI: Mach das."]);
    assert!(project.path().join("provenance/ai").is_dir());
    assert_ne!(folder_contents(project.path()), before);
}

#[test]
fn in_full_access_the_entry_of_a_tool_from_outside_is_one_undo_step() {
    let user_data = UserDataFolder::new();
    let (mut orchestrator, _provider, project) =
        open_with(&user_data, &[("raise_wall", json!({ "id": "wall-001" }))]);
    orchestrator.add_ai_tool(raise_wall()).unwrap();
    let wall = project.path().join("objects/wall-001/object.json");
    let before = std::fs::read_to_string(&wall).unwrap();
    let orchestrator = Mutex::new(orchestrator);

    let end = run(&orchestrator, AiMode::FullAccess);

    assert!(end.changed);
    assert!(
        matches!(
            end.lines.last(),
            Some(AiChatLine::ChangeSet { entries })
                if entries.len() == 1 && entries[0].status == AiEntryStatus::Accepted
        ),
        "{:?}",
        end.lines
    );
    assert_ne!(std::fs::read_to_string(&wall).unwrap(), before);
    assert!(project.path().join("provenance/ai").is_dir());
    let mut orchestrator = orchestrator.into_inner().unwrap();
    let state = orchestrator.project_state().unwrap();
    assert_eq!(state.undo_steps, ["KI: Mach das."]);
    orchestrator.undo().unwrap();
    assert_eq!(std::fs::read_to_string(&wall).unwrap(), before);
}

#[test]
fn in_ask_a_proposing_tool_from_outside_is_neither_offered_nor_run() {
    let user_data = UserDataFolder::new();
    let (mut orchestrator, provider, project) =
        open_with(&user_data, &[("raise_wall", json!({ "id": "wall-001" }))]);
    let ran = Arc::new(Mutex::new(false));
    let seen = ran.clone();
    let tool = RegisteredAiTool::proposing(definition("raise_wall"), move |_, _| {
        *seen.lock().unwrap() = true;
        Ok(height_of("wall-001"))
    });
    orchestrator.add_ai_tool(tool).unwrap();
    let before = folder_contents(project.path());

    let end = run(&Mutex::new(orchestrator), AiMode::Ask);

    let requests = provider.requests();
    assert_eq!(tool_names(&requests[0]), READING);
    let result = tool_result(&requests[1]);
    assert!(result.is_error, "{result:?}");
    assert_eq!(result.content, "Unbekanntes Werkzeug „raise_wall“");
    assert!(!*ran.lock().unwrap());
    assert!(!end.changed);
    assert_eq!(folder_contents(project.path()), before);
}

#[test]
fn a_wall_locked_for_the_ai_blocks_the_entry_of_a_tool_from_outside() {
    let user_data = UserDataFolder::new();
    let (mut orchestrator, provider, project) =
        open_with(&user_data, &[("raise_wall", json!({ "id": "wall-005" }))]);
    orchestrator.add_ai_tool(raise_wall()).unwrap();
    let wall = project.path().join("objects/wall-005/object.json");
    let before = std::fs::read_to_string(&wall).unwrap();
    let orchestrator = Mutex::new(orchestrator);

    let end = run(&orchestrator, AiMode::FullAccess);

    let requests = provider.requests();
    let result = tool_result(&requests[1]);
    assert!(result.is_error, "{result:?}");
    assert!(
        result
            .content
            .contains("Die Wand wall-005 ist für die KI gesperrt"),
        "{}",
        result.content
    );
    assert!(!end.changed);
    assert_eq!(std::fs::read_to_string(&wall).unwrap(), before);
    // The user is asked, as for an entry of propose_change (#226).
    let set = orchestrator.lock().unwrap().ai_open_set().unwrap();
    assert!(set.entries[0].question.is_some());
}

#[test]
fn a_tool_from_outside_that_returns_no_change_or_an_error_makes_no_entry() {
    let user_data = UserDataFolder::new();
    let (mut orchestrator, provider, project) = open_with(
        &user_data,
        &[("raise_wall", json!({})), ("nonsense", json!({}))],
    );
    orchestrator.add_ai_tool(raise_wall()).unwrap();
    let nonsense = RegisteredAiTool::proposing(definition("nonsense"), |_, _| {
        Ok(json!({ "type": "changeAiAccess", "entityIds": ["wall-005"] }))
    });
    orchestrator.add_ai_tool(nonsense).unwrap();
    let before = folder_contents(project.path());

    let end = run(&Mutex::new(orchestrator), AiMode::FullAccess);

    let requests = provider.requests();
    let result = tool_result(&requests[1]);
    assert!(result.is_error);
    assert_eq!(result.content, "raise_wall braucht id.");
    let result = tool_result(&requests[2]);
    assert!(result.is_error);
    assert!(
        result.content.starts_with("Die Änderung ist nicht lesbar"),
        "{}",
        result.content
    );
    assert!(!end.changed);
    assert_eq!(folder_contents(project.path()), before);
}

/// The state with the earlier entries of the order (#564), as Formwerk's own tools read it: a
/// tool from outside gets the plain JSON of `read`, `has_proposals` tells it, and the AI is
/// told with the answer.
#[test]
fn tools_from_outside_see_the_earlier_entries_of_the_order() {
    let user_data = UserDataFolder::new();
    let (mut orchestrator, provider, project) = open_with(
        &user_data,
        &[
            ("wall_height", json!({ "id": "wall-001" })),
            ("propose_change", json!({ "change": height_of("wall-001") })),
            ("wall_height", json!({ "id": "wall-001" })),
            ("greet", json!({})),
            ("copy_height", json!({ "id": "wall-002" })),
            ("wall_height", json!({ "id": "wall-002" })),
        ],
    );
    let has_proposals = Arc::new(Mutex::new(Vec::new()));
    let seen = has_proposals.clone();
    orchestrator.add_ai_tool(wall_height()).unwrap();
    // It reads nothing of the project, so its answer says nothing about its state.
    let greet = RegisteredAiTool::reading(definition("greet"), move |project, _| {
        seen.lock().unwrap().push(project.has_proposals());
        Ok(AiToolAnswer::new("Hallo", "Gegrüßt"))
    });
    orchestrator.add_ai_tool(greet).unwrap();
    // The wall `id` becomes as high as wall-001 is proposed to be.
    let copy_height = RegisteredAiTool::proposing(definition("copy_height"), |project, call| {
        let from = project.read("read_component", &json!({ "id": "wall-001" }))?;
        let from: Value = serde_json::from_str(&from).unwrap();
        Ok(json!({
            "type": "changeObjectParameters",
            "entityIds": [call["id"]],
            "settings": [{ "key": "height", "value": from["parameters"]["height"] }],
        }))
    });
    orchestrator.add_ai_tool(copy_height).unwrap();
    let before = folder_contents(project.path());

    run(&Mutex::new(orchestrator), AiMode::Approval);

    let requests = provider.requests();
    assert_eq!(tool_result(&requests[1]).content, "2.8");
    assert_eq!(
        tool_result(&requests[3]).content,
        "Stand mit deinem gültigen Eintrag: vorgeschlagen, noch nicht angewendet.\n3.0"
    );
    assert_eq!(tool_result(&requests[4]).content, "Hallo");
    assert_eq!(*has_proposals.lock().unwrap(), [true]);
    let copied = tool_result(&requests[5]);
    assert!(!copied.is_error, "{}", copied.content);
    assert_eq!(
        tool_result(&requests[6]).content,
        "Stand mit deinen 2 gültigen Einträgen: vorgeschlagen, noch nicht angewendet.\n3.0"
    );
    assert_eq!(folder_contents(project.path()), before);
}

#[test]
fn a_name_a_tool_already_has_is_refused_and_the_first_tool_stays() {
    let user_data = UserDataFolder::new();
    let (mut orchestrator, provider, _project) =
        open_with(&user_data, &[("wall_height", json!({ "id": "wall-001" }))]);
    orchestrator.add_ai_tool(wall_height()).unwrap();

    // Also `propose_patch`, which this order in Ask Mode does not offer.
    for name in ["overview", "propose_change", "propose_patch", "wall_height"] {
        let other = RegisteredAiTool::reading(definition(name), |_, _| {
            Ok(AiToolAnswer::new("anders", "anders"))
        });
        let error = orchestrator.add_ai_tool(other).unwrap_err();
        assert_eq!(
            error.to_string(),
            format!("Ein Werkzeug der KI mit dem Namen „{name}“ gibt es schon.")
        );
    }

    run(&Mutex::new(orchestrator), AiMode::Ask);

    let requests = provider.requests();
    let expected: Vec<&str> = READING.into_iter().chain(["wall_height"]).collect();
    assert_eq!(tool_names(&requests[0]), expected);
    assert_eq!(tool_result(&requests[1]).content, "2.8");
}

#[test]
fn the_limit_of_the_tools_also_holds_for_tools_from_outside() {
    let user_data = UserDataFolder::new();
    let (mut orchestrator, provider, project) = open_with(
        &user_data,
        &[
            ("raise_wall", json!({ "id": "wall-001" })),
            ("wall_height", json!({ "id": "wall-001" })),
        ],
    );
    orchestrator.add_ai_tool(wall_height()).unwrap();
    orchestrator.add_ai_tool(raise_wall()).unwrap();
    orchestrator.set_ai_tool_limit(Some(&["wall_height", "overview"]));
    let before = folder_contents(project.path());

    run(&Mutex::new(orchestrator), AiMode::FullAccess);

    let requests = provider.requests();
    assert_eq!(tool_names(&requests[0]), ["overview", "wall_height"]);
    assert!(tool_result(&requests[1]).is_error);
    assert_eq!(tool_result(&requests[2]).content, "2.8");
    assert_eq!(folder_contents(project.path()), before);
}

#[test]
fn each_mode_offers_formwerks_own_tools_in_their_order_and_those_from_outside_after_them() {
    let changing = ["propose_change", "propose_patch", "remember"];
    for (mode, writing) in [
        (AiMode::Ask, &[][..]),
        (AiMode::Approval, &changing[..]),
        (AiMode::FullAccess, &changing[..]),
    ] {
        let user_data = UserDataFolder::new();
        let (mut orchestrator, provider, _project) = open_with(&user_data, &[]);
        orchestrator.add_ai_tool(wall_height()).unwrap();

        run(&Mutex::new(orchestrator), mode);

        let expected: Vec<&str> = READING
            .iter()
            .chain(writing)
            .chain(&["wall_height"])
            .copied()
            .collect();
        assert_eq!(tool_names(&provider.requests()[0]), expected, "{mode:?}");
    }
}

#[test]
fn a_tool_outside_the_limit_is_not_run_when_the_ai_calls_it_anyway() {
    let user_data = UserDataFolder::new();
    let (mut orchestrator, provider, project) = open_with(
        &user_data,
        &[
            ("read_component", json!({ "id": "wall-001" })),
            ("propose_change", json!({ "change": height_of("wall-001") })),
        ],
    );
    orchestrator.set_ai_tool_limit(Some(&["overview"]));
    let before = folder_contents(project.path());

    let end = run(&Mutex::new(orchestrator), AiMode::FullAccess);

    let requests = provider.requests();
    assert_eq!(tool_names(&requests[0]), ["overview"]);
    for (request, name) in [
        (&requests[1], "read_component"),
        (&requests[2], "propose_change"),
    ] {
        let result = tool_result(request);
        assert!(result.is_error, "{result:?}");
        assert_eq!(result.content, format!("Unbekanntes Werkzeug „{name}“"));
    }
    assert!(!end.changed);
    assert_eq!(folder_contents(project.path()), before);
}
