//! The floor plans shown first, the rest piece by piece (#667, ADR 0024) at Seam B (ADR 0001):
//! with `set_later_drawing` the answer to opening and to a change has the floor plans shown, made
//! from the parameters without a body; `draw_pending` brings the others and the bodies, until the
//! state is exactly the one computed at once. The profiler counts what is computed, the fake
//! geometry engine the bodies, and [`Ui`] puts the pieces into the state as the UI does.

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use ai_provider::ScriptedProvider;
use application_orchestrator::ai::{AiCancel, AiMode, AiOrder, AiOrderStatus, run_ai_order};
use application_orchestrator::{
    CadAttributeKind, CompareBase, DisplayStyle, NewSavedView, NewWindow, OpeningAnchor,
    Orchestrator, OrchestratorError, ParameterSetting, ParameterValue, ProgressAction,
    ProjectState, SavedViewSetting, ScenePart, ScenePlace, Stage, StoreyEntry, StoreyScene,
    WallEnd, WallEndRef, WallSide,
};
use geometry::{DisplayMesh, GeometryEngine, GeometryError, Solid};
use serde_json::json;

mod support;
use support::display_ui::Ui;
use support::{
    FakeEngine, ProjectFixture, REJECTION, UserDataFolder, WholeState, assert_accepted,
    combination, hide_machine_git_configuration, orchestrator_with, pen_set, positions_of,
    set_test_author, wall_from, without_revision,
};

const GROUND: &str = "storey-ground";
const UMBAU: &str = "saved-view-001";
const TRAGWERK: &str = "saved-view-002";
/// A Layer Combination that hides `layer-002`, so that wall-001 ends square.
const STRUCTURE: &str = "layer-combination-001";
/// The supplied Umbau-Filter „Abbruch und Bestand“, which hides what is new.
const WITHOUT_NEW: &str = "renovation-filter-003";

/// A house with its last Model Commit, and the IDs of its Storeys from the lowest.
struct House {
    folder: ProjectFixture,
    user_data: UserDataFolder,
    storeys: [String; 3],
}

impl House {
    /// On the ground Storey the existing wall-001 with the new window-001 and, connected at its
    /// end and on a Layer of its own, wall-002; wall-003 on the first floor, wall-004 on the
    /// second; two Saved Views of the ground Storey.
    fn new() -> Self {
        hide_machine_git_configuration();
        let (folder, user_data) = (
            ProjectFixture::empty_folder("Musterhaus"),
            UserDataFolder::new(),
        );
        project_kernel::create_project(folder.path()).unwrap();
        let write = |path: &str, json: serde_json::Value| {
            folder.write(path, serde_json::to_string_pretty(&json).unwrap());
        };
        write(
            "cad/layers.json",
            json!({ "recordSchemaVersion": 1, "entries": [
                { "id": "layer-001", "name": "Tragwerk", "visible": true },
                { "id": "layer-002", "name": "Vorsatzschale", "visible": true }
            ]}),
        );
        write(
            "cad/layer-combinations.json",
            json!({ "recordSchemaVersion": 1, "entries": [
                { "id": STRUCTURE, "name": "Tragwerk", "layers": [
                    { "layerRef": "layer-001", "visible": true, "locked": false,
                      "wireframe": false, "intersectionGroup": 1 },
                    { "layerRef": "layer-002", "visible": false, "locked": false,
                      "wireframe": false, "intersectionGroup": 1 }
                ]}
            ]}),
        );
        let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
        orchestrator.open_project(folder.path()).unwrap();
        set_test_author(folder.path());
        let storey = |id: Option<&str>, name: &str, elevation: f64| StoreyEntry {
            id: id.map(str::to_string),
            name: name.to_string(),
            elevation,
            height: 3.0,
        };
        let changed = orchestrator
            .change_storeys(&[
                storey(Some(GROUND), "Erdgeschoss", 0.0),
                storey(None, "1. Obergeschoss", 3.0),
                storey(None, "2. Obergeschoss", 6.0),
            ])
            .unwrap();
        assert_accepted(&changed);
        let id = |index: usize| changed.state.storeys[index].id.clone();
        let storeys = [id(0), id(1), id(2)];
        for (storey, start, end, layer) in [
            (0, [0.0, 0.0], [4.0, 0.0], "layer-001"),
            (0, [4.0, 0.0], [4.0, 3.0], "layer-002"),
            (1, [0.0, 0.0], [4.0, 0.0], "layer-001"),
            (2, [0.0, 0.0], [4.0, 0.0], "layer-001"),
        ] {
            let mut wall = wall_from(start, end);
            wall.base_storey = storeys[storey].clone();
            wall.parameters.push(text("layerRef", layer));
            wall.parameters.push(text("renovationStatus", "existing"));
            if layer == "layer-002" {
                wall.connections.start = vec![WallEndRef {
                    wall_id: "wall-001".to_string(),
                    end: WallEnd::End,
                }];
            }
            assert_accepted(&orchestrator.create_wall(&wall).unwrap());
        }
        let window = NewWindow {
            host_ref: "wall-001".to_string(),
            distance: 2.0,
            anchor: OpeningAnchor::Center,
            exterior_side: WallSide::Left,
            parameters: vec![text("renovationStatus", "new")],
        };
        assert_accepted(&orchestrator.create_window(&window).unwrap());
        for name in ["Umbau", "Tragwerk"] {
            let created = orchestrator
                .create_saved_view(&NewSavedView {
                    view_id: "view-001".to_string(),
                    name: name.to_string(),
                    scale: 50.0,
                    region: None,
                    combinations: Vec::new(),
                    override_rules: Vec::new(),
                    own_of: None,
                    display_style: Default::default(),
                })
                .unwrap();
            assert_accepted(&created);
        }
        orchestrator.model_commit("Haus", "").unwrap();
        Self {
            folder,
            user_data,
            storeys,
        }
    }

