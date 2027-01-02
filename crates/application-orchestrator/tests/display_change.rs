//! The answer to another setting of a view (#666, ADR 0024) at Seam B (ADR 0001): only what is
//! drawn otherwise, the tables and what is shown, and the data of a component only while the UI
//! does not have it. [`Ui`] is a UI that knows nothing but these answers: put into the last whole
//! state, they give the state the orchestrator has.

use std::collections::{BTreeMap, HashMap};

use application_orchestrator::{
    CadAttributeKind, ComponentPieces, ComponentRecord, DisplayChange, DisplayStyle, NewSavedView,
    NewWindow, OpeningAnchor, Orchestrator, OrchestratorError, ParameterSetting, ParameterValue,
    ProjectState, SavedViewSetting, SceneBelow, SceneDisplay, ScenePlace, StoreyEntry, StoreyScene,
    WallSide,
};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, combination, orchestrator_with,
    pen_set, wall_from,
};

const GROUND_VIEW: &str = "view-001";
const VIEWS: [&str; 2] = ["saved-view-001", "saved-view-002"];
/// Supplied entries of a new project.
const ALL: &str = "renovation-filter-001";
const DEMOLITION_AND_EXISTING: &str = "renovation-filter-003";
const DRAFT: &str = "pen-set-003";
const CONVERSION: &str = "pen-set-004";
const OVERVIEW: &str = "model-view-options-002";

/// What the UI has: the state, and of each component drawn since the last whole one the data it
/// got last, and all pieces.
struct Ui {
    state: ProjectState,
    /// The revision of that whole state.
    since: u32,
    records: HashMap<String, ComponentRecord>,
    pieces: HashMap<String, ComponentPieces>,
}

impl Ui {
    fn of(state: ProjectState) -> Self {
        let mut ui = Self {
            since: state.scene_revision,
            state,
            records: HashMap::new(),
            pieces: HashMap::new(),
        };
        ui.know_state();
        ui
    }

    /// Knows exactly the components of the state, its floor plans first and in their order, then
    /// 3D.
    fn know_state(&mut self) {
        self.records.clear();
        self.pieces.clear();
        let state = self.state.clone();
        let views = state
            .view_scenes
            .iter()
            .flat_map(|view| std::iter::once(&view.scene).chain(&view.scene_below));
        let below = state.scenes_below.iter().map(|below| &below.scene);
        for scene in state.scenes.iter().chain(views).chain(below) {
            let mut records: BTreeMap<&str, ComponentRecord> = BTreeMap::new();
            for mesh in &scene.meshes {
                let record = records.entry(&mesh.entity_id).or_default();
                record.meshes.push(mesh.clone());
            }
            for wall in &scene.walls {
                records.entry(&wall.entity_id).or_default().wall = Some(wall.clone());
            }
            for slab in scene.slabs.iter().flatten() {
                records.entry(&slab.entity_id).or_default().slab = Some(slab.clone());
            }
            for opening in scene.openings.iter().flatten() {
                records.entry(&opening.entity_id).or_default().opening = Some(opening.clone());
            }
            for stair in scene.stairs.iter().flatten() {
                records.entry(&stair.entity_id).or_default().stair = Some(stair.clone());
            }
            for (id, record) in records {
                self.records.insert(id.to_string(), record);
            }
            for key in scene.plan_keys.iter().flatten() {
                let id = &key.entity_id;
                let pieces_key = key.pieces_key.clone().expect("the core sends the key");
                let pieces = ComponentPieces {
                    pieces_key: pieces_key.clone(),
                    cut_polygons: scene
                        .cut_polygons
                        .iter()
                        .filter(|polygon| polygon.entity_id == *id)
                        .cloned()
                        .collect(),
                    outlines: scene
                        .outlines
                        .iter()
                        .filter(|outline| outline.entity_id == *id)
                        .cloned()
                        .collect(),
                    lines: scene
                        .lines
                        .iter()
                        .filter(|line| line.entity_id == *id)
                        .cloned()
                        .collect(),
                };
                self.pieces.insert(pieces_key, pieces);
            }
        }
        let mut in_model: BTreeMap<&str, Vec<_>> = BTreeMap::new();
        for mesh in &state.all_storeys_scene.meshes {
            in_model
                .entry(&mesh.entity_id)
                .or_default()
                .push(mesh.clone());
        }
        for (id, meshes) in in_model {
            self.records.entry(id.to_string()).or_default().meshes = meshes;
        }
        for slab in &state.all_storeys_scene.plan_hidden_slabs {
            let record = self.records.entry(slab.entity_id.clone()).or_default();
            record.slab = Some(slab.clone());
        }
        for opening in &state.all_storeys_scene.plan_hidden_openings {
            let record = self.records.entry(opening.entity_id.clone()).or_default();
            record.opening = Some(opening.clone());
        }
    }

