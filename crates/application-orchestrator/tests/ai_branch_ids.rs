//! Die KI versteht beide ID-Formen (#462, ADR 0019) at Seam B (ADR 0001), without network:
//! the AI is a scripted fake provider ([`ScriptedProvider`]), the project a temporary folder
//! with the real Project Kernel and real libgit2. In a branch the AI's new components get
//! Branch IDs, the same ones when its AI Change Set is applied as when it was checked, so a
//! later entry may name what an earlier one created; on `main` the AI reaches a component
//! by its Main ID and by its earlier Branch ID, and Formwerk answers with the Main ID. The
//! random parts come from the fixed sequence with seed 1 (`m23ynw`, `02smkj`, `gw3c9t`, …).
//! Like `branch_ids.rs`, this test program hides the machine's Git configuration and sets
//! the author in each repository.

use std::path::Path;
use std::sync::{Arc, Mutex};

use ai_provider::{AiMessage, AiRequest, ScriptedProvider};
use application_orchestrator::ai::{
    AiCancel, AiChatLine, AiDecision, AiEntryStatus, AiMode, AiOrder, AiOrderEnd, AiOrderStatus,
    AiSetEntry, run_ai_order,
};
use application_orchestrator::{
    ChangeOperation, ChangeResult, NewWindow, OpeningAnchor, Orchestrator, ParameterSetting,
    WallSide,
};
use serde_json::{Value, json};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, hide_machine_git_configuration,
    set_test_author, wall_from,
};

#[test]
fn a_wall_and_a_window_in_it_proposed_in_a_branch_keep_the_ids_of_their_check_in_full_access() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let provider = scripted(&proposing(&[
        propose_wall([0.0, 3.0], [4.0, 3.0]),
        propose_window("wall~DV-m23ynw"),
    ]));
    let orchestrator = in_branch(&user_data, &folder, provider.clone());

    let end = run(
        &orchestrator,
        &order("Wand mit Fenster", AiMode::FullAccess),
    );

    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    let results = tool_results(&provider.requests()[1]);
    assert!(
        results.contains("Wand wall~DV-m23ynw erstellt"),
        "{results}"
    );
    assert!(
        results.contains("Fenster window~DV-02smkj erstellt"),
        "{results}"
    );
    assert_eq!(
        statuses(&summary(&end)),
        [AiEntryStatus::Accepted, AiEntryStatus::Accepted]
    );
    assert_wall_with_window(folder.path());
}

/// `git switch main` beside Formwerk, with the same records: the check of the AI Change Set gives
/// out Main IDs as applying it does, so the window finds the wall proposed before it.
#[test]
fn after_a_switch_to_main_outside_formwerk_the_ai_gets_the_main_ids_its_changes_are_applied_with() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let provider = scripted(&proposing(&[
        propose_wall([0.0, 3.0], [4.0, 3.0]),
        propose_window("wall-002"),
    ]));
    let orchestrator = in_branch(&user_data, &folder, provider.clone());
    switch_to_main_outside(folder.path());

    let end = run(
        &orchestrator,
        &order("Wand mit Fenster", AiMode::FullAccess),
    );

    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    let results = tool_results(&provider.requests()[1]);
    assert!(results.contains("Wand wall-002 erstellt"), "{results}");
    assert_eq!(
        statuses(&summary(&end)),
        [AiEntryStatus::Accepted, AiEntryStatus::Accepted]
    );
    assert_eq!(objects(folder.path()), ["wall-001", "wall-002"]);
}

/// The same between the proposal and its approval.
#[test]
fn after_a_switch_to_main_outside_formwerk_a_proposed_wall_is_accepted_with_a_main_id() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let provider = scripted(&proposing(&[propose_wall([0.0, 3.0], [4.0, 3.0])]));
    let orchestrator = in_branch(&user_data, &folder, provider);
    let end = run(&orchestrator, &order("Wand", AiMode::Approval));
    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    switch_to_main_outside(folder.path());

    let decided = orchestrator
        .lock()
        .unwrap()
        .decide_ai_entries(&[1], AiDecision::Accept)
        .unwrap();

    assert_eq!(created(&decided), "wall-002");
    assert_eq!(objects(folder.path()), ["wall-001", "wall-002"]);
}

