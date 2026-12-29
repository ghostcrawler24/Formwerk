//! Die KI liest ihre eigenen Vorschläge (#564) at Seam B (ADR 0001): after a valid entry of
//! the AI Change Set the reading tools of the order give the project with it, the state the
//! next entry is checked on, and say that it is proposed and not applied. Reading changes
//! neither the project nor the set; without a valid entry the answers are those of the open
//! project.

use std::sync::{Arc, Mutex};

use ai_provider::{AiMessage, AiToolResult, ScriptedProvider};
use application_orchestrator::Orchestrator;
use application_orchestrator::ai::{
    AiCancel, AiChatLine, AiEntryStatus, AiMode, AiOrder, AiOrderEnd, AiOrderStatus, run_ai_order,
};
use serde_json::{Value, json};

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, folder_contents, orchestrator_with};

/// The project of the Testaufträge: walls only, `wall-005` is locked for the AI.
const TASKS: &str = "ai-tasks/project";
/// A room whose `window-001` and `window-002` have the type `window-type-001`.
const ROOM_WITH_OPENINGS: &str = "ai-example-projects/raum-mit-oeffnungen";
const SLAB_FILE: &str = "objects/slab-001/object.json";

/// What an order of the scripted AI gave.
struct Ran {
    end: AiOrderEnd,
    provider: Arc<ScriptedProvider>,
    orchestrator: Mutex<Orchestrator>,
    project: ProjectFixture,
    /// The files of the project before the order.
    before: Vec<(String, Vec<u8>)>,
    _user_data: UserDataFolder,
}

impl Ran {
    /// The result of the call `index`.
    fn result(&self, index: usize) -> AiToolResult {
        match self.provider.requests()[index + 1].messages.last() {
            Some(AiMessage::ToolResults { results }) => results[0].clone(),
            other => panic!("the last message should hold tool results, is {other:?}"),
        }
    }

    /// The answer of the call `index` that read a state with proposals: what stands after the
    /// line that says so.
    fn proposed(&self, index: usize) -> String {
        let result = self.result(index);
        assert!(!result.is_error, "{}", result.content);
        let (line, content) = result.content.split_once('\n').expect("a line before");
        assert!(line.starts_with("Stand mit "), "{line}");
        assert!(
            line.contains("vorgeschlagen, noch nicht angewendet"),
            "{line}"
        );
        content.to_string()
    }

    fn proposed_json(&self, index: usize) -> Value {
        serde_json::from_str(&self.proposed(index)).expect("JSON after the line")
    }

    /// The answer of the call `index` that read the open project: JSON without a line before.
    fn open_json(&self, index: usize) -> Value {
        let result = self.result(index);
        assert!(!result.is_error, "{}", result.content);
        serde_json::from_str(&result.content)
            .unwrap_or_else(|error| panic!("{error}: {}", result.content))
    }

    /// The project is as before the order, with no Undo Step.
    fn assert_unchanged(&self) {
        assert_eq!(folder_contents(self.project.path()), self.before);
        let state = self.orchestrator.lock().unwrap().project_state().unwrap();
        assert_eq!((state.undo, state.redo), (None, None));
    }
}

/// Runs an order in `mode` on `fixture` whose AI makes a call of `calls` per round and then
/// answers.
fn run(fixture: &str, mode: AiMode, calls: &[Value]) -> Ran {
    let mut answers: Vec<Value> = calls
        .iter()
        .map(|call| json!({ "toolCalls": [call] }))
        .collect();
    answers.push(json!({ "text": "Fertig." }));
    let script = Value::Array(answers).to_string();
    let provider = Arc::new(ScriptedProvider::from_json(&script).unwrap());
    let user_data = UserDataFolder::new();
    let project = support::fixture_project(fixture);
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator.add_ai_provider("fake", "Fake", provider.clone());
    let orchestrator = Mutex::new(orchestrator);
    let before = folder_contents(project.path());
    let order = AiOrder {
        max_rounds: Some(20),
        text: "Mach das.".to_string(),
        mode,
        provider: None,
        model: None,
    };
    let end = run_ai_order(&orchestrator, &order, &AiCancel::new());
    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    Ran {
        end,
        provider,
        orchestrator,
        project,
        before,
        _user_data: user_data,
    }
}

fn call(name: &str, arguments: Value) -> Value {
    json!({ "name": name, "arguments": arguments })
}

fn propose(change: Value) -> Value {
    call("propose_change", json!({ "change": change }))
}

fn read(id: &str) -> Value {
    call("read_component", json!({ "id": id }))
}

fn read_file(path: &str) -> Value {
    call("read_project_file", json!({ "path": path }))
}

fn select(criteria: Value) -> Value {
    call("select_by_criteria", json!({ "criteria": criteria }))
}

