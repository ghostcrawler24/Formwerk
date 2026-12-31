//! Die KI legt Saved Views an und stellt sie ein (#595) at Seam B (ADR 0001): on the project
//! `ai-example-projects/umbau`, a room with the Pen Sets „Standard“ and „Umbau“ and the Saved
//! View „Eingabeplan“ of its one View, the AI of a scripted fake provider
//! ([`ScriptedProvider`]) creates „Umbau 1:50“, in Approval as a proposal and in Full Access at
//! once, with the record the user gets by hand. It sets a Saved View, also with own values, and
//! makes one of a Storey it proposed before. What the project lacks is refused with what there
//! is, and nothing is written.

use std::sync::{Arc, Mutex};

use ai_provider::{AiMessage, AiProvider, AiRequest, ScriptedProvider};
use application_orchestrator::ai::{AiCancel, AiDecision, AiMode, AiOrder, AiOrderStatus};
use application_orchestrator::ai::{AiOpenSet, AiOrderEnd, run_ai_order};
use application_orchestrator::{
    CadAttributeKind, ChangeStatus, NewSavedView, Orchestrator, ViewCombination,
};
use serde_json::{Value, json};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, folder_contents, orchestrator_with,
};

/// The room of four walls with two Pen Sets, its View and a Saved View.
const PROJECT: &str = "ai-example-projects/umbau";

const EXISTING: &str = "saved-views/saved-view-001.json";
const CREATED: &str = "saved-views/saved-view-002.json";

/// The project [`PROJECT`] open in a new orchestrator whose only AI provider is `provider`.
fn open_with(
    user_data: &UserDataFolder,
    provider: Arc<dyn AiProvider>,
) -> (Mutex<Orchestrator>, ProjectFixture) {
    let project = support::fixture_project(PROJECT);
    let mut orchestrator = orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator.add_ai_provider("fake", "Fake", provider);
    (Mutex::new(orchestrator), project)
}

/// A provider that proposes each of `changes` in one round and then answers.
fn proposing(changes: &[Value]) -> Arc<ScriptedProvider> {
    let calls: Vec<Value> = changes
        .iter()
        .map(|change| json!({ "name": "propose_change", "arguments": { "change": change } }))
        .collect();
    let script = json!([{ "toolCalls": calls }, { "text": "Fertig." }, { "text": "Ok." }]);
    Arc::new(ScriptedProvider::from_json(&script.to_string()).unwrap())
}

/// Runs an order `text` in `mode`; it must come to an answer.
fn run(orchestrator: &Mutex<Orchestrator>, text: &str, mode: AiMode) -> AiOrderEnd {
    let order = AiOrder {
        max_rounds: None,
        text: text.to_string(),
        mode,
        provider: None,
        model: None,
    };
    let end = run_ai_order(orchestrator, &order, &AiCancel::new());
    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    end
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
    // The references of the order follow it.
    serde_json::from_str(overview.lines().next().unwrap()).unwrap()
}

fn open_set(orchestrator: &Mutex<Orchestrator>) -> AiOpenSet {
    orchestrator
        .lock()
        .unwrap()
        .ai_open_set()
        .expect("an open AI Change Set")
}

fn accept(orchestrator: &Mutex<Orchestrator>, numbers: &[u32]) {
    let accepted = orchestrator
        .lock()
        .unwrap()
        .decide_ai_entries(numbers, AiDecision::Accept)
        .unwrap();
    assert_eq!(
        accepted.status,
        ChangeStatus::Accepted,
        "{:?}",
        accepted.message
    );
}

fn text_of(project: &ProjectFixture, path: &str) -> String {
    std::fs::read_to_string(project.path().join(path)).unwrap()
}

fn json_of(project: &ProjectFixture, path: &str) -> Value {
    serde_json::from_str(&text_of(project, path)).unwrap()
}