/// The overview names the errors of the branch that is the current one now (`branchIdOnMain`).
#[test]
fn after_a_switch_to_main_outside_formwerk_the_overview_names_the_branch_id_as_an_error() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let script = json!([
        { "toolCalls": [{ "name": "overview", "arguments": {} }] },
        { "text": "Gelesen." }
    ]);
    let provider = scripted(&script.to_string());
    let orchestrator = in_branch(&user_data, &folder, provider.clone());
    assert_accepted(
        &orchestrator
            .lock()
            .unwrap()
            .create_wall(&wall_from([0.0, 3.0], [4.0, 3.0]))
            .unwrap(),
    );
    switch_to_main_outside(folder.path());

    let end = run(&orchestrator, &order("Was gibt es?", AiMode::Ask));

    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    let requests = provider.requests();
    let system = &requests[0].system;
    assert!(system.contains("branchIdOnMain"), "{system}");
    let overview = tool_results(&requests[1]);
    assert!(overview.contains("branchIdOnMain"), "{overview}");
}

#[test]
fn a_wall_and_a_window_in_it_proposed_in_a_branch_keep_the_ids_of_their_preview_in_approval() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let provider = scripted(&proposing(&[
        propose_wall([0.0, 3.0], [4.0, 3.0]),
        propose_window("wall~DV-m23ynw"),
    ]));
    let orchestrator = in_branch(&user_data, &folder, provider);

    let end = run(&orchestrator, &order("Wand mit Fenster", AiMode::Approval));
    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    let preview: Vec<String> = orchestrator
        .lock()
        .unwrap()
        .ai_open_set()
        .expect("an open AI Change Set")
        .entries
        .iter()
        .flat_map(|entry| entry.changes.iter().map(|change| change.entity_id.clone()))
        .collect();
    assert_eq!(preview, ["wall~DV-m23ynw", "window~DV-02smkj"]);

    // The wall first, as its own decision; then the window, after the reload in between.
    for number in [1, 2] {
        let decided = orchestrator
            .lock()
            .unwrap()
            .decide_ai_entries(&[number], AiDecision::Accept)
            .unwrap();
        assert_accepted(&decided);
    }

    assert_wall_with_window(folder.path());
}

#[test]
fn in_a_branch_the_overview_names_a_new_wall_by_its_branch_id_and_the_tools_take_it() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let script = json!([
        { "toolCalls": [
            { "name": "read_component", "arguments": { "id": "wall~DV-m23ynw" } },
            { "name": "read_component", "arguments": { "id": "wall-001" } }
        ] },
        { "toolCalls": [
            { "name": "select_by_criteria", "arguments": { "criteria": [
                { "field": "type", "operator": "is", "value": "wall" }
            ] } }
        ] },
        { "text": "Gelesen." }
    ]);
    let provider = scripted(&script.to_string());
    let orchestrator = in_branch(&user_data, &folder, provider.clone());
    assert_eq!(
        created(
            &orchestrator
                .lock()
                .unwrap()
                .create_wall(&wall_from([0.0, 3.0], [4.0, 3.0]))
                .unwrap()
        ),
        "wall~DV-m23ynw"
    );

    let end = run(&orchestrator, &order("Was gibt es?", AiMode::Ask));

    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    let requests = provider.requests();
    let (rules, overview) = requests[0]
        .system
        .split_once("Übersicht des Modells")
        .expect("the overview in the system text");
    assert!(overview.contains("\"id\":\"wall~DV-m23ynw\""), "{overview}");
    assert!(overview.contains("\"id\":\"wall-001\""), "{overview}");
    // The rules name both forms and that the AI gives no ID.
    for text in ["#wall-015", "#wall~DV-7f3k9q", "keine ID vor"] {
        assert!(rules.contains(text), "{text}: {rules}");
    }
    let read: Vec<Value> = tool_results_each(&requests[1])
        .iter()
        .map(|content| serde_json::from_str(content).unwrap())
        .collect();
    assert_eq!(
        (&read[0]["id"], &read[1]["id"]),
        (&json!("wall~DV-m23ynw"), &json!("wall-001"))
    );
    let selected: Value = serde_json::from_str(&tool_results(&requests[2])).unwrap();
    assert_eq!(selected["ids"], json!(["wall-001", "wall~DV-m23ynw"]));
}

