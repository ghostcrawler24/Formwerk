//! The Umbau-Filter of the floor plan (#326), at Seam B (ADR 0001), with a fake geometry
//! engine: with „Neu und Bestand“ the scenes hold no component under demolition, with
//! „Abbruch und Bestand“ no new one, in 2D and in 3D; a component without the field is new.
//! Every floor plan has its own like its Pen Set, and 3D has that of the session (#593); chosen,
//! it writes nothing and is no Undo Step, and it is independent of the Layers. What it hides no
//! selection takes. A wall is whole where it hides a window or door, in the floor plan (#587) and
//! in 3D (#655); what anything else hides leaves its hole.

use application_orchestrator::{
    CadAttributeEdit, CadAttributeKind, Criterion, NewSavedView, NewSlab, NewWall, NewWindow,
    OpeningAnchor, Orchestrator, OutlineKind, OutlinePoint, ParameterSetting, ParameterValue,
    ProjectState, SavedViewSetting, SceneCutPolygon, SceneLine, SceneMesh, SceneOutline,
    StoreyEntry, StoreyScene, WallSide,
};
use geometry::Solid;
use serde_json::json;

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, combination, geometry_of,
    hide_machine_git_configuration, orchestrator_with, set_test_author,
};

/// The supplied Umbau-Filter „Alle“.
const ALL: &str = "renovation-filter-001";
/// The supplied Umbau-Filter „Neu und Bestand“.
const NEW_AND_EXISTING: &str = "renovation-filter-002";
/// The supplied Umbau-Filter „Abbruch und Bestand“.
const DEMOLITION_AND_EXISTING: &str = "renovation-filter-003";

fn status(value: &str) -> ParameterSetting {
    ParameterSetting {
        key: "renovationStatus".to_string(),
        value: Some(ParameterValue::Text(value.to_string())),
    }
}

/// A wall on the ground Storey at `y`; `renovation` is the Renovation Status, none for a
/// wall without the field.
fn wall(y: f64, renovation: Option<&str>) -> NewWall {
    let mut parameters = vec![
        ParameterSetting::number("height", 2.8),
        ParameterSetting::number("thickness", 0.24),
    ];
    parameters.extend(renovation.map(status));
    NewWall {
        base_storey: "storey-ground".to_string(),
        start: [0.0, y],
        end: [4.0, y],
        parameters,
        connections: Default::default(),
    }
}

/// A slab with the tool presets of the slab tool and the Renovation Status `renovation`.
fn slab(presets: &[ParameterSetting], renovation: &str) -> NewSlab {
    let outline = [[10.0, 0.0], [14.0, 0.0], [14.0, 3.0], [10.0, 3.0]];
    NewSlab {
        base_storey: "storey-ground".to_string(),
        outline: outline
            .iter()
            .map(|&point| OutlinePoint {
                point,
                bulge: 0.0,
                edge_angle: None,
            })
            .collect(),
        parameters: presets
            .iter()
            .filter(|setting| setting.key != "renovationStatus")
            .cloned()
            .chain([status(renovation)])
            .collect(),
    }
}

/// The IDs of the walls and slabs of the ground Storey's scene, of the meshes of that scene
/// and of the meshes of the 3D view of all Storeys.
fn shown(state: &ProjectState) -> (Vec<String>, Vec<String>, Vec<String>) {
    let ground = state
        .scenes
        .iter()
        .find(|scene| scene.storey_id == "storey-ground")
        .unwrap();
    let mut plan: Vec<String> = ground.walls.iter().map(|w| w.entity_id.clone()).collect();
    plan.extend(ground.slabs.iter().flatten().map(|s| s.entity_id.clone()));
    let mut meshes: Vec<String> = ground.meshes.iter().map(|m| m.entity_id.clone()).collect();
    meshes.dedup();
    let mut all: Vec<String> = state
        .all_storeys_scene
        .meshes
        .iter()
        .map(|m| m.entity_id.clone())
        .collect();
    all.dedup();
    (plan, meshes, all)
}

/// Shows the floor plan of the ground Storey and 3D, which each have their own (#593), with the
/// filter `id`.
fn choose(orchestrator: &mut Orchestrator, id: &str) -> ProjectState {
    let state = orchestrator.choose_renovation_filter(id).unwrap();
    let filter = combination(CadAttributeKind::RenovationFilter, id);
    orchestrator
        .change_saved_view(&state.views[0].id, &[filter])
        .unwrap()
}

