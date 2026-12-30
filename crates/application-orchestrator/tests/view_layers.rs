//! The Layer Combination of a Saved View (#599) at Seam B (ADR 0001): the floor plan of the view
//! shows the model as if it were applied, with the visibility, the wireframe and the intersection
//! group it has per Layer, and nothing is written; the lock stays that of the project. With a
//! temporary project folder, the real Project Kernel and real libgit2, and a fake geometry
//! engine, which counts the walls it builds.

use std::path::Path;

use application_orchestrator::{
    CadAttributeEdit, CadAttributeKind, ChangeStatus, CompareBase, CompareMark, NewSavedView,
    NewWall, Orchestrator, OrchestratorError, ParameterSetting, ParameterValue, ProjectState,
    SavedViewSetting, Stage, StoreyEntry, StoreyScene, ViewCombination, ViewRegion, WallChain,
    WallEnd, WallEndRef,
};
use git2::{Repository, StatusOptions};
use serde_json::{Value, json};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, hide_machine_git_configuration,
    orchestrator_with, set_test_author, wall_from,
};

const UMBAU: &str = "saved-view-001";
const OVERVIEW: &str = "saved-view-002";
/// Both Layers shown in group 1, as in the project.
const ALL: &str = "layer-combination-001";
/// „Vorsatzschale“ hidden.
const STRUCTURE: &str = "layer-combination-002";
/// „Vorsatzschale“ shown as wireframe in group 0, which meets nothing.
const APART: &str = "layer-combination-003";
/// The outline of `wall-001` in plan, mitred at its corner with `wall-002`, and square there.
const MITRED: [[f64; 2]; 4] = [[0.0, -0.12], [4.12, -0.12], [3.88, 0.12], [0.0, 0.12]];
const SQUARE: [[f64; 2]; 4] = [[0.0, -0.12], [4.0, -0.12], [4.0, 0.12], [0.0, 0.12]];

#[test]
fn two_saved_views_with_different_combinations_show_different_models_and_write_nothing() {
    let (user_data, engine) = (UserDataFolder::new(), FakeEngine::new());
    let project = project_with_corner();
    let mut orchestrator = with_saved_views(&engine, &user_data, &project);
    let before = orchestrator.project_state().unwrap();
    let built = engine.built_walls().len();
    for id in [UMBAU, OVERVIEW] {
        orchestrator.open_saved_view(id).unwrap();
    }

    choose(&mut orchestrator, UMBAU, Some(STRUCTURE));
    let state = choose(&mut orchestrator, OVERVIEW, Some(APART));

    let [umbau, overview] = scenes(&state);
    // Hidden: neither drawn nor to be hit, and wall-001 ends square without its partner.
    assert_eq!(walls(umbau), ["wall-001"]);
    assert_eq!(meshes(umbau), [("wall-001", false)]);
    assert_eq!(outline_of(umbau, "wall-001"), SQUARE);
    // In group 0 both are there, square, and wall-002 is a wireframe.
    assert_eq!(walls(overview), ["wall-001", "wall-002"]);
    assert_eq!(meshes(overview), [("wall-001", false), ("wall-002", true)]);
    assert_eq!(outline_of(overview, "wall-001"), SQUARE);
    // The floor plan and 3D go by the Layers of the project.
    assert_eq!(state.scenes, before.scenes);
    assert_eq!(outline_of(&state.scenes[0], "wall-001"), MITRED);
    assert_eq!(state.all_storeys_scene, before.all_storeys_scene);
    // Beside the mitred ones wall-001 without its partner, and both apart from each other.
    assert_eq!(
        built_since(&engine, built),
        ["wall-001", "wall-001", "wall-002"]
    );
    assert_eq!(changed_files(project.path()), NONE);
    assert_eq!(state.undo_steps, before.undo_steps);
}