#[test]
fn on_main_the_ai_changes_a_wall_once_by_its_earlier_branch_id_and_once_by_its_main_id() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let provider = scripted(&proposing(&[
        propose_parameter("wall~DV-m23ynw", "height", json!(3.1)),
        propose_parameter("wall-002", "description", json!("Dachvariante")),
    ]));
    let orchestrator = merged_into_main(&user_data, &folder, provider.clone());

    let end = run(&orchestrator, &order("Wand anpassen", AiMode::FullAccess));

    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    assert_eq!(
        statuses(&summary(&end)),
        [AiEntryStatus::Accepted, AiEntryStatus::Accepted]
    );
    let results = tool_results(&provider.requests()[1]);
    assert_eq!(
        results.matches("Wand wall-002 geändert").count(),
        2,
        "both answer with the Main ID: {results}"
    );
    let wall = record(folder.path(), "objects/wall-002/object.json");
    assert_eq!(
        (&wall["parameters"]["height"], &wall["description"]),
        (&json!(3.1), &json!("Dachvariante"))
    );
    assert_eq!(objects(folder.path()), ["wall-001", "wall-002"]);
}

#[test]
fn on_main_reading_and_selecting_take_the_earlier_branch_id_and_the_main_id_and_answer_with_the_main_id()
 {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let read = |id: &str| json!({ "name": "read_component", "arguments": { "id": id } });
    let select = |host: &str| {
        json!({ "name": "select_by_criteria", "arguments": { "criteria": [
            { "field": "host", "operator": "is", "value": host }
        ] } })
    };
    let script = json!([
        { "toolCalls": [read("wall~DV-m23ynw"), read("wall-002")] },
        { "toolCalls": [select("wall~DV-m23ynw")] },
        { "toolCalls": [select("wall-002")] },
        { "text": "Gelesen." }
    ]);
    let provider = scripted(&script.to_string());
    let orchestrator = merged_into_main(&user_data, &folder, provider.clone());

    let end = run(
        &orchestrator,
        &order("Wie hoch ist #wall~DV-m23ynw?", AiMode::Ask),
    );

    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    let requests = provider.requests();
    let read: Vec<Value> = tool_results_each(&requests[1])
        .iter()
        .map(|content| serde_json::from_str(content).unwrap())
        .collect();
    assert_eq!(
        (&read[0]["id"], &read[1]["id"]),
        (&json!("wall-002"), &json!("wall-002"))
    );
    assert_eq!(read[0]["parameters"], read[1]["parameters"]);
    for request in &requests[2..] {
        let selected: Value = serde_json::from_str(&tool_results(request)).unwrap();
        assert_eq!(selected["ids"], json!(["window-001"]), "{selected}");
    }
    let lines: Vec<String> = end
        .lines
        .iter()
        .filter_map(|line| match line {
            AiChatLine::System { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        lines,
        [
            "Bauteil wall-002 gelesen",
            "Bauteil wall-002 gelesen",
            "1 Bauteil ausgewählt",
            "1 Bauteil ausgewählt"
        ]
    );
    // A reference by the earlier Branch ID in the order names the wall in the context.
    let (_, referenced) = requests[0]
        .system
        .split_once("Referenziert")
        .expect("a referenced part");
    assert!(referenced.contains("\"id\":\"wall-002\""), "{referenced}");
    assert!(!referenced.contains("Unbekannte"), "{referenced}");
}

/// #564: the AI reads what it proposed by both forms of the ID, in a branch also a component
/// that only its proposal has, by the Branch ID the check gave it.
#[test]
fn the_ai_reads_its_proposals_by_both_forms_of_the_id() {
    let read = |id: &str| json!({ "name": "read_component", "arguments": { "id": id } });
    let call = |call: String| serde_json::from_str::<Value>(&call).unwrap();
    // The JSON after the line that names the state as proposed.
    let proposed = |content: &str| -> Value {
        let (line, json) = content.split_once('\n').expect("a line before");
        assert!(line.contains("noch nicht angewendet"), "{line}");
        serde_json::from_str(json).unwrap()
    };

    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let provider = scripted(
        &json!([
            { "toolCalls": [
                call(propose_wall([0.0, 3.0], [4.0, 3.0])),
                call(propose_window("wall~DV-m23ynw"))
            ] },
            { "toolCalls": [read("wall~DV-m23ynw"), read("window~DV-02smkj")] },
            { "text": "Gelesen." }
        ])
        .to_string(),
    );
    let orchestrator = in_branch(&user_data, &folder, provider.clone());
    run(&orchestrator, &order("Wand mit Fenster", AiMode::Approval));

    let read_back = tool_results_each(&provider.requests()[2]);
    assert_eq!(proposed(&read_back[0])["id"], "wall~DV-m23ynw");
    let window = proposed(&read_back[1]);
    assert_eq!(window["id"], "window~DV-02smkj");
    assert_eq!(window["parameters"]["width"], 1.25, "{window}");
    assert_eq!(objects(folder.path()), ["wall-001"]);

    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let provider = scripted(
        &json!([
            { "toolCalls": [
                call(propose_parameter("wall~DV-m23ynw", "height", json!(3.1)))
            ] },
            { "toolCalls": [read("wall~DV-m23ynw"), read("wall-002")] },
            { "text": "Gelesen." }
        ])
        .to_string(),
    );
    let orchestrator = merged_into_main(&user_data, &folder, provider.clone());
    run(&orchestrator, &order("Wand höher", AiMode::Approval));

    for content in tool_results_each(&provider.requests()[2]) {
        let wall = proposed(&content);
        assert_eq!(
            (&wall["id"], &wall["parameters"]["height"]),
            (&json!("wall-002"), &json!(3.1))
        );
    }
}

/// #453, Story 48: in the branch not updated yet since its wall arrived in `main` as
/// `wall-002`, the AI may name it by that Main ID: reading the component and its file and
/// selecting by its host reach the wall the records of the branch still have under its Branch
/// ID. The tool „Nach Kriterien auswählen“ names the criterion `id`.
#[test]
fn in_a_branch_not_updated_yet_the_tools_take_the_main_id_main_gave() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let script = json!([
        { "toolCalls": [
            { "name": "read_component", "arguments": { "id": "wall-002" } },
            { "name": "read_project_file", "arguments": { "path": "objects/wall-002/object.json" } },
            { "name": "select_by_criteria", "arguments": { "criteria": [
                { "field": "host", "operator": "is", "value": "wall-002" }
            ] } }
        ] },
        { "text": "Gelesen." }
    ]);
    let provider = scripted(&script.to_string());
    let orchestrator = merged_into_main(&user_data, &folder, provider.clone());
    orchestrator
        .lock()
        .unwrap()
        .switch_branch("dachvariante", None)
        .unwrap();

    let end = run(
        &orchestrator,
        &order("Wie hoch ist #wall-002?", AiMode::Ask),
    );

    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    let requests = provider.requests();
    let results = tool_results_each(&requests[1]);
    let read: Value = serde_json::from_str(&results[0]).unwrap();
    assert_eq!(read["id"], json!("wall~DV-m23ynw"), "{}", results[0]);
    assert!(
        results[1].contains("\"id\": \"wall~DV-m23ynw\""),
        "{}",
        results[1]
    );
    let selected: Value = serde_json::from_str(&results[2]).unwrap();
    assert_eq!(selected["ids"], json!(["window~DV-02smkj"]), "{selected}");
    let (_, referenced) = requests[0]
        .system
        .split_once("Referenziert")
        .expect("a referenced part");
    assert!(!referenced.contains("Unbekannte"), "{referenced}");
    let select = requests[0]
        .tools
        .iter()
        .find(|tool| tool.name == "select_by_criteria")
        .unwrap();
    assert!(
        select.description.contains("id (ID des Bauteils"),
        "{}",
        select.description
    );
    assert!(
        select.input_schema.to_string().contains("\"id\""),
        "{}",
        select.input_schema
    );
}

/// #453: on `main` the file of a component and a patch of it take its earlier Branch ID in
/// the path too.
#[test]
fn on_main_reading_a_file_and_a_patch_take_the_earlier_branch_id_in_the_path() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let path = "objects/wall~DV-m23ynw/object.json";
    let script = json!([
        { "toolCalls": [
            { "name": "read_project_file", "arguments": { "path": path } },
            { "name": "propose_patch", "arguments": { "path": path, "patch": [
                { "op": "replace", "path": "/name", "value": "Nordwand" }
            ] } }
        ] },
        { "text": "Geprüft." }
    ]);
    let provider = scripted(&script.to_string());
    let orchestrator = merged_into_main(&user_data, &folder, provider.clone());

    let end = run(
        &orchestrator,
        &order("Nenne sie Nordwand", AiMode::Approval),
    );

    let requests = provider.requests();
    let results = tool_results_each(&requests[1]);
    assert!(
        results[0].contains("\"id\": \"wall-002\""),
        "{}",
        results[0]
    );
    assert!(
        results[1].starts_with("Eintrag 1 gültig: Patch an objects/wall-002/object.json: /name "),
        "{}",
        results[1]
    );
    assert_ne!(end.status, AiOrderStatus::Failed, "{:?}", end.lines);
}

