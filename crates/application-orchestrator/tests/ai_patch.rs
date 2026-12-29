//! AI Patch (#513) at Seam B (ADR 0001): with `propose_patch` the AI changes a field without a
//! command of its own by a JSON Patch (RFC 6902) on a file of the project. A patch is an entry
//! of the AI Change Set beside the commands: numbered with them, checked on the state after
//! the entries before it, applied in the same Undo Step, with AI Repair Attempt, the question
//! about a lock and the Provenance Log. A field with a command, a link, an ID, AI Access and
//! whatever is more than one record are refused.

use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

use ai_provider::{AiMessage, AiRequest, AiToolResult, ScriptedProvider};
use application_orchestrator::ai::{
    AiCancel, AiChatLine, AiDecision, AiEntryStatus, AiLockAnswer, AiMode, AiOpenSet, AiOrder,
    AiOrderEnd, AiOrderStatus, AiPatch, AiPatchedField, AiSetEntry, run_ai_order,
};
use application_orchestrator::{
    CadAttributeEdit, ChangeStatus, Orchestrator, ParameterKind, ParameterSetting, ParameterState,
    ParameterValue,
};
use serde_json::{Value, json};

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, folder_contents, orchestrator_with};

const LAYERS: &str = "cad/layers.json";
const WALL: &str = "objects/wall-001/object.json";
/// The wall locked for the AI.
const LOCKED_WALL: &str = "objects/wall-005/object.json";

/// The project of the Testaufträge (#280; `wall-005` is locked for the AI) in a folder of its
/// own, open in a new orchestrator whose AI makes a call of `calls` per answer and then
/// answers.
fn open(
    user_data: &UserDataFolder,
    calls: &[Value],
) -> (Mutex<Orchestrator>, Arc<ScriptedProvider>, ProjectFixture) {
    open_changed(user_data, calls, |_| {})
}

/// [`open`] with the files of the project changed by `prepare` before.
fn open_changed(
    user_data: &UserDataFolder,
    calls: &[Value],
    prepare: impl Fn(&Path),
) -> (Mutex<Orchestrator>, Arc<ScriptedProvider>, ProjectFixture) {
    let mut answers: Vec<Value> = calls
        .iter()
        .map(|call| json!({ "toolCalls": [call] }))
        .collect();
    answers.push(json!({ "text": "Erledigt." }));
    let script = Value::Array(answers).to_string();
    let provider = Arc::new(ScriptedProvider::from_json(&script).unwrap());
    let project = support::fixture_project("ai-tasks/project");
    prepare(project.path());
    let mut orchestrator = orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator.add_ai_provider("fake", "Fake", provider.clone());
    (Mutex::new(orchestrator), provider, project)
}

fn run(orchestrator: &Mutex<Orchestrator>, mode: AiMode) -> AiOrderEnd {
    let order = AiOrder {
        max_rounds: Some(50),
        text: "Benenne um.".to_string(),
        mode,
        provider: None,
        model: None,
    };
    let end = run_ai_order(orchestrator, &order, &AiCancel::new());
    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    end
}

/// The call of `propose_patch` with `operations` on the file `path`.
fn patch(path: &str, operations: Value) -> Value {
    json!({ "name": "propose_patch", "arguments": { "path": path, "patch": operations } })
}

/// The call of `propose_patch` that sets the field `field` of the file `path` to `value`.
fn set(path: &str, field: &str, value: Value) -> Value {
    patch(
        path,
        json!([{ "op": "add", "path": field, "value": value }]),
    )
}

/// The call of `propose_change` that sets the parameter `key` of wall-001 to `value`.
fn command(key: &str, value: Value) -> Value {
    json!({ "name": "propose_change", "arguments": { "change": {
        "type": "changeObjectParameters",
        "entityIds": ["wall-001"],
        "settings": [{ "key": key, "value": value }],
    } } })
}

/// `call` as the AI Repair Attempt of the entry `number`.
fn replacing(number: u32, mut call: Value) -> Value {
    call["arguments"]["replaces"] = json!(number);
    call
}

fn tool_names(request: &AiRequest) -> Vec<&str> {
    request
        .tools
        .iter()
        .map(|tool| tool.name.as_str())
        .collect()
}

/// The result of the call `index` of the script.
fn result(provider: &ScriptedProvider, index: usize) -> AiToolResult {
    match provider.requests()[index + 1].messages.last() {
        Some(AiMessage::ToolResults { results }) => results[0].clone(),
        other => panic!("the last message should hold tool results, is {other:?}"),
    }
}

