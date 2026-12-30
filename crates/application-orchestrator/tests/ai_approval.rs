//! Approval Mode: AI Change Set mit Vorschau (#223) at Seam B (ADR 0001): the AI proposes
//! changes with `propose_change` to a scripted fake provider's script
//! ([`ScriptedProvider`]); the orchestrator keeps the AI Change Set of the order open
//! instead of applying it, with a preview of its valid entries marked `proposed`. The user
//! accepts (one Undo Step „KI: <Auftrag gekürzt>“ per decision) or rejects each entry; an
//! entry whose dependency is still open is not acceptable, and rejecting rejects those that
//! depend on it. A change of the user checks the set again; opening a project discards it.

use std::path::Path;
use std::sync::{Arc, Mutex};

use ai_provider::ScriptedProvider;
use application_orchestrator::ai::{
    AiCancel, AiDecision, AiEntryStatus, AiMode, AiOpenSet, AiOrder, AiOrderStatus, AiProposed,
    run_ai_order,
};
use application_orchestrator::{
    AiAccess, ChangeOperation, ChangeStatus, Orchestrator, ParameterKind, ParameterState, Stage,
};

mod support;
use support::{
    FakeEngine, ProjectFixture, RemovalLock, UserDataFolder, folder_contents, orchestrator_with,
};

/// The fixture `valid-wall-hosted-opening` (wall-001 with a window) open in a new
/// orchestrator whose only AI provider plays `script`.
fn open_with(user_data: &UserDataFolder, script: &str) -> (Mutex<Orchestrator>, ProjectFixture) {
    let project = support::fixture_project("valid-wall-hosted-opening");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator.add_ai_provider(
        "fake",
        "Fake",
        Arc::new(ScriptedProvider::from_json(script).unwrap()),
    );
    (Mutex::new(orchestrator), project)
}

fn approval(text: &str) -> AiOrder {
    AiOrder {
        max_rounds: None,
        text: text.to_string(),
        mode: AiMode::Approval,
        provider: None,
        model: None,
    }
}

/// Runs the order `text` in Approval; it must come to an answer.
fn order(orchestrator: &Mutex<Orchestrator>, text: &str) {
    let end = run_ai_order(orchestrator, &approval(text), &AiCancel::new());
    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    assert!(!end.changed, "Approval changes nothing by itself");
}

/// The script of an AI that proposes `calls` in one round, then answers.
fn proposing(calls: &[String]) -> String {
    format!(
        r#"[ {{ "toolCalls": [{}] }}, {{ "text": "Vorschlag fertig." }} ]"#,
        calls.join(", ")
    )
}

/// „Änderung vorschlagen“ of a straight wall from `start` to `end` on the Storey „Ground
/// Storey“, as JSON for the script.
fn propose_wall(start: [f64; 2], end: [f64; 2]) -> String {
    format!(
        r#"{{ "name": "propose_change", "arguments": {{ "change": {{
            "type": "createWall", "baseStorey": "storey-ground",
            "start": [{}, {}], "end": [{}, {}],
            "parameters": [
                {{ "key": "height", "value": 2.8 }},
                {{ "key": "thickness", "value": 0.24 }}
            ]
        }} }} }}"#,
        start[0], start[1], end[0], end[1]
    )
}

/// „Änderung vorschlagen“: `wallId` gets the height `height`.
fn propose_height(wall_id: &str, height: f64) -> String {
    format!(
        r#"{{ "name": "propose_change", "arguments": {{ "change": {{
            "type": "changeObjectParameters", "entityIds": ["{wall_id}"],
            "settings": [ {{ "key": "height", "value": {height} }} ]
        }} }} }}"#
    )
}

/// „Änderung vorschlagen“: the component `id` gets the description `description` (#283).
fn propose_description(id: &str, description: &str) -> String {
    format!(
        r#"{{ "name": "propose_change", "arguments": {{ "change": {{
            "type": "changeObjectParameters", "entityIds": ["{id}"],
            "settings": [ {{ "key": "description", "value": "{description}" }} ]
        }} }} }}"#
    )
}