/// „Decke anlegen“ over the room of the outer walls, 0.2 m thick, its top at 3 m.
fn new_slab() -> Value {
    propose(json!({
        "type": "createSlab",
        "baseStorey": "storey-ground",
        "outline": [
            { "point": [0.0, 0.0], "bulge": 0 },
            { "point": [8.0, 0.0], "bulge": 0 },
            { "point": [8.0, 6.0], "bulge": 0 },
            { "point": [0.0, 6.0], "bulge": 0 }
        ],
        "parameters": [
            { "key": "thickness", "value": 0.2 },
            { "key": "baseOffset", "value": 3.0 }
        ]
    }))
}

/// „Einstellungen ändern“ of the component `id`.
fn change(id: &str, settings: &[(&str, Value)]) -> Value {
    let settings: Vec<Value> = settings
        .iter()
        .map(|(key, value)| json!({ "key": key, "value": value }))
        .collect();
    propose(json!({
        "type": "changeObjectParameters", "entityIds": [id], "settings": settings
    }))
}

#[test]
fn a_proposed_slab_is_read_with_all_its_parameters_and_then_with_the_new_values() {
    let ran = run(
        TASKS,
        AiMode::Approval,
        &[
            new_slab(),
            read("slab-001"),
            change(
                "slab-001",
                &[
                    ("sideSurfaces.top", json!("surface-wood")),
                    ("sideSurfaces.bottom", json!("surface-plaster")),
                    ("cutContourPen", json!(3)),
                ],
            ),
            read("slab-001"),
        ],
    );

    let slab = ran.proposed_json(1);
    assert_eq!(
        (&slab["id"], &slab["type"]),
        (&json!("slab-001"), &json!("slab"))
    );
    let parameters = slab["parameters"].as_object().unwrap();
    assert_eq!(parameters["thickness"], 0.2);
    assert_eq!(parameters["baseOffset"], 3.0);
    for key in [
        "surface",
        "sideSurfaces.top",
        "sideSurfaces.bottom",
        "sideSurfaces.edge",
        "cutContourPen",
    ] {
        assert!(parameters.contains_key(key), "{key}: {slab}");
    }
    assert_eq!(parameters["sideSurfaces.top"], Value::Null, "{slab}");

    // The Kennwerte of the overview that are no parameter: its top is at 3 m, it is 0.2 m thick.
    let key_values = slab["keyValues"].as_object().unwrap();
    assert_eq!(
        (&key_values["top"], &key_values["bottom"]),
        (&json!(3.0), &json!(2.8))
    );
    for key in key_values.keys() {
        assert!(!parameters.contains_key(key), "{key} stands twice: {slab}");
    }

    let slab = ran.proposed_json(3);
    let parameters = &slab["parameters"];
    assert_eq!(parameters["sideSurfaces.top"], "surface-wood", "{slab}");
    assert_eq!(
        parameters["sideSurfaces.bottom"], "surface-plaster",
        "{slab}"
    );
    assert_eq!(parameters["cutContourPen"], 3.0, "{slab}");

    // Reading left the two entries as they are, and nothing is applied.
    ran.assert_unchanged();
    let set = ran.orchestrator.lock().unwrap().ai_open_set().unwrap();
    let statuses: Vec<AiEntryStatus> = set.entries.iter().map(|entry| entry.status).collect();
    assert_eq!(statuses, [AiEntryStatus::Open, AiEntryStatus::Open]);
}

#[test]
fn overview_and_files_show_the_proposals_and_a_patch_fits_what_was_read() {
    for mode in [AiMode::Approval, AiMode::FullAccess] {
        let ran = run(
            TASKS,
            mode,
            &[
                new_slab(),
                call("overview", json!({})),
                read_file(SLAB_FILE),
                call(
                    "propose_patch",
                    json!({
                        "path": SLAB_FILE,
                        "patch": [
                            { "op": "test", "path": "/id", "value": "slab-001" },
                            { "op": "add", "path": "/name", "value": "Dachdecke" }
                        ]
                    }),
                ),
                read_file(SLAB_FILE),
            ],
        );

        let overview = ran.proposed_json(1);
        let slab = overview["components"]
            .as_array()
            .unwrap()
            .iter()
            .find(|component| component["id"] == "slab-001")
            .unwrap_or_else(|| panic!("{mode:?}: no slab in {overview}"))
            .clone();
        assert_eq!(slab["keyValues"]["top"], 3.0, "{mode:?}");
        assert_eq!(slab["keyValues"]["bottom"], 2.8, "{mode:?}");
        assert_eq!(ran.proposed_json(2)["parameters"]["baseOffset"], 3.0);
        let patched = ran.result(3);
        assert!(!patched.is_error, "{mode:?}: {}", patched.content);
        assert_eq!(ran.proposed_json(4)["name"], "Dachdecke", "{mode:?}");

        if mode == AiMode::FullAccess {
            // What was read is what the project then has.
            assert!(ran.end.changed);
            let written = std::fs::read_to_string(ran.project.path().join(SLAB_FILE)).unwrap();
            assert_eq!(
                serde_json::from_str::<Value>(&written).unwrap(),
                ran.proposed_json(4)
            );
        } else {
            ran.assert_unchanged();
        }
    }
}

