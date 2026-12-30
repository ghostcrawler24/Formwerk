//! KI legt eine Decke an (#435) at Seam B (ADR 0001): the AI proposes „Decke anlegen“
//! (`createSlab`) and „Decke aus Wänden“ (`createSlabFromWalls`, Zauberstab) with
//! `propose_change` to a scripted fake provider's script ([`ScriptedProvider`]), with the input
//! types of the UI; the kernel checks them like a change of the user.

use std::sync::{Arc, Mutex};

use ai_provider::{AiMessage, ScriptedProvider};
use application_orchestrator::ai::{
    AiCancel, AiChatLine, AiDecision, AiEntryStatus, AiMode, AiOpenSet, AiOrder, AiOrderEnd,
    AiOrderStatus, AiProposed, AiSetEntry, run_ai_order,
};
use application_orchestrator::{
    ChangeStatus, MeshStore, Orchestrator, ProjectState, SceneMesh, StoreyScene,
};
use serde_json::{Value, json};

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, geometry_of, orchestrator_with};

/// The fixture `fixture` open in a new orchestrator whose only AI provider is `provider`.
fn open_with(
    user_data: &UserDataFolder,
    fixture: &str,
    provider: Arc<ScriptedProvider>,
) -> (Mutex<Orchestrator>, ProjectFixture) {
    let project = support::fixture_project(fixture);
    let mut orchestrator = orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator.add_ai_provider("fake", "Fake", provider);
    (Mutex::new(orchestrator), project)
}

fn scripted(script: &str) -> Arc<ScriptedProvider> {
    Arc::new(ScriptedProvider::from_json(script).unwrap())
}

/// Runs the order `text` in `mode`; it must come to an answer.
fn order(orchestrator: &Mutex<Orchestrator>, text: &str, mode: AiMode) -> AiOrderEnd {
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

/// The entries of the AI Change Set the summary in `end` shows.
fn summary(end: &AiOrderEnd) -> Vec<AiSetEntry> {
    end.lines
        .iter()
        .filter_map(|line| match line {
            AiChatLine::ChangeSet { entries } => Some(entries.clone()),
            _ => None,
        })
        .flatten()
        .collect()
}

/// The script of an AI that proposes `changes` in one round, then answers.
fn proposing(changes: &[&str]) -> String {
    let calls: Vec<String> = changes
        .iter()
        .map(|change| {
            format!(r#"{{ "name": "propose_change", "arguments": {{ "change": {change} }} }}"#)
        })
        .collect();
    format!(
        r#"[ {{ "toolCalls": [{}] }}, {{ "text": "Vorschlag fertig." }} ]"#,
        calls.join(", ")
    )
}

/// „Decke aus Wänden“ at `point` on the ground Storey, along the inside of the walls, with a
/// thickness of 0.2 m.
fn slab_from_walls(point: [f64; 2]) -> String {
    format!(
        r#"{{ "type": "createSlabFromWalls", "baseStorey": "storey-ground",
            "point": [{}, {}], "edge": "inside", "slabId": null,
            "parameters": [ {{ "key": "thickness", "value": 0.2 }} ] }}"#,
        point[0], point[1]
    )
}

/// „Decke anlegen“ on the ground Storey with the outline `points`, all straight, 0.2 m thick.
fn slab(points: &[[f64; 2]]) -> String {
    let outline: Vec<String> = points
        .iter()
        .map(|[x, y]| format!(r#"{{ "point": [{x}, {y}], "bulge": 0 }}"#))
        .collect();
    format!(
        r#"{{ "type": "createSlab", "baseStorey": "storey-ground",
            "outline": [{}],
            "parameters": [ {{ "key": "thickness", "value": 0.2 }} ] }}"#,
        outline.join(", ")
    )
}

/// The script of an AI that proposes `changes` in one round and answers, then answers a
/// second order at once.
fn proposing_then_answering(changes: &[&str]) -> String {
    let mut script: Vec<Value> = serde_json::from_str(&proposing(changes)).unwrap();
    script.push(json!({ "text": "Ok." }));
    Value::Array(script).to_string()
}