    fn take(&mut self, change: &DisplayChange) {
        assert_eq!(change.based_on, self.state.scene_revision);
        if change.known_since == self.state.scene_revision {
            self.know_state();
            self.since = change.known_since;
        }
        assert_eq!(change.known_since, self.since);
        for display in &change.scenes {
            let scene = self.scene(display);
            match &display.place {
                ScenePlace::Storey(id) => {
                    let mut scenes = self.state.scenes.iter_mut();
                    *scenes.find(|scene| scene.storey_id == *id).unwrap() = scene;
                }
                ScenePlace::View(id) => {
                    let mut views = self.state.view_scenes.iter_mut();
                    views.find(|view| view.view_id == *id).unwrap().scene = scene;
                }
                ScenePlace::BelowView(id) => {
                    let mut views = self.state.view_scenes.iter_mut();
                    views.find(|view| view.view_id == *id).unwrap().scene_below = Some(scene);
                }
                ScenePlace::BelowStorey(id) => {
                    let below = &mut self.state.scenes_below;
                    below.retain(|below| below.storey_id != *id);
                    below.push(SceneBelow {
                        storey_id: id.clone(),
                        scene,
                    });
                }
            }
        }
        for place in &change.gone {
            match place {
                ScenePlace::BelowStorey(id) => {
                    let below = &mut self.state.scenes_below;
                    below.retain(|below| below.storey_id != *id);
                }
                ScenePlace::BelowView(id) => {
                    let mut views = self.state.view_scenes.iter_mut();
                    views.find(|view| view.view_id == *id).unwrap().scene_below = None;
                }
                other => panic!("a setting closes no view: {other:?}"),
            }
        }
        let storeys: Vec<&str> = change
            .storeys
            .iter()
            .map(|entry| entry.id.as_str())
            .collect();
        self.state
            .scenes_below
            .sort_by_key(|below| storeys.iter().position(|id| *id == below.storey_id));
        if let Some(model) = &change.model {
            self.learn(&model.records);
            let record = |id: &String| &self.records[id];
            let scene = &mut self.state.all_storeys_scene;
            scene.surfaces = model.surfaces.clone();
            scene.meshes = model
                .shown
                .iter()
                .flat_map(|id| record(id).meshes.clone())
                .collect();
            scene.plan_hidden_slabs = model
                .plan_hidden_slabs
                .iter()
                .map(|id| record(id).slab.clone().unwrap())
                .collect();
            scene.plan_hidden_openings = model
                .plan_hidden_openings
                .iter()
                .map(|id| record(id).opening.clone().unwrap())
                .collect();
        }
        self.state.scene_revision = change.scene_revision;
        self.state.geometry_hints = change.geometry_hints.clone();
        self.state.storeys = change.storeys.clone();
        self.state.views = change.views.clone();
        self.state.saved_views = change.saved_views.clone();
        self.state.renovation_filter = change.renovation_filter.clone();
    }

    fn learn(&mut self, records: &[ComponentRecord]) {
        for record in records {
            self.records
                .insert(record.entity_id.clone(), record.clone());
        }
    }