#[test]
fn going_back_and_forth_between_the_views_builds_and_derives_nothing_again() {
    let (user_data, engine) = (UserDataFolder::new(), FakeEngine::new());
    let project = project_with_corner();
    let mut orchestrator = with_saved_views(&engine, &user_data, &project);
    for (id, combination) in [(UMBAU, STRUCTURE), (OVERVIEW, APART)] {
        orchestrator.open_saved_view(id).unwrap();
        choose(&mut orchestrator, id, Some(combination));
    }
    let built = engine.built_walls().len();

    // The scenes of both come with every state; a Pen Set draws them anew.
    for id in [UMBAU, OVERVIEW, UMBAU] {
        for pen_set in ["pen-set-003", "pen-set-001"] {
            orchestrator
                .profiled("change_saved_view", |orchestrator| {
                    orchestrator.change_saved_view(id, &[support::pen_set(pen_set)])
                })
                .unwrap();
            let profile = orchestrator.last_profile().unwrap();
            assert_eq!(profile.cache_misses(), 0, "{id}: no body is built");
            assert_eq!(derived(&orchestrator), 0, "{id}: nothing is derived");
        }
    }

    assert_eq!(engine.built_walls().len(), built);
    // Nor does the comparison of the one after that of the other: the commit keeps both.
    let compare = |orchestrator: &mut Orchestrator, id: &str| {
        orchestrator
            .compare_scene("storey-ground", &CompareBase::LastCommit, None, Some(id))
            .unwrap()
    };
    for id in [UMBAU, OVERVIEW] {
        compare(&mut orchestrator, id);
    }
    let built = engine.built_walls().len();
    for id in [UMBAU, OVERVIEW] {
        compare(&mut orchestrator, id);
    }
    assert_eq!(engine.built_walls().len(), built);
}