/// The entries of the summary in the chat.
fn summary(end: &AiOrderEnd) -> Vec<AiSetEntry> {
    end.lines
        .iter()
        .find_map(|line| match line {
            AiChatLine::ChangeSet { entries } => Some(entries.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no summary in {:?}", end.lines))
}

/// What `patch` changes: per field its entry, its label (else its JSON Pointer) and its values
/// before and after, by their names if they have some.
fn words(patch: &AiPatch) -> Vec<String> {
    let value = |state: &ParameterState, name: &Option<String>| match (name, state) {
        (Some(name), _) => name.clone(),
        (None, ParameterState::Missing) => "fehlt".to_string(),
        (None, ParameterState::Set { value }) => value.to_string(),
    };
    patch
        .entries
        .iter()
        .flat_map(|entry| entry.fields.iter().map(move |field| (entry, field)))
        .map(|(entry, field)| {
            format!(
                "{} | {} | {} → {}",
                entry.name,
                field.label.as_ref().unwrap_or(&field.pointer),
                value(&field.before, &field.before_name),
                value(&field.after, &field.after_name)
            )
        })
        .collect()
}

/// The open AI Change Set of the project.
fn open_set(orchestrator: &Orchestrator) -> AiOpenSet {
    orchestrator.ai_open_set().expect("a set is open")
}

/// The user renames the Layer „Wand“ to `name`.
fn rename_layer(orchestrator: &mut Orchestrator, name: &str) {
    let renamed = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Change {
            id: "layer-001".to_string(),
            settings: vec![ParameterSetting {
                key: "name".to_string(),
                value: Some(ParameterValue::Text(name.to_string())),
            }],
        }])
        .unwrap();
    assert_eq!(renamed.status, ChangeStatus::Accepted, "{renamed:?}");
}

/// The JSON of the file `path` of the project.
fn record(project: &ProjectFixture, path: &str) -> Value {
    serde_json::from_str(&fs::read_to_string(project.path().join(path)).unwrap()).unwrap()
}

/// The files of the model: all but the Provenance Logs and the repository.
fn model(project: &ProjectFixture) -> Vec<(String, Vec<u8>)> {
    folder_contents(project.path())
        .into_iter()
        .filter(|(path, _)| !path.starts_with("provenance/") && !path.starts_with(".git/"))
        .collect()
}

/// The entries of the results of all Provenance Logs of the AI, by file name.
fn logged(project: &ProjectFixture) -> Vec<Value> {
    let Ok(folder) = fs::read_dir(project.path().join("provenance/ai")) else {
        return Vec::new();
    };
    let mut files: Vec<_> = folder.map(|entry| entry.unwrap().path()).collect();
    files.sort();
    files
        .iter()
        .flat_map(|file| {
            let line: Value = serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap();
            line["result"]["entries"].as_array().unwrap().clone()
        })
        .collect()
}

/// Locks the Layer of all walls of the project in `folder`.
fn lock_layer(folder: &Path) {
    let file = folder.join(LAYERS);
    let mut layers: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    layers["entries"][0]["locked"] = json!(true);
    fs::write(file, layers.to_string()).unwrap();
}

#[test]
fn approval_and_full_access_offer_the_patch_and_ask_does_not() {
    for (mode, offered) in [
        (AiMode::Ask, false),
        (AiMode::Approval, true),
        (AiMode::FullAccess, true),
    ] {
        let user_data = UserDataFolder::new();
        let call = set(LAYERS, "/entries/0/name", json!("Mauer"));
        let (orchestrator, provider, project) = open(&user_data, &[call]);
        let before = model(&project);

        run(&orchestrator, mode);

        let request = &provider.requests()[0];
        assert_eq!(
            tool_names(request).contains(&"propose_patch"),
            offered,
            "{mode:?}"
        );
        assert_eq!(
            request.system.contains("propose_patch"),
            offered,
            "{mode:?}"
        );
        if !offered {
            let result = result(&provider, 0);
            assert!(result.is_error);
            assert!(result.content.contains("Unbekanntes Werkzeug"));
            assert_eq!(model(&project), before);
        }
    }
}

#[test]
fn full_access_applies_a_patch_as_one_undo_step_with_its_provenance() {
    let user_data = UserDataFolder::new();
    let operations = json!([{ "op": "replace", "path": "/entries/0/name", "value": "Mauer" }]);
    let (orchestrator, provider, project) = open(&user_data, &[patch(LAYERS, operations.clone())]);
    let before = model(&project);

    let end = run(&orchestrator, AiMode::FullAccess);

    let answer = result(&provider, 0);
    assert!(!answer.is_error, "{}", answer.content);
    assert!(
        answer.content.starts_with(
            "Eintrag 1 gültig: Patch an cad/layers.json: /entries/0/name \"Wand\" → \"Mauer\" ("
        ),
        "{}",
        answer.content
    );
    assert!(end.changed);
    let after = model(&project);
    assert_eq!(
        record(&project, LAYERS)["entries"][0]["name"],
        json!("Mauer")
    );
    let entries = summary(&end);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].status, AiEntryStatus::Accepted);
    assert_eq!(entries[0].title, "Layer „Wand“ ändern");
    assert_eq!(
        words(entries[0].patch.as_ref().unwrap()),
        ["Layer „Wand“ | Name | \"Wand\" → \"Mauer\""]
    );
    assert_eq!(entries[0].changes[0].entity_id, "layer-001");
    let log = logged(&project);
    assert_eq!(
        log,
        [json!({
            "entityId": "layer-001",
            "operation": "updated",
            "decision": "accepted",
            "title": entries[0].title,
            "patch": { "path": LAYERS, "operations": operations },
        })]
    );

    let mut orchestrator = orchestrator.into_inner().unwrap();
    assert_eq!(orchestrator.undo().unwrap().status, ChangeStatus::Accepted);
    assert_eq!(model(&project), before);
    assert_eq!(logged(&project), log);
    assert!(orchestrator.undo().is_err());
    orchestrator.redo().unwrap();
    assert_eq!(model(&project), after);
}

/// `project.json` is no Project Entity, so the log names only the file.
#[test]
fn a_patch_of_the_project_file_is_logged_without_an_entity() {
    let user_data = UserDataFolder::new();
    let call = set("project.json", "/name", json!("Haus am See"));
    let (orchestrator, _provider, project) = open(&user_data, &[call]);

    run(&orchestrator, AiMode::FullAccess);

    assert_eq!(
        record(&project, "project.json")["name"],
        json!("Haus am See")
    );
    let log = logged(&project);
    assert_eq!(log.len(), 1);
    assert_eq!(log[0]["decision"], json!("accepted"));
    assert_eq!(log[0].get("entityId"), None);
    assert_eq!(log[0]["patch"]["path"], json!("project.json"));
}