    fn scene(&mut self, display: &SceneDisplay) -> StoreyScene {
        self.learn(&display.records);
        for pieces in &display.pieces {
            self.pieces
                .insert(pieces.pieces_key.clone(), pieces.clone());
        }
        let planned = || {
            let keys = display.plan_keys.iter();
            keys.map(|key| key.entity_id.clone()).collect()
        };
        let records: Vec<&ComponentRecord> = display
            .shown
            .clone()
            .unwrap_or_else(planned)
            .iter()
            .map(|id| &self.records[id])
            .collect();
        let pieces: Vec<&ComponentPieces> = display
            .plan_keys
            .iter()
            .map(|key| &self.pieces[key.pieces_key.as_ref().unwrap()])
            .collect();
        let records = || records.iter().copied();
        let pieces = || pieces.iter().copied();
        StoreyScene {
            storey_id: display.storey_id.clone(),
            meshes: records().flat_map(|record| record.meshes.clone()).collect(),
            walls: records().filter_map(|record| record.wall.clone()).collect(),
            surfaces: display.surfaces.clone(),
            cut_polygons: pieces()
                .flat_map(|pieces| pieces.cut_polygons.clone())
                .collect(),
            outlines: pieces()
                .flat_map(|pieces| pieces.outlines.clone())
                .collect(),
            hatch_patterns: display.hatch_patterns.clone(),
            pens: display.pens.clone(),
            lines: pieces().flat_map(|pieces| pieces.lines.clone()).collect(),
            line_types: display.line_types.clone(),
            pen_set_id: display.pen_set_id.clone(),
            slabs: Some(records().filter_map(|record| record.slab.clone()).collect()),
            appearances: display.appearances.clone(),
            openings: Some(
                records()
                    .filter_map(|record| record.opening.clone())
                    .collect(),
            ),
            stairs: Some(
                records()
                    .filter_map(|record| record.stair.clone())
                    .collect(),
            ),
            plan_keys: Some(display.plan_keys.clone()),
        }
    }
}

fn text(key: &str, value: &str) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Text(value.to_string())),
    }
}

fn filter(id: &str) -> SavedViewSetting {
    combination(CadAttributeKind::RenovationFilter, id)
}

fn options(id: &str) -> SavedViewSetting {
    combination(CadAttributeKind::ModelViewOptions, id)
}

/// On the ground Storey the existing wall-001 with the new window-001, the demolished wall-002 and
/// the new wall-003, on the upper one the new wall-004; two Saved Views of the ground Storey, both
/// open.
fn house(engine: &FakeEngine, user_data: &UserDataFolder, folder: &ProjectFixture) -> Orchestrator {
    let mut orchestrator = orchestrator_with(engine.clone(), user_data);
    orchestrator.create_project(folder.path()).unwrap();
    let storey = |id: Option<&str>, name: &str, elevation: f64| StoreyEntry {
        id: id.map(str::to_string),
        name: name.to_string(),
        elevation,
        height: 3.0,
    };
    let two = orchestrator
        .change_storeys(&[
            storey(Some("storey-ground"), "Erdgeschoss", 0.0),
            storey(None, "Obergeschoss", 3.0),
        ])
        .unwrap();
    assert_accepted(&two);
    for (y, status) in [(0.0, "existing"), (3.0, "demolish"), (6.0, "new")] {
        let mut wall = wall_from([0.0, y], [4.0, y]);
        wall.parameters.push(text("renovationStatus", status));
        assert_accepted(&orchestrator.create_wall(&wall).unwrap());
    }
    let mut upper = wall_from([0.0, 0.0], [4.0, 0.0]);
    upper.base_storey = two.state.storeys[1].id.clone();
    assert_accepted(&orchestrator.create_wall(&upper).unwrap());
    let window = orchestrator
        .create_window(&NewWindow {
            host_ref: "wall-001".to_string(),
            distance: 2.0,
            anchor: OpeningAnchor::Center,
            exterior_side: WallSide::Left,
            parameters: vec![text("renovationStatus", "new")],
        })
        .unwrap();
    assert_accepted(&window);
    for id in VIEWS {
        let created = orchestrator
            .create_saved_view(&NewSavedView {
                view_id: GROUND_VIEW.to_string(),
                name: id.to_string(),
                scale: 50.0,
                region: None,
                combinations: Vec::new(),
                override_rules: Vec::new(),
                own_of: None,
                display_style: Default::default(),
            })
            .unwrap();
        assert_accepted(&created);
        orchestrator.open_saved_view(id).unwrap();
    }
    orchestrator
}

/// How many records and pieces of components go along with `change`.
fn sent(change: &DisplayChange) -> (usize, usize) {
    let of_scenes = change.scenes.iter();
    let in_model = change.model.iter().map(|model| model.records.len());
    (
        of_scenes
            .clone()
            .map(|scene| scene.records.len())
            .sum::<usize>()
            + in_model.sum::<usize>(),
        of_scenes.map(|scene| scene.pieces.len()).sum(),
    )
}