/// „Änderung vorschlagen“: `wallId` moves by `offset`.
fn propose_move(wall_id: &str, offset: [f64; 2]) -> String {
    format!(
        r#"{{ "name": "propose_change", "arguments": {{ "change": {{
            "type": "moveObjects", "entityIds": ["{wall_id}"],
            "offset": [{}, {}]
        }} }} }}"#,
        offset[0], offset[1]
    )
}

/// The IDs of the components in the folder `project`, by their records
/// `objects/<id>/object.json`.
fn objects(project: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(project.join("objects"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|folder| folder.join("object.json").is_file())
        .map(|folder| folder.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn open_set(orchestrator: &Mutex<Orchestrator>) -> Option<AiOpenSet> {
    orchestrator.lock().unwrap().ai_open_set()
}

/// The components the preview of `set` marks, with their mark, from the walls of the scenes
/// of its Storeys, in their order.
fn proposed_walls(set: &AiOpenSet) -> Vec<(String, AiProposed)> {
    set.preview
        .scenes
        .iter()
        .flat_map(|scene| &scene.walls)
        .map(|wall| (wall.entity_id.clone(), wall.proposed.expect("marked")))
        .collect()
}

/// The components the meshes of the preview of all Storeys mark, each once.
fn proposed_meshes(set: &AiOpenSet) -> Vec<(String, AiProposed)> {
    let mut marked: Vec<(String, AiProposed)> = Vec::new();
    for mesh in &set.preview.all_storeys_scene.meshes {
        let entry = (mesh.entity_id.clone(), mesh.proposed.expect("marked"));
        if !marked.contains(&entry) {
            marked.push(entry);
        }
    }
    marked
}

#[test]
fn of_two_proposed_walls_one_is_accepted_and_one_rejected() {
    let user_data = UserDataFolder::new();
    let (orchestrator, project) = open_with(
        &user_data,
        &proposing(&[
            propose_wall([0.0, 5.0], [4.0, 5.0]),
            propose_wall([0.0, 8.0], [4.0, 8.0]),
        ]),
    );
    let before = folder_contents(project.path());

    order(&orchestrator, "Lege zwei Wände an");

    assert_eq!(
        folder_contents(project.path()),
        before,
        "the proposals are no Working Changes"
    );
    let set = open_set(&orchestrator).expect("an open AI Change Set");
    assert_eq!(set.order, "Lege zwei Wände an");
    let entries: Vec<(u32, AiEntryStatus, bool)> = set
        .entries
        .iter()
        .map(|entry| (entry.number, entry.status, entry.acceptable))
        .collect();
    assert_eq!(
        entries,
        [
            (1, AiEntryStatus::Open, true),
            (2, AiEntryStatus::Open, true)
        ]
    );
    assert_eq!(set.entries[0].title, "Wand anlegen");
    assert_eq!(set.entries[0].changes[0].entity_id, "wall-002");
    assert_eq!(
        set.entries[0].changes[0].operation,
        ChangeOperation::Created
    );
    assert_eq!(
        proposed_walls(&set),
        [
            ("wall-002".to_string(), AiProposed::Created),
            ("wall-003".to_string(), AiProposed::Created),
        ]
    );
    assert_eq!(proposed_meshes(&set), proposed_walls(&set));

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
    assert_eq!(objects(project.path()), ["wall-001", "wall-002"]);
    assert_eq!(accepted.state.undo_steps, ["KI: Lege zwei Wände an"]);
    let set = open_set(&orchestrator).expect("entry 2 is still open");
    assert_eq!(
        set.entries
            .iter()
            .map(|entry| entry.number)
            .collect::<Vec<_>>(),
        [2]
    );
    assert_eq!(
        proposed_walls(&set),
        [("wall-003".to_string(), AiProposed::Created)]
    );

    let rejected = orchestrator
        .lock()
        .unwrap()
        .decide_ai_entries(&[2], AiDecision::Reject)
        .unwrap();
    assert_eq!(rejected.status, ChangeStatus::Accepted);
    assert_eq!(objects(project.path()), ["wall-001", "wall-002"]);
    assert_eq!(rejected.state.undo_steps, ["KI: Lege zwei Wände an"]);
    assert_eq!(open_set(&orchestrator), None, "every entry is decided");
}

#[test]
fn accepting_all_is_one_undo_step() {
    let user_data = UserDataFolder::new();
    let (orchestrator, project) = open_with(
        &user_data,
        &proposing(&[
            propose_wall([0.0, 5.0], [4.0, 5.0]),
            propose_wall([0.0, 8.0], [4.0, 8.0]),
        ]),
    );
    order(&orchestrator, "Lege zwei Wände an");

    let accepted = orchestrator
        .lock()
        .unwrap()
        .decide_ai_entries(&[1, 2], AiDecision::Accept)
        .unwrap();

    assert_eq!(accepted.status, ChangeStatus::Accepted);
    assert_eq!(
        objects(project.path()),
        ["wall-001", "wall-002", "wall-003"]
    );
    assert_eq!(accepted.state.undo_steps, ["KI: Lege zwei Wände an"]);
    assert_eq!(open_set(&orchestrator), None);
    orchestrator.lock().unwrap().undo().unwrap();
    assert_eq!(objects(project.path()), ["wall-001"]);
}

#[test]
fn an_entry_is_not_acceptable_while_its_host_entry_is_open_and_rejecting_the_host_rejects_it() {
    let user_data = UserDataFolder::new();
    let (orchestrator, project) = open_with(
        &user_data,
        &proposing(&[
            propose_wall([0.0, 5.0], [4.0, 5.0]),
            propose_height("wall-002", 3.2),
        ]),
    );
    order(&orchestrator, "Lege eine hohe Wand an");

    let set = open_set(&orchestrator).unwrap();
    let entries: Vec<(u32, bool, Vec<u32>)> = set
        .entries
        .iter()
        .map(|entry| (entry.number, entry.acceptable, entry.depends_on.clone()))
        .collect();
    assert_eq!(entries, [(1, true, vec![]), (2, false, vec![1])]);
    let before = folder_contents(project.path());

    let refused = orchestrator
        .lock()
        .unwrap()
        .decide_ai_entries(&[2], AiDecision::Accept)
        .unwrap();

    assert_eq!(refused.status, ChangeStatus::Blocked);
    assert_eq!(
        refused.message.as_deref(),
        Some("Eintrag 2 ist noch nicht annehmbar: erst über Eintrag 1 entscheiden.")
    );
    assert_eq!(folder_contents(project.path()), before);

    orchestrator
        .lock()
        .unwrap()
        .decide_ai_entries(&[1], AiDecision::Reject)
        .unwrap();

    assert_eq!(
        open_set(&orchestrator),
        None,
        "entry 2 was rejected with it"
    );
    // Rejecting changes no file of the model; the Provenance Log (#227) is the one new file.
    let mut after = folder_contents(project.path());
    after.retain(|(path, _)| !path.starts_with("provenance/ai/"));
    assert_eq!(after, before);
}

#[test]
fn a_change_of_the_user_checks_the_set_again_and_blocks_an_entry_it_made_invalid() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open_with(
        &user_data,
        &proposing(&[
            propose_move("wall-001", [1.0, 0.0]),
            propose_wall([0.0, 5.0], [4.0, 5.0]),
        ]),
    );
    order(&orchestrator, "Verschiebe die Wand");
    assert_eq!(
        proposed_walls(&open_set(&orchestrator).unwrap()),
        [
            ("wall-001".to_string(), AiProposed::Updated),
            ("wall-002".to_string(), AiProposed::Created),
        ]
    );

    orchestrator
        .lock()
        .unwrap()
        .delete_objects(&["wall-001".to_string()])
        .unwrap();

    let set = open_set(&orchestrator).unwrap();
    assert_eq!(set.entries[0].status, AiEntryStatus::Blocked);
    assert!(!set.entries[0].acceptable);
    assert!(
        set.entries[0]
            .message
            .as_deref()
            .is_some_and(|message| message.contains("wall-001")),
        "{:?}",
        set.entries[0].message
    );
    assert_eq!(set.entries[1].status, AiEntryStatus::Open);
    assert_eq!(
        proposed_walls(&set),
        [("wall-002".to_string(), AiProposed::Created)]
    );
}

#[test]
fn the_preview_derives_the_proposed_state_once() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open_with(
        &user_data,
        &proposing(&[
            propose_wall([0.0, 5.0], [4.0, 5.0]),
            propose_wall([0.0, 9.0], [4.0, 9.0]),
        ]),
    );
    order(&orchestrator, "Zwei Wände");
    let mut orchestrator = orchestrator.lock().unwrap();

    orchestrator
        .profiled("decide_ai_entries", |orchestrator| {
            orchestrator.decide_ai_entries(&[2], AiDecision::Reject)
        })
        .unwrap();

    // The open project stays as it is; only the state with the first wall is new.
    let profile = orchestrator.last_profile().unwrap();
    assert_eq!(profile.stage(Stage::Derive).count, 1);
}

/// The entries accepted together go on the state each one leaves, loaded once before the first
/// (#499).
#[test]
fn accepting_two_entries_loads_the_project_once() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open_with(
        &user_data,
        &proposing(&[
            propose_wall([0.0, 5.0], [4.0, 5.0]),
            propose_wall([0.0, 9.0], [4.0, 9.0]),
            propose_wall([0.0, 13.0], [4.0, 13.0]),
        ]),
    );
    order(&orchestrator, "Drei Wände");
    let mut orchestrator = orchestrator.lock().unwrap();

    let result = orchestrator
        .profiled("decide_ai_entries", |orchestrator| {
            orchestrator.decide_ai_entries(&[1, 2], AiDecision::Accept)
        })
        .unwrap();

    assert_eq!(result.status, ChangeStatus::Accepted, "{result:?}");
    assert_eq!(result.entries.len(), 2);
    let profile = orchestrator.last_profile().unwrap();
    assert_eq!(profile.stage(Stage::Load).count, 1);
}