#[test]
fn commands_and_patches_of_an_order_hold_in_their_order_as_one_undo_step() {
    let user_data = UserDataFolder::new();
    let new_wall = json!({ "name": "propose_change", "arguments": { "change": {
        "type": "createWall", "baseStorey": "storey-ground",
        "start": [20.0, 0.0], "end": [24.0, 0.0],
        "parameters": [
            { "key": "height", "value": 2.8 }, { "key": "thickness", "value": 0.24 },
        ],
    } } });
    // Each later entry holds only on the state after the ones before: a `test` asks for it.
    let rename = patch(
        WALL,
        json!([
            { "op": "test", "path": "/parameters/height", "value": 3.1 },
            { "op": "replace", "path": "/name", "value": "Südwand" },
        ]),
    );
    let again = patch(
        WALL,
        json!([
            { "op": "test", "path": "/description", "value": "tragend" },
            { "op": "test", "path": "/name", "value": "Südwand" },
            { "op": "replace", "path": "/name", "value": "Südwand A" },
        ]),
    );
    let calls = [
        command("height", json!(3.1)),
        rename,
        command("description", json!("tragend")),
        again,
        new_wall,
        set(
            "objects/wall-007/object.json",
            "/name",
            json!("Gartenmauer"),
        ),
    ];
    let (orchestrator, provider, project) = open(&user_data, &calls);
    let before = model(&project);

    let end = run(&orchestrator, AiMode::FullAccess);

    for index in 0..calls.len() {
        let answer = result(&provider, index);
        let numbered = format!("Eintrag {} gültig", index + 1);
        assert!(answer.content.starts_with(&numbered), "{}", answer.content);
    }
    assert!(
        summary(&end)
            .iter()
            .all(|entry| entry.status == AiEntryStatus::Accepted)
    );
    let wall = record(&project, WALL);
    assert_eq!(wall["name"], json!("Südwand A"));
    assert_eq!(wall["description"], json!("tragend"));
    assert_eq!(wall["parameters"]["height"], json!(3.1));
    assert_eq!(
        record(&project, "objects/wall-007/object.json")["name"],
        json!("Gartenmauer")
    );
    orchestrator.into_inner().unwrap().undo().unwrap();
    // The counter of the IDs stays, so the ID of the new wall is not given again.
    let without_counters = |files: Vec<(String, Vec<u8>)>| -> Vec<(String, Vec<u8>)> {
        files
            .into_iter()
            .filter(|(path, _)| path != "id-counters.json")
            .collect()
    };
    assert_eq!(without_counters(model(&project)), without_counters(before));
}

#[test]
fn a_patch_of_a_field_with_a_command_is_refused_and_the_command_may_replace_it() {
    let user_data = UserDataFolder::new();
    let calls = [
        set(WALL, "/parameters/height", json!(3.1)),
        replacing(1, command("height", json!(3.1))),
    ];
    let (orchestrator, provider, project) = open(&user_data, &calls);

    let end = run(&orchestrator, AiMode::FullAccess);

    let refused = result(&provider, 0);
    assert!(refused.is_error);
    for part in [
        "Eintrag 1 ist ungültig",
        "/parameters/height",
        "changeObjectParameters",
        "replaces = 1",
    ] {
        assert!(refused.content.contains(part), "{}", refused.content);
    }
    let replaced = result(&provider, 1);
    assert!(!replaced.is_error, "{}", replaced.content);
    assert_eq!(summary(&end).len(), 1);
    assert_eq!(record(&project, WALL)["parameters"]["height"], json!(3.1));
    // The entry is the command now.
    let log = logged(&project);
    assert_eq!(log[0]["entityId"], json!("wall-001"));
    assert_eq!(log[0].get("patch"), None);
}

