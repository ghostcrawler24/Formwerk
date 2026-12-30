//! The chain of hosts for the AI (#649, ADR 0022) at Seam B (ADR 0001): `overview` and
//! `read_component` name the hosts of a Subblock up to the topmost Block, a Storey the order
//! names holds the Subblocks of every level, and with `moveIntoBlock` the AI takes a Freiform
//! into a component or out of it. The preview marks the whole chain, an entry depends on what
//! creates one of its hosts, and a host locked for the AI takes nothing in.
//! The order goes to a scripted fake provider ([`ScriptedProvider`]), which keeps what it got.

use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

use ai_provider::{AiMessage, AiToolResult, ScriptedProvider};
use application_orchestrator::ai::{
    AiCancel, AiDecision, AiLockAnswer, AiMode, AiOpenSet, AiOrder, AiOrderStatus, AiProposed,
    run_ai_order,
};
use application_orchestrator::{AiAccess, ChangeStatus, Orchestrator};
use serde_json::{Value, json};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, fixture_project,
    orchestrator_with, wall_from,
};

/// `freeform-002` in `freeform-001` in `window-001` in `wall-001`.
const NESTED: &str = "valid-wall-nested-subblocks";
/// The same with `freeform-001` standing alone, `freeform-002` still in it.
const ALONE: &str = "ai-example-projects/freiform-und-fenster";
/// `window-001` with its frame promoted as `part-001`.
const PROMOTED: &str = "valid-part";

/// Writes the records in `folder` the way Formwerk does. The fixtures keep short lists on one
/// line, and a change that is taken back would still leave that difference.
fn write_as_formwerk_does(folder: &Path) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            write_as_formwerk_does(&path);
        } else {
            let record: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
            let text = serde_json::to_string_pretty(&record).unwrap();
            fs::write(&path, format!("{text}\n")).unwrap();
        }
    }
}

/// The project `fixture`, opened, whose only AI provider makes `calls` (name and arguments of
/// a tool each) in one round and then answers.
fn open_with(
    user_data: &UserDataFolder,
    fixture: &str,
    calls: &[(&str, Value)],
) -> (Mutex<Orchestrator>, ProjectFixture, Arc<ScriptedProvider>) {
    let calls: Vec<Value> = calls
        .iter()
        .map(|(name, arguments)| json!({ "name": name, "arguments": arguments }))
        .collect();
    let script = json!([{ "toolCalls": calls }, { "text": "Fertig." }]).to_string();
    let provider = Arc::new(ScriptedProvider::from_json(&script).unwrap());
    let project = fixture_project(fixture);
    write_as_formwerk_does(&project.path().join("objects"));
    let mut orchestrator = orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator.add_ai_provider("fake", "Fake", provider.clone());
    (Mutex::new(orchestrator), project, provider)
}

/// Runs the order `text` in `mode` to its answer and gives the results of its calls.
fn order(
    orchestrator: &Mutex<Orchestrator>,
    provider: &ScriptedProvider,
    mode: AiMode,
    text: &str,
) -> Vec<AiToolResult> {
    let order = AiOrder {
        max_rounds: None,
        text: text.to_string(),
        mode,
        provider: None,
        model: None,
    };
    let end = run_ai_order(orchestrator, &order, &AiCancel::new());
    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    match provider.requests()[1].messages.last() {
        Some(AiMessage::ToolResults { results }) => results.clone(),
        other => panic!("the last message should hold tool results, is {other:?}"),
    }
}

/// The results of `calls`, read in Ask Mode on the project `fixture`.
fn read(fixture: &str, calls: &[(&str, Value)]) -> Vec<AiToolResult> {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project, provider) = open_with(&user_data, fixture, calls);
    order(&orchestrator, &provider, AiMode::Ask, "Was sitzt worin?")
}

/// (ID, `hostChain`) of the components `entries` of the overview and of their `subblocks`, at
/// any depth, sorted.
fn chains(entries: &Value) -> Vec<(String, Value)> {
    let mut chains: Vec<(String, Value)> = Vec::new();
    for entry in entries.as_array().into_iter().flatten() {
        chains.push((
            entry["id"].as_str().unwrap().to_string(),
            entry["hostChain"].clone(),
        ));
        chains.extend(self::chains(&entry["subblocks"]));
    }
    chains.sort_by(|a, b| a.0.cmp(&b.0));
    chains
}