/// What a selection takes in 3D, sorted; the floor plan takes the same.
fn selectable(orchestrator: &Orchestrator) -> Vec<String> {
    let of = |storey| {
        let mut ids = orchestrator.select_by_criteria(&[], storey, None).unwrap();
        ids.sort();
        ids
    };
    assert_eq!(of(Some("storey-ground")), of(None));
    of(None)
}

fn has(ids: &[String], id: &str) -> bool {
    ids.iter().any(|candidate| candidate == id)
}

#[test]
fn the_filter_hides_components_in_the_plan_and_in_3d_and_nothing_selects_them() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    // wall-001 without the field (new), wall-002 existing, wall-003 demolish, slab-001 new,
    // slab-002 demolish.
    orchestrator.create_wall(&wall(0.0, None)).unwrap();
    orchestrator
        .create_wall(&wall(2.0, Some("existing")))
        .unwrap();
    orchestrator
        .create_wall(&wall(4.0, Some("demolish")))
        .unwrap();
    let presets = orchestrator.tool_presets("slab").unwrap();
    for renovation in ["new", "demolish"] {
        let result = orchestrator
            .create_slab(&slab(&presets, renovation))
            .unwrap();
        assert_accepted(&result);
    }
    let undo_steps = orchestrator.project_state().unwrap().undo_steps;
    let files_before = support::folder_contents(folder.path());

    let everything = ["wall-001", "wall-002", "wall-003", "slab-001", "slab-002"];
    assert_eq!(shown(&orchestrator.project_state().unwrap()).0, everything);

    let new = choose(&mut orchestrator, NEW_AND_EXISTING);
    let (plan, meshes, in_3d) = shown(&new);
    assert_eq!(plan, ["wall-001", "wall-002", "slab-001"]);
    for id in ["wall-003", "slab-002"] {
        assert!(!has(&meshes, id), "{id} in the meshes of the Storey");
        assert!(!has(&in_3d, id), "{id} in 3D");
    }
    assert!(has(&in_3d, "wall-001"));
    // Not selectable: „Nach Kriterien auswählen“ leaves them out.
    assert_eq!(
        selectable(&orchestrator),
        ["slab-001", "wall-001", "wall-002"]
    );
    let demolished = Criterion {
        field: "renovationStatus".to_string(),
        operator: "is".to_string(),
        value: json!("demolish"),
    };
    assert!(
        orchestrator
            .select_by_criteria(&[demolished], None, None)
            .unwrap()
            .is_empty()
    );

    let demolition = choose(&mut orchestrator, DEMOLITION_AND_EXISTING);
    let (plan, _, in_3d) = shown(&demolition);
    assert_eq!(plan, ["wall-002", "wall-003", "slab-002"]);
    assert!(!has(&in_3d, "wall-001"));
    assert!(!has(&in_3d, "slab-001"));

    // Back to „Alle“; the filter wrote nothing and is no Undo Step.
    let again = choose(&mut orchestrator, ALL);
    assert_eq!(shown(&again).0, everything);
    assert_eq!(again.undo_steps, undo_steps);
    assert_eq!(support::folder_contents(folder.path()), files_before);
}

#[test]
fn the_filter_ends_when_a_project_is_opened_again() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    orchestrator
        .create_wall(&wall(0.0, Some("demolish")))
        .unwrap();
    let filtered = choose(&mut orchestrator, NEW_AND_EXISTING);
    assert!(shown(&filtered).0.is_empty());
    // The state names the filter, so the UI shows the one that holds.
    assert_eq!(filtered.renovation_filter, NEW_AND_EXISTING);
    let changed = orchestrator
        .create_wall(&wall(2.0, Some("existing")))
        .unwrap();
    assert_eq!(changed.state.renovation_filter, NEW_AND_EXISTING);
    orchestrator.close_project();
    let reopened = orchestrator.open_project(folder.path()).unwrap();
    assert_eq!(shown(&reopened).0, ["wall-001", "wall-002"]);
    assert_eq!(reopened.renovation_filter, ALL);
}