/// Whatever way an operation takes, the result decides: every one of these patches changes a
/// field the AI may not change with a patch, and the message names it.
#[test]
fn a_patch_may_not_reach_a_command_a_link_an_id_or_ai_access_by_any_way() {
    let whole = |change: fn(&mut Value)| {
        let text = fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../fixtures/ai-tasks/project")
                .join(WALL),
        )
        .unwrap();
        let mut wall: Value = serde_json::from_str(&text).unwrap();
        change(&mut wall);
        json!([{ "op": "replace", "path": "", "value": wall }])
    };
    let layer = json!({ "id": "layer-002", "name": "Neu", "visible": true });
    let cases: Vec<(&str, Value, &[&str])> = vec![
        // Fields with a command.
        (
            WALL,
            json!([{ "op": "add", "path": "/description", "value": "x" }]),
            &["/description", "changeObjectParameters"],
        ),
        (
            WALL,
            json!([{ "op": "replace", "path": "/parameters",
                "value": { "height": 3.1, "thickness": 0.24 } }]),
            &["/parameters/height", "changeObjectParameters"],
        ),
        (
            WALL,
            json!([{ "op": "copy", "from": "/parameters/thickness", "path": "/parameters/height" }]),
            &["/parameters/height", "changeObjectParameters"],
        ),
        (
            WALL,
            json!([{ "op": "move", "from": "/name", "path": "/description" }]),
            &["/description", "changeObjectParameters"],
        ),
        (
            WALL,
            whole(|wall| wall["parameters"]["thickness"] = json!(0.3)),
            &["/parameters/thickness", "changeObjectParameters"],
        ),
        (
            WALL,
            whole(|wall| wall["placement"]["axis"][1][0] = json!(9.0)),
            &["/placement/axis/1/0", "moveCorner"],
        ),
        (
            "storeys.json",
            json!([{ "op": "replace", "path": "/storeys/0/name", "value": "EG" }]),
            &["/storeys/0/name", "changeStoreys"],
        ),
        // Links.
        (
            WALL,
            json!([{ "op": "remove", "path": "/references/connections/start" }]),
            &["/references/connections/start", "joinCorners"],
        ),
        (
            WALL,
            json!([{ "op": "add", "path": "/references/hostRef", "value": "wall-002" }]),
            &["/references/hostRef", "Verknüpfung"],
        ),
        (
            WALL,
            json!([{ "op": "remove", "path": "/references" }]),
            &["/references/"],
        ),
        // IDs.
        (
            WALL,
            json!([{ "op": "replace", "path": "/id", "value": "wall-099" }]),
            &["/id", "ID"],
        ),
        (
            LAYERS,
            json!([{ "op": "replace", "path": "/entries/0",
                "value": { "id": "layer-009", "name": "Wand", "visible": true } }]),
            &["/entries/0/id", "ID"],
        ),
        (
            "project.json",
            json!([{ "op": "copy", "from": "/name", "path": "/id" }]),
            &["/id", "ID"],
        ),
        // AI Access and the lock of a Layer.
        (
            WALL,
            json!([{ "op": "add", "path": "/aiAccess", "value": "locked" }]),
            &["/aiAccess", "AI Access"],
        ),
        (
            LOCKED_WALL,
            json!([{ "op": "remove", "path": "/aiAccess" }]),
            &["/aiAccess", "AI Access"],
        ),
        (
            LAYERS,
            json!([{ "op": "add", "path": "/entries/0/locked", "value": true }]),
            &["/entries/0/locked", "Sperre"],
        ),
        // What a file is.
        (
            WALL,
            json!([{ "op": "replace", "path": "/type", "value": "slab" }]),
            &["/type"],
        ),
        (
            LAYERS,
            json!([{ "op": "replace", "path": "/recordSchemaVersion", "value": 2 }]),
            &["/recordSchemaVersion"],
        ),
        (
            LAYERS,
            json!([{ "op": "replace", "path": "", "value": 5 }]),
            &["/entries"],
        ),
        // Creating and deleting.
        (
            LAYERS,
            json!([{ "op": "add", "path": "/entries/-", "value": layer }]),
            &["anlegen oder löschen"],
        ),
        (
            LAYERS,
            json!([{ "op": "add", "path": "/entries/-", "value": { "name": "ohne ID" } }]),
            &["anlegen oder löschen"],
        ),
        (
            "cad/surfaces.json",
            json!([{ "op": "remove", "path": "/entries/1" }]),
            &["anlegen oder löschen"],
        ),
        (
            "cad/surfaces.json",
            json!([{ "op": "move", "from": "/entries/0", "path": "/entries/1" }]),
            &["/entries/0/id", "ID"],
        ),
        // Nothing at all.
        (
            WALL,
            json!([{ "op": "test", "path": "/type", "value": "wall" }]),
            &["ändert nichts"],
        ),
        (WALL, whole(|_| {}), &["ändert nichts"]),
    ];
    let calls: Vec<Value> = cases
        .iter()
        .map(|(path, operations, _)| patch(path, operations.clone()))
        .collect();
    let user_data = UserDataFolder::new();
    let (orchestrator, provider, project) = open(&user_data, &calls);
    let before = model(&project);

    let end = run(&orchestrator, AiMode::FullAccess);

    for (index, (path, operations, parts)) in cases.iter().enumerate() {
        let refused = result(&provider, index);
        assert!(refused.is_error, "{path} {operations}: {}", refused.content);
        for part in *parts {
            assert!(
                refused.content.contains(part),
                "{path} {operations}: {part} in {}",
                refused.content
            );
        }
    }
    assert_eq!(model(&project), before);
    assert!(!end.changed);
    assert_eq!(summary(&end).len(), cases.len());
}

#[test]
fn a_patch_the_kernel_blocks_comes_back_with_its_message_and_is_replaced_exactly_once() {
    let user_data = UserDataFolder::new();
    let roughness = |value: f64| set("cad/surfaces.json", "/entries/0/roughness", json!(value));
    let calls = [
        roughness(5.0),
        replacing(1, roughness(0.5)),
        replacing(1, roughness(0.6)),
        roughness(6.0),
        replacing(2, roughness(7.0)),
    ];
    let (orchestrator, provider, project) = open(&user_data, &calls);

    let end = run(&orchestrator, AiMode::FullAccess);

    let first = result(&provider, 0);
    assert!(first.is_error);
    assert!(first.content.contains("roughness"), "{}", first.content);
    assert!(first.content.contains("propose_patch"), "{}", first.content);
    assert!(!result(&provider, 1).is_error);
    let again = result(&provider, 2);
    assert!(
        again.content.contains("kann nicht ersetzt werden"),
        "{}",
        again.content
    );
    assert!(
        result(&provider, 4)
            .content
            .contains("Kein weiterer Versuch")
    );
    let entries = summary(&end);
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].status, AiEntryStatus::Accepted);
    assert_eq!(entries[1].status, AiEntryStatus::Blocked);
    // The kernel refuses its value, but what it was to change is known.
    assert_eq!(entries[1].title, "Oberfläche „Putz“ ändern");
    assert_eq!(
        words(entries[1].patch.as_ref().unwrap()),
        ["Oberfläche „Putz“ | Rauheit | 0.5 → 7.0"]
    );
    assert_eq!(
        record(&project, "cad/surfaces.json")["entries"][0]["roughness"],
        json!(0.5)
    );
    let log = logged(&project);
    assert_eq!(log[1]["decision"], json!("blocked"));
    assert_eq!(log[1]["patch"]["path"], json!("cad/surfaces.json"));
}