fn places(change: &DisplayChange) -> Vec<ScenePlace> {
    let scenes = change.scenes.iter();
    scenes.map(|scene| scene.place.clone()).collect()
}

/// The Plan-Geometrie-Schlüssel of `scene` by the component.
fn geometry_keys(scene: &StoreyScene) -> BTreeMap<String, String> {
    let keys = scene.plan_keys.iter().flatten();
    keys.map(|key| (key.entity_id.clone(), key.geometry_key.clone().unwrap()))
        .collect()
}

fn storey(id: &str) -> ScenePlace {
    ScenePlace::Storey(id.to_string())
}

fn view(id: &str) -> ScenePlace {
    ScenePlace::View(id.to_string())
}

#[test]
fn another_pen_set_answers_with_the_tables_of_its_floor_plan_and_no_component() {
    let (user_data, folder) = (UserDataFolder::new(), ProjectFixture::empty_folder("Haus"));
    let mut orchestrator = house(&FakeEngine::new(), &user_data, &folder);
    let mut ui = Ui::of(orchestrator.project_state().unwrap());
    let before = ui.state.clone();

    for id in [DRAFT, CONVERSION] {
        let change = orchestrator
            .change_saved_view(VIEWS[0], &[pen_set(id)])
            .unwrap();

        // The other floor plans and 3D are not in it.
        assert_eq!(places(&change), [view(VIEWS[0])], "{id}");
        assert_eq!((&change.gone[..], &change.model), (&[][..], &None), "{id}");
        assert_eq!(sent(&change), (0, 0), "{id}");
        assert_eq!(change.scenes[0].pen_set_id.as_deref(), Some(id));
        let json = serde_json::to_string(&change).unwrap();
        assert!(!json.contains("points"), "{id}: no geometry: {json}");
        ui.take(&change);
        let drawn = &ui.state.view_scenes[0].scene;
        let as_before = &before.view_scenes[0].scene;
        assert_eq!(geometry_keys(drawn), geometry_keys(as_before), "{id}");
        assert_ne!(drawn.plan_keys, as_before.plan_keys, "{id}");
    }
    // „Umbau“ draws in the colours of the Renovation Status.
    assert!(ui.state.view_scenes[0].scene.appearances.is_some());
    assert_eq!(ui.state, orchestrator.project_state().unwrap());
}

#[test]
fn a_filter_there_and_back_builds_nothing_and_sends_each_component_once() {
    let (user_data, folder) = (UserDataFolder::new(), ProjectFixture::empty_folder("Haus"));
    let engine = FakeEngine::new();
    let mut orchestrator = house(&engine, &user_data, &folder);
    let mut ui = Ui::of(orchestrator.project_state().unwrap());
    let before = ui.state.clone();
    let mut built = engine.built_walls();

    let mut switch = |ui: &mut Ui, id: &str| {
        let change = orchestrator.choose_renovation_filter(id).unwrap();
        assert_eq!(places(&change), [], "{id}: 3D alone");
        // Of wall-001 the names of the meshes of its other body (#655).
        assert_eq!(sent(&change), (1, 0), "{id}");
        ui.take(&change);
        // The floor plans too, so that nothing shows what the filter hides.
        let mut pieces = 0;
        for view in [GROUND_VIEW, "view-002", VIEWS[0], VIEWS[1]] {
            let change = orchestrator.change_saved_view(view, &[filter(id)]).unwrap();
            pieces += sent(&change).1;
            // Which body of wall-001 it is may differ from one view to the next.
            let mut records = change.scenes.iter().flat_map(|scene| &scene.records);
            assert!(records.all(|record| record.entity_id == "wall-001"), "{id}");
            ui.take(&change);
        }
        pieces
    };

    // wall-001 with the hole closed is a form the UI has not seen, once for all views, and a body
    // of its own, whose name 3D already brought.
    assert_eq!(switch(&mut ui, DEMOLITION_AND_EXISTING), 1);
    built.push("wall-001".to_string());
    assert_eq!(engine.built_walls(), built);
    let shown: Vec<String> = geometry_keys(&ui.state.scenes[0]).into_keys().collect();
    assert_eq!(shown, ["wall-001", "wall-002"]);
    let closed = geometry_keys(&ui.state.scenes[0])["wall-001"].clone();
    assert_ne!(closed, geometry_keys(&before.scenes[0])["wall-001"]);
    let in_3d = &ui.state.all_storeys_scene.meshes;
    assert!(in_3d.iter().all(|mesh| mesh.entity_id != "wall-003"));

    assert_eq!(switch(&mut ui, ALL), 0, "back");
    assert_eq!(ui.state.scenes, before.scenes);
    assert_eq!(ui.state.view_scenes, before.view_scenes);
    assert_eq!(ui.state.all_storeys_scene, before.all_storeys_scene);

    assert_eq!(switch(&mut ui, DEMOLITION_AND_EXISTING), 0, "again");
    assert_eq!(geometry_keys(&ui.state.scenes[0])["wall-001"], closed);
    assert_eq!(engine.built_walls(), built, "no body is built again");
    assert_eq!(ui.state, orchestrator.project_state().unwrap());
}