    fn path(&self) -> &Path {
        self.folder.path()
    }

    /// An orchestrator as the App has it, with the house open; the profile is that of opening.
    fn open(&self, engine: &FakeEngine) -> (Orchestrator, ProjectState) {
        let mut orchestrator = orchestrator_with(engine.clone(), &self.user_data);
        orchestrator.set_later_drawing(true);
        let state = orchestrator
            .profiled("open_project", |orchestrator| {
                orchestrator.open_project(self.path())
            })
            .unwrap();
        (orchestrator, state)
    }

    /// The whole state of the house as an orchestrator gives it that computes everything at once,
    /// after `session`.
    fn at_once(&self, engine: FakeEngine, session: impl Fn(&mut Orchestrator)) -> ProjectState {
        let user_data = UserDataFolder::new();
        let mut orchestrator = orchestrator_with(engine, &user_data);
        orchestrator.open_project(self.path()).unwrap();
        session(&mut orchestrator);
        let state = orchestrator.project_state().unwrap();
        assert_eq!(state.pending, None);
        state
    }

    fn storey(&self, index: usize) -> ScenePlace {
        ScenePlace::Storey(self.storeys[index].clone())
    }

    fn below(&self, index: usize) -> ScenePlace {
        ScenePlace::BelowStorey(self.storeys[index].clone())
    }
}

fn text(key: &str, value: &str) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Text(value.to_string())),
    }
}

/// What is pending in `state`: the floor plans, and whether bodies are.
fn pending(state: &ProjectState) -> (Vec<ScenePlace>, bool) {
    let pending = state.pending.clone();
    pending.map_or_else(Default::default, |pending| (pending.plans, pending.model))
}

/// Draws what is pending and puts it into `ui` until nothing is; then the UI has the state of the
/// orchestrator. What was pending after each piece.
#[track_caller]
fn finish(orchestrator: &mut Orchestrator, ui: &mut Ui) -> Vec<(Vec<ScenePlace>, bool)> {
    let mut after = Vec::new();
    while ui.state.pending.is_some() {
        ui.take(&orchestrator.draw_pending().unwrap());
        after.push(pending(&ui.state));
        assert!(after.len() < 100, "it comes to an end: {after:?}");
    }
    assert_eq!(ui.state, orchestrator.project_state().unwrap());
    after
}

/// `state` without what only the session knows: its Undo Steps and the number of its drawing.
fn without_steps(state: ProjectState) -> ProjectState {
    ProjectState {
        undo: None,
        undo_steps: Vec::new(),
        redo: None,
        ..without_revision(state)
    }
}

fn parts(scene: &StoreyScene) -> Vec<&str> {
    ids(&scene.parts)
}

fn ids(parts: &[ScenePart]) -> Vec<&str> {
    let parts = parts.iter();
    parts.map(|part| part.entity_id.as_str()).collect()
}

/// The components with pieces in the floor plan.
fn planned(scene: &StoreyScene) -> Vec<&str> {
    let keys = scene.plan_keys.iter().flatten();
    keys.map(|key| key.entity_id.as_str()).collect()
}

/// How many components had the pieces of their plan made in the last action, and how many bodies
/// were built.
fn computed(orchestrator: &Orchestrator) -> (u32, u32) {
    let profile = orchestrator.last_profile().unwrap();
    (profile.planned(), profile.cache_misses())
}

fn raise(orchestrator: &mut Orchestrator, wall: &str, height: f64) -> ProjectState {
    let changed = orchestrator
        .profiled("change_object_parameters", |orchestrator| {
            orchestrator.change_object_parameters(
                &[wall.to_string()],
                &[ParameterSetting::number("height", height)],
            )
        })
        .unwrap();
    assert_accepted(&changed);
    changed.state
}

/// `orchestrator` with an open AI Change Set that deletes wall-004.
fn with_proposed_deletion(mut orchestrator: Orchestrator) -> Orchestrator {
    let script = r#"[ { "toolCalls": [ { "name": "propose_change", "arguments": { "change": {
        "type": "deleteObjects", "entityIds": ["wall-004"] } } } ] }, { "text": "Fertig." } ]"#;
    let provider = ScriptedProvider::from_json(script).unwrap();
    orchestrator.add_ai_provider("fake", "Fake", Arc::new(provider));
    let orchestrator = Mutex::new(orchestrator);
    let order = AiOrder {
        max_rounds: None,
        text: "Wand löschen".to_string(),
        mode: AiMode::Approval,
        provider: None,
        model: None,
    };
    let end = run_ai_order(&orchestrator, &order, &AiCancel::new());
    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    orchestrator.into_inner().unwrap()
}