#[test]
fn a_patch_of_a_component_locked_for_the_ai_asks_the_user_and_allows_no_replacement() {
    let user_data = UserDataFolder::new();
    let calls = [
        set(LOCKED_WALL, "/name", json!("Trennwand")),
        replacing(1, set(WALL, "/name", json!("Trennwand"))),
    ];
    let (orchestrator, provider, project) = open(&user_data, &calls);
    let before = model(&project);

    run(&orchestrator, AiMode::FullAccess);

    let blocked = result(&provider, 0);
    assert!(blocked.is_error);
    for part in [
        "Die Wand wall-005 ist für die KI gesperrt",
        "auch nicht mit einem Ersatz",
    ] {
        assert!(blocked.content.contains(part), "{}", blocked.content);
    }
    assert!(result(&provider, 1).is_error);
    assert_eq!(model(&project), before);
    let mut orchestrator = orchestrator.into_inner().unwrap();
    let question = orchestrator.ai_open_set().unwrap().entries[0]
        .question
        .clone()
        .unwrap();
    assert_eq!(question.entity_ids, ["wall-005"]);
    assert!(question.unlockable);

    let answered = orchestrator
        .answer_ai_lock(1, AiLockAnswer::AllowOnce)
        .unwrap();

    assert_eq!(answered.status, ChangeStatus::Accepted, "{answered:?}");
    let wall = record(&project, LOCKED_WALL);
    assert_eq!(wall["name"], json!("Trennwand"));
    assert_eq!(wall["aiAccess"], json!("locked"));
    orchestrator.undo().unwrap();
    assert_eq!(model(&project), before);
}

/// Neither a component on a locked Layer nor the Layer itself; allowed once, an entry changes
/// only what its own patch says, also with an earlier one of the same file still open.
#[test]
fn a_patch_on_a_locked_layer_is_blocked_until_the_user_allows_it_once() {
    let user_data = UserDataFolder::new();
    let calls = [
        set(WALL, "/name", json!("Südwand")),
        set(LAYERS, "/entries/0/name", json!("Mauer")),
        set(LAYERS, "/entries/0/visible", json!(false)),
    ];
    let (orchestrator, provider, project) = open_changed(&user_data, &calls, lock_layer);
    let before = model(&project);

    run(&orchestrator, AiMode::FullAccess);

    let wall = result(&provider, 0);
    assert!(
        wall.content
            .contains("wall-001 liegt auf dem gesperrten Layer „Wand“"),
        "{}",
        wall.content
    );
    let layer = result(&provider, 1);
    assert!(
        layer
            .content
            .contains("Der Layer „Wand“ (layer-001) ist gesperrt"),
        "{}",
        layer.content
    );
    assert_eq!(model(&project), before);
    let mut orchestrator = orchestrator.into_inner().unwrap();
    let question = orchestrator.ai_open_set().unwrap().entries[2]
        .question
        .clone()
        .unwrap();
    assert_eq!(question.entity_ids, ["layer-001"]);
    assert!(!question.unlockable);

    let answered = orchestrator
        .answer_ai_lock(3, AiLockAnswer::AllowOnce)
        .unwrap();

    assert_eq!(answered.status, ChangeStatus::Accepted, "{answered:?}");
    let entry = &record(&project, LAYERS)["entries"][0];
    assert_eq!(entry["visible"], json!(false));
    assert_eq!(entry["name"], json!("Wand"));
    assert_eq!(entry["locked"], json!(true));
}

#[test]
fn in_approval_a_patch_waits_for_the_user_and_is_accepted_or_rejected_like_any_entry() {
    let user_data = UserDataFolder::new();
    let calls = [
        set(LAYERS, "/entries/0/name", json!("Mauer")),
        set(WALL, "/name", json!("Südwand")),
    ];
    let (orchestrator, _provider, project) = open(&user_data, &calls);
    let before = model(&project);

    let end = run(&orchestrator, AiMode::Approval);

    assert!(!end.changed);
    assert_eq!(model(&project), before);
    let mut orchestrator = orchestrator.into_inner().unwrap();
    let open = orchestrator.ai_open_set().unwrap();
    assert_eq!(open.entries[0].title, "Layer „Wand“ ändern");
    let patch = open.entries[0].patch.as_ref().unwrap();
    assert_eq!(patch.file, LAYERS);
    assert_eq!(patch.entries[0].name, "Layer „Wand“");
    let set = |value: &str| ParameterState::Set {
        value: json!(value),
    };
    assert_eq!(
        patch.entries[0].fields,
        [AiPatchedField {
            pointer: "/entries/0/name".to_string(),
            label: Some("Name".to_string()),
            kind: Some(ParameterKind::Text),
            before: set("Wand"),
            after: set("Mauer"),
            before_name: None,
            after_name: None,
        }]
    );
    assert_eq!(
        open.entries[1].title,
        "Wand „Aussenwand Süd“ (wall-001) ändern"
    );
    assert_eq!(open.entries[1].patch.as_ref().unwrap().file, WALL);
    assert!(open.entries.iter().all(|entry| entry.acceptable));

    orchestrator
        .decide_ai_entries(&[1], AiDecision::Accept)
        .unwrap();
    orchestrator
        .decide_ai_entries(&[2], AiDecision::Reject)
        .unwrap();

    assert_eq!(
        record(&project, LAYERS)["entries"][0]["name"],
        json!("Mauer")
    );
    assert_eq!(record(&project, WALL)["name"], json!("Aussenwand Süd"));
    let log = logged(&project);
    assert_eq!(log[0]["decision"], json!("accepted"));
    assert_eq!(log[1]["decision"], json!("rejected"));
    assert_eq!(log[1]["entityId"], json!("wall-001"));
    assert_eq!(log[1]["patch"]["path"], json!(WALL));
    orchestrator.undo().unwrap();
    assert_eq!(model(&project), before);
}