/// The files of the project but its repository and the Provenance Log.
fn files(project: &ProjectFixture) -> Vec<(String, Vec<u8>)> {
    folder_contents(project.path())
        .into_iter()
        .filter(|(path, _)| !path.starts_with(".git/") && !path.starts_with("provenance/"))
        .collect()
}

fn exists(project: &ProjectFixture, path: &str) -> bool {
    project.path().join(path).exists()
}

fn combination(kind: &str, id: &str) -> Value {
    json!({ "setting": "combination", "kind": kind, "id": id })
}

/// „Umbau 1:50“ of the ticket, its settings in another order than the UI sends them and one of
/// them the standard.
fn umbau() -> Value {
    json!({
        "type": "createSavedView",
        "viewId": "view-001",
        "name": "Umbau 1:50",
        "scale": 50,
        "settings": [
            { "setting": "style", "value": "hiddenLine" },
            combination("renovationFilter", "renovation-filter-002"),
            combination("penSet", "pen-set-002"),
        ]
    })
}

/// The files of „Umbau 1:50“ as the user makes it by hand: the Saved View and the counters.
fn made_by_hand() -> [String; 2] {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project(PROJECT);
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    let named = |kind, id: &str| ViewCombination {
        kind,
        id: id.to_string(),
    };
    let created = orchestrator
        .create_saved_view(&NewSavedView {
            view_id: "view-001".to_string(),
            name: "Umbau 1:50".to_string(),
            scale: 50.0,
            region: None,
            combinations: vec![
                named(CadAttributeKind::PenSet, "pen-set-002"),
                named(CadAttributeKind::RenovationFilter, "renovation-filter-002"),
            ],
            override_rules: Vec::new(),
            own_of: None,
            display_style: Default::default(),
        })
        .unwrap();
    assert_accepted(&created);
    [CREATED, "id-counters.json"].map(|path| text_of(&project, path))
}

#[test]
fn in_approval_the_saved_view_is_a_proposal_and_accepted_it_is_the_one_made_by_hand() {
    let user_data = UserDataFolder::new();
    let provider = proposing(&[umbau()]);
    let (orchestrator, project) = open_with(&user_data, provider.clone());

    run(
        &orchestrator,
        "Leg eine Saved View Umbau 1:50 mit Stiftset Umbau und Filter Neu und Bestand an",
        AiMode::Approval,
    );

    let report = tool_results(&provider.requests()[1]);
    assert!(report.contains("Eintrag 1 gültig"), "{report}");
    let set = open_set(&orchestrator);
    assert_eq!(set.entries.len(), 1);
    assert_eq!(set.entries[0].title, "Saved View anlegen");
    assert!(!exists(&project, CREATED), "nothing is written yet");

    accept(&orchestrator, &[1]);

    let files = [CREATED, "id-counters.json"].map(|path| text_of(&project, path));
    assert_eq!(files, made_by_hand());
    let state = orchestrator.lock().unwrap().project_state().unwrap();
    assert!(
        state
            .undo
            .as_deref()
            .is_some_and(|undo| undo.starts_with("KI: Leg eine Saved View")),
        "{:?}",
        state.undo
    );
}

#[test]
fn in_full_access_the_saved_view_is_there_at_once() {
    let user_data = UserDataFolder::new();
    let (orchestrator, project) = open_with(&user_data, proposing(&[umbau()]));

    run(&orchestrator, "Leg „Umbau 1:50“ an", AiMode::FullAccess);

    let files = [CREATED, "id-counters.json"].map(|path| text_of(&project, path));
    assert_eq!(files, made_by_hand());
}