/// The Mesh Keys and Plan-Geometrie-Schlüssel the scenes of `state` name.
fn keys(state: &ProjectState) -> Vec<String> {
    let meshes = state.scenes.iter().flat_map(|scene| &scene.meshes);
    let meshes = meshes.chain(&state.all_storeys_scene.meshes);
    let plans = state.scenes.iter().flat_map(|scene| &scene.plan_keys);
    meshes
        .map(|mesh| mesh.mesh_key.clone())
        .chain(plans.flatten().filter_map(|key| key.geometry_key.clone()))
        .collect()
}

/// Does `step` while something is pending, and a piece has just come: that piece is then for an
/// older state, and what comes afterwards ends in the state of the folder computed at once.
#[track_caller]
fn while_pending(
    house: &House,
    orchestrator: &mut Orchestrator,
    step: impl FnOnce(&mut Orchestrator) -> ProjectState,
) {
    assert!(orchestrator.project_state().unwrap().pending.is_some());
    let piece = orchestrator.draw_pending().unwrap();

    let state = step(orchestrator);

    assert!(state.scene_revision > piece.scene_revision);
    let mut ui = Ui::of(state);
    finish(orchestrator, &mut ui);
    let at_once = house.at_once(FakeEngine::new(), |_| {});
    assert_eq!(ui.state.scenes, at_once.scenes);
    assert_eq!(ui.state.scenes_below, at_once.scenes_below);
    assert_eq!(ui.state.all_storeys_scene, at_once.all_storeys_scene);
    assert_eq!(ui.state.geometry_hints, at_once.geometry_hints);
}

/// [`FakeEngine`], which takes longer for each body than a step of `draw_pending` lasts.
struct SlowEngine(FakeEngine);

impl GeometryEngine for SlowEngine {
    fn tessellate(&self, solid: &Solid, entity_id: &str) -> Result<DisplayMesh, GeometryError> {
        thread::sleep(Duration::from_millis(60));
        self.0.tessellate(solid, entity_id)
    }

    fn geometry_version(&self) -> u32 {
        self.0.geometry_version()
    }
}

#[test]
fn opening_computes_the_floor_plan_shown_and_no_body_and_names_the_rest() {
    let house = House::new();
    let engine = FakeEngine::new();

    let (orchestrator, state) = house.open(&engine);

    assert_eq!(
        pending(&state),
        (vec![house.storey(1), house.storey(2)], true)
    );
    assert_eq!(engine.built_walls(), Vec::<String>::new());
    let [ground, first, second] = &state.scenes[..] else {
        panic!("three Storeys: {:?}", state.scenes)
    };
    let shown = ["wall-001", "wall-002", "window-001"];
    assert_eq!(parts(ground), shown);
    assert_eq!(planned(ground), shown);
    assert_eq!(computed(&orchestrator), (3, 0));
    assert!(!ground.cut_polygons.is_empty());
    assert!(ground.meshes.is_empty(), "the bodies come later");
    let keys: Vec<String> = ground
        .plan_keys
        .iter()
        .flatten()
        .filter_map(|key| key.geometry_key.clone())
        .collect();
    assert!(orchestrator.mesh_store().meshes(&keys).missing.is_empty());
    // The others stand there with their components, so that they are not taken for empty.
    for (scene, wall) in [(first, "wall-003"), (second, "wall-004")] {
        assert_eq!(parts(scene), [wall]);
        assert_eq!(scene.walls.len(), 1, "{wall}");
        assert_eq!(planned(scene), Vec::<&str>::new(), "{wall}");
        assert!(scene.cut_polygons.is_empty() && scene.meshes.is_empty());
    }
    // So do those of 3D.
    assert!(state.all_storeys_scene.meshes.is_empty());
    let mut in_model = ids(&state.all_storeys_scene.parts);
    in_model.sort_unstable();
    let all = ["wall-001", "wall-002", "wall-003", "wall-004", "window-001"];
    assert_eq!(in_model, all);
    // What does not come from the scenes is complete.
    let at_once = house.at_once(FakeEngine::new(), |_| {});
    assert_eq!(state.diagnostics, at_once.diagnostics);
    assert_eq!(state.geometry_hints, at_once.geometry_hints);
    assert_eq!(
        state.all_storeys_scene.parts,
        at_once.all_storeys_scene.parts
    );
    let list = orchestrator.component_list().unwrap();
    assert_eq!(list.len(), 5);
    let window = list.iter().find(|entry| entry.id == "window-001").unwrap();
    assert!(window.quantities.is_some());
}

