//! Der Patch-Prototyp `propose_patch` (#289) at Seam B (ADR 0001): with the debug switch of
//! the orchestrator on, the AI describes a change as a JSON Patch (RFC 6902) on a file of
//! the project, and the orchestrator checks it with the kernel's „Records ersetzen“ before
//! anything is applied. The answer says valid with the Change Entries, or blocked with the
//! kernel's messages; nothing is applied: no preview, no Undo Step, no Provenance Log.

use std::sync::{Arc, Mutex};

use ai_provider::{AiMessage, AiRequest, AiToolResult, ScriptedProvider};
use application_orchestrator::Orchestrator;
use application_orchestrator::ai::{
    AiCancel, AiChatLine, AiMode, AiOrder, AiOrderEnd, AiOrderStatus, run_ai_order,
};
use serde_json::{Value, json};

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, folder_contents, orchestrator_with};

/// The project of the Testaufträge (#280; `wall-005` is locked for the AI) open in a new
/// orchestrator whose only AI provider plays `script`, with the patch prototype `on` or
/// off.
fn open_with(
    user_data: &UserDataFolder,
    script: &str,
    on: bool,
) -> (Mutex<Orchestrator>, Arc<ScriptedProvider>, ProjectFixture) {
    let provider = Arc::new(ScriptedProvider::from_json(script).unwrap());
    let project = support::fixture_project("ai-tasks/project");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator.add_ai_provider("fake", "Fake", provider.clone());
    orchestrator.set_ai_patch_prototype(on);
    (Mutex::new(orchestrator), provider, project)
}

fn run(orchestrator: &Mutex<Orchestrator>, mode: AiMode) -> AiOrderEnd {
    let order = AiOrder {
        max_rounds: None,
        text: "Ändere die Wand.".to_string(),
        mode,
        provider: None,
        model: None,
    };
    run_ai_order(orchestrator, &order, &AiCancel::new())
}

/// The names of the tools offered in `request`.
fn tool_names(request: &AiRequest) -> Vec<String> {
    request.tools.iter().map(|tool| tool.name.clone()).collect()
}

/// The results of the tools in the last message of `request`.
fn tool_results(request: &AiRequest) -> Vec<AiToolResult> {
    match request.messages.last() {
        Some(AiMessage::ToolResults { results }) => results.clone(),
        other => panic!("the last message should hold tool results, is {other:?}"),
    }
}

/// A script whose AI calls `propose_patch` once per patch in `patches` (path, operations),
/// one answer each, and then answers.
fn script(patches: &[(&str, Value)]) -> String {
    let mut answers: Vec<Value> = patches
        .iter()
        .map(|(path, patch)| {
            json!({ "toolCalls": [{
                "name": "propose_patch",
                "arguments": { "path": path, "patch": patch },
            }] })
        })
        .collect();
    answers.push(json!({ "text": "Geprüft." }));
    Value::Array(answers).to_string()
}

/// The patch that sets `parameters.<key>` to `value`.
fn replace(key: &str, value: Value) -> Value {
    json!([{ "op": "replace", "path": format!("/parameters/{key}"), "value": value }])
}

#[test]
fn without_the_switch_the_orchestrator_offers_no_propose_patch() {
    for mode in [AiMode::Ask, AiMode::Approval, AiMode::FullAccess] {
        let user_data = UserDataFolder::new();
        let patch = script(&[(
            "objects/wall-001/object.json",
            replace("thickness", json!(0.3)),
        )]);
        let (orchestrator, provider, project) = open_with(&user_data, &patch, false);
        let before = folder_contents(project.path());

        run(&orchestrator, mode);

        let requests = provider.requests();
        assert!(
            !tool_names(&requests[0]).contains(&"propose_patch".to_string()),
            "{mode:?}"
        );
        let results = tool_results(&requests[1]);
        assert!(results[0].is_error, "{mode:?}: {results:?}");
        assert!(
            results[0].content.contains("Unbekanntes Werkzeug"),
            "{results:?}"
        );
        assert_eq!(folder_contents(project.path()), before);
    }
}

#[test]
fn with_the_switch_a_valid_patch_is_answered_with_its_change_entries_and_nothing_is_applied() {
    let user_data = UserDataFolder::new();
    let patch = script(&[(
        "objects/wall-001/object.json",
        replace("thickness", json!(0.3)),
    )]);
    let (orchestrator, provider, project) = open_with(&user_data, &patch, true);
    let before = folder_contents(project.path());

    let end = run(&orchestrator, AiMode::Approval);

    assert_eq!(end.status, AiOrderStatus::Answered);
    let requests = provider.requests();
    let tools = tool_names(&requests[0]);
    assert_eq!(
        tools[tools.len() - 2..],
        ["propose_change".to_string(), "propose_patch".to_string()]
    );
    let result = &tool_results(&requests[1])[0];
    assert!(!result.is_error, "{result:?}");
    assert!(result.content.contains("gültig"), "{}", result.content);
    assert!(
        result
            .content
            .contains("Wand „Aussenwand Süd“ (wall-001) geändert"),
        "{}",
        result.content
    );
    assert!(matches!(
        &end.lines[0],
        AiChatLine::System { ok: true, text } if text.contains("objects/wall-001/object.json")
    ));
    // Nothing is applied: the files stay, no preview, no Undo Step, no Provenance Log.
    assert!(!end.changed);
    assert_eq!(folder_contents(project.path()), before);
    let mut orchestrator = orchestrator.into_inner().unwrap();
    assert!(orchestrator.ai_open_set().is_none());
    assert!(orchestrator.undo().is_err());
    assert!(!project.path().join("provenance").exists());
}