/// The component `id` in the overview of the model the AI got with the last order, in the
/// system text of its last request.
fn in_overview(provider: &ScriptedProvider, id: &str) -> Value {
    let requests = provider.requests();
    let (_, overview) = requests[requests.len() - 1]
        .system
        .split_once(
            "Übersicht des Modells (JSON):
",
        )
        .expect("the system text holds the overview");
    let overview: Value = serde_json::from_str(overview).expect("the overview is JSON");
    overview["components"]
        .as_array()
        .unwrap()
        .iter()
        .find(|component| component["id"] == id)
        .unwrap_or_else(|| panic!("no {id} in {overview}"))
        .clone()
}

fn open_set(orchestrator: &Mutex<Orchestrator>) -> Option<AiOpenSet> {
    orchestrator.lock().unwrap().ai_open_set()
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

/// The points of the outline of the slab `id` in the scene of `state`, rounded to millimetres.
fn outline(state: &ProjectState, id: &str) -> Vec<[f64; 2]> {
    let slab = state
        .scenes
        .iter()
        .flat_map(|scene| scene.slabs.iter().flatten())
        .find(|slab| slab.entity_id == id)
        .unwrap_or_else(|| panic!("no slab {id}"));
    slab.outline
        .iter()
        .map(|point| point.point.map(|value| (value * 1000.0).round() / 1000.0))
        .collect()
}

#[test]
fn a_slab_by_the_magic_wand_over_a_room_of_four_walls_is_previewed_and_accepted() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open_with(
        &user_data,
        "ai-example-projects/raum",
        scripted(&proposing(&[&slab_from_walls([4.0, 3.0])])),
    );

    order(
        &orchestrator,
        "Lege eine Decke über den Raum",
        AiMode::Approval,
    );

    let set = open_set(&orchestrator).expect("an open AI Change Set");
    assert_eq!(set.entries.len(), 1, "{:?}", set.entries);
    assert_eq!(set.entries[0].status, AiEntryStatus::Open);
    assert_eq!(set.entries[0].title, "Decke aus Wänden");
    assert_eq!(
        proposed_meshes(&set),
        [("slab-001".to_string(), AiProposed::Created)]
    );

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
    assert_eq!(
        accepted.state.undo_steps,
        ["KI: Lege eine Decke über den Raum"]
    );
    let mut points = outline(&accepted.state, "slab-001");
    points.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert_eq!(
        points,
        [[0.12, 0.12], [0.12, 5.88], [7.88, 0.12], [7.88, 5.88]],
        "the outline follows the inside of the walls"
    );
    assert_eq!(open_set(&orchestrator), None);
}

#[test]
fn a_slab_whose_outline_crosses_itself_is_blocked_with_the_kernels_reason() {
    let user_data = UserDataFolder::new();
    // A bow tie: the second and the fourth piece cross.
    let bow_tie = slab(&[[0.0, 0.0], [4.0, 4.0], [4.0, 0.0], [0.0, 4.0]]);
    let (orchestrator, _project) = open_with(
        &user_data,
        "ai-example-projects/raum",
        scripted(&proposing(&[&bow_tie])),
    );

    let end = order(&orchestrator, "Lege eine Decke an", AiMode::Approval);

    let entries = summary(&end);
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert_eq!(entries[0].status, AiEntryStatus::Blocked);
    assert!(
        entries[0]
            .message
            .as_deref()
            .is_some_and(|message| message.contains("crosses itself")),
        "the kernel's message: {:?}",
        entries[0].message
    );
    assert_eq!(open_set(&orchestrator), None, "nothing to decide");
}

#[test]
fn the_overview_names_the_slab_with_outline_top_thickness_area_and_storey() {
    let user_data = UserDataFolder::new();
    let provider = scripted(&proposing_then_answering(&[&slab_from_walls([4.0, 3.0])]));
    let (orchestrator, _project) =
        open_with(&user_data, "ai-example-projects/raum", provider.clone());

    let end = order(
        &orchestrator,
        "Lege eine Decke über den Raum",
        AiMode::FullAccess,
    );
    let entries = summary(&end);
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert_eq!(entries[0].status, AiEntryStatus::Accepted, "{entries:?}");
    order(&orchestrator, "Wo ist die Decke?", AiMode::Ask);

    let slab = in_overview(&provider, "slab-001");
    assert_eq!(slab["type"], "slab");
    assert_eq!(slab["storeys"], json!(["storey-ground"]));
    let values = &slab["keyValues"];
    let mut outline: Vec<[f64; 2]> = serde_json::from_value(values["outline"].clone())
        .expect("a straight outline is a list of points [x, y]");
    outline.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert_eq!(
        outline,
        [[0.12, 0.12], [0.12, 5.88], [7.88, 0.12], [7.88, 5.88]]
    );
    assert_eq!(values["cutouts"], 0);
    assert_eq!(values["thickness"], 0.2);
    assert_eq!(values["top"], 0.0);
    assert_eq!(values["bottom"], -0.2);
    // 7.76 × 5.76 m inside the walls.
    let area = values["areaNet"].as_f64().unwrap();
    assert!((area - 44.6976).abs() < 1e-6, "{values}");
    assert!(values.get("slopes").is_none(), "{values}");
}