/// The chains of the overview of the project `fixture`.
fn overview_chains(fixture: &str) -> Vec<(String, Value)> {
    let results = read(fixture, &[("overview", json!({}))]);
    let overview: Value = serde_json::from_str(&results[0].content).unwrap();
    chains(&overview["components"])
}

fn chain(id: &str, hosts: Value) -> (String, Value) {
    (id.to_string(), hosts)
}

/// „Änderung vorschlagen“ of `change`.
fn propose(change: Value) -> (&'static str, Value) {
    ("propose_change", json!({ "change": change }))
}

fn into_block(id: &str, host: Option<&str>) -> (&'static str, Value) {
    propose(json!({ "type": "moveIntoBlock", "entityIds": [id], "hostRef": host }))
}

fn open_set(orchestrator: &Mutex<Orchestrator>) -> AiOpenSet {
    let set = orchestrator.lock().unwrap().ai_open_set();
    set.expect("the set is open")
}

/// The components the meshes of the preview mark, each once, sorted.
fn marked(set: &AiOpenSet) -> Vec<(&str, AiProposed)> {
    let mut marked: Vec<(&str, AiProposed)> = Vec::new();
    for mesh in &set.preview.all_storeys_scene.meshes {
        let entry = (mesh.entity_id.as_str(), mesh.proposed.expect("marked"));
        if !marked.contains(&entry) {
            marked.push(entry);
        }
    }
    marked.sort_by_key(|(id, _)| *id);
    marked
}

#[test]
fn the_overview_names_the_hosts_of_a_subblock_up_to_the_topmost_block_and_none_of_a_block() {
    assert_eq!(
        overview_chains(NESTED),
        [
            chain("freeform-001", json!(["window-001", "wall-001"])),
            chain(
                "freeform-002",
                json!(["freeform-001", "window-001", "wall-001"])
            ),
            chain("wall-001", Value::Null),
            chain("window-001", json!(["wall-001"])),
        ]
    );
}

/// `freeform-001` and `freeform-002` sit in each other, `freeform-003` in the first, and
/// `freeform-004` in itself.
#[test]
fn in_a_circle_of_hosts_every_component_stays_and_its_chain_names_each_other_host_once() {
    assert_eq!(
        overview_chains("invalid-host-cycle"),
        [
            chain("freeform-001", json!(["freeform-002"])),
            chain("freeform-002", json!(["freeform-001"])),
            chain("freeform-003", json!(["freeform-001", "freeform-002"])),
            chain("freeform-004", Value::Null),
            chain("wall-001", Value::Null),
        ]
    );
}

#[test]
fn read_component_names_the_chain_of_a_subblock() {
    let results = read(
        NESTED,
        &[
            ("read_component", json!({ "id": "freeform-002" })),
            ("read_component", json!({ "id": "wall-001" })),
        ],
    );

    let [subblock, block] =
        [0, 1].map(|index| -> Value { serde_json::from_str(&results[index].content).unwrap() });
    assert_eq!(
        subblock["hostChain"],
        json!(["freeform-001", "window-001", "wall-001"])
    );
    assert!(block.get("hostChain").is_none(), "{block}");
}

/// A Subblock has no Storey of its own: it belongs to that of its topmost Block.
#[test]
fn a_storey_named_in_the_order_holds_the_subblocks_of_every_level() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project, provider) =
        open_with(&user_data, NESTED, &[("overview", json!({}))]);

    order(
        &orchestrator,
        &provider,
        AiMode::Ask,
        "Was steht auf #storey-ground?",
    );

    let context = &provider.requests()[0].system;
    let (_, details) = context.split_once("Referenziert").expect("the details");
    let details = details.split_once(":\n").unwrap().1;
    let details: Value = serde_json::from_str(details).unwrap();
    let mut components: Vec<&str> = details["storeys"][0]["components"]
        .as_array()
        .unwrap()
        .iter()
        .map(|id| id.as_str().unwrap())
        .collect();
    components.sort_unstable();
    assert_eq!(
        components,
        ["freeform-001", "freeform-002", "wall-001", "window-001"]
    );
}