#[test]
fn a_wall_says_where_its_floor_is_before_its_body_is_built() {
    let house = House::new();
    let (mut orchestrator, _) = house.open(&FakeEngine::new());
    let mut raised = wall_from([0.0, 5.0], [4.0, 5.0]);
    raised.base_storey = house.storeys[2].clone();
    raised
        .parameters
        .push(ParameterSetting::number("baseOffset", 0.25));
    assert_accepted(&orchestrator.create_wall(&raised).unwrap());
    let state = orchestrator.project_state().unwrap();
    let floors = |state: &ProjectState| -> Vec<(String, f64)> {
        let walls = state.scenes.iter().flat_map(|scene| &scene.walls);
        walls
            .map(|wall| (wall.entity_id.clone(), wall.floor))
            .collect()
    };
    let expected = [
        ("wall-001", 0.0),
        ("wall-002", 0.0),
        ("wall-003", 3.0),
        ("wall-004", 6.0),
        ("wall-005", 6.25),
    ]
    .map(|(wall, floor)| (wall.to_string(), floor));

    assert!(pending(&state).1, "the bodies are still to come");
    assert_eq!(floors(&state), expected);

    let mut ui = Ui::of(state);
    finish(&mut orchestrator, &mut ui);
    assert_eq!(floors(&ui.state), expected);
    for (wall, floor) in expected {
        let positions = positions_of(&orchestrator, &ui.state, &wall);
        let heights = positions.iter().skip(2).step_by(3);
        let lowest = heights.fold(f64::INFINITY, |lowest, z| lowest.min(f64::from(*z)));
        assert_eq!(lowest, floor, "the body of {wall} stands on its floor");
    }
}

#[test]
fn piece_by_piece_it_becomes_exactly_the_state_computed_at_once() {
    let house = House::new();
    let (mut orchestrator, state) = house.open(&FakeEngine::new());
    let mut ui = Ui::of(state);

    let after = finish(&mut orchestrator, &mut ui);

    // The neighbour first, the bodies last.
    assert_eq!(after[0], (vec![house.storey(2)], true));
    assert_eq!(after[1], (vec![], true));
    assert_eq!(after.last(), Some(&(vec![], false)));
    let at_once = house.at_once(FakeEngine::new(), |_| {});
    assert_eq!(without_steps(ui.state), without_steps(at_once));
}

#[test]
fn what_the_app_shows_comes_first_with_the_storey_that_shows_through() {
    let house = House::new();
    let (mut orchestrator, state) = house.open(&FakeEngine::new());
    let mut ui = Ui::of(state.clone());

    // Telling what is shown computes nothing and is no other state.
    orchestrator
        .profiled("show_plans", |orchestrator| {
            orchestrator.show_plans(vec![house.storey(2), house.below(2)], true)
        })
        .unwrap();
    assert_eq!(computed(&orchestrator), (0, 0));
    assert_eq!(orchestrator.project_state().unwrap(), state);

    let after = finish(&mut orchestrator, &mut ui);

    assert_eq!(after[0], (vec![house.storey(1)], true));
    // The Storey below is drawn as in its own floor plan, so that one is meant.
    assert_eq!(after[1], (vec![], true));
    assert_eq!(after.last(), Some(&(vec![], false)));
}

#[test]
fn a_3d_view_shown_comes_before_the_floor_plans_nobody_sees() {
    let house = House::new();
    let (mut orchestrator, state) = house.open(&FakeEngine::new());
    let mut ui = Ui::of(state);
    orchestrator
        .show_plans(vec![house.storey(0)], true)
        .unwrap();

    let after = finish(&mut orchestrator, &mut ui);

    let bodies = after.iter().position(|(_, model)| !model).unwrap();
    let others = vec![house.storey(1), house.storey(2)];
    assert_eq!(after[bodies], (others, false));
    assert_eq!(after[bodies + 1], (vec![house.storey(2)], false));
    assert_eq!(after[bodies + 2], (vec![], false));
    assert_eq!(after.len(), bodies + 3);
}

#[test]
fn each_step_goes_on_with_the_bodies_and_says_how_many_are_left() {
    let house = House::new();
    let mut orchestrator = orchestrator_with(SlowEngine(FakeEngine::new()), &house.user_data);
    orchestrator.set_later_drawing(true);
    let mut ui = Ui::of(orchestrator.open_project(house.path()).unwrap());
    orchestrator
        .show_plans(vec![house.storey(0)], true)
        .unwrap();
    let left = |ui: &Ui| {
        ui.state
            .pending
            .as_ref()
            .map_or(0, |pending| pending.bodies)
    };
    let all = left(&ui);
    assert!(all >= 4, "a body for each wall: {all}");

    for expected in (0..all).rev() {
        let change = orchestrator
            .profiled("draw_pending", |orchestrator| orchestrator.draw_pending())
            .unwrap();
        ui.take(&change);

        assert_eq!(left(&ui), expected);
        let profile = orchestrator.last_profile().unwrap();
        assert_eq!(
            profile.stage(Stage::Occt).count,
            1,
            "one body outlasts the step"
        );
        if expected > 0 {
            assert_eq!(change.scene_revision, change.based_on);
            assert!(change.scenes.is_empty() && change.model.is_none());
            // The state is not put together again, or it would find the bodies there are.
            assert_eq!(profile.cache_hits(), 0);
        }
    }

    assert!(!pending(&ui.state).1);
    finish(&mut orchestrator, &mut ui);
    let at_once = house.at_once(FakeEngine::new(), |_| {});
    assert_eq!(without_steps(ui.state), without_steps(at_once));
}