/// An entry whose write fails is blocked; the next one goes on what is on disk then.
#[test]
fn after_an_entry_that_cannot_be_written_the_next_one_goes_on_the_state_on_disk() {
    let user_data = UserDataFolder::new();
    let (orchestrator, project) = open_with(
        &user_data,
        &proposing(&[
            r#"{ "name": "propose_change", "arguments": { "change": {
            "type": "deleteObjects", "entityIds": ["wall-001"] } } }"#
                .to_string(),
            propose_wall([0.0, 5.0], [4.0, 5.0]),
        ]),
    );
    order(&orchestrator, "Ersetze die Wand");
    let mut orchestrator = orchestrator.lock().unwrap();
    let lock = RemovalLock::new(&project.path().join("objects/wall-001/object.json"));

    let result = orchestrator
        .decide_ai_entries(&[1, 2], AiDecision::Accept)
        .unwrap();
    drop(lock);

    assert_eq!(result.status, ChangeStatus::Blocked);
    let walls: Vec<&str> = result.state.scenes[0]
        .walls
        .iter()
        .map(|wall| wall.entity_id.as_str())
        .collect();
    assert_eq!(walls, ["wall-001", "wall-002"]);
}

#[test]
fn a_deleted_component_stays_in_the_preview_marked_deleted() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open_with(
        &user_data,
        &proposing(&[r#"{ "name": "propose_change", "arguments": { "change": {
            "type": "deleteObjects", "entityIds": ["wall-001"] } } }"#
            .to_string()]),
    );
    order(&orchestrator, "Lösche die Wand");

    let set = open_set(&orchestrator).unwrap();

    assert_eq!(
        proposed_walls(&set),
        [("wall-001".to_string(), AiProposed::Deleted)]
    );
    // With the wall go its window and its door, which have bodies of their own (#333, #335).
    assert_eq!(
        proposed_meshes(&set),
        ["wall-001", "door-001", "window-001"].map(|id| (id.to_string(), AiProposed::Deleted))
    );
}