#[test]
fn a_window_and_a_door_are_hidden_with_their_wall() {
    let user_data = UserDataFolder::new();
    let folder = support::fixture_project("valid-wall-hosted-opening");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(folder.path()).unwrap();
    // The wall is demolished; its window and door have no status of their own (new).
    let result = orchestrator
        .change_object_parameters(&["wall-001".to_string()], &[status("demolish")])
        .unwrap();
    assert_accepted(&result);
    assert_eq!(
        selectable(&orchestrator),
        ["door-001", "wall-001", "window-001"]
    );

    // „Neu und Bestand“ hides the wall and with it what sits in it, though new by itself.
    choose(&mut orchestrator, NEW_AND_EXISTING);
    assert!(selectable(&orchestrator).is_empty());

    // „Abbruch und Bestand“ shows the wall; the new window and door it hides by their own
    // status.
    choose(&mut orchestrator, DEMOLITION_AND_EXISTING);
    assert_eq!(selectable(&orchestrator), ["wall-001"]);
}

/// The switch `<status>.visible` of an Umbau-Filter, off.
fn hide(status: &str) -> ParameterSetting {
    ParameterSetting {
        key: format!("{status}.visible"),
        value: Some(ParameterValue::Switch(false)),
    }
}

#[test]
fn an_own_filter_hides_and_a_changed_entry_takes_effect_at_once() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    // wall-001 new, wall-002 existing, wall-003 demolish.
    for (y, renovation) in [
        (0.0, None),
        (2.0, Some("existing")),
        (4.0, Some("demolish")),
    ] {
        orchestrator.create_wall(&wall(y, renovation)).unwrap();
    }
    let created = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Create {
            kind: CadAttributeKind::RenovationFilter,
            settings: vec![
                ParameterSetting {
                    key: "name".to_string(),
                    value: Some(ParameterValue::Text("Nur Bestand".to_string())),
                },
                hide("demolish"),
                hide("new"),
            ],
        }])
        .unwrap();
    assert_accepted(&created);
    let names: Vec<&str> = created
        .state
        .renovation_filters
        .iter()
        .map(|filter| filter.name.as_str())
        .collect();
    assert_eq!(
        names,
        [
            "Alle",
            "Neu und Bestand",
            "Abbruch und Bestand",
            "Alle · Graustufen",
            "Neu und Bestand · Graustufen",
            "Abbruch und Bestand · Graustufen",
            "Alle · Entwurf",
            "Neu und Bestand · Entwurf",
            "Abbruch und Bestand · Entwurf",
            "Alle · SIA-Farben",
            "Nur Bestand"
        ]
    );
    let own = created.state.renovation_filters.last().unwrap().id.clone();

    let chosen = choose(&mut orchestrator, &own);
    assert_eq!(chosen.renovation_filter, own);
    let (plan, _, in_3d) = shown(&chosen);
    assert_eq!(plan, ["wall-002"]);
    assert!(!has(&in_3d, "wall-001"));
    assert_eq!(selectable(&orchestrator), ["wall-002"]);

    // The entry shows demolition again: the scenes and the selection follow without a choice.
    let changed = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Change {
            id: own,
            settings: vec![ParameterSetting {
                key: "demolish.visible".to_string(),
                value: Some(ParameterValue::Switch(true)),
            }],
        }])
        .unwrap();
    assert_accepted(&changed);
    assert_eq!(shown(&changed.state).0, ["wall-002", "wall-003"]);
    assert_eq!(selectable(&orchestrator), ["wall-002", "wall-003"]);
}

/// 3D keeps the filter of the session, the floor plan the one of its View (#593).
#[test]
fn the_filter_of_a_floor_plan_and_that_of_3d_leave_each_other_alone() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    for (y, renovation) in [(0.0, "new"), (2.0, "existing"), (4.0, "demolish")] {
        orchestrator
            .create_wall(&wall(y, Some(renovation)))
            .unwrap();
    }

    orchestrator
        .choose_renovation_filter(NEW_AND_EXISTING)
        .unwrap();
    let filter = combination(CadAttributeKind::RenovationFilter, DEMOLITION_AND_EXISTING);
    let state = orchestrator
        .change_saved_view("view-001", &[filter])
        .unwrap();

    let (plan, _, in_3d) = shown(&state);
    assert_eq!(plan, ["wall-002", "wall-003"]);
    assert_eq!(in_3d, ["wall-001", "wall-002"]);
    assert_eq!(state.renovation_filter, NEW_AND_EXISTING);
    let hits = |storey: Option<&str>| {
        let mut ids = orchestrator.select_by_criteria(&[], storey, None).unwrap();
        ids.sort();
        ids
    };
    assert_eq!(hits(Some("storey-ground")), ["wall-002", "wall-003"]);
    assert_eq!(hits(None), ["wall-001", "wall-002"]);
}