#[test]
fn through_changes_the_open_views_show_what_a_new_session_shows_and_the_store_has_their_meshes() {
    let (user_data, engine) = (UserDataFolder::new(), FakeEngine::new());
    let project = project_with_corner();
    let mut orchestrator = with_saved_views(&engine, &user_data, &project);
    add_upper_storey(&mut orchestrator);
    let upper = NewSavedView {
        view_id: "view-002".to_string(),
        ..saved_view("Oben")
    };
    assert_accepted(&orchestrator.create_saved_view(&upper).unwrap());
    let show = |orchestrator: &mut Orchestrator| {
        for (id, combination) in [
            (UMBAU, STRUCTURE),
            (OVERVIEW, APART),
            ("saved-view-003", STRUCTURE),
        ] {
            orchestrator.open_saved_view(id).unwrap();
            choose(orchestrator, id, Some(combination));
        }
    };
    show(&mut orchestrator);
    let store = orchestrator.mesh_store();
    let one = |id: &str| [id.to_string()];
    type Step<'s> = &'s dyn Fn(&mut Orchestrator) -> ChangeStatus;
    let steps: [(&str, Step<'_>); 6] = [
        ("moved", &|orchestrator| {
            let moved = orchestrator.move_objects(&one("wall-001"), [0.0, -0.5]);
            moved.unwrap().status
        }),
        ("other moved", &|orchestrator| {
            let moved = orchestrator.move_objects(&one("wall-002"), [0.5, 0.0]);
            moved.unwrap().status
        }),
        ("created", &|orchestrator| {
            let wall = wall_from([0.0, 6.0], [4.0, 6.0]);
            orchestrator.create_wall(&wall).unwrap().status
        }),
        ("deleted", &|orchestrator| {
            let deleted = orchestrator.delete_objects(&one("wall-002"));
            deleted.unwrap().status
        }),
        ("undone", &|orchestrator| {
            orchestrator.undo().unwrap().status
        }),
        ("group", &|orchestrator| {
            let setting = ParameterSetting::number("intersectionGroup", 2.0);
            let edit = CadAttributeEdit::Change {
                id: "layer-002".to_string(),
                settings: vec![setting],
            };
            orchestrator.change_cad_attributes(&[edit]).unwrap().status
        }),
    ];
    for (at, step) in steps {
        assert_eq!(step(&mut orchestrator), ChangeStatus::Accepted, "{at}");
        let state = orchestrator.project_state().unwrap();
        let mut again = orchestrator_with(FakeEngine::new(), &UserDataFolder::new());
        again.open_project(project.path()).unwrap();
        show(&mut again);
        let fresh = again.project_state().unwrap();
        assert_eq!(state.scenes, fresh.scenes, "{at}");
        assert_eq!(state.view_scenes, fresh.view_scenes, "{at}");
        assert_eq!(state.scenes_below, fresh.scenes_below, "{at}");
        assert_eq!(state.all_storeys_scene, fresh.all_storeys_scene, "{at}");
        assert_eq!(state.view_scenes.len(), 3, "{at}");
        assert!(state.view_scenes[2].scene_below.is_some(), "{at}");

        let scenes = state
            .view_scenes
            .iter()
            .flat_map(|view| std::iter::once(&view.scene).chain(&view.scene_below))
            .chain(state.scenes_below.iter().map(|below| &below.scene));
        for scene in scenes {
            assert!(scene.plan_keys.is_some(), "{at}");
            let keys: Vec<String> = (scene.meshes.iter())
                .map(|mesh| mesh.mesh_key.clone())
                .collect();
            assert_eq!(store.meshes(&keys).missing, NONE, "{at}");
        }
    }
}

#[test]
fn a_search_in_a_saved_view_hits_what_that_shows_and_the_lock_of_the_project_counts_in_all() {
    let (user_data, engine) = (UserDataFolder::new(), FakeEngine::new());
    let project = project_with_corner();
    let mut orchestrator = with_saved_views(&engine, &user_data, &project);
    choose(&mut orchestrator, UMBAU, Some(STRUCTURE));
    let hits = |orchestrator: &Orchestrator, saved_view: Option<&str>| {
        orchestrator
            .select_by_criteria(&[], Some("storey-ground"), saved_view)
            .unwrap()
    };
    assert_eq!(hits(&orchestrator, Some(UMBAU)), ["wall-001"]);
    assert_eq!(
        hits(&orchestrator, Some(OVERVIEW)),
        ["wall-001", "wall-002"]
    );
    assert_eq!(hits(&orchestrator, None), ["wall-001", "wall-002"]);

    // Every combination has the Layers unlocked; hidden in the project, a Layer the view shows
    // is there and can be hit.
    change_layer(&mut orchestrator, "layer-001", "locked", true);
    change_layer(&mut orchestrator, "layer-002", "visible", false);
    choose(&mut orchestrator, OVERVIEW, Some(ALL));
    for id in [UMBAU, OVERVIEW] {
        orchestrator.open_saved_view(id).unwrap();
    }
    let state = orchestrator.project_state().unwrap();

    let [umbau, overview] = scenes(&state);
    assert_eq!(walls(&state.scenes[0]), ["wall-001"]);
    assert_eq!(walls(overview), ["wall-001", "wall-002"]);
    for scene in [&state.scenes[0], umbau, overview] {
        assert!(scene.walls[0].locked, "locked by the project");
        assert!(scene.meshes[0].locked);
    }
    assert_eq!(hits(&orchestrator, None), NONE);
    assert_eq!(hits(&orchestrator, Some(UMBAU)), NONE);
    assert_eq!(hits(&orchestrator, Some(OVERVIEW)), ["wall-002"]);
    let unknown = orchestrator
        .select_by_criteria(&[], None, Some("saved-view-009"))
        .unwrap_err();
    assert_eq!(
        unknown.to_string(),
        "invalid change: saved-view-009 is no Saved View"
    );
}

/// A Layer Combination makes a state with all records of the project: a search on one Storey
/// makes only the one its floor plan shows, and none without a hit.
#[test]
fn a_search_on_one_storey_makes_only_the_state_its_floor_plan_shows() {
    let (user_data, engine) = (UserDataFolder::new(), FakeEngine::new());
    let project = project_with_corner();
    let mut orchestrator = with_saved_views(&engine, &user_data, &project);
    let state = add_upper_storey(&mut orchestrator);
    let upper = state.storeys[1].id.clone();
    choose(&mut orchestrator, &state.views[0].id, Some(STRUCTURE));
    choose(&mut orchestrator, &state.views[1].id, Some(APART));
    let mut search = |storey: &str| {
        let hits = orchestrator.profiled("select_by_criteria", |orchestrator| {
            orchestrator
                .select_by_criteria(&[], Some(storey), None)
                .unwrap()
        });
        (hits, orchestrator.last_profile().unwrap().layer_states())
    };

    assert_eq!(search("storey-ground"), (vec!["wall-001".to_string()], 1));
    assert_eq!(search(&upper), (Vec::new(), 0));
}

#[test]
fn a_changed_combination_changes_every_saved_view_that_names_it() {
    let (user_data, engine) = (UserDataFolder::new(), FakeEngine::new());
    let project = project_with_corner();
    let mut orchestrator = with_saved_views(&engine, &user_data, &project);
    for id in [UMBAU, OVERVIEW] {
        orchestrator.open_saved_view(id).unwrap();
        choose(&mut orchestrator, id, Some(ALL));
    }
    let state = orchestrator.project_state().unwrap();
    for scene in scenes(&state) {
        assert_eq!(*scene, state.scenes[0], "as the Layers are");
    }

    let changed = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Change {
            id: ALL.to_string(),
            settings: vec![ParameterSetting {
                key: "layers".to_string(),
                value: Some(rows([("layer-001", true), ("layer-002", false)])),
            }],
        }])
        .unwrap();

    assert_accepted(&changed);
    for scene in scenes(&changed.state) {
        assert_eq!(walls(scene), ["wall-001"]);
        assert_eq!(outline_of(scene, "wall-001"), SQUARE);
    }
    assert_eq!(walls(&changed.state.scenes[0]), ["wall-001", "wall-002"]);

    // Without it the standard counts, the Layers of the project.
    let deleted = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Delete {
            id: ALL.to_string(),
        }])
        .unwrap();
    assert_accepted(&deleted);
    for scene in scenes(&deleted.state) {
        assert_eq!(*scene, deleted.state.scenes[0]);
    }
}