#[test]
fn a_patch_that_sets_the_thickness_to_zero_is_refused_with_the_validation_error() {
    let user_data = UserDataFolder::new();
    let patch = script(&[(
        "objects/wall-001/object.json",
        replace("thickness", json!(0)),
    )]);
    let (orchestrator, provider, project) = open_with(&user_data, &patch, true);
    let before = folder_contents(project.path());

    run(&orchestrator, AiMode::FullAccess);

    let result = &tool_results(&provider.requests()[1])[0];
    assert!(result.is_error, "{result:?}");
    assert!(result.content.contains("blockiert"), "{}", result.content);
    assert!(
        result
            .content
            .contains("wall wall-001 parameters.thickness must be"),
        "{}",
        result.content
    );
    assert_eq!(folder_contents(project.path()), before);
}

#[test]
fn a_patch_on_a_wall_locked_for_the_ai_is_blocked() {
    let user_data = UserDataFolder::new();
    let patch = script(&[(
        "objects/wall-005/object.json",
        replace("thickness", json!(0.3)),
    )]);
    let (orchestrator, provider, _project) = open_with(&user_data, &patch, true);

    run(&orchestrator, AiMode::FullAccess);

    let result = &tool_results(&provider.requests()[1])[0];
    assert!(result.is_error, "{result:?}");
    assert!(
        result
            .content
            .contains("Die Wand wall-005 ist für die KI gesperrt"),
        "{}",
        result.content
    );
}

#[test]
fn a_second_patch_of_the_order_is_checked_on_the_state_after_the_first() {
    let user_data = UserDataFolder::new();
    // The second patch holds only if the first one counts: its `test` asks for 0.3.
    let second = json!([
        { "op": "test", "path": "/parameters/thickness", "value": 0.3 },
        { "op": "replace", "path": "/parameters/height", "value": 3.0 },
    ]);
    let patch = script(&[
        (
            "objects/wall-001/object.json",
            replace("thickness", json!(0.3)),
        ),
        ("objects/wall-001/object.json", second),
    ]);
    let (orchestrator, provider, project) = open_with(&user_data, &patch, true);
    let before = folder_contents(project.path());

    run(&orchestrator, AiMode::FullAccess);

    let result = &tool_results(&provider.requests()[2])[0];
    assert!(!result.is_error, "{result:?}");
    assert_eq!(folder_contents(project.path()), before);
}

#[test]
fn a_patch_outside_the_places_or_that_does_not_apply_is_refused_with_a_message() {
    let user_data = UserDataFolder::new();
    let patch = script(&[
        ("AGENTS.md", replace("thickness", json!(0.3))),
        ("schema/wall.json", replace("thickness", json!(0.3))),
        (
            "objects/wall-001/object.json",
            json!([{ "op": "remove", "path": "/parameters/missing" }]),
        ),
        (
            "objects/wall-099/object.json",
            replace("thickness", json!(0.3)),
        ),
    ]);
    let (orchestrator, provider, _project) = open_with(&user_data, &patch, true);

    run(&orchestrator, AiMode::FullAccess);

    let requests = provider.requests();
    for index in 0..2 {
        let result = &tool_results(&requests[index + 1])[0];
        assert!(result.is_error, "{result:?}");
        assert!(
            result.content.contains(
                "Erlaubt sind project.json, storeys.json und Dateien unter objects/ und cad/"
            ),
            "{}",
            result.content
        );
    }
    let not_applied = &tool_results(&requests[3])[0];
    assert!(not_applied.is_error, "{not_applied:?}");
    assert!(
        not_applied.content.contains("/parameters/missing"),
        "{}",
        not_applied.content
    );
    let missing = &tool_results(&requests[4])[0];
    assert!(missing.is_error, "{missing:?}");
    assert!(
        missing.content.contains("objects/wall-099/object.json"),
        "{}",
        missing.content
    );
}

#[test]
fn a_patch_path_with_backslashes_is_the_file_with_slashes_and_an_absolute_one_is_refused() {
    let user_data = UserDataFolder::new();
    let patch = script(&[
        (
            r"objects\wall-001\object.json",
            replace("thickness", json!(0.3)),
        ),
        ("C:/x.json", replace("thickness", json!(0.3))),
    ]);
    let (orchestrator, provider, _project) = open_with(&user_data, &patch, true);

    run(&orchestrator, AiMode::FullAccess);

    let requests = provider.requests();
    let with_backslashes = &tool_results(&requests[1])[0];
    assert!(!with_backslashes.is_error, "{with_backslashes:?}");
    assert!(
        with_backslashes
            .content
            .contains("Patch an objects/wall-001/object.json gültig"),
        "{}",
        with_backslashes.content
    );
    let absolute = &tool_results(&requests[2])[0];
    assert!(absolute.is_error, "{absolute:?}");
    assert!(
        absolute
            .content
            .contains("Pfad „C:/x.json“ ist nicht erlaubt"),
        "{}",
        absolute.content
    );
}
