//! One scene per open Saved View, with its Pen Set (#583), at Seam B (ADR 0001): with a
//! temporary project folder, the real Project Kernel and real libgit2, and a fake geometry
//! engine, which counts the walls it builds.

use std::path::Path;

use application_orchestrator::{
    CadAttributeEdit, CadAttributeKind, NewSavedView, Orchestrator, OrchestratorError,
    ParameterSetting, ParameterValue, ProjectState, SavedViewSetting, ScenePen, StoreyEntry,
    ViewCombination,
};
use git2::{Repository, StatusOptions};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, combination,
    hide_machine_git_configuration, orchestrator_with, pen_set, set_test_author, wall_from,
};

const UMBAU: &str = "saved-view-001";
const OVERVIEW: &str = "saved-view-002";

#[test]
fn two_open_saved_views_of_a_storey_are_drawn_with_their_own_pen_sets_and_write_nothing() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let engine = FakeEngine::new();
    let mut orchestrator = with_saved_views(&engine, &user_data, &folder);
    let before = orchestrator.project_state().unwrap();
    // A closed Saved View has no scene.
    assert_eq!(before.view_scenes, []);
    let built = engine.built_walls().len();

    orchestrator.open_saved_view(UMBAU).unwrap();
    orchestrator.open_saved_view(OVERVIEW).unwrap();
    let chosen = orchestrator
        .change_saved_view(UMBAU, &[pen_set("pen-set-003")])
        .unwrap();

    assert_eq!(
        drawn(&chosen),
        [(UMBAU, "pen-set-003"), (OVERVIEW, "pen-set-001")]
    );
    let [umbau, overview] = &chosen.view_scenes[..] else {
        panic!("two scenes: {:?}", chosen.view_scenes);
    };
    // Pen 1 of „Entwurf“ is blue. The other one looks like the floor plan, which stays.
    assert_eq!(first_pen(&umbau.scene.pens), ("#1d4ed8", 0.13));
    assert_eq!(first_pen(&overview.scene.pens), ("#000000", 0.13));
    assert_eq!(overview.scene, before.scenes[0]);
    assert_eq!(chosen.scenes, before.scenes);
    assert_eq!(umbau.scene.meshes, overview.scene.meshes);
    assert!(chosen.saved_views[0].unsaved);
    assert_eq!(changed_files(folder.path()), NONE);
    assert_eq!(chosen.undo_steps, before.undo_steps);
    assert_eq!(engine.built_walls().len(), built, "no body is built again");
    assert_eq!(orchestrator.project_state().unwrap(), chosen);
}

#[test]
fn a_saved_pen_set_is_there_again_after_opening_the_project_and_the_standard_leaves_the_field_out()
{
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = with_saved_views(&FakeEngine::new(), &user_data, &folder);
    orchestrator
        .change_saved_view(UMBAU, &[pen_set("pen-set-003")])
        .unwrap();

    let saved = orchestrator.save_saved_view(UMBAU).unwrap();

    assert_accepted(&saved);
    assert_eq!(
        changed_files(folder.path()),
        ["saved-views/saved-view-001.json"]
    );
    let expected = [ViewCombination {
        kind: CadAttributeKind::PenSet,
        id: "pen-set-003".to_string(),
    }];
    assert_eq!(saved.state.saved_views[0].saved.combinations, expected);
    orchestrator.close_project();
    let reopened = orchestrator.open_project(folder.path()).unwrap();
    // No Saved View is open in a project opened anew.
    assert_eq!(reopened.view_scenes, []);
    assert_eq!(reopened.saved_views[0].shown.combinations, expected);
    let opened = orchestrator.open_saved_view(UMBAU).unwrap();
    assert_eq!(drawn(&opened), [(UMBAU, "pen-set-003")]);

    orchestrator
        .change_saved_view(
            UMBAU,
            &[SavedViewSetting::Combination {
                kind: CadAttributeKind::PenSet,
                id: None,
            }],
        )
        .unwrap();
    let standard = orchestrator.save_saved_view(UMBAU).unwrap();
    assert_accepted(&standard);
    assert_eq!(drawn(&standard.state), [(UMBAU, "pen-set-001")]);
    assert_eq!(changed_files(folder.path()), NONE);
}