#[test]
fn a_project_from_before_gets_the_supplied_filters_when_it_is_opened() {
    let user_data = UserDataFolder::new();
    let folder = support::fixture_as_it_is("valid-wall-hosted-opening");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let state = orchestrator.open_project(folder.path()).unwrap();

    let names: Vec<&str> = state
        .renovation_filters
        .iter()
        .map(|filter| filter.name.as_str())
        .collect();
    assert_eq!(names.len(), 10);
    assert_eq!(
        names[..4],
        [
            "Alle",
            "Neu und Bestand",
            "Abbruch und Bestand",
            "Alle · Graustufen"
        ]
    );
    assert_eq!(state.renovation_filter, ALL);
    assert!(folder.path().join("cad/renovation-filters.json").exists());
    let list = orchestrator
        .cad_attributes()
        .unwrap()
        .into_iter()
        .find(|list| list.kind == CadAttributeKind::RenovationFilter)
        .unwrap();
    assert_eq!(list.entries.len(), 10);
    assert_eq!(list.entries[1].name, "Neu und Bestand");

    // Its Storey got a View too (#579), which takes a supplied filter.
    let files = support::folder_contents(folder.path());
    let chosen = choose(&mut orchestrator, DEMOLITION_AND_EXISTING);
    let settings = chosen.views[0].shown.as_ref().unwrap();
    assert_eq!(settings.combinations[0].id, DEMOLITION_AND_EXISTING);
    assert!(shown(&chosen).0.is_empty(), "the wall is new");
    assert_eq!(support::folder_contents(folder.path()), files);
}

fn text(key: &str, value: &str) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Text(value.to_string())),
    }
}

/// Shows the floor plan of the View or Saved View `id` with the Umbau-Filter `filter`; 3D stays.
fn draw(orchestrator: &mut Orchestrator, id: &str, filter: &str) -> ProjectState {
    let filter = combination(CadAttributeKind::RenovationFilter, filter);
    orchestrator.change_saved_view(id, &[filter]).unwrap()
}

/// „Fenster anlegen“ in `wall-001`, 1 m wide with its centre at `distance`, across the cut plane,
/// with the Renovation Status `renovation`, none for a window without the field.
fn add_window(orchestrator: &mut Orchestrator, distance: f64, renovation: Option<&str>) {
    let mut parameters = vec![
        ParameterSetting::number("width", 1.0),
        ParameterSetting::number("height", 1.25),
        ParameterSetting::number("sillHeight", 0.9),
    ];
    parameters.extend(renovation.map(status));
    let window = NewWindow {
        host_ref: "wall-001".to_string(),
        distance,
        anchor: OpeningAnchor::Center,
        exterior_side: WallSide::Left,
        parameters,
    };
    assert_accepted(&orchestrator.create_window(&window).unwrap());
}

/// A new project with the existing wall `wall-001` of 4 m on the ground Storey, with
/// `parameters` beside its height.
fn existing_wall(
    engine: &FakeEngine,
    parameters: Vec<ParameterSetting>,
) -> (Orchestrator, ProjectFixture, UserDataFolder) {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    let mut wall = wall(0.0, Some("existing"));
    wall.parameters.extend(parameters);
    assert_accepted(&orchestrator.create_wall(&wall).unwrap());
    (orchestrator, folder, user_data)
}

/// What `scene` draws of `wall-001`: its hatched areas, its outlines, which a click hits, and its
/// lines.
fn drawn(scene: &StoreyScene) -> (Vec<SceneCutPolygon>, Vec<SceneOutline>, Vec<SceneLine>) {
    let areas = scene.cut_polygons.iter();
    let outlines = scene.outlines.iter();
    let lines = scene.lines.iter();
    (
        areas
            .filter(|a| a.entity_id == "wall-001")
            .cloned()
            .collect(),
        outlines
            .filter(|o| o.entity_id == "wall-001")
            .cloned()
            .collect(),
        lines
            .filter(|l| l.entity_id == "wall-001")
            .cloned()
            .collect(),
    )
}