#[test]
fn the_tools_say_where_the_file_of_a_subblock_lies_and_what_the_chain_is() {
    let user_data = UserDataFolder::new();
    let path = "objects/wall-001/freeform-002.json";
    let (orchestrator, _project, provider) = open_with(
        &user_data,
        NESTED,
        &[("read_project_file", json!({ "path": path }))],
    );

    let results = order(&orchestrator, &provider, AiMode::Ask, "Lies den Haken.");

    assert!(!results[0].is_error, "{}", results[0].content);
    let request = &provider.requests()[0];
    let description = |name: &str| {
        let tool = request.tools.iter().find(|tool| tool.name == name);
        &tool.unwrap().description
    };
    let file = description("read_project_file");
    assert!(file.contains("im Ordner seines obersten Blocks"), "{file}");
    assert!(!file.contains("Ordner seines Hosts"), "{file}");
    assert!(description("read_component").contains("hostChain"));
    let (rules, _) = request.system.split_once("Übersicht des Modells").unwrap();
    assert!(rules.contains("hostChain"), "{rules}");
}

#[test]
fn describe_type_explains_block_subblock_host_ref_and_the_command() {
    let names = [
        "Block",
        "Subblock",
        "hostRef",
        "moveIntoBlock",
        "freeform",
        "genericObject",
    ];
    let calls = names.map(|name| ("describe_type", json!({ "name": name })));

    let results = read(NESTED, &calls);

    let expected: [&[&str]; 6] = [
        &["steht", "Subblocks"],
        &["Host", "obersten Blocks"],
        &["hostCycle", "moveIntoBlock"],
        &["Aus Block lösen", "hostRef", "Blocked when"],
        &["moveIntoBlock"],
        &["moveIntoBlock"],
    ];
    for ((name, result), texts) in names.iter().zip(&results).zip(expected) {
        for text in texts {
            assert!(
                result.content.contains(text),
                "{name} should say {text}: {}",
                result.content
            );
        }
    }
}

#[test]
fn a_freeform_goes_into_a_window_with_the_window_and_its_wall_marked_in_the_preview() {
    let user_data = UserDataFolder::new();
    let calls = [into_block("freeform-001", Some("window-001"))];
    let (orchestrator, project, provider) = open_with(&user_data, ALONE, &calls);

    order(
        &orchestrator,
        &provider,
        AiMode::Approval,
        "Den Trog ins Fenster",
    );

    let set = open_set(&orchestrator);
    assert_eq!(set.entries[0].title, "In Block aufnehmen");
    assert_eq!(
        marked(&set),
        [
            ("wall-001", AiProposed::Updated),
            ("window-001", AiProposed::Updated),
        ]
    );
    let accepted = orchestrator
        .lock()
        .unwrap()
        .decide_ai_entries(&[1], AiDecision::Accept)
        .unwrap();
    assert_eq!(accepted.status, ChangeStatus::Accepted);
    for id in ["freeform-001", "freeform-002"] {
        let path = format!("objects/wall-001/{id}.json");
        assert!(project.path().join(&path).exists(), "{path}");
    }
}

/// (path, label, before, after) of the parameters of the first change of the first entry.
fn shown_parameters(set: &AiOpenSet) -> Vec<(String, Option<String>, Value, Value)> {
    set.entries[0].changes[0]
        .parameters
        .iter()
        .map(|parameter| {
            let shown = serde_json::to_value(parameter).unwrap();
            (
                parameter.path.clone(),
                parameter.label.clone(),
                shown["before"]["value"].clone(),
                shown["after"]["value"].clone(),
            )
        })
        .collect()
}

/// The user sees in the proposal where the Freiform comes from and where it goes (#612), each
/// field by its name.
#[test]
fn a_proposed_move_into_a_block_shows_the_old_and_the_new_place_by_name() {
    let user_data = UserDataFolder::new();
    let calls = [into_block("freeform-001", Some("window-001"))];
    let (orchestrator, _project, provider) = open_with(&user_data, ALONE, &calls);
    order(&orchestrator, &provider, AiMode::Approval, "Ins Fenster");

    let parameters = shown_parameters(&open_set(&orchestrator));
    let find = |path: &str| {
        parameters
            .iter()
            .find(|(of, ..)| of == path)
            .unwrap_or_else(|| panic!("{path}: {parameters:?}"))
    };
    let (_, label, before, after) = find("references.hostRef");
    assert_eq!(label.as_deref(), Some("Host"));
    assert_eq!((before, after), (&Value::Null, &json!("window-001")));
    let (_, label, before, after) = find("references.baseStorey");
    assert_eq!(label.as_deref(), Some("Geschoss"));
    assert_eq!((before, after), (&json!("storey-ground"), &Value::Null));
    let (_, label, before, after) = find("role");
    assert_eq!(label.as_deref(), Some("Rolle"));
    assert_eq!((before, after), (&json!("block"), &json!("subblock")));
    for (path, label, ..) in &parameters {
        assert!(label.is_some(), "{path} has no name");
    }
}