#[test]
fn a_new_saved_view_takes_the_pen_set_of_the_plan_shown_along() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = with_saved_views(&FakeEngine::new(), &user_data, &folder);
    let mut third = saved_view("Dritte");
    third.combinations = vec![ViewCombination {
        kind: CadAttributeKind::PenSet,
        id: "pen-set-002".to_string(),
    }];

    let created = orchestrator.create_saved_view(&third).unwrap();

    assert_accepted(&created);
    assert_eq!(
        created.state.saved_views[2].saved.combinations,
        third.combinations
    );
    assert!(!created.state.saved_views[2].unsaved);
    third.combinations[0].id = "pen-set-999".to_string();
    let error = orchestrator.create_saved_view(&third).unwrap_err();
    assert_eq!(
        error.to_string(),
        "invalid change: pen-set-999 is no Pen Set"
    );
}

#[test]
fn a_changed_pen_set_changes_every_open_view_that_refers_to_it() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let engine = FakeEngine::new();
    let mut orchestrator = with_saved_views(&engine, &user_data, &folder);
    assert_accepted(
        &orchestrator
            .create_saved_view(&saved_view("Dritte"))
            .unwrap(),
    );
    for id in [UMBAU, OVERVIEW, "saved-view-003"] {
        orchestrator.open_saved_view(id).unwrap();
    }
    for id in [UMBAU, OVERVIEW] {
        orchestrator
            .change_saved_view(id, &[pen_set("pen-set-003")])
            .unwrap();
    }
    let built = engine.built_walls().len();

    let changed = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Change {
            id: "pen-set-003".to_string(),
            settings: vec![ParameterSetting {
                key: "pens".to_string(),
                value: Some(ParameterValue::Rows(red_pens(&orchestrator))),
            }],
        }])
        .unwrap();

    assert_accepted(&changed);
    let pens: Vec<_> = changed
        .state
        .view_scenes
        .iter()
        .map(|view| first_pen(&view.scene.pens))
        .collect();
    assert_eq!(
        pens,
        [("#ff0000", 0.5), ("#ff0000", 0.5), ("#000000", 0.13)]
    );
    assert_eq!(engine.built_walls().len(), built, "no mesh changes");
}

/// The same settings draw a Saved View as they draw the floor plan of its Storey (#593): the
/// Override-Regeln, the Modellansichtsoptionen and the Umbau-Filter.
#[test]
fn filter_options_and_rules_act_in_a_saved_view_as_in_the_floor_plan() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = with_saved_views(&FakeEngine::new(), &user_data, &folder);
    let text = |key: &str, value: &str| ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Text(value.to_string())),
    };
    let walls = ParameterValue::Rows(vec![vec![
        text("field", "type"),
        text("operator", "is"),
        text("value", "wall"),
    ]]);
    let mut create = |kind, settings| {
        assert_accepted(
            &orchestrator
                .change_cad_attributes(&[CadAttributeEdit::Create { kind, settings }])
                .unwrap(),
        );
        let lists = orchestrator.cad_attributes().unwrap();
        let list = lists.iter().find(|list| list.kind == kind).unwrap();
        list.entries.last().unwrap().id.clone()
    };
    let set = create(
        CadAttributeKind::CriteriaSet,
        vec![
            text("name", "Wände"),
            ParameterSetting {
                key: "criteria".to_string(),
                value: Some(walls),
            },
        ],
    );
    let rule = create(
        CadAttributeKind::OverrideRule,
        vec![
            text("name", "Wände grau"),
            text("criteriaSetRef", &set),
            text("color", "#999999"),
        ],
    );
    let before = orchestrator.open_saved_view(OVERVIEW).unwrap();

    let mut set = |setting: SavedViewSetting| {
        orchestrator
            .change_saved_view("view-001", std::slice::from_ref(&setting))
            .unwrap();
        orchestrator
            .change_saved_view(OVERVIEW, &[setting])
            .unwrap()
    };
    let ruled = set(SavedViewSetting::OverrideRules { ids: vec![rule] });
    let without_hatches = set(combination(
        CadAttributeKind::ModelViewOptions,
        "model-view-options-002",
    ));
    let filtered = set(combination(
        CadAttributeKind::RenovationFilter,
        "renovation-filter-003",
    ));

    let looks = ruled.view_scenes[0].scene.appearances.as_ref().unwrap();
    assert_eq!(looks[0].color.as_deref(), Some("#999999"));
    assert!(!ruled.view_scenes[0].scene.cut_polygons.is_empty());
    assert_eq!(
        without_hatches.view_scenes[0].scene.cut_polygons,
        [],
        "„Übersicht“ has no hatches"
    );
    assert_eq!(before.view_scenes[0].scene.walls.len(), 1);
    assert_eq!(filtered.view_scenes[0].scene.walls, [], "the wall is new");
    for state in [&ruled, &without_hatches, &filtered] {
        assert_eq!(state.view_scenes[0].scene, state.scenes[0]);
    }
}

