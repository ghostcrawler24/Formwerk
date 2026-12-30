//! Die KI setzt View Overrides für die Darstellung (#596) at Seam B (ADR 0001): on the project
//! `ai-example-projects/umbau`, whose wall-003 is grey in the one View, the AI of a scripted fake
//! provider ([`ScriptedProvider`]) draws a wall red in the View, with the record the user gets by
//! hand, and takes a View Override back. A geometry of one View alone is refused with the reason
//! and nothing is written; a component locked for the AI keeps its drawing.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use ai_provider::{AiMessage, AiRequest, ScriptedProvider};
use application_orchestrator::ai::{
    AiCancel, AiDecision, AiMode, AiOpenSet, AiOrder, AiOrderStatus, AiProposed, run_ai_order,
};
use application_orchestrator::{
    AiAccess, ChangeStatus, NewWindow, OpeningAnchor, Orchestrator, ParameterSetting,
    ParameterValue, SceneMesh, StoreyScene, WallSide,
};
use serde_json::{Value, json};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, folder_contents, orchestrator_with,
};

const PROJECT: &str = "ai-example-projects/umbau";
/// The Saved View of the one View of the project.
const SAVED_VIEW: &str = "saved-view-001";
/// The View Override of wall-003 the project has.
const EXISTING: &str = "views/view-001/overrides/override-001.json";
const CREATED: &str = "views/view-001/overrides/override-002.json";

/// The project [`PROJECT`] open in a new orchestrator.
fn open(user_data: &UserDataFolder) -> (Orchestrator, ProjectFixture) {
    let project = support::fixture_project(PROJECT);
    let mut orchestrator = orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.open_project(project.path()).unwrap();
    (orchestrator, project)
}

/// Runs an order in `mode` whose AI calls propose_change with each of `rounds`, one per round,
/// then answers. The orchestrator after it, and what the AI got for each call.
fn propose(
    mut orchestrator: Orchestrator,
    mode: AiMode,
    rounds: &[Value],
) -> (Mutex<Orchestrator>, Vec<String>) {
    let mut script: Vec<Value> = rounds
        .iter()
        .map(|arguments| {
            json!({ "toolCalls": [{ "name": "propose_change", "arguments": arguments }] })
        })
        .collect();
    script.push(json!({ "text": "Fertig." }));
    let script = Value::from(script).to_string();
    let provider = Arc::new(ScriptedProvider::from_json(&script).unwrap());
    orchestrator.add_ai_provider("fake", "Fake", provider.clone());
    let orchestrator = Mutex::new(orchestrator);
    let order = AiOrder {
        max_rounds: None,
        text: "Mach die Wand im Grundriss rot".to_string(),
        mode,
        provider: None,
        model: None,
    };
    let end = run_ai_order(&orchestrator, &order, &AiCancel::new());
    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    let results = provider.requests()[1..].iter().map(tool_result).collect();
    (orchestrator, results)
}

/// The result of the tool the provider called last, in `request`.
fn tool_result(request: &AiRequest) -> String {
    match request.messages.last() {
        Some(AiMessage::ToolResults { results }) => results[0].content.clone(),
        other => panic!("the last message should hold tool results, is {other:?}"),
    }
}

/// `settings` for the components `ids` in the View of the project.
fn set(ids: &[&str], settings: Value) -> Value {
    json!({ "change": {
        "type": "setViewOverride", "viewId": "view-001", "entityIds": ids, "settings": settings
    }})
}

fn reset(ids: &[&str]) -> Value {
    json!({ "change": {
        "type": "resetViewOverrides", "viewId": "view-001", "entityIds": ids
    }})
}

fn red() -> Value {
    json!([{ "key": "color", "value": "#cc0000" }])
}

fn hidden() -> Value {
    json!([{ "key": "visibility", "value": "hidden" }])
}

/// What a floor plan of the preview marks: its walls, its meshes and every outline it draws.
fn marks_in(scene: &StoreyScene) -> BTreeMap<&str, AiProposed> {
    let mut marks = marks_of(&scene.meshes);
    for wall in &scene.walls {
        let mark = wall.proposed.expect("marked");
        assert_eq!(*marks.entry(&wall.entity_id).or_insert(mark), mark);
    }
    for id in marks.keys() {
        assert!(
            scene
                .outlines
                .iter()
                .any(|outline| outline.entity_id == *id),
            "{id} has an outline to draw"
        );
    }
    marks
}