/// The new wall of the scripts with its window, by the IDs the AI got when they were
/// checked; nothing else is new.
fn assert_wall_with_window(folder: &Path) {
    assert_eq!(objects(folder), ["wall-001", "wall~DV-m23ynw"]);
    let window = record(folder, "objects/wall~DV-m23ynw/window~DV-02smkj.json");
    assert_eq!(window["references"]["hostRef"], json!("wall~DV-m23ynw"));
}

/// A project with `wall-001` committed on `main`, then the branch `dachvariante` with the
/// Branch Code `DV` open in a new orchestrator whose only AI provider is `provider`.
fn in_branch(
    user_data: &UserDataFolder,
    folder: &ProjectFixture,
    provider: Arc<ScriptedProvider>,
) -> Mutex<Orchestrator> {
    let mut orchestrator = committed_project_with_a_wall(user_data, folder);
    orchestrator
        .create_branch("dachvariante", Some("DV"))
        .unwrap();
    orchestrator.add_ai_provider("fake", "Fake", provider);
    Mutex::new(orchestrator)
}

/// A project with `wall-001` on `main` and the branch `dachvariante` (Branch Code `DV`)
/// merged into it, with the wall `wall~DV-m23ynw` and its window `window~DV-02smkj` drawn
/// there, which are `wall-002` and `window-001` on `main` now; open on `main` in a new
/// orchestrator whose only AI provider is `provider`.
fn merged_into_main(
    user_data: &UserDataFolder,
    folder: &ProjectFixture,
    provider: Arc<ScriptedProvider>,
) -> Mutex<Orchestrator> {
    let mut orchestrator = committed_project_with_a_wall(user_data, folder);
    orchestrator
        .create_branch("dachvariante", Some("DV"))
        .unwrap();
    let wall = created(
        &orchestrator
            .create_wall(&wall_from([0.0, 3.0], [4.0, 3.0]))
            .unwrap(),
    );
    let window = created(
        &orchestrator
            .create_window(&NewWindow {
                host_ref: wall.clone(),
                distance: 2.0,
                anchor: OpeningAnchor::Center,
                exterior_side: WallSide::Left,
                parameters: vec![ParameterSetting::number("width", 1.0)],
            })
            .unwrap(),
    );
    assert_eq!([wall, window], ["wall~DV-m23ynw", "window~DV-02smkj"]);
    orchestrator.model_commit("Wand mit Fenster", "").unwrap();
    orchestrator.switch_branch("main", None).unwrap();
    orchestrator.merge_start("dachvariante").unwrap();
    orchestrator.merge_keep_all().unwrap();
    orchestrator.merge_take_all_without_conflict().unwrap();
    orchestrator.merge_finish().unwrap();
    assert_eq!(objects(folder.path()), ["wall-001", "wall-002"]);
    orchestrator.add_ai_provider("fake", "Fake", provider);
    Mutex::new(orchestrator)
}