/// The component a click at `x` metres along the middle of `wall-001`, 0.24 m thick, hits in
/// `scene`; none in a hole without a window.
fn hit(scene: &StoreyScene, x: f64) -> Option<&str> {
    let within = |outline: &&SceneOutline| {
        let xs = outline.points.iter().map(|point| point[0]);
        let ys = outline.points.iter().map(|point| point[1]);
        outline.kind == OutlineKind::Cut
            && xs.clone().fold(f64::INFINITY, f64::min) < x
            && xs.fold(f64::NEG_INFINITY, f64::max) > x
            && ys.clone().fold(f64::INFINITY, f64::min) < 0.0
            && ys.fold(f64::NEG_INFINITY, f64::max) > 0.0
    };
    let hit = scene.outlines.iter().find(within)?;
    Some(&hit.entity_id)
}

#[test]
fn an_existing_wall_is_whole_with_its_layers_where_the_filter_hides_a_new_window() {
    let engine = FakeEngine::new();
    let assembly = vec![
        text("structure", "assembly"),
        text("assemblyRef", "assembly-001"),
    ];
    let (mut orchestrator, _folder, _user_data) = existing_wall(&engine, assembly);
    let whole = draw(&mut orchestrator, "view-001", DEMOLITION_AND_EXISTING);
    let whole = drawn(&whole.scenes[0]);
    // The four layers of „Außenwand verputzt“.
    assert_eq!(whole.0.len(), 4);

    // Without the field it is new.
    add_window(&mut orchestrator, 2.0, None);
    let built = engine.built_walls().len();
    let closed = orchestrator.project_state().unwrap();
    assert_eq!(drawn(&closed.scenes[0]), whole);
    assert_eq!(closed.scenes[0].openings.iter().flatten().count(), 0);

    let all = draw(&mut orchestrator, "view-001", ALL);
    assert_eq!(drawn(&all.scenes[0]).0.len(), 8, "two sides of the hole");
    // Another filter of the floor plan builds nothing again, and 3D keeps its own with the hole.
    assert_eq!(engine.built_walls().len(), built);
    assert_eq!(
        all.all_storeys_scene.meshes,
        closed.all_storeys_scene.meshes
    );
}

#[test]
fn two_open_views_of_a_wall_each_close_the_holes_their_own_filter_hides() {
    let engine = FakeEngine::new();
    let (mut orchestrator, _folder, _user_data) = existing_wall(&engine, Vec::new());
    add_window(&mut orchestrator, 1.0, Some("new"));
    add_window(&mut orchestrator, 3.0, Some("demolish"));
    for name in ["Abbruch", "Neubau"] {
        let view = NewSavedView {
            view_id: "view-001".to_string(),
            name: name.to_string(),
            scale: 50.0,
            region: None,
            combinations: Vec::new(),
            override_rules: Vec::new(),
            own_of: None,
            display_style: Default::default(),
        };
        assert_accepted(&orchestrator.create_saved_view(&view).unwrap());
    }
    for id in ["saved-view-001", "saved-view-002"] {
        orchestrator.open_saved_view(id).unwrap();
    }

    draw(&mut orchestrator, "saved-view-001", DEMOLITION_AND_EXISTING);
    let state = draw(&mut orchestrator, "saved-view-002", NEW_AND_EXISTING);

    let hits = |scene: &StoreyScene| [1.0, 2.0, 3.0].map(|x| hit(scene, x).map(str::to_string));
    let ids = |ids: [&str; 3]| ids.map(|id| Some(id.to_string()));
    let [demolition, new] = [0, 1].map(|index| &state.view_scenes[index].scene);
    // A click where the hole is closed hits the wall.
    assert_eq!(
        hits(demolition),
        ids(["wall-001", "wall-001", "window-002"])
    );
    assert_eq!(hits(new), ids(["window-001", "wall-001", "wall-001"]));
    assert_eq!(
        hits(&state.scenes[0]),
        ids(["window-001", "wall-001", "window-002"])
    );
}