#[test]
fn a_slab_whose_base_storey_the_ai_changes_goes_along_to_that_storey() {
    let user_data = UserDataFolder::new();
    let to_upper = r#"{ "type": "changeObjectParameters", "entityIds": ["slab-001"],
        "settings": [ { "key": "baseStorey", "value": "storey-upper" } ] }"#;
    let provider = scripted(&proposing_then_answering(&[
        &slab(&[[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0]]),
        to_upper,
    ]));
    // The upper Storey lies at 3 m.
    let (orchestrator, _project) = open_with(&user_data, "valid-two-storeys", provider.clone());

    let end = order(
        &orchestrator,
        "Lege eine Decke ins Obergeschoss",
        AiMode::FullAccess,
    );

    let entries = summary(&end);
    assert_eq!(entries.len(), 2, "{entries:?}");
    assert!(
        entries
            .iter()
            .all(|entry| entry.status == AiEntryStatus::Accepted),
        "{entries:?}"
    );
    order(&orchestrator, "Wo ist die Decke?", AiMode::Ask);
    let slab = in_overview(&provider, "slab-001");
    assert_eq!(slab["storeys"], json!(["storey-upper"]));
    assert_eq!(slab["keyValues"]["top"], 3.0);
    assert_eq!(slab["keyValues"]["bottom"], 2.8);
    let state = orchestrator.lock().unwrap().project_state().unwrap();
    let upper = state
        .scenes
        .iter()
        .find(|scene| scene.storey_id == "storey-upper")
        .unwrap();
    let slabs: Vec<(&str, f64)> = upper
        .slabs
        .iter()
        .flatten()
        .map(|slab| (slab.entity_id.as_str(), slab.top))
        .collect();
    assert_eq!(slabs, [("slab-001", 3.0)]);
}

#[test]
fn describe_type_slab_says_on_which_storey_the_slab_over_a_room_lies() {
    let user_data = UserDataFolder::new();
    let provider = scripted(
        r#"[ { "toolCalls": [{ "name": "describe_type", "arguments": { "name": "slab" } }] },
             { "text": "Fertig." } ]"#,
    );
    let (orchestrator, _project) =
        open_with(&user_data, "ai-example-projects/raum", provider.clone());

    order(&orchestrator, "Wie liegt eine Decke?", AiMode::Ask);

    let requests = provider.requests();
    let slab = match requests[1].messages.last() {
        Some(AiMessage::ToolResults { results }) => results[0].content.clone(),
        other => panic!("the last message should hold the description, is {other:?}"),
    };
    let rule = slab
        .lines()
        .find(|line| line.contains("über einem Raum"))
        .unwrap_or_else(|| panic!("no rule for the slab over a room in\n{slab}"));
    for part in [
        "Geschoss darüber",
        "Oberkante",
        "Unterkante",
        "top",
        "bottom",
        "Startpunkt",
        "baseOffset",
        "Geschosshöhe",
        "Übersicht",
    ] {
        assert!(rule.contains(part), "the rule should say {part}: {rule}");
    }
}

// --- #436: the AI edits a slab like the UI --------------------------------------------------

/// A slope divider of the slab `slab-001` of the room, from `from` to `to`.
fn divider(from: [f64; 2], to: [f64; 2]) -> String {
    format!(
        r#"{{ "type": "editSlabSlope", "slabId": "slab-001",
            "operation": {{ "kind": "setDivider", "index": null,
                "from": [{}, {}], "to": [{}, {}] }} }}"#,
        from[0], from[1], to[0], to[1]
    )
}