/// The components of `meshes` with their marks.
fn marks_of(meshes: &[SceneMesh]) -> BTreeMap<&str, AiProposed> {
    meshes
        .iter()
        .map(|mesh| (mesh.entity_id.as_str(), mesh.proposed.expect("marked")))
        .collect()
}

/// `window-001` in the wall-001 of the project, placed by the user.
fn place_window(orchestrator: &mut Orchestrator) {
    let number = |key: &str, value: f64| ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Number(value)),
    };
    let window = NewWindow {
        host_ref: "wall-001".to_string(),
        distance: 3.0,
        anchor: OpeningAnchor::Center,
        exterior_side: WallSide::Right,
        parameters: vec![
            number("width", 1.25),
            number("height", 1.25),
            number("sillHeight", 0.9),
        ],
    };
    assert_accepted(&orchestrator.create_window(&window).unwrap());
}

fn open_set(orchestrator: &Mutex<Orchestrator>) -> AiOpenSet {
    orchestrator
        .lock()
        .unwrap()
        .ai_open_set()
        .expect("an open AI Change Set")
}

fn text_of(project: &ProjectFixture, path: &str) -> String {
    std::fs::read_to_string(project.path().join(path)).unwrap()
}

fn exists(project: &ProjectFixture, path: &str) -> bool {
    project.path().join(path).exists()
}

/// The files of the project but its repository and the Provenance Log.
fn files(project: &ProjectFixture) -> Vec<(String, Vec<u8>)> {
    folder_contents(project.path())
        .into_iter()
        .filter(|(path, _)| !path.starts_with(".git/") && !path.starts_with("provenance/"))
        .collect()
}

#[test]
fn in_approval_the_colour_is_a_proposal_and_accepted_it_is_the_one_set_by_hand() {
    let user_data = UserDataFolder::new();
    let (orchestrator, project) = open(&user_data);

    let (orchestrator, results) =
        propose(orchestrator, AiMode::Approval, &[set(&["wall-001"], red())]);

    assert!(results[0].contains("Eintrag 1 gültig"), "{}", results[0]);
    assert!(!exists(&project, CREATED), "nothing is written yet");
    let open_set = open_set(&orchestrator);
    let entry = &open_set.entries[0];
    assert_eq!(entry.title, "Darstellung in View ändern");
    let change = &entry.changes[0];
    assert!(
        change
            .label
            .starts_with("View Override override-002 von Wand"),
        "{}",
        change.label
    );
    assert_eq!(change.component.as_deref(), Some("wall-001"));
    let marked: Vec<_> = open_set.preview.scenes[0]
        .walls
        .iter()
        .map(|wall| (wall.entity_id.as_str(), wall.proposed))
        .collect();
    assert_eq!(marked, [("wall-001", Some(AiProposed::Updated))]);
    assert!(
        open_set.preview.all_storeys_scene.meshes.is_empty(),
        "3D never shows a View Override"
    );

    let accepted = orchestrator
        .lock()
        .unwrap()
        .decide_ai_entries(&[1], AiDecision::Accept)
        .unwrap();
    assert_eq!(accepted.status, ChangeStatus::Accepted);

    let other = UserDataFolder::new();
    let (mut by_hand, made_by_hand) = open(&other);
    let color = ParameterSetting {
        key: "color".to_string(),
        value: Some(ParameterValue::Text("#cc0000".to_string())),
    };
    assert_accepted(
        &by_hand
            .set_view_override("view-001", &["wall-001".to_string()], vec![color])
            .unwrap(),
    );
    for path in [CREATED, "id-counters.json"] {
        assert_eq!(text_of(&project, path), text_of(&made_by_hand, path));
    }
}