#[test]
fn undo_redo_another_branch_and_the_end_of_a_merge_make_what_was_pending_outdated() {
    let house = House::new();
    let (mut orchestrator, _) = house.open(&FakeEngine::new());
    while_pending(&house, &mut orchestrator, |orchestrator| {
        raise(orchestrator, "wall-003", 2.5)
    });
    raise(&mut orchestrator, "wall-004", 2.5);
    while_pending(&house, &mut orchestrator, |orchestrator| {
        orchestrator.undo().unwrap().state
    });
    raise(&mut orchestrator, "wall-002", 2.5);
    orchestrator.undo().unwrap();
    raise(&mut orchestrator, "wall-004", 2.6);
    orchestrator.undo().unwrap();
    while_pending(&house, &mut orchestrator, |orchestrator| {
        orchestrator.redo().unwrap().state
    });

    orchestrator.model_commit("Höhen", "").unwrap();
    orchestrator.create_branch("variante", None).unwrap();
    raise(&mut orchestrator, "wall-003", 2.7);
    orchestrator.model_commit("Andere Höhe", "").unwrap();
    while_pending(&house, &mut orchestrator, |orchestrator| {
        orchestrator.switch_branch("main", None).unwrap()
    });
    raise(&mut orchestrator, "wall-004", 2.8);
    orchestrator.model_commit("Noch eine Höhe", "").unwrap();
    while_pending(&house, &mut orchestrator, |orchestrator| {
        orchestrator.merge_start("variante").unwrap();
        orchestrator.merge_keep_all().unwrap();
        orchestrator.merge_take_all_without_conflict().unwrap();
        orchestrator.merge_finish().unwrap()
    });
}

#[test]
fn another_project_has_nothing_of_what_was_pending_in_the_one_before() {
    let (house, other) = (House::new(), House::new());
    let (mut orchestrator, _) = house.open(&FakeEngine::new());
    orchestrator
        .show_plans(vec![house.storey(2)], true)
        .unwrap();
    while_pending(&other, &mut orchestrator, |orchestrator| {
        let state = orchestrator.open_project(other.path()).unwrap();
        // It begins with its own Storey, and its bodies come last again.
        assert!(!planned(&state.scenes[0]).is_empty());
        assert!(!pending(&state).0.contains(&other.storey(0)));
        state
    });
}

#[test]
fn with_an_open_ai_change_set_the_meshes_of_the_state_shown_stay_to_be_fetched() {
    let house = House::new();
    let (orchestrator, _) = house.open(&FakeEngine::new());
    let mut orchestrator = with_proposed_deletion(orchestrator);
    let mut ui = Ui::of(orchestrator.project_state().unwrap());
    finish(&mut orchestrator, &mut ui);
    let shown = ui.state;

    // The preview is computed for the whole project again, the change goes out without bodies.
    let state = raise(&mut orchestrator, "wall-002", 2.5);

    let store = orchestrator.mesh_store();
    for (name, state) in [("the one before", &shown), ("the last", &state)] {
        let missing = store.meshes(&keys(state)).missing;
        assert!(missing.is_empty(), "{name}: {missing:?}");
    }
    // Nor does the comparison in 3D take them away.
    orchestrator
        .compare_model_scene(&CompareBase::LastCommit, None)
        .unwrap();
    assert!(store.meshes(&keys(&shown)).missing.is_empty());
    finish(&mut orchestrator, &mut Ui::of(state));
}

#[test]
fn a_change_answers_with_the_floor_plans_shown_and_only_what_it_concerns_is_pending() {
    let house = House::new();
    let engine = FakeEngine::new();
    let (mut orchestrator, state) = house.open(&engine);
    let mut ui = Ui::of(state);
    finish(&mut orchestrator, &mut ui);
    let before = keys(&ui.state);
    let built = engine.built_walls().len();

    // On the Storey shown: its plan at once, its body later; the others are as they were.
    let state = raise(&mut orchestrator, "wall-002", 2.5);
    assert_eq!(pending(&state), (vec![], true));
    assert_eq!(engine.built_walls().len(), built);
    assert_eq!(computed(&orchestrator).1, 0);
    ui = Ui::of(state);
    finish(&mut orchestrator, &mut ui);
    // However many pieces came, the state before the change stays to be fetched.
    let missing = orchestrator.mesh_store().meshes(&before).missing;
    assert!(missing.is_empty(), "{missing:?}");

    // On another Storey.
    let state = raise(&mut orchestrator, "wall-004", 2.5);
    assert_eq!(pending(&state), (vec![house.storey(2)], true));
    assert_eq!(computed(&orchestrator), (0, 0));
    ui = Ui::of(state);
    finish(&mut orchestrator, &mut ui);
    let at_once = house.at_once(FakeEngine::new(), |_| {});
    assert_eq!(without_steps(ui.state), without_steps(at_once));

    // Shown, it is there at once, with what shows through it.
    orchestrator
        .show_plans(vec![house.storey(2), house.below(2)], false)
        .unwrap();
    let state = raise(&mut orchestrator, "wall-004", 2.6);
    assert_eq!(pending(&state), (vec![], true));
    assert_eq!(computed(&orchestrator), (1, 0));
    let state = raise(&mut orchestrator, "wall-003", 2.6);
    assert_eq!(pending(&state), (vec![], true));
    // Nothing the App named is there any more: the Storey it begins with.
    let gone = ScenePlace::Storey("storey-gone".to_string());
    orchestrator.show_plans(vec![gone], false).unwrap();
    let state = raise(&mut orchestrator, "wall-002", 2.7);
    assert_eq!(pending(&state), (vec![], true));
}