/// A slope arrow on the slab `slab-001` of the room.
fn arrow(start: [f64; 2], direction: [f64; 2], slope: f64) -> String {
    format!(
        r#"{{ "type": "editSlabSlope", "slabId": "slab-001",
            "operation": {{ "kind": "set", "index": null,
                "slope": {{ "start": [{}, {}], "direction": [{}, {}], "slope": {slope},
                    "layer": null }} }} }}"#,
        start[0], start[1], direction[0], direction[1]
    )
}

#[test]
fn a_cutout_the_ai_proposes_is_previewed_by_its_title_and_accepted() {
    let user_data = UserDataFolder::new();
    let cutout = r#"{ "type": "createSlabCutout", "slabId": "slab-001",
        "ring": [ { "point": [2.0, 1.5], "bulge": 0 }, { "point": [4.0, 1.5], "bulge": 0 },
                  { "point": [4.0, 3.0], "bulge": 0 }, { "point": [2.0, 3.0], "bulge": 0 } ] }"#;
    let (orchestrator, _project) = open_with(
        &user_data,
        "ai-example-projects/raum-mit-decke",
        scripted(&proposing(&[cutout])),
    );

    order(&orchestrator, "Spare ein Loch aus", AiMode::Approval);

    let set = open_set(&orchestrator).expect("an open AI Change Set");
    assert_eq!(set.entries.len(), 1, "{:?}", set.entries);
    assert_eq!(set.entries[0].title, "Aussparung anlegen");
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
    assert_eq!(accepted.state.undo_steps, ["KI: Spare ein Loch aus"]);
}

#[test]
fn a_cutout_the_ai_proposes_outside_the_slab_is_blocked() {
    let user_data = UserDataFolder::new();
    let cutout = r#"{ "type": "createSlabCutout", "slabId": "slab-001",
        "ring": [ { "point": [20.0, 20.0], "bulge": 0 }, { "point": [21.0, 20.0], "bulge": 0 },
                  { "point": [21.0, 21.0], "bulge": 0 } ] }"#;
    let (orchestrator, _project) = open_with(
        &user_data,
        "ai-example-projects/raum-mit-decke",
        scripted(&proposing(&[cutout])),
    );

    let end = order(&orchestrator, "Spare aus", AiMode::Approval);

    let entries = summary(&end);
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert_eq!(entries[0].status, AiEntryStatus::Blocked, "{entries:?}");
    assert_eq!(open_set(&orchestrator), None, "nothing to decide");
}

#[test]
fn an_edge_the_ai_offsets_moves_the_outline_like_the_ui() {
    let user_data = UserDataFolder::new();
    let offset = r#"{ "type": "editSlabOutline", "slabId": "slab-001",
        "ring": { "kind": "outline" },
        "operation": { "kind": "offsetEdge", "edge": 1, "distance": 0.5 } }"#;
    let (orchestrator, _project) = open_with(
        &user_data,
        "ai-example-projects/raum-mit-decke",
        scripted(&proposing(&[offset])),
    );

    order(&orchestrator, "Verlängere die Decke", AiMode::Approval);

    let set = open_set(&orchestrator).expect("an open AI Change Set");
    assert_eq!(set.entries[0].title, "Kante versetzen");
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
    let mut points = outline(&accepted.state, "slab-001");
    points.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert_eq!(
        points,
        [[0.12, 0.12], [0.12, 5.88], [8.38, 0.12], [8.38, 5.88]]
    );
}

#[test]
fn two_slope_areas_the_ai_sets_with_a_divider_show_as_slopes_in_the_overview() {
    let user_data = UserDataFolder::new();
    let provider = scripted(&proposing_then_answering(&[
        &divider([4.0, 0.12], [4.0, 5.88]),
        &arrow([0.12, 3.0], [1.0, 0.0], 0.02),
        &arrow([7.88, 3.0], [-1.0, 0.0], 0.02),
    ]));
    let (orchestrator, _project) = open_with(
        &user_data,
        "ai-example-projects/raum-mit-decke",
        provider.clone(),
    );

    let end = order(&orchestrator, "Gib der Decke ein Tal", AiMode::FullAccess);

    let entries = summary(&end);
    assert_eq!(entries.len(), 3, "{entries:?}");
    assert!(
        entries
            .iter()
            .all(|entry| entry.status == AiEntryStatus::Accepted),
        "{entries:?}"
    );
    assert_eq!(entries[0].title, "Teilungslinie setzen");
    assert_eq!(entries[1].title, "Gefälle setzen");
    order(&orchestrator, "Wie fällt die Decke?", AiMode::Ask);
    let slopes = in_overview(&provider, "slab-001")["keyValues"]["slopes"].clone();
    assert_eq!(slopes.as_array().map(Vec::len), Some(2), "{slopes}");
    assert_eq!(slopes[0]["slope"], 0.02, "{slopes}");
    assert_eq!(slopes[0]["start"], json!([0.12, 3.0]), "{slopes}");
    // The system text says where top and bottom of a slab in slope lie.
    let requests = provider.requests();
    let system = &requests[requests.len() - 1].system;
    assert!(
        system.contains("top und bottom die Höhen ihrer Ober- und Unterkante")
            && system.contains("am Startpunkt (start)"),
        "{system}"
    );
}