/// What `git switch main` and `git merge --ff-only dachvariante` do beside Formwerk: the records
/// stay, `main` is the current branch.
fn switch_to_main_outside(folder: &Path) {
    let repository = git2::Repository::open(folder).unwrap();
    let tip = repository.refname_to_id("refs/heads/dachvariante").unwrap();
    repository
        .reference("refs/heads/main", tip, true, "")
        .unwrap();
    repository.set_head("refs/heads/main").unwrap();
}

fn committed_project_with_a_wall(
    user_data: &UserDataFolder,
    folder: &ProjectFixture,
) -> Orchestrator {
    hide_machine_git_configuration();
    let mut orchestrator = support::orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    assert_eq!(
        created(
            &orchestrator
                .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
                .unwrap()
        ),
        "wall-001"
    );
    orchestrator.model_commit("Erste Wand", "").unwrap();
    orchestrator
}

fn scripted(script: &str) -> Arc<ScriptedProvider> {
    Arc::new(ScriptedProvider::from_json(script).unwrap())
}

/// The script of an AI that calls `calls` in one round, then answers.
fn proposing(calls: &[String]) -> String {
    format!(
        r#"[ {{ "toolCalls": [{}] }}, {{ "text": "Fertig." }} ]"#,
        calls.join(", ")
    )
}