#[test]
fn a_piece_for_a_state_before_a_change_is_recognized() {
    let house = House::new();
    let (mut orchestrator, _) = house.open(&FakeEngine::new());

    let before = orchestrator.draw_pending().unwrap();
    let state = raise(&mut orchestrator, "wall-003", 2.5);

    assert!(state.scene_revision > before.scene_revision);
    assert_ne!(state.scene_revision, before.based_on);
    // The next one goes on from the change, which made the plan of wall-003 pending again.
    assert_eq!(
        pending(&state),
        (vec![house.storey(1), house.storey(2)], true)
    );
    let mut ui = Ui::of(state);
    finish(&mut orchestrator, &mut ui);
    let at_once = house.at_once(FakeEngine::new(), |_| {});
    assert_eq!(without_steps(ui.state), without_steps(at_once));
}

#[test]
fn a_component_the_engine_rejects_leaves_with_the_bodies_and_is_then_known() {
    let house = House::new();
    let (mut orchestrator, state) = house.open(&FakeEngine::rejecting("wall-001"));
    // Nobody knows yet.
    assert_eq!(state.geometry_hints, []);
    assert!(planned(&state.scenes[0]).contains(&"wall-001"));
    assert!(parts(&state.scenes[0]).contains(&"wall-001"));
    let mut ui = Ui::of(state);

    finish(&mut orchestrator, &mut ui);

    let ground = &ui.state.scenes[0];
    assert!(!planned(ground).contains(&"wall-001"));
    assert!(!parts(ground).contains(&"wall-001"));
    assert!(!ids(&ui.state.all_storeys_scene.parts).contains(&"wall-001"));
    let [hint] = &ui.state.geometry_hints[..] else {
        panic!("one hint: {:?}", ui.state.geometry_hints)
    };
    assert_eq!(hint.entity_id, "wall-001");
    assert!(hint.message.contains(REJECTION), "{}", hint.message);
    let at_once = house.at_once(FakeEngine::rejecting("wall-001"), |_| {});
    assert_eq!(without_steps(ui.state), without_steps(at_once));

    // From now on it is left out at once, and its hint is there.
    let state = raise(&mut orchestrator, "wall-003", 2.5);
    assert!(!planned(&state.scenes[0]).contains(&"wall-001"));
    assert_eq!(state.geometry_hints.len(), 1);
}

#[test]
fn saved_views_with_combinations_filters_and_view_overrides_come_piece_by_piece_too() {
    let house = House::new();
    let session = |orchestrator: &mut Orchestrator| {
        for (id, settings) in [
            (
                UMBAU,
                [
                    combination(CadAttributeKind::RenovationFilter, WITHOUT_NEW),
                    pen_set("pen-set-004"),
                ],
            ),
            (
                TRAGWERK,
                [
                    combination(CadAttributeKind::LayerCombination, STRUCTURE),
                    pen_set("pen-set-003"),
                ],
            ),
        ] {
            orchestrator.open_saved_view(id).unwrap();
            orchestrator.show_view(id, &settings).unwrap();
        }
    };
    let (mut orchestrator, _) = house.open(&FakeEngine::new());
    session(&mut orchestrator);
    // The Storey above shows what is below with the combination, in a scene of its own.
    let structure: [SavedViewSetting; 1] =
        [combination(CadAttributeKind::LayerCombination, STRUCTURE)];
    orchestrator.show_view("view-002", &structure).unwrap();
    orchestrator
        .show_plans(vec![ScenePlace::View(TRAGWERK.to_string())], false)
        .unwrap();
    let overridden = orchestrator
        .set_view_override(
            "view-001",
            &["wall-001".to_string()],
            vec![text("color", "#1d4ed8")],
        )
        .unwrap();
    assert_accepted(&overridden);

    // Both concern the same wall: the view shown has it at once.
    let state = raise(&mut orchestrator, "wall-001", 2.5);
    let (plans, model) = pending(&state);
    assert!(model);
    assert!(plans.contains(&house.storey(0)), "{plans:?}");
    assert!(plans.contains(&ScenePlace::View(UMBAU.to_string())));
    assert!(!plans.contains(&ScenePlace::View(TRAGWERK.to_string())));
    let mut ui = Ui::of(state);
    finish(&mut orchestrator, &mut ui);

    let at_once = house.at_once(FakeEngine::new(), |orchestrator| {
        session(orchestrator);
        orchestrator.show_view("view-002", &structure).unwrap();
    });
    assert_eq!(without_steps(ui.state), without_steps(at_once));
    // With the window it is drawn as the floor plan of the Storey, whose pieces are in memory.
    let mut set = |setting| orchestrator.change_saved_view(UMBAU, &[setting]).unwrap();
    let everything = combination(CadAttributeKind::RenovationFilter, "renovation-filter-001");
    assert_eq!(set(everything).pending, None);
    // A style nothing is drawn in yet comes later too, and back it is from memory.
    let style = |value| SavedViewSetting::Style { value };
    let umbau = ScenePlace::View(UMBAU.to_string());
    let wireframe = set(style(DisplayStyle::Wireframe));
    assert_eq!(wireframe.pending.unwrap().plans, [umbau]);
    assert_eq!(set(style(DisplayStyle::default())).pending, None);
}