#[test]
fn the_ai_sets_a_saved_view_also_with_own_values_that_start_with_those_shown() {
    let user_data = UserDataFolder::new();
    let change = json!({
        "type": "changeSavedView",
        "savedViewId": "saved-view-001",
        "settings": [
            { "setting": "scale", "value": 50 },
            { "setting": "region", "value": { "center": [4.0, 3.0], "width": 10.0 } },
            { "setting": "style", "value": "wireframe" },
            combination("penSet", "pen-set-002"),
            combination("modelViewOptions", "model-view-options-002"),
            // Its own values start with those of „Übersicht“, chosen just before.
            {
                "setting": "own", "kind": "modelViewOptions",
                "entries": [[{ "key": "hatches", "value": true }]]
            },
        ]
    });
    let (orchestrator, project) = open_with(&user_data, proposing(&[change]));

    run(
        &orchestrator,
        "Stell den Eingabeplan um",
        AiMode::FullAccess,
    );

    assert_eq!(
        json_of(&project, EXISTING),
        json!({
            "id": "saved-view-001",
            "recordSchemaVersion": 1,
            "type": "savedView",
            "name": "Eingabeplan",
            "viewRef": "view-001",
            "scale": 50,
            "penSetRef": "pen-set-002",
            "region": { "center": [4.0, 3.0], "width": 10.0 },
            "display": { "style": "wireframe" },
            "modelViewOptions": {
                "hatches": true,
                "assemblies": "core",
                "window": { "display": "simplified" },
                "door": { "display": "simplified" },
                "stair": { "display": "simplified" }
            }
        })
    );
}

/// Each with its reason in German and the entries there are, so that the repair can name one.
#[test]
fn what_the_project_lacks_or_has_already_is_refused_with_what_there_is() {
    let pen_set = |mut command: Value| {
        command["settings"] = json!([combination("penSet", "pen-set-009")]);
        command
    };
    let edit = json!({ "type": "changeSavedView", "savedViewId": "saved-view-001" });
    let known_pen_sets = "Stiftset pen-set-009 gibt es im Projekt nicht; vorhanden: pen-set-001 \
                          „Standard“, pen-set-002 „Umbau“";
    for (change, reason) in [
        (pen_set(umbau()), known_pen_sets),
        (pen_set(edit.clone()), known_pen_sets),
        (
            json!({ "type": "createSavedView", "viewId": "view-009", "name": "Plan", "scale": 50 }),
            "View view-009 gibt es im Projekt nicht; vorhanden: view-001 „Erdgeschoss“",
        ),
        (
            json!({
                "type": "changeSavedView", "savedViewId": "saved-view-009",
                "settings": [{ "setting": "scale", "value": 50 }]
            }),
            "Saved View saved-view-009 gibt es im Projekt nicht; vorhanden: saved-view-001 \
             „Eingabeplan“",
        ),
        (
            json!({
                "type": "changeSavedView", "savedViewId": "saved-view-001",
                "settings": [{ "setting": "scale", "value": 100 }]
            }),
            "Saved View „Eingabeplan“ (saved-view-001) hat diese Einstellungen schon",
        ),
        (
            json!({
                "type": "changeSavedView", "savedViewId": "saved-view-001",
                "settings": [{ "setting": "overrideRules", "ids": ["override-rule-001"] }]
            }),
            "Override-Regel override-rule-001 gibt es im Projekt nicht; vorhanden: keine",
        ),
        (
            json!({ "type": "createFloorPlanView", "storeyId": "storey-ground" }),
            "Geschoss „Erdgeschoss“ (storey-ground) hat seine Grundriss-View schon: View \
             „Erdgeschoss“ (view-001)",
        ),
        (
            json!({ "type": "createFloorPlanView", "storeyId": "storey-009" }),
            "Geschoss storey-009 gibt es im Projekt nicht; vorhanden: storey-ground „Erdgeschoss“",
        ),
    ] {
        let user_data = UserDataFolder::new();
        let provider = proposing(std::slice::from_ref(&change));
        let (orchestrator, project) = open_with(&user_data, provider.clone());
        let before = files(&project);

        run(&orchestrator, "Bitte", AiMode::FullAccess);

        let report = tool_results(&provider.requests()[1]);
        assert!(report.contains("Eintrag 1 ist ungültig"), "{report}");
        assert!(report.contains(reason), "{reason}\nin\n{report}");
        assert_eq!(files(&project), before, "{change}");
    }
}