#[test]
fn slope_areas_that_do_not_meet_are_blocked_and_the_ai_does_not_repair_the_warning() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open_with(
        &user_data,
        "ai-example-projects/raum-mit-decke",
        scripted(&proposing(&[
            &divider([4.0, 0.12], [4.0, 5.88]),
            &arrow([0.12, 3.0], [1.0, 0.0], 0.02),
            &arrow([7.88, 3.0], [-1.0, 0.0], 0.03),
        ])),
    );

    let end = order(&orchestrator, "Gib der Decke ein Tal", AiMode::FullAccess);

    let entries = summary(&end);
    assert_eq!(entries.len(), 3, "{entries:?}");
    assert_eq!(entries[0].status, AiEntryStatus::Accepted, "{entries:?}");
    assert_eq!(entries[1].status, AiEntryStatus::Accepted, "{entries:?}");
    assert_eq!(entries[2].status, AiEntryStatus::Blocked, "{entries:?}");
    assert!(
        entries[2]
            .message
            .as_deref()
            .is_some_and(|message| message.contains("do not meet")),
        "the kernel's message: {:?}",
        entries[2].message
    );
}

// --- #480: contour pen, Line Type and Surfaces of the slab ----------------------------------

/// „Einstellungen ändern“: the slab over the room gets wood on top, plaster below and the
/// contour pen 3.
const SURFACES_AND_PEN: &str = r#"{ "type": "changeObjectParameters", "entityIds": ["slab-001"],
    "settings": [ { "key": "sideSurfaces.top", "value": "surface-wood" },
                  { "key": "sideSurfaces.bottom", "value": "surface-plaster" },
                  { "key": "cutContourPen", "value": 3 } ] }"#;

/// The Surface the faces `face` of `slab-001` show in `meshes`, whose geometry `store` has.
fn surface_of(store: &MeshStore, meshes: &[SceneMesh], face: &str) -> Option<String> {
    meshes
        .iter()
        .filter(|mesh| mesh.entity_id == "slab-001")
        .flat_map(|mesh| geometry_of(store, mesh).groups.clone())
        .find(|group| group.name == face)
        .unwrap_or_else(|| panic!("no face {face} of slab-001"))
        .surface_id
}

/// The pens of the outlines of `slab-001` in the floor plans `scenes`.
fn contour_pens(scenes: &[StoreyScene]) -> Vec<u32> {
    scenes
        .iter()
        .flat_map(|scene| &scene.outlines)
        .filter(|outline| outline.entity_id == "slab-001")
        .map(|outline| outline.pen)
        .collect()
}