#[test]
fn a_window_hidden_by_its_layer_a_rule_or_a_view_override_leaves_its_hole() {
    let engine = FakeEngine::new();
    let (mut orchestrator, _folder, _user_data) = existing_wall(&engine, Vec::new());
    add_window(&mut orchestrator, 2.0, Some("new"));
    let window = ["window-001".to_string()];
    let create = |kind, settings| CadAttributeEdit::Create { kind, settings };
    let visible = |on| ParameterSetting {
        key: "visible".to_string(),
        value: Some(ParameterValue::Switch(on)),
    };
    let layer = vec![text("name", "Fenster"), visible(true)];
    let criteria = ParameterSetting {
        key: "criteria".to_string(),
        value: Some(ParameterValue::Rows(vec![vec![
            text("field", "id"),
            text("operator", "is"),
            text("value", "window-001"),
        ]])),
    };
    let set = vec![text("name", "Fenster"), criteria];
    let rule = vec![
        text("name", "Ohne Fenster"),
        text("criteriaSetRef", "criteria-001"),
        text("visibility", "hidden"),
    ];
    for edit in [
        create(CadAttributeKind::Layer, layer),
        create(CadAttributeKind::CriteriaSet, set),
        create(CadAttributeKind::OverrideRule, rule),
    ] {
        assert_accepted(&orchestrator.change_cad_attributes(&[edit]).unwrap());
    }
    let on_layer = [text("layerRef", "layer-002")];
    let moved = orchestrator.change_object_parameters(&window, &on_layer);
    assert_accepted(&moved.unwrap());

    // By a rule, with every filter.
    let rules = |ids: &[&str]| SavedViewSetting::OverrideRules {
        ids: ids.iter().map(|id| id.to_string()).collect(),
    };
    let by_rule = [rules(&["override-rule-001"])];
    orchestrator
        .change_saved_view("view-001", &by_rule)
        .unwrap();
    for filter in [ALL, DEMOLITION_AND_EXISTING] {
        let state = draw(&mut orchestrator, "view-001", filter);
        assert_eq!(hit(&state.scenes[0], 2.0), None, "{filter}");
    }
    orchestrator
        .change_saved_view("view-001", &[rules(&[])])
        .unwrap();

    // By a View Override.
    let hidden = vec![text("visibility", "hidden")];
    let set = orchestrator.set_view_override("view-001", &window, hidden);
    assert_accepted(&set.unwrap());
    for filter in [ALL, DEMOLITION_AND_EXISTING] {
        let state = draw(&mut orchestrator, "view-001", filter);
        assert_eq!(hit(&state.scenes[0], 2.0), None, "{filter}");
    }
    let reset = orchestrator.reset_view_overrides("view-001", &window);
    assert_accepted(&reset.unwrap());

    // By its Layer; the filter closes the hole on a hidden Layer too.
    let hide_layer = CadAttributeEdit::Change {
        id: "layer-002".to_string(),
        settings: vec![visible(false)],
    };
    assert_accepted(&orchestrator.change_cad_attributes(&[hide_layer]).unwrap());
    let all = draw(&mut orchestrator, "view-001", ALL);
    assert_eq!(hit(&all.scenes[0], 2.0), None);
    let filtered = draw(&mut orchestrator, "view-001", DEMOLITION_AND_EXISTING);
    assert_eq!(hit(&filtered.scenes[0], 2.0), Some("wall-001"));
}

#[test]
fn what_shows_through_from_below_is_closed_by_the_filter_of_the_view_above() {
    let engine = FakeEngine::new();
    let (mut orchestrator, _folder, _user_data) = existing_wall(&engine, Vec::new());
    add_window(&mut orchestrator, 2.0, Some("new"));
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

    let state = draw(&mut orchestrator, "view-002", DEMOLITION_AND_EXISTING);

    assert_eq!(hit(&state.scenes[0], 2.0), Some("window-001"));
    assert_eq!(hit(&state.scenes_below[0].scene, 2.0), Some("wall-001"));
}

/// The mesh of `wall-001`, of one layer, among `meshes`.
fn wall_mesh(meshes: &[SceneMesh]) -> &SceneMesh {
    let mut of_wall = meshes.iter().filter(|mesh| mesh.entity_id == "wall-001");
    let mesh = of_wall.next().expect("the wall is shown");
    assert!(of_wall.next().is_none(), "a wall of one layer");
    mesh
}

/// Whether the body of `mesh` in the Mesh-Store has a hole, whose faces are its reveals.
fn has_hole(orchestrator: &Orchestrator, mesh: &SceneMesh) -> bool {
    let geometry = geometry_of(&orchestrator.mesh_store(), mesh);
    let mut names = geometry.groups.iter().map(|group| group.name.as_str());
    names.any(|name| name == "reveal-left")
}