#[test]
fn two_views_of_a_storey_keep_their_own_forms_of_a_wall_with_another_hole_closed() {
    let (user_data, folder) = (UserDataFolder::new(), ProjectFixture::empty_folder("Haus"));
    let mut orchestrator = house(&FakeEngine::new(), &user_data, &folder);
    // As thick as it never was without the window, whose form may still be known.
    let thicker = orchestrator
        .change_object_parameters(
            &["wall-001".to_string()],
            &[ParameterSetting::number("thickness", 0.5)],
        )
        .unwrap();
    assert_accepted(&thicker);
    let mut ui = Ui::of(orchestrator.project_state().unwrap());
    let open = geometry_keys(&ui.state.scenes[0])["wall-001"].clone();
    let mut set = |ui: &mut Ui, id: &str, setting: SavedViewSetting| {
        let (change, cut) = {
            let change = orchestrator
                .profiled("test", |orchestrator| {
                    orchestrator.change_saved_view(id, &[setting])
                })
                .unwrap();
            let profile = orchestrator.last_profile().unwrap();
            (change, profile.triangulated())
        };
        ui.take(&change);
        (places(&change), sent(&change), cut)
    };
    let of_wall = |ui: &Ui| {
        [0, 1].map(|index| {
            let scene = &ui.state.view_scenes[index].scene;
            geometry_keys(scene).get("wall-001").cloned()
        })
    };
    let [first, second] = VIEWS;

    // The form with the closed hole is cut and sent once, the other view has its own. The name of
    // the other body goes along each time (#655).
    let changed = set(&mut ui, first, filter(DEMOLITION_AND_EXISTING));
    assert_eq!(changed, (vec![view(first)], (1, 1), 1));
    let [closed, still_open] = of_wall(&ui);
    assert_eq!(still_open.as_ref(), Some(&open));
    assert_ne!(closed.as_ref(), Some(&open));

    // Both draw the other way round, and back: neither pushes the form of the other out.
    for round in 0..3 {
        for (id, setting) in [
            (second, filter(DEMOLITION_AND_EXISTING)),
            (first, filter(ALL)),
            (first, filter(DEMOLITION_AND_EXISTING)),
            (second, filter(ALL)),
        ] {
            let (places, sent, cut) = set(&mut ui, id, setting);
            assert_eq!(places, [view(id)], "round {round}");
            assert_eq!((sent.1, cut), (0, 0), "round {round}, {id}");
        }
        assert_eq!(of_wall(&ui), [closed.clone(), Some(open.clone())]);
    }
    assert_eq!(ui.state, orchestrator.project_state().unwrap());
}