#[test]
fn invalid_and_locked_entries_do_not_count_until_a_valid_replacement() {
    let mut replacement = change("wall-001", &[("height", json!(3.0))]);
    replacement["arguments"]["replaces"] = json!(1);
    let ran = run(
        TASKS,
        AiMode::Approval,
        &[
            change("wall-001", &[("height", json!(-1.0))]),
            read("wall-001"),
            // wall-005 is locked for the AI.
            change("wall-005", &[("height", json!(3.0))]),
            read("wall-005"),
            replacement,
            read("wall-001"),
            read("wall-005"),
        ],
    );

    assert!(ran.result(0).is_error);
    assert_eq!(ran.open_json(1)["parameters"]["height"], 2.8);
    assert!(ran.result(2).is_error);
    assert_eq!(ran.open_json(3)["parameters"]["height"], 2.8);
    assert!(!ran.result(4).is_error, "{}", ran.result(4).content);
    assert_eq!(ran.proposed_json(5)["parameters"]["height"], 3.0);
    assert_eq!(ran.proposed_json(6)["parameters"]["height"], 2.8);
    // Only the one valid entry counts in the line.
    let line = ran.result(5).content;
    assert!(
        line.starts_with("Stand mit deinem gültigen Eintrag: "),
        "{line}"
    );
    ran.assert_unchanged();
}

#[test]
fn a_component_or_file_a_proposal_deletes_is_named_as_deleted_by_it() {
    let ran = run(
        TASKS,
        AiMode::Approval,
        &[
            propose(json!({ "type": "deleteObjects", "entityIds": ["wall-006"] })),
            read("wall-006"),
            read_file("objects/wall-006/object.json"),
            read("wall-099"),
        ],
    );

    assert!(!ran.result(0).is_error, "{}", ran.result(0).content);
    for index in [1, 2] {
        let result = ran.result(index);
        assert!(result.is_error, "{}", result.content);
        assert!(
            result.content.contains("dein Vorschlag löscht"),
            "{}",
            result.content
        );
    }
    let unknown = ran.result(3);
    assert!(unknown.is_error);
    assert!(!unknown.content.contains("löscht"), "{}", unknown.content);
    ran.assert_unchanged();
}

#[test]
fn a_selection_marks_only_what_the_project_has_and_names_the_hits_that_are_only_proposed() {
    let slabs = json!([{ "field": "type", "operator": "is", "value": "slab" }]);
    let high = json!([{ "field": "height", "operator": "is", "value": 3.0 }]);
    let ran = run(
        TASKS,
        AiMode::Approval,
        &[
            new_slab(),
            select(slabs),
            change("wall-001", &[("height", json!(3.0))]),
            select(high),
        ],
    );

    let selected = ran.proposed_json(1);
    assert_eq!(selected["count"], 0, "{selected}");
    assert_eq!(selected["ids"], json!([]), "{selected}");
    assert_eq!(selected["proposed"], json!(["slab-001"]), "{selected}");
    assert!(
        selected["note"]
            .as_str()
            .is_some_and(|note| note.contains("nicht markiert")),
        "{selected}"
    );
    assert!(
        ran.end.lines.contains(&AiChatLine::System {
            ok: true,
            text: "0 Bauteile ausgewählt (1 Treffer nur vorgeschlagen)".to_string(),
        }),
        "{:?}",
        ran.end.lines
    );
    // A wall of the project counts with its proposed height.
    let selected = ran.proposed_json(3);
    assert_eq!(selected["ids"], json!(["wall-001"]), "{selected}");
    assert!(selected.get("proposed").is_none(), "{selected}");
    assert_eq!(ran.end.select, ["wall-001"]);
    ran.assert_unchanged();
}

#[test]
fn a_window_with_a_type_is_read_with_the_values_the_proposal_overrides() {
    let ran = run(
        ROOM_WITH_OPENINGS,
        AiMode::Approval,
        &[
            read("window-002"),
            change("window-002", &[("frame.depth", json!(0.06))]),
            read("window-002"),
        ],
    );

    assert_eq!(ran.open_json(0)["overridden"], json!([]));
    let window = ran.proposed_json(2);
    assert_eq!(window["parameters"]["frame.depth"], 0.06, "{window}");
    assert_eq!(window["overridden"], json!(["frame.depth"]), "{window}");
    let from_type = window["fromType"].as_array().unwrap();
    assert!(from_type.contains(&json!("frame.width")), "{window}");
    assert!(!from_type.contains(&json!("frame.depth")), "{window}");
}

#[test]
fn the_rules_of_the_changing_modes_say_that_reading_shows_the_proposals() {
    for (mode, said) in [
        (AiMode::Ask, false),
        (AiMode::Approval, true),
        (AiMode::FullAccess, true),
    ] {
        let ran = run(TASKS, mode, &[]);
        let system = ran.provider.requests()[0].system.clone();
        assert_eq!(
            system
                .contains("zeigen die lesenden Werkzeuge den Stand mit deinen gültigen Einträgen"),
            said,
            "{mode:?}: {system}"
        );
    }
}