/// The body of `wall-001` the engine built last, and how many holes are cut out of it.
fn last_body(engine: &FakeEngine) -> (Solid, usize) {
    let body = engine.built_solids("wall-001").pop().unwrap();
    let mut holes = 0;
    let mut rest = &body;
    while let Solid::Difference(from, _) = rest {
        holes += 1;
        rest = from;
    }
    (body.clone(), holes)
}

#[test]
fn in_3d_a_wall_is_whole_where_the_filter_of_the_session_hides_a_window() {
    let engine = FakeEngine::new();
    let (mut orchestrator, _folder, _user_data) = existing_wall(&engine, Vec::new());
    let (whole, _) = last_body(&engine);
    add_window(&mut orchestrator, 1.0, Some("new"));
    add_window(&mut orchestrator, 3.0, Some("demolish"));
    let all = orchestrator.project_state().unwrap();
    let open = wall_mesh(&all.all_storeys_scene.meshes).clone();
    assert_eq!(last_body(&engine).1, 2);

    // The demolition plan does not have the new window yet, after the conversion the opening of
    // the demolished one is bricked up.
    let demolition = orchestrator
        .choose_renovation_filter(DEMOLITION_AND_EXISTING)
        .unwrap();
    let without_new = wall_mesh(&demolition.all_storeys_scene.meshes).clone();
    let (demolition_body, holes) = last_body(&engine);
    assert_eq!(holes, 1);
    let converted = orchestrator
        .choose_renovation_filter(NEW_AND_EXISTING)
        .unwrap();
    let without_demolished = wall_mesh(&converted.all_storeys_scene.meshes).clone();
    let (converted_body, holes) = last_body(&engine);
    assert_eq!(holes, 1);
    assert_ne!(demolition_body, converted_body, "each keeps another window");
    let keys = [&open, &without_new, &without_demolished].map(|mesh| &mesh.mesh_key);
    assert!(keys[0] != keys[1] && keys[1] != keys[2] && keys[0] != keys[2]);

    // The floor plan has its own filter, „Alle“, and the wall there its holes; what the tools
    // work with is the same.
    let ground = &converted.scenes[0];
    assert_eq!(wall_mesh(&ground.meshes), &open);
    assert_eq!(ground.walls, all.scenes[0].walls);
    assert_eq!(ground.openings, all.scenes[0].openings);
    assert_eq!(converted.geometry_hints, all.geometry_hints);

    // The same filter gives the same body, no filter the one from before.
    let again = orchestrator
        .choose_renovation_filter(DEMOLITION_AND_EXISTING)
        .unwrap();
    assert_eq!(wall_mesh(&again.all_storeys_scene.meshes), &without_new);
    let none = orchestrator.choose_renovation_filter(ALL).unwrap();
    assert_eq!(wall_mesh(&none.all_storeys_scene.meshes), &open);

    // Without any hole it is the wall as it was before it had windows.
    let demolished = orchestrator
        .change_object_parameters(&["window-001".to_string()], &[status("demolish")])
        .unwrap();
    assert_accepted(&demolished);
    let closed = orchestrator
        .choose_renovation_filter(NEW_AND_EXISTING)
        .unwrap();
    assert_eq!(last_body(&engine).0, whole);
    let closed = wall_mesh(&closed.all_storeys_scene.meshes);
    assert!(!has_hole(&orchestrator, closed));
}

#[test]
fn a_filter_that_hides_no_window_of_a_wall_leaves_its_body_and_key() {
    let engine = FakeEngine::new();
    let (mut orchestrator, _folder, _user_data) = existing_wall(&engine, Vec::new());
    add_window(&mut orchestrator, 2.0, Some("new"));
    let second = wall(3.0, Some("existing"));
    assert_accepted(&orchestrator.create_wall(&second).unwrap());
    let all = orchestrator.project_state().unwrap().all_storeys_scene;
    let built = engine.built_walls().len();

    let new = orchestrator
        .choose_renovation_filter(NEW_AND_EXISTING)
        .unwrap();
    assert_eq!(new.all_storeys_scene, all);
    assert_eq!(engine.built_walls().len(), built, "nothing is built");

    // Only the wall with the window is built again, and once: another change keeps its body.
    orchestrator
        .choose_renovation_filter(DEMOLITION_AND_EXISTING)
        .unwrap();
    assert_eq!(engine.built_walls()[built..], ["wall-001"]);
    let heightened = orchestrator
        .change_object_parameters(
            &["wall-002".to_string()],
            &[ParameterSetting::number("height", 3.0)],
        )
        .unwrap();
    assert_accepted(&heightened);
    assert_eq!(engine.built_walls()[built..], ["wall-001", "wall-002"]);
}