#[test]
fn a_closed_saved_view_loses_its_scene_and_what_is_unsaved() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = with_saved_views(&FakeEngine::new(), &user_data, &folder);
    orchestrator.open_saved_view(OVERVIEW).unwrap();
    orchestrator.open_saved_view(UMBAU).unwrap();
    // Opened again, it stays where it is.
    let opened = orchestrator.open_saved_view(OVERVIEW).unwrap();
    assert_eq!(
        drawn(&opened),
        [(OVERVIEW, "pen-set-001"), (UMBAU, "pen-set-001")]
    );
    orchestrator
        .change_saved_view(UMBAU, &[pen_set("pen-set-003")])
        .unwrap();

    let closed = orchestrator.close_saved_view(UMBAU).unwrap();

    assert_eq!(drawn(&closed), [(OVERVIEW, "pen-set-001")]);
    assert!(!closed.saved_views[0].unsaved);
    let again = orchestrator.open_saved_view(UMBAU).unwrap();
    assert_eq!(
        drawn(&again),
        [(OVERVIEW, "pen-set-001"), (UMBAU, "pen-set-001")]
    );
    // One that is not open, or gone, is closed already.
    orchestrator.close_saved_view("saved-view-009").unwrap();
}

#[test]
fn an_open_saved_view_closes_with_its_storey_and_an_unsaved_pen_set_goes_with_its_entry() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = with_saved_views(&FakeEngine::new(), &user_data, &folder);
    let storey = |id: Option<&str>, name: &str, elevation: f64| StoreyEntry {
        id: id.map(str::to_string),
        name: name.to_string(),
        elevation,
        height: 3.0,
    };
    let ground = storey(Some("storey-ground"), "Erdgeschoss", 0.0);
    let two = orchestrator
        .change_storeys(&[ground.clone(), storey(None, "Obergeschoss", 3.0)])
        .unwrap();
    assert_accepted(&two);
    let upper = NewSavedView {
        view_id: two.state.views[1].id.clone(),
        ..saved_view("Oben")
    };
    assert_accepted(&orchestrator.create_saved_view(&upper).unwrap());
    let opened = orchestrator.open_saved_view("saved-view-003").unwrap();
    assert_eq!(
        opened.view_scenes[0].scene.storey_id,
        two.state.storeys[1].id
    );
    orchestrator.open_saved_view(UMBAU).unwrap();
    // A Pen Set of the user's own, chosen and then deleted.
    let created = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Create {
            kind: CadAttributeKind::PenSet,
            settings: vec![
                ParameterSetting {
                    key: "name".to_string(),
                    value: Some(ParameterValue::Text("Eigenes".to_string())),
                },
                ParameterSetting {
                    key: "pens".to_string(),
                    value: Some(ParameterValue::Rows(red_pens(&orchestrator))),
                },
            ],
        }])
        .unwrap();
    assert_accepted(&created);
    let own = created.state.pen_sets.last().unwrap().id.clone();
    let chosen = orchestrator
        .change_saved_view(UMBAU, &[pen_set(&own)])
        .unwrap();
    assert_eq!(chosen.view_scenes[1].scene.pen_set_id, Some(own.clone()));

    let deleted = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Delete { id: own }])
        .unwrap();

    assert_accepted(&deleted);
    assert_eq!(drawn(&deleted.state)[1], (UMBAU, "pen-set-001"));
    assert!(!deleted.state.saved_views[0].unsaved);

    let without = orchestrator.change_storeys(&[ground]).unwrap();
    assert_accepted(&without);
    assert_eq!(drawn(&without.state), [(UMBAU, "pen-set-001")]);
}