/// So it does for a promoted detail (#643), whose values the settings of its window change too.
#[test]
fn a_proposed_change_of_a_promoted_detail_shows_its_old_and_its_new_value_by_name() {
    let user_data = UserDataFolder::new();
    let calls = [propose(json!({
        "type": "changeObjectParameters",
        "entityIds": ["part-001"],
        "settings": [{ "key": "frame.width", "value": 0.12 }]
    }))];
    let (orchestrator, _project, provider) = open_with(&user_data, PROMOTED, &calls);
    order(&orchestrator, &provider, AiMode::Approval, "Rahmen breiter");

    let set = open_set(&orchestrator);
    assert_eq!(set.entries[0].changes[0].entity_id, "part-001");
    let parameters = shown_parameters(&set);
    let [(path, label, before, after)] = parameters.as_slice() else {
        panic!("{parameters:?}");
    };
    assert_eq!(path, "parameters.frame.width");
    assert_eq!(label.as_deref(), Some("Ansichtsbreite"));
    assert!(before.is_number(), "{before}");
    assert_eq!(after, &json!(0.12));
}

/// The chain it leaves is marked as well: the wall may look different without it.
#[test]
fn a_freeform_that_comes_out_marks_the_chain_it_leaves() {
    let user_data = UserDataFolder::new();
    let calls = [into_block("freeform-002", None)];
    let (orchestrator, _project, provider) = open_with(&user_data, NESTED, &calls);

    order(&orchestrator, &provider, AiMode::Approval, "Haken weg");

    let set = open_set(&orchestrator);
    assert_eq!(set.entries[0].title, "Aus Block lösen");
    assert_eq!(
        marked(&set),
        [
            ("wall-001", AiProposed::Updated),
            ("window-001", AiProposed::Updated),
        ]
    );
}

/// The Freiform goes into a new window of a new wall and out again: its first entry needs both
/// new hosts, also after the last entry, when it sits in neither.
#[test]
fn an_entry_depends_on_the_entries_that_create_one_of_its_hosts_at_any_level() {
    let user_data = UserDataFolder::new();
    let wall = json!({
        "type": "createWall",
        "baseStorey": "storey-ground",
        "start": [0.0, 5.0],
        "end": [4.0, 5.0],
        "parameters": [
            { "key": "height", "value": 2.8 },
            { "key": "thickness", "value": 0.24 },
        ],
    });
    let window = json!({
        "type": "createWindow",
        "hostRef": "wall-002",
        "distance": 2.0,
        "anchor": "center",
        "exteriorSide": "left",
        "parameters": [
            { "key": "width", "value": 1.0 },
            { "key": "height", "value": 1.2 },
        ],
    });
    let calls = [
        propose(wall),
        propose(window),
        into_block("freeform-001", Some("window-002")),
        into_block("freeform-001", None),
    ];
    let (orchestrator, _project, provider) = open_with(&user_data, ALONE, &calls);

    let results = order(&orchestrator, &provider, AiMode::Approval, "Neue Wand");

    for result in &results {
        assert!(!result.is_error, "{}", result.content);
    }
    let depends_on: Vec<Vec<u32>> = open_set(&orchestrator)
        .entries
        .iter()
        .map(|entry| entry.depends_on.clone())
        .collect();
    assert_eq!(depends_on, [vec![], vec![1], vec![1, 2], vec![3]]);
}

/// `window-001` into the wall `host`, its centre at 2 m as before.
fn rehost_window(host: &str) -> (&'static str, Value) {
    propose(json!({
        "type": "rehostOpening",
        "entityId": "window-001",
        "hostRef": host,
        "centerDistance": 2.0,
    }))
}

/// Those of `files` that hold components; the Provenance Log names every decision.
fn objects(files: Vec<(String, String)>) -> Vec<(String, String)> {
    files
        .into_iter()
        .filter(|(path, _)| path.starts_with("objects/"))
        .collect()
}