#[test]
fn views_with_other_filters_and_a_branch_have_a_body_of_the_wall_each() {
    hide_machine_git_configuration();
    let engine = FakeEngine::new();
    let (mut orchestrator, folder, _user_data) = existing_wall(&engine, Vec::new());
    set_test_author(folder.path());
    add_window(&mut orchestrator, 1.0, Some("new"));
    add_window(&mut orchestrator, 3.0, Some("demolish"));
    orchestrator.model_commit("Umbau", "").unwrap();
    for (id, name) in [("saved-view-001", "Abbruch"), ("saved-view-002", "Neubau")] {
        let view = NewSavedView {
            view_id: "view-001".to_string(),
            name: name.to_string(),
            scale: 50.0,
            region: None,
            combinations: Vec::new(),
            override_rules: Vec::new(),
            own_of: None,
            display_style: Default::default(),
        };
        assert_accepted(&orchestrator.create_saved_view(&view).unwrap());
        orchestrator.open_saved_view(id).unwrap();
    }
    draw(&mut orchestrator, "saved-view-001", DEMOLITION_AND_EXISTING);
    let state = draw(&mut orchestrator, "saved-view-002", NEW_AND_EXISTING);

    let [demolition, new] = [0, 1].map(|index| wall_mesh(&state.view_scenes[index].scene.meshes));
    let open = wall_mesh(&state.all_storeys_scene.meshes);
    assert_ne!(demolition.mesh_key, new.mesh_key);
    assert_ne!(demolition.mesh_key, open.mesh_key);
    assert_ne!(new.mesh_key, open.mesh_key);
    // The store has all three at once.
    for mesh in [demolition, new, open] {
        assert!(has_hole(&orchestrator, mesh));
    }

    // The 3D view of a branch goes by the filter of the session.
    let whole = orchestrator.branch_model_scene("main").unwrap();
    assert_eq!(wall_mesh(&whole.meshes).mesh_key, open.mesh_key);
    orchestrator
        .choose_renovation_filter(DEMOLITION_AND_EXISTING)
        .unwrap();
    let filtered = orchestrator.branch_model_scene("main").unwrap();
    assert_eq!(wall_mesh(&filtered.meshes).mesh_key, demolition.mesh_key);
}

#[test]
fn in_3d_a_window_hidden_by_its_layer_or_a_view_override_leaves_its_hole() {
    let engine = FakeEngine::new();
    let (mut orchestrator, _folder, _user_data) = existing_wall(&engine, Vec::new());
    add_window(&mut orchestrator, 2.0, Some("new"));
    let window = ["window-001".to_string()];
    let hidden = vec![text("visibility", "hidden")];
    let set = orchestrator.set_view_override("view-001", &window, hidden);
    let state = set.unwrap().state;
    // The View Override goes before the filter of its floor plan.
    let filtered = draw(&mut orchestrator, "view-001", DEMOLITION_AND_EXISTING);
    for state in [&state, &filtered] {
        assert!(has_hole(&orchestrator, wall_mesh(&state.scenes[0].meshes)));
        let in_3d = wall_mesh(&state.all_storeys_scene.meshes);
        assert!(has_hole(&orchestrator, in_3d));
    }

    let visible = |on| ParameterSetting {
        key: "visible".to_string(),
        value: Some(ParameterValue::Switch(on)),
    };
    let layer = CadAttributeEdit::Create {
        kind: CadAttributeKind::Layer,
        settings: vec![text("name", "Fenster"), visible(false)],
    };
    assert_accepted(&orchestrator.change_cad_attributes(&[layer]).unwrap());
    let moved = orchestrator
        .change_object_parameters(&window, &[text("layerRef", "layer-002")])
        .unwrap();
    assert_accepted(&moved);
    let in_3d = wall_mesh(&moved.state.all_storeys_scene.meshes);
    assert!(has_hole(&orchestrator, in_3d));
    // The filter closes the hole on a hidden Layer too, like in the floor plan.
    let filtered = orchestrator
        .choose_renovation_filter(DEMOLITION_AND_EXISTING)
        .unwrap();
    let in_3d = wall_mesh(&filtered.all_storeys_scene.meshes);
    assert!(!has_hole(&orchestrator, in_3d));
}