#[test]
fn an_unknown_saved_view_an_unknown_pen_set_and_a_closed_project_are_errors() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut closed = support::orchestrator(&user_data);
    assert!(matches!(
        closed.open_saved_view(UMBAU),
        Err(OrchestratorError::NoOpenProject)
    ));
    assert!(matches!(
        closed.close_saved_view(UMBAU),
        Err(OrchestratorError::NoOpenProject)
    ));
    let mut orchestrator = with_saved_views(&FakeEngine::new(), &user_data, &folder);
    let before = orchestrator.open_saved_view(UMBAU).unwrap();

    let errors = [
        orchestrator.open_saved_view("saved-view-009").unwrap_err(),
        // All or none: the scale does not hold either.
        orchestrator
            .change_saved_view(
                UMBAU,
                &[
                    SavedViewSetting::Scale { value: 20.0 },
                    pen_set("pen-set-999"),
                ],
            )
            .unwrap_err(),
    ]
    .map(|error| error.to_string());

    assert_eq!(
        errors,
        [
            "invalid change: saved-view-009 is no Saved View",
            "invalid change: pen-set-999 is no Pen Set",
        ]
    );
    assert_eq!(orchestrator.project_state().unwrap(), before);
}

/// The open Saved Views of `state`, each with the Pen Set its scene is drawn with.
fn drawn(state: &ProjectState) -> Vec<(&str, &str)> {
    state
        .view_scenes
        .iter()
        .map(|view| {
            (
                view.view_id.as_str(),
                view.scene.pen_set_id.as_deref().unwrap(),
            )
        })
        .collect()
}

/// Colour and width of pen 1 among `pens`.
fn first_pen(pens: &[ScenePen]) -> (&str, f64) {
    let pen = pens.iter().find(|pen| pen.number == 1).unwrap();
    (&pen.color, pen.width)
}

/// The pens of „Entwurf“ with pen 1 red and 0.5 mm wide.
fn red_pens(orchestrator: &Orchestrator) -> Vec<Vec<ParameterSetting>> {
    let attributes = orchestrator.cad_attributes().unwrap();
    let Some(ParameterValue::Rows(mut pens)) = attributes
        .iter()
        .find(|list| list.kind == CadAttributeKind::PenSet)
        .and_then(|list| list.entries.iter().find(|entry| entry.id == "pen-set-003"))
        .and_then(|entry| entry.values.iter().find(|value| value.key == "pens"))
        .and_then(|value| value.value.clone())
    else {
        panic!("„Entwurf“ has pens");
    };
    pens[0] = vec![
        ParameterSetting::number("number", 1.0),
        ParameterSetting {
            key: "color".to_string(),
            value: Some(ParameterValue::Text("#ff0000".to_string())),
        },
        ParameterSetting::number("width", 0.5),
        ParameterSetting::number("row", 0.0),
    ];
    pens
}

/// Musterhaus with a wall and the Saved Views „Umbau“ and „Übersicht“ of its floor plan in its
/// last Model Commit.
fn with_saved_views(
    engine: &FakeEngine,
    user_data: &UserDataFolder,
    folder: &ProjectFixture,
) -> Orchestrator {
    hide_machine_git_configuration();
    let mut orchestrator = orchestrator_with(engine.clone(), user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
            .unwrap(),
    );
    for name in ["Umbau", "Übersicht"] {
        assert_accepted(&orchestrator.create_saved_view(&saved_view(name)).unwrap());
    }
    orchestrator.model_commit("Start", "").unwrap();
    orchestrator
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