/// A wall a proposal hides stays in every plan of its View with its window, marked as going;
/// 3D marks only what a proposal changes in the project.
#[test]
fn the_preview_keeps_what_a_proposal_hides_and_3d_marks_no_view_override() {
    let user_data = UserDataFolder::new();
    let (mut orchestrator, _project) = open(&user_data);
    place_window(&mut orchestrator);
    orchestrator.open_saved_view(SAVED_VIEW).unwrap();
    let higher = json!({ "change": {
        "type": "changeObjectParameters", "entityIds": ["wall-002"],
        "settings": [{ "key": "height", "value": 3.0 }]
    }});

    let (orchestrator, _) = propose(
        orchestrator,
        AiMode::Approval,
        &[
            set(&["wall-001"], hidden()),
            set(&["wall-003"], red()),
            higher,
        ],
    );

    let preview = open_set(&orchestrator).preview;
    for plan in [&preview.scenes[0], &preview.view_scenes[0].scene] {
        assert_eq!(
            marks_in(plan),
            BTreeMap::from([
                ("wall-001", AiProposed::Hidden),
                ("wall-002", AiProposed::Updated),
                ("wall-003", AiProposed::Updated),
                ("window-001", AiProposed::Hidden),
            ])
        );
    }
    assert_eq!(
        marks_of(&preview.all_storeys_scene.meshes),
        BTreeMap::from([("wall-002", AiProposed::Updated)])
    );

    // Hidden once accepted, it is no longer about to be.
    let accepted = orchestrator
        .lock()
        .unwrap()
        .decide_ai_entries(&[1], AiDecision::Accept)
        .unwrap();
    assert_eq!(accepted.status, ChangeStatus::Accepted);
    let preview = open_set(&orchestrator).preview;
    assert_eq!(
        marks_in(&preview.scenes[0]).into_keys().collect::<Vec<_>>(),
        ["wall-002", "wall-003"]
    );
}

/// Drawing a window anew leaves the hole in its wall as it is; what the View hides already stays
/// hidden, and a wall deleted by a later proposal is deleted.
#[test]
fn the_preview_marks_a_redrawn_window_alone_and_nothing_hidden_before() {
    let user_data = UserDataFolder::new();
    let (mut orchestrator, _project) = open(&user_data);
    place_window(&mut orchestrator);
    let hide = ParameterSetting {
        key: "visibility".to_string(),
        value: Some(ParameterValue::Text("hidden".to_string())),
    };
    assert_accepted(
        &orchestrator
            .set_view_override("view-001", &["wall-002".to_string()], vec![hide])
            .unwrap(),
    );
    let delete = json!({ "change": { "type": "deleteObjects", "entityIds": ["wall-003"] } });

    let (orchestrator, _) = propose(
        orchestrator,
        AiMode::Approval,
        &[
            set(&["window-001", "wall-002"], red()),
            set(&["wall-003"], hidden()),
            delete,
        ],
    );

    let preview = open_set(&orchestrator).preview;
    let plan = marks_in(&preview.scenes[0]);
    assert_eq!(plan.get("window-001"), Some(&AiProposed::Updated));
    assert_eq!(plan.get("wall-003"), Some(&AiProposed::Deleted));
    assert_eq!(plan.get("wall-001"), None);
    assert_eq!(plan.get("wall-002"), None);
    let in_3d = marks_of(&preview.all_storeys_scene.meshes);
    assert_eq!(in_3d.get("wall-003"), Some(&AiProposed::Deleted));
    assert_eq!(in_3d.get("window-001"), None);
}

#[test]
fn in_full_access_a_view_override_changes_and_goes_at_once() {
    let user_data = UserDataFolder::new();
    let (orchestrator, project) = open(&user_data);

    let (orchestrator, _) = propose(
        orchestrator,
        AiMode::FullAccess,
        &[set(
            &["wall-003"],
            json!([{ "key": "pen", "value": 7 }, { "key": "color", "value": null }]),
        )],
    );
    let record: Value = serde_json::from_str(&text_of(&project, EXISTING)).unwrap();
    assert_eq!(record["parameters"], json!({ "pen": 7 }));

    propose(
        orchestrator.into_inner().unwrap(),
        AiMode::FullAccess,
        &[reset(&["wall-003"])],
    );
    assert!(!exists(&project, EXISTING));
}