/// The View of a new Storey comes with the Storey; the Saved View of it depends on that entry.
#[test]
fn a_saved_view_of_a_storey_proposed_before_depends_on_it() {
    let user_data = UserDataFolder::new();
    let provider = proposing(&[
        json!({
            "type": "changeStoreys",
            "storeys": [
                { "id": "storey-ground", "name": "Erdgeschoss", "elevation": 0.0, "height": 3.0 },
                { "id": null, "name": "Obergeschoss", "elevation": 3.0, "height": 3.0 }
            ]
        }),
        json!({
            "type": "createSavedView", "viewId": "view-002", "name": "OG 1:100", "scale": 100
        }),
        json!({
            "type": "changeSavedView", "savedViewId": "saved-view-002",
            "settings": [combination("penSet", "pen-set-002")]
        }),
    ]);
    let (orchestrator, project) = open_with(&user_data, provider);

    run(&orchestrator, "Obergeschoss mit Plan", AiMode::Approval);

    let set = open_set(&orchestrator);
    let entries: Vec<(&str, Vec<u32>)> = set
        .entries
        .iter()
        .map(|entry| (entry.title.as_str(), entry.depends_on.clone()))
        .collect();
    assert_eq!(
        entries,
        [
            ("Geschosse ändern", vec![]),
            ("Saved View anlegen", vec![1]),
            ("Saved View ändern", vec![1, 2]),
        ]
    );
    accept(&orchestrator, &[1, 2, 3]);
    let created = json_of(&project, CREATED);
    assert_eq!(created["viewRef"], "view-002");
    assert_eq!(created["penSetRef"], "pen-set-002");
}

/// In the overview always, with the settings in the form of the commands; of own values the kind.
#[test]
fn the_overview_and_a_reference_name_views_and_saved_views() {
    let user_data = UserDataFolder::new();
    let change = json!({
        "type": "changeSavedView", "savedViewId": "saved-view-001",
        "settings": [
            combination("renovationFilter", "renovation-filter-002"),
            {
                "setting": "own", "kind": "modelViewOptions",
                "entries": [[{ "key": "hatches", "value": false }]]
            },
        ]
    });
    let provider = proposing(&[change]);
    let (orchestrator, _project) = open_with(&user_data, provider.clone());
    run(&orchestrator, "Stell um", AiMode::FullAccess);

    run(
        &orchestrator,
        "Was zeigen #view-001 und #saved-view-001?",
        AiMode::Ask,
    );

    let requests = provider.requests();
    let before = overview(&requests[0]);
    assert_eq!(
        before["views"],
        json!([{
            "id": "view-001", "name": "Erdgeschoss", "storey": "storey-ground",
            "overrides": { "override-001": "wall-003" }
        }])
    );
    assert_eq!(
        before["savedViews"],
        json!([{
            "id": "saved-view-001", "name": "Eingabeplan", "view": "view-001", "scale": 100.0,
            "settings": [combination("penSet", "pen-set-001")]
        }])
    );
    let last = requests.last().unwrap();
    let after = json!({
        "id": "saved-view-001", "name": "Eingabeplan", "view": "view-001", "scale": 100.0,
        "settings": [
            combination("penSet", "pen-set-001"),
            combination("renovationFilter", "renovation-filter-002"),
            { "setting": "own", "kind": "modelViewOptions" },
        ]
    });
    assert_eq!(overview(last)["savedViews"], json!([after]));
    let (_, referenced) = last
        .system
        .split_once("Referenziert im Auftrag")
        .expect("the references");
    assert!(referenced.contains("\"savedViews\":[{"), "{referenced}");
    assert!(
        !last.system.contains("Unbekannte Referenzen"),
        "{}",
        last.system
    );
}