/// The user is an architect: fields, entries and values have the names of the editors, and the
/// JSON Pointer stands only for a field that has none.
#[test]
fn the_proposal_names_entries_fields_and_values_as_the_editors_do() {
    let add = |path: &str, value: Value| json!({ "op": "add", "path": path, "value": value });
    let remove = |path: &str| json!({ "op": "remove", "path": path });
    let cases: Vec<(&str, Value, &str, &[&str])> = vec![
        (
            "cad/surfaces.json",
            json!([
                add("/entries/0/color", json!("#aa3322")),
                json!({ "op": "replace", "path": "/entries/0/textureSize/1", "value": 2.5 }),
                add(
                    "/entries/1/emission",
                    json!({ "color": "#ffffff", "strength": 2.0 })
                ),
                add("/entries/1/note", json!("neu")),
            ]),
            "Oberfläche „Putz“ und 1 weitere ändern",
            &[
                "Oberfläche „Putz“ | Farbe | \"#f5f5f0\" → \"#aa3322\"",
                "Oberfläche „Putz“ | Texturhöhe | 1.0 → 2.5",
                "Oberfläche „Mauerwerk“ | Leuchtfarbe | fehlt → \"#ffffff\"",
                "Oberfläche „Mauerwerk“ | Leuchtstärke | fehlt → 2.0",
                "Oberfläche „Mauerwerk“ | /entries/1/note | fehlt → \"neu\"",
            ],
        ),
        (
            "cad/building-materials.json",
            json!([
                add("/entries/1/surfaceRef", json!("surface-masonry")),
                add("/entries/1/cutBackgroundPen", json!(3)),
            ]),
            "Baustoff „Kalkputz“ ändern",
            &[
                "Baustoff „Kalkputz“ | Hintergrundstift | null → 3",
                "Baustoff „Kalkputz“ | Oberfläche | Putz → Mauerwerk",
            ],
        ),
        (
            "cad/assemblies.json",
            json!([
                add("/entries/0/layers/1/thickness", json!(0.2)),
                add("/entries/0/layers/1/kind", json!("other")),
                add(
                    "/entries/0/layers/1/materialRef",
                    json!("material-allgemein")
                ),
                add("/entries/0/useWith", json!(["wall", "roof"])),
            ]),
            "Aufbau „Aussenwand gedämmt“ ändern",
            &[
                "Aufbau „Aussenwand gedämmt“ | Schicht 2: Baustoff | Kalksandstein → Allgemein",
                "Aufbau „Aussenwand gedämmt“ | Schicht 2: Dicke | 0.175 → 0.2",
                "Aufbau „Aussenwand gedämmt“ | Schicht 2: Schichtart | Kern → andere Schicht",
                "Aufbau „Aussenwand gedämmt“ | Verwenden mit | fehlt → Wand, Dach",
            ],
        ),
        (
            "cad/assemblies.json",
            json!([remove("/entries/0/layers/3")]),
            "Aufbau „Aussenwand gedämmt“ ändern",
            &["Aufbau „Aussenwand gedämmt“ | Schichten | 4 Zeilen → 3 Zeilen"],
        ),
        (
            "cad/hatch-patterns.json",
            json!([add("/entries/1/scale", json!("model"))]),
            "Schraffur „Schraffur 45°“ ändern",
            &["Schraffur „Schraffur 45°“ | Gebunden an | Papier (mm) → Modell (m)"],
        ),
        (
            WALL,
            json!([remove("/name")]),
            "Wand „Aussenwand Süd“ (wall-001) ändern",
            &["Wand „Aussenwand Süd“ (wall-001) | Name | \"Aussenwand Süd\" → fehlt"],
        ),
        (
            "project.json",
            json!([
                add("/name", json!("Neubau")),
                add("/settings", json!({ "units": { "length": "cm" } })),
            ]),
            "Projekt ändern",
            &[
                "Projekt | Projektname | \"Testaufträge der KI\" → \"Neubau\"",
                "Projekt | Länge | fehlt → cm",
            ],
        ),
    ];
    // What differs in any case, so that one run shows all of it.
    let mut wrong = Vec::new();
    for (file, operations, title, expected) in cases {
        let user_data = UserDataFolder::new();
        let (orchestrator, provider, _project) =
            open(&user_data, &[patch(file, operations.clone())]);

        run(&orchestrator, AiMode::Approval);

        let answer = result(&provider, 0);
        if answer.is_error {
            wrong.push(format!("{title}: {}", answer.content));
            continue;
        }
        let orchestrator = orchestrator.into_inner().unwrap();
        let set = open_set(&orchestrator);
        let mut shown = set.entries[0].patch.clone().unwrap();
        // A list as the number of its rows.
        for field in shown.entries.iter_mut().flat_map(|entry| &mut entry.fields) {
            if field.kind == Some(ParameterKind::Table) {
                let rows = |state: &ParameterState| match state {
                    ParameterState::Set { value } => {
                        Some(format!("{} Zeilen", value.as_array().unwrap().len()))
                    }
                    ParameterState::Missing => None,
                };
                field.before_name = rows(&field.before);
                field.after_name = rows(&field.after);
            }
        }
        let shown = (shown.file.as_str(), &set.entries[0].title, words(&shown));
        let expected: Vec<String> = expected.iter().map(ToString::to_string).collect();
        let expected = (file, &title.to_string(), expected);
        if shown != expected {
            wrong.push(format!("{shown:#?}\nshould be {expected:#?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}

/// What the click on an entry selects and moves the view to: the component itself, or the
/// components that use the changed CAD Attribute, also through others.
#[test]
fn a_proposal_names_the_components_it_touches() {
    let user_data = UserDataFolder::new();
    let calls = [
        set(WALL, "/name", json!("Südwand")),
        // By the Building Materials of the only Assembly in use.
        set("cad/surfaces.json", "/entries/0/color", json!("#aa3322")),
        set(LAYERS, "/entries/0/name", json!("Mauer")),
        set(
            "cad/building-materials.json",
            "/entries/0/name",
            json!("Unbenutzt"),
        ),
    ];
    let (orchestrator, _provider, _project) = open(&user_data, &calls);

    run(&orchestrator, AiMode::Approval);

    let orchestrator = orchestrator.into_inner().unwrap();
    let set = open_set(&orchestrator);
    let components = |index: usize| &set.entries[index].patch.as_ref().unwrap().components;
    assert_eq!(*components(0), ["wall-001"]);
    assert_eq!(*components(1), ["wall-anbau-001"]);
    assert_eq!(components(2).len(), 7);
    assert_eq!(*components(3), [""; 0]);
    // The preview marks the component a patch changes, and not every user of an attribute.
    let mut marked: Vec<&str> = set
        .preview
        .all_storeys_scene
        .meshes
        .iter()
        .map(|mesh| mesh.entity_id.as_str())
        .collect();
    marked.dedup();
    assert_eq!(marked, ["wall-001"]);
}

#[test]
fn patches_accepted_together_are_one_undo_step() {
    let user_data = UserDataFolder::new();
    let calls = [
        set(LAYERS, "/entries/0/name", json!("Mauer")),
        set(WALL, "/name", json!("Südwand")),
        set(LAYERS, "/entries/0/folder", json!("Bestand")),
    ];
    let (orchestrator, _provider, project) = open(&user_data, &calls);
    let before = model(&project);
    run(&orchestrator, AiMode::Approval);
    let mut orchestrator = orchestrator.into_inner().unwrap();

    let accepted = orchestrator
        .decide_ai_entries(&[1, 2, 3], AiDecision::Accept)
        .unwrap();

    assert_eq!(accepted.status, ChangeStatus::Accepted, "{accepted:?}");
    assert_eq!(accepted.state.undo_steps, ["KI: Benenne um."]);
    assert_eq!(orchestrator.ai_open_set(), None);
    let layer = &record(&project, LAYERS)["entries"][0];
    assert_eq!(layer["name"], json!("Mauer"));
    assert_eq!(layer["folder"], json!("Bestand"));
    assert_eq!(record(&project, WALL)["name"], json!("Südwand"));
    let log = logged(&project);
    assert_eq!(log.len(), 3);
    assert!(log.iter().all(|entry| entry["decision"] == "accepted"));
    assert_eq!(log[0]["title"], json!("Layer „Wand“ ändern"));
    assert_eq!(log[0]["patch"]["path"], json!(LAYERS));
    orchestrator.undo().unwrap();
    assert_eq!(model(&project), before);
}

/// The preview follows the project: the old value is that of the user, and a patch that no
/// longer applies is blocked but still says what it was to change.
#[test]
fn a_change_of_the_user_checks_an_open_patch_again() {
    let user_data = UserDataFolder::new();
    let guarded = patch(
        LAYERS,
        json!([
            { "op": "test", "path": "/entries/0/name", "value": "Wand" },
            { "op": "replace", "path": "/entries/0/name", "value": "Mauer" },
        ]),
    );
    let calls = [guarded, set(LAYERS, "/entries/0/name", json!("Mauern"))];
    let (orchestrator, _provider, project) = open(&user_data, &calls);
    run(&orchestrator, AiMode::Approval);
    let mut orchestrator = orchestrator.into_inner().unwrap();

    rename_layer(&mut orchestrator, "Wände");

    let set = open_set(&orchestrator);
    assert_eq!(set.entries[0].status, AiEntryStatus::Blocked);
    assert!(!set.entries[0].acceptable);
    assert!(set.entries[0].message.is_some());
    assert_eq!(set.entries[0].title, "Layer „Wand“ ändern");
    assert_eq!(
        words(set.entries[0].patch.as_ref().unwrap()),
        ["Layer „Wand“ | Name | \"Wand\" → \"Mauer\""]
    );
    assert_eq!(set.entries[1].status, AiEntryStatus::Open);
    assert_eq!(
        words(set.entries[1].patch.as_ref().unwrap()),
        ["Layer „Wände“ | Name | \"Wände\" → \"Mauern\""]
    );

    let refused = orchestrator
        .decide_ai_entries(&[1], AiDecision::Accept)
        .unwrap();
    assert_eq!(refused.status, ChangeStatus::Blocked);
    assert_eq!(
        record(&project, LAYERS)["entries"][0]["name"],
        json!("Wände")
    );
}

/// In Approval the answer to the question opens the entry; it is applied only by *Annehmen*.
#[test]
fn in_approval_a_patch_on_something_locked_asks_and_then_waits_for_the_user() {
    let user_data = UserDataFolder::new();
    let calls = [
        set(LOCKED_WALL, "/name", json!("Trennwand")),
        set(LAYERS, "/entries/0/visible", json!(false)),
    ];
    let (orchestrator, _provider, project) = open(&user_data, &calls);
    let before = model(&project);
    run(&orchestrator, AiMode::Approval);
    let mut orchestrator = orchestrator.into_inner().unwrap();
    let locked = open_set(&orchestrator).entries.remove(0);
    assert_eq!(locked.status, AiEntryStatus::Blocked);
    assert!(locked.question.unwrap().unlockable);
    assert_eq!(
        words(locked.patch.as_ref().unwrap()),
        ["Wand „Innenwand“ (wall-005) | Name | \"Innenwand\" → \"Trennwand\""]
    );

    orchestrator
        .answer_ai_lock(1, AiLockAnswer::AllowOnce)
        .unwrap();

    let allowed = open_set(&orchestrator).entries.remove(0);
    assert!(allowed.acceptable, "{allowed:?}");
    assert_eq!(allowed.patch, locked.patch);
    assert_eq!(model(&project), before);
    orchestrator
        .decide_ai_entries(&[1], AiDecision::Accept)
        .unwrap();
    let wall = record(&project, LOCKED_WALL);
    assert_eq!(wall["name"], json!("Trennwand"));
    assert_eq!(wall["aiAccess"], json!("locked"));
}

/// Formwerk's own format stays: a pen of a Pen Set is one line, so Git shows the changed pen.
#[test]
fn a_patch_of_a_pen_changes_one_line_of_the_file() {
    let pens = "cad/pen-sets.json";
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/valid-thickness-rules")
        .join(pens);
    let user_data = UserDataFolder::new();
    let call = set(pens, "/entries/0/pens/1/width", json!(0.2));
    let (orchestrator, provider, project) = open_changed(&user_data, &[call], |folder| {
        fs::copy(&source, folder.join(pens)).unwrap();
    });
    let before = fs::read_to_string(project.path().join(pens)).unwrap();

    let end = run(&orchestrator, AiMode::FullAccess);

    let answer = result(&provider, 0);
    assert!(!answer.is_error, "{}", answer.content);
    let words = words(summary(&end)[0].patch.as_ref().unwrap());
    assert!(words[0].contains(" | Stift 2: Dicke (mm) | "), "{words:?}");
    let after = fs::read_to_string(project.path().join(pens)).unwrap();
    assert_eq!(before.lines().count(), after.lines().count());
    let changed: Vec<&str> = before
        .lines()
        .zip(after.lines())
        .filter(|(old, new)| old != new)
        .map(|(_, new)| new.trim())
        .collect();
    assert_eq!(changed.len(), 1, "{changed:?}");
    assert!(changed[0].contains("\"width\": 0.2,"), "{changed:?}");
}

#[test]
fn a_patch_outside_the_places_or_that_does_not_apply_is_refused_with_a_message() {
    let places = "Erlaubt sind project.json, storeys.json und Dateien unter objects/ und cad/";
    let cases = [
        ("AGENTS.md", places),
        ("schema/wall.json", places),
        ("id-counters.json", places),
        ("branch-codes.json", places),
        ("provenance/ai/x.jsonl", places),
        ("../project.json", places),
        ("C:/x.json", "Pfad „C:/x.json“ ist nicht erlaubt"),
        (
            "objects/wall-099/object.json",
            "Datei „objects/wall-099/object.json“ nicht gefunden",
        ),
    ];
    let mut calls: Vec<Value> = cases
        .iter()
        .map(|(path, _)| set(path, "/name", json!("x")))
        .collect();
    calls.push(patch(WALL, json!([{ "op": "remove", "path": "/missing" }])));
    let user_data = UserDataFolder::new();
    let (orchestrator, provider, project) = open(&user_data, &calls);
    let before = model(&project);

    run(&orchestrator, AiMode::FullAccess);

    let messages = cases
        .iter()
        .map(|(_, message)| *message)
        .chain(["/missing"]);
    for (index, message) in messages.enumerate() {
        let refused = result(&provider, index);
        assert!(refused.is_error, "{}", refused.content);
        assert!(refused.content.contains(message), "{}", refused.content);
    }
    assert_eq!(model(&project), before);
}

#[test]
fn a_patch_path_with_backslashes_is_the_file_with_slashes() {
    let user_data = UserDataFolder::new();
    let call = set(r"objects\wall-001\object.json", "/name", json!("Südwand"));
    let (orchestrator, provider, project) = open(&user_data, &[call]);

    let end = run(&orchestrator, AiMode::FullAccess);

    let answer = result(&provider, 0);
    assert!(!answer.is_error, "{}", answer.content);
    assert_eq!(summary(&end)[0].patch.as_ref().unwrap().file, WALL);
    assert_eq!(record(&project, WALL)["name"], json!("Südwand"));
}

/// What is no JSON Patch at all is no entry, as an unreadable change is none.
#[test]
fn a_call_that_is_no_json_patch_is_no_entry() {
    let user_data = UserDataFolder::new();
    let calls = [
        patch(WALL, json!([{ "op": "rename", "path": "/name" }])),
        json!({ "name": "propose_patch", "arguments": { "path": WALL } }),
    ];
    let (orchestrator, provider, project) = open(&user_data, &calls);

    let end = run(&orchestrator, AiMode::FullAccess);

    for index in 0..2 {
        let refused = result(&provider, index);
        assert!(refused.is_error);
        assert!(
            refused.content.starts_with("Der Patch ist nicht lesbar"),
            "{}",
            refused.content
        );
    }
    assert!(
        !end.lines
            .iter()
            .any(|line| matches!(line, AiChatLine::ChangeSet { .. }))
    );
    assert_eq!(logged(&project), Vec::<Value>::new());
}