#[test]
fn a_saved_combination_is_there_again_after_opening_the_project() {
    let (user_data, engine) = (UserDataFolder::new(), FakeEngine::new());
    let project = project_with_corner();
    let mut orchestrator = with_saved_views(&engine, &user_data, &project);
    choose(&mut orchestrator, UMBAU, Some(STRUCTURE));

    let saved = orchestrator.save_saved_view(UMBAU).unwrap();

    assert_accepted(&saved);
    assert_eq!(
        changed_files(project.path()),
        ["saved-views/saved-view-001.json"]
    );
    orchestrator.close_project();
    let reopened = orchestrator.open_project(project.path()).unwrap();
    assert_eq!(
        reopened.saved_views[0].shown.combinations,
        [ViewCombination {
            kind: CadAttributeKind::LayerCombination,
            id: STRUCTURE.to_string(),
        }]
    );
    let names: Vec<_> = reopened
        .layer_combinations
        .iter()
        .map(|combination| (combination.id.as_str(), combination.name.as_str()))
        .collect();
    assert_eq!(
        names,
        [(ALL, "Alles"), (STRUCTURE, "Tragwerk"), (APART, "Getrennt")]
    );
    let opened = orchestrator.open_saved_view(UMBAU).unwrap();
    assert_eq!(walls(&opened.view_scenes[0].scene), ["wall-001"]);
}

#[test]
fn the_compare_mode_of_a_saved_view_leaves_out_what_the_view_hides() {
    let (user_data, engine) = (UserDataFolder::new(), FakeEngine::new());
    let project = project_with_corner();
    let mut orchestrator = with_saved_views(&engine, &user_data, &project);
    choose(&mut orchestrator, UMBAU, Some(STRUCTURE));
    let compare = |orchestrator: &mut Orchestrator, saved_view: Option<&str>| {
        orchestrator.compare_scene("storey-ground", &CompareBase::LastCommit, None, saved_view)
    };
    // It compares the scene the view shows, so it has to be open.
    assert!(matches!(
        compare(&mut orchestrator, Some(UMBAU)),
        Err(OrchestratorError::ViewMissing { id }) if id == UMBAU
    ));
    for id in [UMBAU, OVERVIEW] {
        orchestrator.open_saved_view(id).unwrap();
    }
    assert_accepted(
        &orchestrator
            .change_object_parameters(
                &["wall-001".to_string(), "wall-002".to_string()],
                &[ParameterSetting::number("height", 3.0)],
            )
            .unwrap(),
    );

    let umbau = compare(&mut orchestrator, Some(UMBAU)).unwrap();
    let overview = compare(&mut orchestrator, Some(OVERVIEW)).unwrap();
    let floor_plan = compare(&mut orchestrator, None).unwrap();

    let marked = |marks: &[CompareMark]| -> Vec<String> {
        marks.iter().map(|mark| mark.entity_id.clone()).collect()
    };
    assert_eq!(marked(&umbau.marks), ["wall-001"]);
    assert_eq!(umbau.base_meshes.len(), 1);
    // The base is drawn as the view would show it, without the corner.
    assert_eq!(umbau.base_outlines.len(), 1);
    assert_eq!(rounded(&umbau.base_outlines[0].points), SQUARE);
    // The list of the changes has them all.
    assert_eq!(umbau.changes, floor_plan.changes);
    assert_eq!(marked(&overview.marks), ["wall-001", "wall-002"]);
    assert_eq!(overview, floor_plan);

    // What another branch lays over the plan goes by it too (#392).
    let laid_over = orchestrator
        .branch_scene("main", "storey-ground", Some(UMBAU))
        .unwrap();
    assert_eq!(walls(&laid_over), ["wall-001"]);
    let plain = orchestrator
        .branch_scene("main", "storey-ground", None)
        .unwrap();
    assert_eq!(walls(&plain), ["wall-001", "wall-002"]);
}