/// Every kind of setting, one after the other in all views, gives a UI that has only the answers
/// the state a project that answers with whole states has.
#[test]
fn a_ui_that_gets_only_the_changes_has_the_state_of_the_project() {
    let (user_data, folder) = (UserDataFolder::new(), ProjectFixture::empty_folder("Haus"));
    let (other_data, other_folder) = (UserDataFolder::new(), ProjectFixture::empty_folder("Haus"));
    // wall-003 is rejected: it has data and a hint, but neither meshes nor a floor plan.
    let engine = || FakeEngine::rejecting("wall-003");
    let mut orchestrator = house(&engine(), &user_data, &folder);
    let mut whole = house(&engine(), &other_data, &other_folder);
    let mut ui = Ui::of(orchestrator.project_state().unwrap());
    let style = |value| SavedViewSetting::Style { value };
    let standard = |kind| SavedViewSetting::Combination { kind, id: None };
    let settings = [
        filter(DEMOLITION_AND_EXISTING),
        pen_set(CONVERSION),
        options(OVERVIEW),
        style(DisplayStyle::Wireframe),
        filter("renovation-filter-002"),
        style(DisplayStyle::HiddenLine),
        standard(CadAttributeKind::ModelViewOptions),
        pen_set(DRAFT),
        standard(CadAttributeKind::RenovationFilter),
        SavedViewSetting::Scale { value: 20.0 },
    ];
    let mut check =
        |what: String,
         change: &dyn Fn(&mut Orchestrator) -> Result<DisplayChange, OrchestratorError>| {
            ui.take(&change(&mut orchestrator).unwrap());
            change(&mut whole).unwrap();
            let mut expected = whole.project_state().unwrap();
            assert_eq!(ui.state.scene_revision, expected.scene_revision);
            expected.folder = ui.state.folder.clone();
            assert_eq!(ui.state, expected, "{what}");
        };
    for setting in settings {
        for id in [VIEWS[0], GROUND_VIEW, "view-002", VIEWS[1]] {
            let of_saved_view_only = matches!(setting, SavedViewSetting::Scale { .. });
            if of_saved_view_only && !VIEWS.contains(&id) {
                continue;
            }
            check(format!("{id}: {setting:?}"), &|orchestrator| {
                orchestrator.change_saved_view(id, std::slice::from_ref(&setting))
            });
        }
        for id in [DEMOLITION_AND_EXISTING, ALL] {
            check(format!("3D: {id} after {setting:?}"), &|orchestrator| {
                orchestrator.choose_renovation_filter(id)
            });
        }
    }
    for id in [VIEWS[0], VIEWS[0], "view-002", GROUND_VIEW] {
        check(format!("{id} as saved"), &|orchestrator| {
            orchestrator.reset_saved_view(id)
        });
    }
}

#[test]
fn the_revision_rises_with_every_drawing_and_says_what_a_change_fits_to() {
    let (user_data, folder) = (UserDataFolder::new(), ProjectFixture::empty_folder("Haus"));
    let mut orchestrator = house(&FakeEngine::new(), &user_data, &folder);
    let start = orchestrator.project_state().unwrap().scene_revision;
    let read = orchestrator.project_state().unwrap().scene_revision;
    assert_eq!(read, start, "only read again");

    let shown = orchestrator
        .change_saved_view(VIEWS[0], &[pen_set(DRAFT)])
        .unwrap();
    assert_eq!((shown.based_on, shown.known_since), (start, start));
    assert!(shown.scene_revision > start);
    let filtered = orchestrator
        .choose_renovation_filter(DEMOLITION_AND_EXISTING)
        .unwrap();
    assert_eq!(filtered.based_on, shown.scene_revision);
    assert_eq!(filtered.known_since, start, "no whole state since");
    assert!(filtered.scene_revision > shown.scene_revision);

    // A change of the project, and one that a whole state answered without the UI: the next
    // setting names the state it changes, so a UI without it sees that it does not fit.
    let wall = orchestrator
        .create_wall(&wall_from([0.0, 9.0], [4.0, 9.0]))
        .unwrap();
    assert_accepted(&wall);
    assert!(wall.state.scene_revision > filtered.scene_revision);
    let back = orchestrator.choose_renovation_filter(ALL).unwrap();
    assert_eq!(back.based_on, wall.state.scene_revision);
    assert_eq!(back.known_since, wall.state.scene_revision);

    // Another project goes on from there.
    orchestrator.close_project();
    let other = ProjectFixture::empty_folder("Garten");
    let opened = orchestrator.create_project(other.path()).unwrap();
    assert!(opened.scene_revision > back.scene_revision);
}