/// „Änderung vorschlagen“ of a straight wall from `start` to `end` on the Storey „Ground
/// Storey“, as JSON for the script.
fn propose_wall(start: [f64; 2], end: [f64; 2]) -> String {
    json!({
        "name": "propose_change",
        "arguments": { "change": {
            "type": "createWall", "baseStorey": "storey-ground",
            "start": start, "end": end,
            "parameters": [
                { "key": "height", "value": 2.8 },
                { "key": "thickness", "value": 0.24 }
            ]
        } }
    })
    .to_string()
}

/// „Änderung vorschlagen“ of „Fenster anlegen“: a window 1.25 m wide and high, its centre
/// 2 m along the wall `host_ref`.
fn propose_window(host_ref: &str) -> String {
    json!({
        "name": "propose_change",
        "arguments": { "change": {
            "type": "createWindow",
            "hostRef": host_ref,
            "distance": 2.0,
            "anchor": "center",
            "exteriorSide": "right",
            "parameters": [
                { "key": "width", "value": 1.25 },
                { "key": "height", "value": 1.25 },
                { "key": "sillHeight", "value": 0.9 }
            ],
        } }
    })
    .to_string()
}

/// „Änderung vorschlagen“: the component `id` gets `value` for the parameter `key`.
fn propose_parameter(id: &str, key: &str, value: Value) -> String {
    json!({
        "name": "propose_change",
        "arguments": { "change": {
            "type": "changeObjectParameters", "entityIds": [id],
            "settings": [ { "key": key, "value": value } ]
        } }
    })
    .to_string()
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

fn run(orchestrator: &Mutex<Orchestrator>, order: &AiOrder) -> AiOrderEnd {
    run_ai_order(orchestrator, order, &AiCancel::new())
}

/// The text the provider got as the results of the tools it called, in `request`.
fn tool_results(request: &AiRequest) -> String {
    tool_results_each(request).join("\n")
}

/// The result of each tool the provider called, as it got them in `request`.
fn tool_results_each(request: &AiRequest) -> Vec<String> {
    match request.messages.last() {
        Some(AiMessage::ToolResults { results }) => results
            .iter()
            .map(|result| result.content.clone())
            .collect(),
        other => panic!("the last message should hold tool results, is {other:?}"),
    }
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

fn statuses(entries: &[AiSetEntry]) -> Vec<AiEntryStatus> {
    entries.iter().map(|entry| entry.status).collect()
}

/// The ID of the one Project Entity the accepted change `result` created.
fn created(result: &ChangeResult) -> String {
    assert_accepted(result);
    let created: Vec<String> = result
        .entries
        .iter()
        .filter(|entry| entry.operation == ChangeOperation::Created)
        .map(|entry| entry.entity_id.clone())
        .collect();
    assert_eq!(created.len(), 1, "{created:?}");
    created.into_iter().next().unwrap()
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

/// The JSON of the record at `path` in the project folder `folder`.
fn record(folder: &Path, path: &str) -> Value {
    serde_json::from_slice(&std::fs::read(folder.join(path)).unwrap()).unwrap()
}