/// Two entries that change the host of the same component build on each other: the second alone
/// would take out what sits in nothing, change nothing or be taken back by the first later.
#[test]
fn an_entry_that_changes_a_host_again_needs_the_one_before() {
    let into = |host: &str| into_block("freeform-001", Some(host));
    let out = || into_block("freeform-001", None);
    let cases = [
        ("in, out", ALONE, [into("window-001"), out()], None),
        (
            "in, in",
            ALONE,
            [into("wall-001"), into("wall-002")],
            Some("objects/wall-002/freeform-001.json"),
        ),
        ("out, back", NESTED, [out(), into("window-001")], None),
        (
            "rehosted, back",
            NESTED,
            [rehost_window("wall-002"), rehost_window("wall-001")],
            None,
        ),
    ];
    for (case, fixture, calls, moved_to) in cases {
        let user_data = UserDataFolder::new();
        let (orchestrator, project, provider) = open_with(&user_data, fixture, &calls);
        assert_accepted(
            &orchestrator
                .lock()
                .unwrap()
                .create_wall(&wall_from([0.0, 3.0], [4.0, 3.0]))
                .unwrap(),
        );
        let before = project.files();

        let results = order(&orchestrator, &provider, AiMode::Approval, "Zwei Schritte");

        for result in &results {
            assert!(!result.is_error, "{case}: {}", result.content);
        }
        let entries: Vec<(bool, Vec<u32>)> = open_set(&orchestrator)
            .entries
            .iter()
            .map(|entry| (entry.acceptable, entry.depends_on.clone()))
            .collect();
        assert_eq!(entries, [(true, vec![]), (false, vec![1])], "{case}");

        let accept = |numbers: &[u32]| {
            let mut orchestrator = orchestrator.lock().unwrap();
            orchestrator
                .decide_ai_entries(numbers, AiDecision::Accept)
                .unwrap()
        };
        let refused = accept(&[2]);

        assert_eq!(refused.status, ChangeStatus::Blocked, "{case}");
        assert_eq!(
            refused.message.as_deref(),
            Some("Eintrag 2 ist noch nicht annehmbar: erst über Eintrag 1 entscheiden."),
            "{case}"
        );
        assert_eq!(project.files(), before, "{case}");
        assert_eq!(
            refused.state.undo.as_deref(),
            Some("Wand anlegen"),
            "{case}"
        );

        let accepted = accept(&[1, 2]);

        // Together they are one Undo Step, or none where the second takes the first back.
        assert_accepted(&accepted);
        let step = match moved_to {
            Some(path) => {
                assert!(project.path().join(path).exists(), "{case}: {path}");
                "KI: Zwei Schritte"
            }
            None => {
                assert_eq!(objects(project.files()), objects(before), "{case}");
                "Wand anlegen"
            }
        };
        assert_eq!(accepted.state.undo.as_deref(), Some(step), "{case}");
    }
}

/// What does not change the host again stands on its own.
#[test]
fn another_change_of_a_component_does_not_need_the_entry_that_changed_its_host() {
    let user_data = UserDataFolder::new();
    let calls = [
        into_block("freeform-001", Some("window-001")),
        propose(json!({
            "type": "changeObjectParameters",
            "entityIds": ["freeform-001"],
            "settings": [{ "key": "description", "value": "Mit Kräutern" }],
        })),
    ];
    let (orchestrator, _project, provider) = open_with(&user_data, ALONE, &calls);

    order(&orchestrator, &provider, AiMode::Approval, "Kräuter");

    assert!(open_set(&orchestrator).entries[1].depends_on.is_empty());
}

/// The file of the wall does not change, but the lock holds for it. The AI gets no replacement,
/// the user the question about the wall.
#[test]
fn a_host_locked_for_the_ai_takes_nothing_in_until_the_user_allows_it() {
    let user_data = UserDataFolder::new();
    let calls = [into_block("freeform-001", Some("wall-001"))];
    let (orchestrator, _project, provider) = open_with(&user_data, ALONE, &calls);
    orchestrator
        .lock()
        .unwrap()
        .change_ai_access(&["wall-001".to_string()], AiAccess::Locked)
        .unwrap();

    let results = order(&orchestrator, &provider, AiMode::Approval, "In die Wand");

    assert!(results[0].is_error);
    let answer = &results[0].content;
    assert!(
        answer.contains("Die Wand wall-001 ist für die KI gesperrt")
            && answer.contains("der Nutzer entscheidet"),
        "{answer}"
    );
    let set = open_set(&orchestrator);
    let question = set.entries[0].question.as_ref().expect("a question");
    assert_eq!(question.entity_ids, ["wall-001"]);

    let answered = orchestrator
        .lock()
        .unwrap()
        .answer_ai_lock(1, AiLockAnswer::AllowOnce)
        .unwrap();

    assert_eq!(answered.status, ChangeStatus::Accepted);
    assert!(open_set(&orchestrator).entries[0].acceptable);
}