#[test]
fn what_only_3d_shows_is_among_its_parts_at_once_and_each_filter_acts_in_its_scene_alone() {
    let house = House::new();
    let (mut orchestrator, state) = house.open(&FakeEngine::new());
    let mut ui = Ui::of(state);
    let in_model = |state: &ProjectState| {
        let parts = ids(&state.all_storeys_scene.parts);
        parts.contains(&"window-001")
    };

    // The floor plan hides what is new, the window; 3D shows it, still without a body.
    let without_new = combination(CadAttributeKind::RenovationFilter, WITHOUT_NEW);
    let change = orchestrator
        .change_saved_view("view-001", std::slice::from_ref(&without_new))
        .unwrap();
    ui.take(&change);
    assert_eq!(parts(&ui.state.scenes[0]), ["wall-001", "wall-002"]);
    assert!(in_model(&ui.state));
    assert!(ui.state.all_storeys_scene.meshes.is_empty());

    // Hidden in 3D as well, and that alone, it leaves with the same answer.
    let change = orchestrator.choose_renovation_filter(WITHOUT_NEW).unwrap();
    assert!(pending(&ui.state).1, "the bodies are still missing");
    ui.take(&change);
    assert!(!in_model(&ui.state));

    finish(&mut orchestrator, &mut ui);
    let at_once = house.at_once(FakeEngine::new(), |orchestrator| {
        let settings = [without_new.clone()];
        orchestrator.show_view("view-001", &settings).unwrap();
        orchestrator.show_in_model(WITHOUT_NEW).unwrap();
    });
    assert_eq!(without_steps(ui.state), without_steps(at_once));
}

#[test]
fn a_saved_view_is_drawn_when_it_is_opened_and_closed_nothing_of_it_is_pending() {
    let house = House::new();
    let (mut orchestrator, _) = house.open(&FakeEngine::new());

    let state = orchestrator.open_saved_view(UMBAU).unwrap();
    let view = ScenePlace::View(UMBAU.to_string());
    assert!(!pending(&state).0.contains(&view));
    assert!(!planned(&state.view_scenes[0].scene).is_empty());
    // The Storey the App began with is still shown beside it.
    let state = raise(&mut orchestrator, "wall-002", 2.5);
    let (plans, _) = pending(&state);
    assert!(!plans.contains(&view) && !plans.contains(&house.storey(0)));

    orchestrator
        .show_plans(vec![house.storey(1)], false)
        .unwrap();
    let state = raise(&mut orchestrator, "wall-001", 2.5);
    assert!(pending(&state).0.contains(&view));
    let state = orchestrator.close_saved_view(UMBAU).unwrap();
    assert!(!pending(&state).0.contains(&view));
    finish(&mut orchestrator, &mut Ui::of(state));
}

#[test]
fn with_nothing_missing_nothing_changes_and_without_a_project_it_is_an_error() {
    let house = House::new();
    let (mut orchestrator, state) = house.open(&FakeEngine::new());
    let mut ui = Ui::of(state);
    finish(&mut orchestrator, &mut ui);

    let change = orchestrator.draw_pending().unwrap();

    assert_eq!(change.scene_revision, change.based_on);
    assert_eq!((change.scenes, change.gone), (vec![], vec![]));
    assert_eq!((change.model, change.pending), (None, None));
    orchestrator.close_project();
    for error in [
        orchestrator.draw_pending().unwrap_err(),
        orchestrator.show_plans(Vec::new(), false).unwrap_err(),
    ] {
        assert!(matches!(error, OrchestratorError::NoOpenProject));
    }
}

#[test]
fn the_progress_does_not_wait_for_bodies_that_come_later() {
    let house = House::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &house.user_data);
    let told: Arc<Mutex<Vec<ProgressAction>>> = Arc::default();
    let reports = Arc::clone(&told);
    orchestrator
        .set_progress_listener(move |progress| reports.lock().unwrap().push(progress.action));
    orchestrator.set_later_drawing(true);

    orchestrator.open_project(house.path()).unwrap();
    while orchestrator.draw_pending().unwrap().pending.is_some() {}

    assert_eq!(*told.lock().unwrap(), []);
}