/// The notice of a new wall on a hidden Layer (#177) goes by the view it is drawn in (#593).
#[test]
fn a_new_wall_is_said_to_be_hidden_where_the_view_it_is_drawn_in_hides_its_layer() {
    let (user_data, engine) = (UserDataFolder::new(), FakeEngine::new());
    let project = project_with_corner();
    let mut orchestrator = with_saved_views(&engine, &user_data, &project);
    choose(&mut orchestrator, UMBAU, Some(STRUCTURE));
    choose(&mut orchestrator, OVERVIEW, Some(ALL));
    let mut y = 10.0;
    let mut notice = |orchestrator: &mut Orchestrator, saved_view: Option<&str>| {
        y += 2.0;
        let mut wall = wall_from([0.0, y], [4.0, y]);
        wall.parameters.push(ParameterSetting {
            key: "layerRef".to_string(),
            value: Some(ParameterValue::Text("layer-002".to_string())),
        });
        let created = orchestrator.create_wall_in(&wall, saved_view).unwrap();
        assert_eq!(created.status, ChangeStatus::Accepted);
        created.notice
    };
    let hidden = Some(
        "Die neue Wand liegt auf dem ausgeblendeten Layer „Vorsatzschale“ und ist nicht zu sehen."
            .to_string(),
    );

    assert_eq!(notice(&mut orchestrator, Some(UMBAU)), hidden);
    assert_eq!(notice(&mut orchestrator, Some(OVERVIEW)), None);
    assert_eq!(notice(&mut orchestrator, None), None);

    // Hidden in the project, the Layer is there in the view that shows it.
    change_layer(&mut orchestrator, "layer-002", "visible", false);
    assert_eq!(notice(&mut orchestrator, Some(OVERVIEW)), None);
    assert_eq!(notice(&mut orchestrator, None), hidden);

    // Several walls drawn at once go the same way, and an unknown view creates none.
    let walls = [30.0, 32.0].map(|y| wall_from([0.0, y], [4.0, y]));
    let created = orchestrator
        .create_walls_in(&walls, WallChain::Unchained, Some(UMBAU))
        .unwrap();
    assert_eq!(created.notice, None);
    let error = orchestrator
        .create_wall_in(&walls[0], Some("saved-view-009"))
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        "invalid change: saved-view-009 is no Saved View"
    );
    assert_eq!(orchestrator.project_state().unwrap(), created.state);
}

/// However many walls there are, the state the view shows is made once.
#[test]
fn several_new_walls_make_the_state_of_the_view_once() {
    let (user_data, engine) = (UserDataFolder::new(), FakeEngine::new());
    let project = project_with_corner();
    let mut orchestrator = with_saved_views(&engine, &user_data, &project);
    choose(&mut orchestrator, UMBAU, Some(STRUCTURE));
    let walls = [10.0, 12.0, 14.0].map(|y| {
        let mut wall = wall_from([0.0, y], [4.0, y]);
        wall.parameters.push(ParameterSetting {
            key: "layerRef".to_string(),
            value: Some(ParameterValue::Text("layer-002".to_string())),
        });
        wall
    });

    let created = orchestrator
        .profiled("create_walls", |orchestrator| {
            orchestrator.create_walls_in(&walls, WallChain::Unchained, Some(UMBAU))
        })
        .unwrap();

    assert_eq!(
        created.notice.as_deref(),
        Some(
            "Die neuen Wände liegen auf dem ausgeblendeten Layer „Vorsatzschale“ und sind nicht \
             zu sehen."
        )
    );
    assert_eq!(orchestrator.last_profile().unwrap().layer_states(), 1);
}

#[test]
fn what_shows_through_from_the_storey_below_goes_by_the_combination_too() {
    let (user_data, engine) = (UserDataFolder::new(), FakeEngine::new());
    let project = project_with_corner();
    let mut orchestrator = with_saved_views(&engine, &user_data, &project);
    let two = add_upper_storey(&mut orchestrator);
    let upper = NewSavedView {
        view_id: two.views[1].id.clone(),
        ..saved_view("Oben")
    };
    assert_accepted(&orchestrator.create_saved_view(&upper).unwrap());

    let plain = orchestrator.open_saved_view("saved-view-003").unwrap();
    let layered = choose(&mut orchestrator, "saved-view-003", Some(STRUCTURE));

    // Without a combination it is the scene of the Storey, which the state has already.
    assert_eq!(plain.view_scenes[0].scene_below, None);
    let below = layered.view_scenes[0].scene_below.as_ref().unwrap();
    assert_eq!(below.storey_id, "storey-ground");
    assert_eq!(walls(below), ["wall-001"]);
    let ground = orchestrator.open_saved_view(UMBAU).unwrap();
    assert_eq!(ground.view_scenes[1].scene_below, None, "the lowest");
}