/// A geometry with the reason and the way that changes it in every View; what the project lacks
/// with what there is.
#[test]
fn a_geometry_and_what_the_project_lacks_are_refused_and_nothing_is_written() {
    let mut elsewhere = set(&["wall-001"], red());
    elsewhere["change"]["viewId"] = json!("view-009");
    for (call, reasons) in [
        (
            set(&["wall-001"], json!([{ "key": "thickness", "value": 0.5 }])),
            &[
                "thickness gehört nicht zur Darstellung",
                "nie seine Geometrie",
                "color (Farbe)",
                "changeObjectParameters",
            ][..],
        ),
        (
            // Also beside a field that would do.
            set(
                &["wall-001"],
                json!([
                    { "key": "color", "value": "#cc0000" },
                    { "key": "offset", "value": 0.5 }
                ]),
            ),
            &["offset gehört nicht zur Darstellung"],
        ),
        (
            elsewhere,
            &["View view-009 gibt es im Projekt nicht; vorhanden: view-001 „Erdgeschoss“"],
        ),
        (
            set(
                &["wall-001"],
                json!([{ "key": "lineTypeRef", "value": "line-type-099" }]),
            ),
            &["Linientyp line-type-099 gibt es im Projekt nicht; vorhanden: line-type-001"],
        ),
        (
            reset(&["wall-001"]),
            &["Keinen View Override in View „Erdgeschoss“ (view-001) hat: Wand"],
        ),
    ] {
        let user_data = UserDataFolder::new();
        let (orchestrator, project) = open(&user_data);
        let before = files(&project);

        let (_, results) = propose(
            orchestrator,
            AiMode::FullAccess,
            std::slice::from_ref(&call),
        );

        assert!(
            results[0].contains("Eintrag 1 ist ungültig"),
            "{}",
            results[0]
        );
        for reason in reasons {
            assert!(results[0].contains(reason), "{reason}\nin\n{}", results[0]);
        }
        assert_eq!(files(&project), before, "{call}");
    }
}

/// The lock is that of the component, not of the record of the override: setting and removing are
/// blocked, the user is asked, and the one replacement leaves the locked wall out.
#[test]
fn a_component_locked_for_the_ai_keeps_its_drawing() {
    for call in [set(&["wall-003"], red()), reset(&["wall-003"])] {
        let user_data = UserDataFolder::new();
        let (mut orchestrator, project) = open(&user_data);
        lock_wall_003(&mut orchestrator);
        let before = files(&project);

        let (orchestrator, results) = propose(orchestrator, AiMode::FullAccess, &[call]);

        assert!(
            results[0].contains("Die Wand wall-003 ist für die KI gesperrt"),
            "{}",
            results[0]
        );
        assert_eq!(files(&project), before);
        let question = open_set(&orchestrator).entries[0].question.clone();
        let question = question.expect("a question to the user");
        assert_eq!(question.entity_ids, ["wall-003"]);
        assert!(question.unlockable);
    }

    let user_data = UserDataFolder::new();
    let (mut orchestrator, project) = open(&user_data);
    lock_wall_003(&mut orchestrator);
    let grey = text_of(&project, EXISTING);
    let mut without = set(&["wall-001"], red());
    without["replaces"] = json!(1);

    propose(
        orchestrator,
        AiMode::FullAccess,
        &[set(&["wall-001", "wall-003"], red()), without],
    );

    assert!(exists(&project, CREATED));
    assert_eq!(text_of(&project, EXISTING), grey);
}

fn lock_wall_003(orchestrator: &mut Orchestrator) {
    let locked = orchestrator
        .change_ai_access(&["wall-003".to_string()], AiAccess::Locked)
        .unwrap();
    assert_accepted(&locked);
}

/// Accepted alone, the colour of a wall not yet there would name nothing. Resetting it needs the
/// entry that sets it and the one that creates the wall.
#[test]
fn the_colour_of_a_wall_proposed_before_depends_on_it() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open(&user_data);

    let (orchestrator, results) = propose(
        orchestrator,
        AiMode::Approval,
        &[
            json!({ "change": {
                "type": "createWall", "baseStorey": "storey-ground",
                "start": [0.0, 9.0], "end": [4.0, 9.0],
                "parameters": [{ "key": "height", "value": 2.8 }, { "key": "thickness", "value": 0.24 }]
            }}),
            set(&["wall-005"], red()),
            reset(&["wall-005"]),
        ],
    );

    assert!(results[2].contains("Eintrag 3 gültig"), "{}", results[2]);
    let depends_on: Vec<Vec<u32>> = open_set(&orchestrator)
        .entries
        .iter()
        .map(|entry| entry.depends_on.clone())
        .collect();
    assert_eq!(depends_on, [vec![], vec![1], vec![1, 2]]);
}