#[test]
fn a_hidden_component_that_changed_or_is_gone_leaves_the_memory() {
    let (user_data, folder) = (UserDataFolder::new(), ProjectFixture::empty_folder("Haus"));
    let engine = FakeEngine::new();
    let mut orchestrator = house(&engine, &user_data, &folder);
    let filter_all = |orchestrator: &mut Orchestrator, id: &str| {
        for view in [GROUND_VIEW, "view-002", VIEWS[0], VIEWS[1]] {
            orchestrator.change_saved_view(view, &[filter(id)]).unwrap();
        }
        orchestrator.choose_renovation_filter(id).unwrap();
        engine.built_walls()
    };
    let hidden = filter_all(&mut orchestrator, DEMOLITION_AND_EXISTING);
    let built = |now: &[String]| now[hidden.len()..].to_vec();

    // wall-003 is new, so nothing shows it now: another height builds it only once it is shown.
    let heightened = orchestrator
        .change_object_parameters(
            &["wall-003".to_string()],
            &[ParameterSetting::number("height", 2.0)],
        )
        .unwrap();
    assert_accepted(&heightened);
    assert_eq!(built(&engine.built_walls()), [""; 0]);
    let shown = filter_all(&mut orchestrator, ALL);
    assert_eq!(built(&shown), ["wall-003"]);

    // Without wall-001 there is neither its body nor the one with the closed hole any more.
    let ids = ["wall-001".to_string()];
    assert_accepted(&orchestrator.delete_objects(&ids).unwrap());
    let bodies = engine.built_walls().len();
    assert!(orchestrator.undo().unwrap().state.scene_revision > 0);
    filter_all(&mut orchestrator, DEMOLITION_AND_EXISTING);
    let again = ["wall-001", "window-001", "wall-001"];
    assert_eq!(engine.built_walls()[bodies..], again);
}

#[test]
fn after_a_whole_state_only_its_components_are_known() {
    let (user_data, folder) = (UserDataFolder::new(), ProjectFixture::empty_folder("Haus"));
    let mut orchestrator = house(&FakeEngine::new(), &user_data, &folder);
    let ground = filter(DEMOLITION_AND_EXISTING);
    let views = [GROUND_VIEW, "view-002", VIEWS[0], VIEWS[1]];
    let first = orchestrator
        .choose_renovation_filter(DEMOLITION_AND_EXISTING)
        .unwrap();
    let since = first.known_since;
    assert_eq!(first.based_on, since);
    for id in views {
        let change = orchestrator
            .change_saved_view(id, std::slice::from_ref(&ground))
            .unwrap();
        assert_eq!(change.known_since, since);
        assert_ne!(change.based_on, since);
    }
    // The UI starts anew with a state that has neither wall-003 nor window-001.
    let mut ui = Ui::of(orchestrator.project_state().unwrap());

    let back = orchestrator
        .change_saved_view(GROUND_VIEW, &[filter(ALL)])
        .unwrap();

    assert_eq!(back.known_since, ui.state.scene_revision);
    // Of wall-001 only the form and the name of the body with the hole, of wall-003 and
    // window-001 all.
    let ground = &back.scenes[0];
    assert_eq!(ground.place, storey("storey-ground"));
    let records: Vec<&str> = ground
        .records
        .iter()
        .map(|record| record.entity_id.as_str())
        .collect();
    assert_eq!(records, ["wall-001", "wall-003", "window-001"]);
    assert_eq!(ground.pieces.len(), 3);
    ui.take(&back);
    assert_eq!(ui.state, orchestrator.project_state().unwrap());
}

#[test]
fn a_setting_without_an_open_project_or_with_an_unknown_value_is_refused() {
    let (user_data, folder) = (UserDataFolder::new(), ProjectFixture::empty_folder("Haus"));
    let mut orchestrator = house(&FakeEngine::new(), &user_data, &folder);
    let error = orchestrator
        .change_saved_view(GROUND_VIEW, &[pen_set("pen-set-999")])
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        "invalid change: pen-set-999 is no Pen Set"
    );
    orchestrator.close_project();
    for refused in [
        orchestrator.change_saved_view(GROUND_VIEW, &[pen_set(DRAFT)]),
        orchestrator.reset_saved_view(GROUND_VIEW),
        orchestrator.choose_renovation_filter(ALL),
    ] {
        assert_eq!(refused, Err(OrchestratorError::NoOpenProject));
    }
}