#[test]
fn a_branch_a_merge_and_a_comparison_compute_the_storey_shown_alone() {
    let house = House::new();
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), &house.user_data);
    orchestrator.open_project(house.path()).unwrap();
    let on_ground = ["wall-001", "wall-002", "window-001"];
    let since = |built: usize| {
        let mut walls = engine.built_walls().split_off(built);
        walls.sort();
        walls.dedup();
        walls
    };
    let only_ground = |walls: Vec<String>| {
        assert!(!walls.is_empty());
        let on_ground = |wall: &String| on_ground.contains(&wall.as_str());
        assert!(walls.iter().all(on_ground), "{walls:?}");
    };

    // The last commit of a branch.
    let built = engine.built_walls().len();
    let scene = orchestrator
        .profiled("branch_scene", |orchestrator| {
            orchestrator.branch_scene("main", GROUND, None)
        })
        .unwrap();
    assert_eq!(parts(&scene), on_ground);
    assert_eq!(computed(&orchestrator).0, 3);
    only_ground(since(built));
    let keys: Vec<String> = scene
        .meshes
        .iter()
        .map(|mesh| mesh.mesh_key.clone())
        .collect();
    // Another Storey of the same commit, then the first again: each computed once, and the
    // Mesh-Store has the meshes of both.
    let built = engine.built_walls().len();
    orchestrator
        .branch_scene("main", &house.storeys[1], None)
        .unwrap();
    assert_eq!(since(built), ["wall-003"]);
    assert!(orchestrator.mesh_store().meshes(&keys).missing.is_empty());
    let again = orchestrator
        .profiled("branch_scene", |orchestrator| {
            orchestrator.branch_scene("main", GROUND, None)
        })
        .unwrap();
    assert_eq!(again, scene);
    assert_eq!(computed(&orchestrator), (0, 0));

    // The comparison with the last commit, in a session that has not drawn it yet.
    let mut orchestrator = orchestrator_with(engine.clone(), &house.user_data);
    orchestrator.open_project(house.path()).unwrap();
    raise(&mut orchestrator, "wall-001", 2.5);
    raise(&mut orchestrator, "wall-003", 2.5);
    let built = engine.built_walls().len();
    let compared = orchestrator
        .compare_scene(GROUND, &CompareBase::LastCommit, None, None)
        .unwrap();
    // That of wall-003 stands on its own Storey.
    assert_eq!(compared.marks.len(), 1);
    assert!(!compared.base_meshes.is_empty());
    only_ground(since(built));

    // A merge, each side.
    orchestrator.create_branch("variante", None).unwrap();
    orchestrator.model_commit("Höhen", "").unwrap();
    orchestrator.switch_branch("main", None).unwrap();
    raise(&mut orchestrator, "wall-002", 2.6);
    raise(&mut orchestrator, "wall-004", 2.6);
    orchestrator.model_commit("Andere Höhen", "").unwrap();
    orchestrator.merge_start("variante").unwrap();
    let built = engine.built_walls().len();
    let scenes = orchestrator.merge_scene(GROUND).unwrap();
    only_ground(since(built));
    let meshes: Vec<String> = [&scenes.target, &scenes.incoming]
        .iter()
        .flat_map(|scene| &scene.scene.meshes)
        .map(|mesh| mesh.mesh_key.clone())
        .collect();
    assert!(!meshes.is_empty());
    for storey in &house.storeys[1..] {
        orchestrator.merge_scene(storey).unwrap();
    }
    let missing = orchestrator.mesh_store().meshes(&meshes).missing;
    assert!(missing.is_empty(), "{missing:?}");
}

#[test]
fn compared_in_3d_while_bodies_are_pending_every_component_is_there() {
    let house = House::new();
    let (mut orchestrator, _) = house.open(&FakeEngine::new());
    let state = raise(&mut orchestrator, "wall-004", 2.5);

    let compared = orchestrator
        .compare_model_scene(&CompareBase::LastCommit, None)
        .unwrap();

    let mut at_once = orchestrator_with(FakeEngine::new(), &house.user_data);
    at_once.open_project(house.path()).unwrap();
    let complete = at_once
        .compare_model_scene(&CompareBase::LastCommit, None)
        .unwrap();
    assert_eq!(compared, complete);
    // What is pending still goes to the UI piece by piece.
    assert_eq!(orchestrator.project_state().unwrap().pending, state.pending);
    finish(&mut orchestrator, &mut Ui::of(state));
}

#[test]
fn compared_in_3d_while_bodies_are_pending_the_state_before_the_change_stays_to_be_fetched() {
    let house = House::new();
    let (mut orchestrator, _) = house.open(&FakeEngine::new());
    let mut ui = Ui::of(raise(&mut orchestrator, "wall-004", 2.5));
    finish(&mut orchestrator, &mut ui);
    let state = raise(&mut orchestrator, "wall-004", 2.6);
    assert!(pending(&state).1, "its body is still missing");

    orchestrator
        .compare_model_scene(&CompareBase::LastCommit, None)
        .unwrap();
    orchestrator.project_state().unwrap();

    // The complete scenes of the comparison take the place of neither state of the project.
    let missing = orchestrator.mesh_store().meshes(&keys(&ui.state)).missing;
    assert!(missing.is_empty(), "{missing:?}");
}

#[test]
fn the_preview_of_the_ai_shows_what_it_deletes_on_a_storey_still_pending() {
    let house = House::new();
    let engine = FakeEngine::new();
    let (orchestrator, state) = house.open(&engine);

    let mut orchestrator = with_proposed_deletion(orchestrator);

    let preview = orchestrator.ai_open_set().unwrap().preview;

    let second = &preview.scenes[2];
    assert_eq!(parts(second), ["wall-004"]);
    assert_eq!(planned(second), ["wall-004"]);
    assert_eq!(ids(&preview.all_storeys_scene.parts), ["wall-004"]);
    let keys: Vec<String> = preview
        .all_storeys_scene
        .meshes
        .iter()
        .chain(&second.meshes)
        .map(|mesh| mesh.mesh_key.clone())
        .collect();
    assert!(!keys.is_empty());
    // Its meshes stay to be fetched while the rest of the project comes.
    finish(&mut orchestrator, &mut Ui::of(state));
    assert!(orchestrator.mesh_store().meshes(&keys).missing.is_empty());
    // The project and the preview share every body: each is built once, as at once.
    let at_once = FakeEngine::new();
    house.at_once(at_once.clone(), |_| {});
    let sorted = |engine: &FakeEngine| {
        let mut built = engine.built_walls();
        built.sort();
        built
    };
    assert_eq!(sorted(&engine), sorted(&at_once));
}