#[test]
fn the_surfaces_and_the_pen_the_ai_gives_the_slab_show_in_the_preview_and_then_in_the_project() {
    let user_data = UserDataFolder::new();
    let provider = scripted(&proposing_then_answering(&[SURFACES_AND_PEN]));
    // The slab over the room lies on the Storey above it, whose floor plan shows it from
    // above; that of the ground Storey does not, it lies above its cut plane.
    let project = support::fixture_project("ai-example-projects/raum-mit-decke");
    project.write(
        "storeys.json",
        json!({
            "recordSchemaVersion": 1,
            "type": "storeyCollection",
            "storeys": [
                { "id": "storey-ground", "name": "Erdgeschoss", "elevation": 0.0 },
                { "id": "storey-upper", "name": "Obergeschoss", "elevation": 3.0 }
            ]
        })
        .to_string(),
    );
    let file = project.path().join("objects/slab-001/object.json");
    let on_the_upper_storey = std::fs::read_to_string(&file)
        .unwrap()
        .replace("storey-ground", "storey-upper")
        .replace("\"baseOffset\": 3.0", "\"baseOffset\": 0.0");
    project.write("objects/slab-001/object.json", on_the_upper_storey);
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator.add_ai_provider("fake", "Fake", provider.clone());
    let store = orchestrator.mesh_store();
    let orchestrator = Mutex::new(orchestrator);
    let before = orchestrator.lock().unwrap().project_state().unwrap();
    assert_eq!(contour_pens(&before.scenes), [1], "pen 1 without one");
    assert_ne!(
        surface_of(&store, &before.all_storeys_scene.meshes, "top").as_deref(),
        Some("surface-wood")
    );

    order(
        &orchestrator,
        "Gib der Decke oben Holz, unten Putz und den Konturstift 3",
        AiMode::Approval,
    );

    let set = open_set(&orchestrator).expect("an open AI Change Set");
    assert_eq!(set.entries.len(), 1, "{:?}", set.entries);
    assert_eq!(set.entries[0].title, "Einstellungen ändern");
    assert_eq!(
        proposed_meshes(&set),
        [("slab-001".to_string(), AiProposed::Updated)]
    );
    let preview = &set.preview.all_storeys_scene.meshes;
    assert_eq!(
        surface_of(&store, preview, "top").as_deref(),
        Some("surface-wood")
    );
    assert_eq!(
        surface_of(&store, preview, "bottom").as_deref(),
        Some("surface-plaster")
    );
    assert_eq!(contour_pens(&set.preview.scenes), [3]);
    let untouched: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert!(
        untouched["parameters"].get("sideSurfaces").is_none(),
        "a proposal writes nothing: {untouched}"
    );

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
    let meshes = &accepted.state.all_storeys_scene.meshes;
    assert_eq!(
        surface_of(&store, meshes, "top").as_deref(),
        Some("surface-wood")
    );
    assert_eq!(
        surface_of(&store, meshes, "bottom").as_deref(),
        Some("surface-plaster")
    );
    assert_eq!(contour_pens(&accepted.state.scenes), [3]);
    let record: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(
        record["parameters"]["sideSurfaces"],
        json!({ "top": "surface-wood", "bottom": "surface-plaster" })
    );
    assert_eq!(record["parameters"]["cutContourPen"], 3);

    // The AI of the next order knows them from the overview.
    order(&orchestrator, "Wie sieht die Decke aus?", AiMode::Ask);
    let values = in_overview(&provider, "slab-001")["keyValues"].clone();
    assert_eq!(values["cutContourPen"], 3, "{values}");
    assert_eq!(
        values["sideSurfaces"],
        json!({
            "top": { "id": "surface-wood", "name": "Holz" },
            "bottom": { "id": "surface-plaster", "name": "Putz" }
        }),
        "{values}"
    );
    assert!(values.get("cutContourLineType").is_none(), "{values}");
}

#[test]
fn a_new_slab_of_the_ai_takes_pen_and_surface_among_its_parameters() {
    let user_data = UserDataFolder::new();
    let with_surface = r#"{ "type": "createSlab", "baseStorey": "storey-ground",
        "outline": [ { "point": [0.0, 0.0], "bulge": 0 }, { "point": [8.0, 0.0], "bulge": 0 },
                     { "point": [8.0, 6.0], "bulge": 0 }, { "point": [0.0, 6.0], "bulge": 0 } ],
        "parameters": [ { "key": "thickness", "value": 0.2 },
                        { "key": "cutContourPen", "value": 5 },
                        { "key": "surface", "value": "surface-wood" } ] }"#;
    let provider = scripted(&proposing_then_answering(&[with_surface]));
    let (orchestrator, _project) =
        open_with(&user_data, "ai-example-projects/raum", provider.clone());

    let end = order(
        &orchestrator,
        "Lege eine Decke aus Holz an",
        AiMode::FullAccess,
    );
    let entries = summary(&end);
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert_eq!(entries[0].status, AiEntryStatus::Accepted, "{entries:?}");
    order(&orchestrator, "Wie sieht die Decke aus?", AiMode::Ask);

    let values = in_overview(&provider, "slab-001")["keyValues"].clone();
    assert_eq!(values["cutContourPen"], 5, "{values}");
    assert_eq!(
        values["surface"],
        json!({ "id": "surface-wood", "name": "Holz" }),
        "{values}"
    );
    assert!(values.get("sideSurfaces").is_none(), "{values}");
}