#[test]
fn a_view_override_is_in_every_scene_of_its_view_also_with_a_combination_and_in_no_other() {
    let (user_data, engine) = (UserDataFolder::new(), FakeEngine::new());
    let project = project_with_corner();
    let mut orchestrator = with_saved_views(&engine, &user_data, &project);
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
    let above = NewWall {
        base_storey: two.state.storeys[1].id.clone(),
        ..wall_from([0.0, 0.0], [4.0, 0.0])
    };
    assert_accepted(&orchestrator.create_wall(&above).unwrap());
    let upper_view = two.state.views[1].id.clone();
    let upper = NewSavedView {
        view_id: upper_view.clone(),
        ..saved_view("Oben")
    };
    assert_accepted(&orchestrator.create_saved_view(&upper).unwrap());
    for id in [UMBAU, OVERVIEW, "saved-view-003"] {
        orchestrator.open_saved_view(id).unwrap();
    }
    choose(&mut orchestrator, UMBAU, Some(STRUCTURE));

    for (view, wall, color) in [
        ("view-001", "wall-001", "#0000ff"),
        (upper_view.as_str(), "wall-003", "#00ff00"),
    ] {
        let setting = ParameterSetting {
            key: "color".to_string(),
            value: Some(ParameterValue::Text(color.to_string())),
        };
        let changed = orchestrator
            .set_view_override(view, &[wall.to_string()], vec![setting])
            .unwrap();
        assert_accepted(&changed);
    }

    let state = orchestrator.project_state().unwrap();
    let [umbau, overview, upper] = &state.view_scenes[..] else {
        panic!("three scenes: {:?}", state.view_scenes);
    };
    let ground = [("wall-001", "#0000ff")];
    let green = [("wall-003", "#00ff00")];
    assert_eq!(walls(&umbau.scene), ["wall-001"], "with its combination");
    assert_eq!(colors(&umbau.scene), ground);
    assert_eq!(colors(&overview.scene), ground);
    assert_eq!(colors(&state.scenes[0]), ground);
    assert_eq!(colors(&upper.scene), green);
    assert_eq!(colors(&state.scenes[1]), green);
}

#[test]
fn a_copy_of_a_saved_view_has_its_region_its_pen_set_and_its_combination_and_looks_the_same() {
    let (user_data, engine) = (UserDataFolder::new(), FakeEngine::new());
    let project = project_with_corner();
    let mut orchestrator = with_saved_views(&engine, &user_data, &project);
    let region = Some(ViewRegion {
        center: [2.0, 1.5],
        width: 6.0,
    });
    orchestrator
        .change_saved_view(
            UMBAU,
            &[
                support::pen_set("pen-set-003"),
                SavedViewSetting::Region { value: region },
            ],
        )
        .unwrap();
    choose(&mut orchestrator, UMBAU, Some(STRUCTURE));
    assert_accepted(&orchestrator.save_saved_view(UMBAU).unwrap());

    let copied = orchestrator.duplicate_saved_view(UMBAU).unwrap();

    assert_accepted(&copied);
    let [original, _, copy] = &copied.state.saved_views[..] else {
        panic!("three Saved Views: {:?}", copied.state.saved_views);
    };
    assert_eq!(copy.saved.region, region);
    assert_eq!(copy.saved.combinations.len(), 2);
    assert_eq!(copy.saved, original.saved);
    orchestrator.open_saved_view(UMBAU).unwrap();
    let state = orchestrator.open_saved_view(&copy.id).unwrap();
    let [umbau, copy] = scenes(&state);
    assert_eq!(walls(copy), ["wall-001"]);
    assert_eq!(copy.pen_set_id.as_deref(), Some("pen-set-003"));
    assert_eq!(copy, umbau);
}