#[test]
fn opening_the_project_again_and_a_new_order_discard_the_open_set() {
    let user_data = UserDataFolder::new();
    let script = format!(
        r#"[
            {{ "toolCalls": [{wall}] }}, {{ "text": "Eins." }},
            {{ "toolCalls": [{wall}] }}, {{ "text": "Zwei." }},
            {{ "text": "Nur eine Antwort." }}
        ]"#,
        wall = propose_wall([0.0, 5.0], [4.0, 5.0])
    );
    let (orchestrator, project) = open_with(&user_data, &script);
    order(&orchestrator, "Lege eine Wand an");
    assert!(open_set(&orchestrator).is_some());

    // Branchwechsel comes with M8; opening the project again stands in for it here.
    orchestrator
        .lock()
        .unwrap()
        .open_project(project.path())
        .unwrap();
    assert_eq!(open_set(&orchestrator), None);

    order(&orchestrator, "Lege eine Wand an");
    assert!(open_set(&orchestrator).is_some());
    order(&orchestrator, "Was ist das für ein Projekt?");
    assert_eq!(
        open_set(&orchestrator),
        None,
        "a new order discards the set"
    );

    orchestrator.lock().unwrap().close_project();
    assert_eq!(open_set(&orchestrator), None);
}

#[test]
fn the_rules_of_approval_in_the_system_text_have_no_runs_of_spaces() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open_with(&user_data, "[]");
    let provider = Arc::new(ScriptedProvider::from_json(r#"[{ "text": "Gern." }]"#).unwrap());
    orchestrator
        .lock()
        .unwrap()
        .add_ai_provider("fake", "Fake", provider.clone());

    order(&orchestrator, "Lege eine Wand an");

    let system = provider.requests()[0].system.clone();
    let rules = system.split("Übersicht des Modells").next().unwrap();
    assert!(rules.contains("Modus: Approval."), "{rules}");
    assert!(!rules.contains("  "), "{rules}");
}

#[test]
fn the_ai_proposes_a_description_and_on_a_wall_locked_for_it_the_proposal_is_blocked() {
    let user_data = UserDataFolder::new();
    let (orchestrator, project) = open_with(
        &user_data,
        &proposing(&[
            propose_description("door-001", "Haustür, einbruchhemmend"),
            propose_description("wall-001", "Aussenwand Nord, tragend"),
        ]),
    );
    orchestrator
        .lock()
        .unwrap()
        .change_ai_access(&["wall-001".to_string()], AiAccess::Locked)
        .unwrap();
    let wall = project.path().join("objects/wall-001/object.json");
    let locked = std::fs::read_to_string(&wall).unwrap();

    order(&orchestrator, "Beschreibe die Tür und die Wand");

    let set = open_set(&orchestrator).unwrap();
    assert_eq!(set.entries[0].status, AiEntryStatus::Open);
    assert_eq!(set.entries[1].status, AiEntryStatus::Blocked);
    assert_eq!(
        set.entries[1].message.as_deref(),
        Some("Die Wand wall-001 ist für die KI gesperrt")
    );
    let accepted = orchestrator
        .lock()
        .unwrap()
        .decide_ai_entries(&[1], AiDecision::Accept)
        .unwrap();
    assert_eq!(accepted.status, ChangeStatus::Accepted);
    let door: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(project.path().join("objects/wall-001/door-001.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(door["description"], "Haustür, einbruchhemmend");
    assert_eq!(std::fs::read_to_string(&wall).unwrap(), locked);
}

/// The list of the proposals names what a command changes of a component (#612): each field
/// with its name and its value before and after, as the Working Changes do; nothing of a
/// component it creates. The AI gets the line it got before.
#[test]
fn a_changed_wall_names_its_changed_fields_with_old_and_new_value() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open_with(
        &user_data,
        &proposing(&[
            propose_height("wall-001", 3.0),
            propose_wall([0.0, 5.0], [4.0, 5.0]),
        ]),
    );

    order(&orchestrator, "Mach die Wand 3 m hoch und lege eine an");

    let set = open_set(&orchestrator).expect("an open AI Change Set");
    let [height] = set.entries[0].changes[0].parameters.as_slice() else {
        panic!("one field: {:?}", set.entries[0].changes);
    };
    assert_eq!(height.path, "parameters.height");
    assert_eq!(height.label.as_deref(), Some("Höhe"));
    assert_eq!(height.kind, Some(ParameterKind::Length));
    assert_eq!(
        (&height.before, &height.after),
        (
            &ParameterState::Set { value: 2.8.into() },
            &ParameterState::Set { value: 3.0.into() }
        )
    );
    assert_eq!(set.entries[1].changes[0].parameters, []);
}