#[test]
fn a_saved_view_renamed_while_open_keeps_its_scene_and_one_deleted_loses_it() {
    let (user_data, engine) = (UserDataFolder::new(), FakeEngine::new());
    let project = project_with_corner();
    let mut orchestrator = with_saved_views(&engine, &user_data, &project);
    for id in [UMBAU, OVERVIEW] {
        orchestrator.open_saved_view(id).unwrap();
    }
    // Unsaved, so that the scene has to come from what the session shows.
    let before = choose(&mut orchestrator, UMBAU, Some(STRUCTURE));

    let renamed = orchestrator.rename_saved_view(UMBAU, "Bad").unwrap();

    assert_accepted(&renamed);
    assert_eq!(renamed.state.saved_views[0].name, "Bad");
    assert_eq!(renamed.state.view_scenes, before.view_scenes);

    let deleted = orchestrator.delete_saved_view(UMBAU).unwrap();

    assert_accepted(&deleted);
    assert_eq!(deleted.state.view_scenes, before.view_scenes[1..]);
    // Rückgängig brings it back, but does not open it.
    let undone = orchestrator.undo().unwrap();
    assert_accepted(&undone);
    assert_eq!(undone.state.saved_views.len(), 2);
    assert_eq!(undone.state.view_scenes, before.view_scenes[1..]);
}

/// `cad/layers.json` with „Tragwerk“ and „Vorsatzschale“, both shown and in group 1, three Layer
/// Combinations, and two walls 0.24 thick around their axis: `wall-001` (`layer-001`) along x to
/// (4, 0) and `wall-002` (`layer-002`) from there along y, connected at that L corner.
fn project_with_corner() -> ProjectFixture {
    let project = ProjectFixture::empty_folder("Musterhaus");
    project_kernel::create_project(project.path()).unwrap();
    let write = |path: &str, json: Value| {
        project.write(path, serde_json::to_string_pretty(&json).unwrap());
    };
    write(
        "cad/layers.json",
        json!({ "recordSchemaVersion": 1, "entries": [
            { "id": "layer-001", "name": "Tragwerk", "visible": true },
            { "id": "layer-002", "name": "Vorsatzschale", "visible": true }
        ]}),
    );
    let combination = |id: &str, name: &str, visible: bool, wireframe: bool, group: u32| {
        json!({ "id": id, "name": name, "layers": [
            { "layerRef": "layer-001", "visible": true, "locked": false, "wireframe": false,
              "intersectionGroup": 1 },
            { "layerRef": "layer-002", "visible": visible, "locked": false,
              "wireframe": wireframe, "intersectionGroup": group }
        ]})
    };
    write(
        "cad/layer-combinations.json",
        json!({ "recordSchemaVersion": 1, "entries": [
            combination(ALL, "Alles", true, false, 1),
            combination(STRUCTURE, "Tragwerk", false, false, 1),
            combination(APART, "Getrennt", true, true, 0)
        ]}),
    );
    project
}

/// `project` with its two walls and the Saved Views „Umbau“ and „Übersicht“ of its floor plan in
/// its last Model Commit.
fn with_saved_views(
    engine: &FakeEngine,
    user_data: &UserDataFolder,
    project: &ProjectFixture,
) -> Orchestrator {
    hide_machine_git_configuration();
    let mut orchestrator = orchestrator_with(engine.clone(), user_data);
    orchestrator.open_project(project.path()).unwrap();
    set_test_author(project.path());
    for (start, end, layer) in [
        ([0.0, 0.0], [4.0, 0.0], "layer-001"),
        ([4.0, 0.0], [4.0, 3.0], "layer-002"),
    ] {
        let mut wall = wall_from(start, end);
        wall.parameters.push(ParameterSetting {
            key: "layerRef".to_string(),
            value: Some(ParameterValue::Text(layer.to_string())),
        });
        if layer == "layer-002" {
            wall.connections.start = vec![WallEndRef {
                wall_id: "wall-001".to_string(),
                end: WallEnd::End,
            }];
        }
        assert_accepted(&orchestrator.create_wall(&wall).unwrap());
    }
    for name in ["Umbau", "Übersicht"] {
        assert_accepted(&orchestrator.create_saved_view(&saved_view(name)).unwrap());
    }
    orchestrator.model_commit("Start", "").unwrap();
    orchestrator
}

/// Adds the Storey „Obergeschoss“, with its View, above the one there is.
fn add_upper_storey(orchestrator: &mut Orchestrator) -> ProjectState {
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
    two.state
}

fn saved_view(name: &str) -> NewSavedView {
    NewSavedView {
        view_id: "view-001".to_string(),
        name: name.to_string(),
        scale: 50.0,
        region: None,
        combinations: Vec::new(),
        override_rules: Vec::new(),
        own_of: None,
        display_style: Default::default(),
    }
}

/// Shows the Saved View `id` with the Layer Combination `combination`; `None` for the standard.
fn choose(orchestrator: &mut Orchestrator, id: &str, combination: Option<&str>) -> ProjectState {
    let setting = SavedViewSetting::Combination {
        kind: CadAttributeKind::LayerCombination,
        id: combination.map(str::to_string),
    };
    orchestrator.change_saved_view(id, &[setting]).unwrap()
}

/// „Attribute ändern“ of the switch `key` of the Layer `id`.
fn change_layer(orchestrator: &mut Orchestrator, id: &str, key: &str, value: bool) {
    let changed = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Change {
            id: id.to_string(),
            settings: vec![ParameterSetting {
                key: key.to_string(),
                value: Some(ParameterValue::Switch(value)),
            }],
        }])
        .unwrap();
    assert_accepted(&changed);
}

/// The `layers` of a combination: each Layer shown or not, open, not as wireframe, in group 1.
fn rows(layers: [(&str, bool); 2]) -> ParameterValue {
    let set = |key: &str, value: ParameterValue| ParameterSetting {
        key: key.to_string(),
        value: Some(value),
    };
    ParameterValue::Rows(
        layers
            .map(|(layer, visible)| {
                vec![
                    set("layerRef", ParameterValue::Text(layer.to_string())),
                    set("visible", ParameterValue::Switch(visible)),
                    set("locked", ParameterValue::Switch(false)),
                    set("wireframe", ParameterValue::Switch(false)),
                    set("intersectionGroup", ParameterValue::Number(1.0)),
                ]
            })
            .to_vec(),
    )
}

/// The scenes of the two Saved Views open.
fn scenes(state: &ProjectState) -> [&StoreyScene; 2] {
    let [first, second] = &state.view_scenes[..] else {
        panic!("two scenes: {:?}", state.view_scenes);
    };
    [&first.scene, &second.scene]
}

/// The components `scene` draws in a colour of their own, each with it.
fn colors(scene: &StoreyScene) -> Vec<(&str, &str)> {
    scene
        .appearances
        .iter()
        .flatten()
        .filter_map(|appearance| {
            Some((appearance.entity_id.as_str(), appearance.color.as_deref()?))
        })
        .collect()
}

fn walls(scene: &StoreyScene) -> Vec<&str> {
    scene
        .walls
        .iter()
        .map(|wall| wall.entity_id.as_str())
        .collect()
}

/// The meshes of `scene`, each with whether it is a wireframe.
fn meshes(scene: &StoreyScene) -> Vec<(&str, bool)> {
    scene
        .meshes
        .iter()
        .map(|mesh| (mesh.entity_id.as_str(), mesh.wireframe))
        .collect()
}

/// The outline of the cut of `entity_id` in `scene`, rounded to 1e-6 m.
fn outline_of(scene: &StoreyScene, entity_id: &str) -> Vec<[f64; 2]> {
    let outline = scene
        .outlines
        .iter()
        .find(|outline| outline.entity_id == entity_id)
        .expect("the wall should have an outline");
    rounded(&outline.points)
}

fn rounded(points: &[[f64; 2]]) -> Vec<[f64; 2]> {
    points
        .iter()
        .map(|[x, y]| [(x * 1e6).round() / 1e6, (y * 1e6).round() / 1e6])
        .collect()
}

/// The walls the engine was asked for since it had built `since`, sorted.
fn built_since(engine: &FakeEngine, since: usize) -> Vec<String> {
    let mut built = engine.built_walls()[since..].to_vec();
    built.sort();
    built
}

/// How often the last profile derived a model.
fn derived(orchestrator: &Orchestrator) -> u32 {
    orchestrator
        .last_profile()
        .unwrap()
        .stage(Stage::Derive)
        .count
}

const NONE: [&str; 0] = [];

/// The files of the project folder `folder` that differ from the last Model Commit, sorted.
fn changed_files(folder: &Path) -> Vec<String> {
    let repository = Repository::open(folder).unwrap();
    let mut options = StatusOptions::new();
    options.include_untracked(true).recurse_untracked_dirs(true);
    let mut files = repository
        .statuses(Some(&mut options))
        .unwrap()
        .iter()
        .filter_map(|entry| entry.path().map(str::to_string))
        .collect::<Vec<_>>();
    files.sort();
    files
}
