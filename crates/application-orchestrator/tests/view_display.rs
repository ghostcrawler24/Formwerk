//! Umbau-Filter, Modellansichtsoptionen, Override-Regeln and style of a view (#593) at Seam B
//! (ADR 0001): each open view is drawn with its own, and selection, Compare Mode, the view of
//! another branch and the preview of the AI go by the view they are seen in; 3D keeps the
//! Umbau-Filter of the session. Own values of a Saved View (#594) act in it alone. With a temporary project folder, the real Project Kernel and real
//! libgit2, and a fake geometry engine.

use std::path::Path;
use std::sync::{Arc, Mutex};

use ai_provider::ScriptedProvider;
use application_orchestrator::ai::{
    AiCancel, AiMode, AiOrder, AiOrderStatus, AiProposed, run_ai_order,
};
use application_orchestrator::{
    CadAttributeEdit, CadAttributeKind, CompareBase, DisplayStyle, NewSavedView, Orchestrator,
    ParameterSetting, ParameterValue, ProjectState, SavedViewSetting, StoreyScene,
};
use git2::{Repository, StatusOptions};
use serde_json::{Value, json};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, combination,
    hide_machine_git_configuration, orchestrator_with, pen_set, set_test_author, wall_from,
};

const UMBAU: &str = "saved-view-001";
const OVERVIEW: &str = "saved-view-002";
/// The supplied Umbau-Filters „Neu und Bestand“ and „Abbruch und Bestand“.
const NEW_AND_EXISTING: &str = "renovation-filter-002";
const DEMOLITION_AND_EXISTING: &str = "renovation-filter-003";
/// The Override-Regeln of [`with_saved_views`]: every wall grey, and the existing one black.
const GREY: &str = "override-rule-001";
const BLACK: &str = "override-rule-002";

#[test]
fn umbau_1_50_looks_the_same_after_opening_the_project_again_and_only_its_file_changes() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = with_saved_views(&user_data, &folder);
    orchestrator.open_saved_view(UMBAU).unwrap();
    let settings = [
        pen_set("pen-set-004"),
        filter(NEW_AND_EXISTING),
        combination(CadAttributeKind::ModelViewOptions, "model-view-options-002"),
        rules(&[GREY, BLACK]),
        style(DisplayStyle::Wireframe),
    ];
    let set = orchestrator.change_saved_view(UMBAU, &settings).unwrap();
    assert!(set.saved_views[0].unsaved);
    assert_eq!(changed_files(folder.path()), NONE);

    let saved = orchestrator.save_saved_view(UMBAU).unwrap();

    assert_accepted(&saved);
    assert!(!saved.state.saved_views[0].unsaved);
    assert_eq!(
        changed_files(folder.path()),
        ["saved-views/saved-view-001.json"]
    );
    let path = folder.path().join("saved-views/saved-view-001.json");
    let record: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(record["penSetRef"], "pen-set-004");
    assert_eq!(record["renovationFilterRef"], NEW_AND_EXISTING);
    assert_eq!(record["modelViewOptionsRef"], "model-view-options-002");
    assert_eq!(record["overrideRuleRefs"], json!([GREY, BLACK]));
    assert_eq!(record["display"], json!({ "style": "wireframe" }));
    let scene = saved.state.view_scenes[0].scene.clone();
    assert_eq!(walls(&scene), ["wall-001", "wall-002"]);
    assert_eq!(
        colours(&scene),
        [("wall-001", "#999999"), ("wall-002", "#000000")]
    );

    orchestrator.close_project();
    orchestrator.open_project(folder.path()).unwrap();
    let opened = orchestrator.open_saved_view(UMBAU).unwrap();

    assert_eq!(opened.view_scenes[0].scene, scene);
    assert_eq!(opened.saved_views[0], saved.state.saved_views[0]);
    // The floor plan of the Storey has the standards.
    assert_eq!(opened.views[0].shown, None);
    assert_eq!(
        walls(&opened.scenes[0]),
        ["wall-001", "wall-002", "wall-003"]
    );
}

#[test]
fn a_wireframe_has_the_lines_but_no_areas_and_hidden_line_is_the_standard() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = with_saved_views(&user_data, &folder);
    let standard = orchestrator.open_saved_view(UMBAU).unwrap();
    let hidden_line = &standard.view_scenes[0].scene;
    assert!(!hidden_line.cut_polygons.is_empty());

    let state = orchestrator
        .change_saved_view(UMBAU, &[style(DisplayStyle::Wireframe)])
        .unwrap();

    let wireframe = &state.view_scenes[0].scene;
    assert_eq!(wireframe.cut_polygons, []);
    assert_eq!(wireframe.outlines, hidden_line.outlines);
    assert_eq!(wireframe.lines, hidden_line.lines);
    // What a click hits stays, and so do the other plans and 3D.
    assert_eq!(wireframe.meshes, hidden_line.meshes);
    assert_eq!(state.scenes, standard.scenes);
    assert_eq!(state.all_storeys_scene, standard.all_storeys_scene);

    let back = orchestrator
        .change_saved_view(UMBAU, &[style(DisplayStyle::HiddenLine)])
        .unwrap();
    assert!(!back.saved_views[0].unsaved);
    assert_eq!(back.view_scenes, standard.view_scenes);
}

#[test]
fn two_open_saved_views_have_their_own_filters_and_everything_seen_in_them_goes_by_them() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = with_saved_views(&user_data, &folder);
    let before = orchestrator.project_state().unwrap();
    for id in [UMBAU, OVERVIEW] {
        orchestrator.open_saved_view(id).unwrap();
    }

    change(&mut orchestrator, UMBAU, filter(NEW_AND_EXISTING));
    let state = change(&mut orchestrator, OVERVIEW, filter(DEMOLITION_AND_EXISTING));

    let new_and_existing = ["wall-001", "wall-002"];
    let demolition_and_existing = ["wall-002", "wall-003"];
    let all = ["wall-001", "wall-002", "wall-003"];
    assert_eq!(walls(&state.view_scenes[0].scene), new_and_existing);
    assert_eq!(walls(&state.view_scenes[1].scene), demolition_and_existing);
    // Neither the floor plan nor 3D, whose filter is that of the session.
    assert_eq!(state.scenes, before.scenes);
    assert_eq!(state.all_storeys_scene, before.all_storeys_scene);
    assert_eq!(state.renovation_filter, before.renovation_filter);
    assert_eq!(changed_files(folder.path()), NONE);

    let hits = |orchestrator: &Orchestrator, saved_view: Option<&str>| {
        let mut hits = orchestrator
            .select_by_criteria(&[], Some("storey-ground"), saved_view)
            .unwrap();
        hits.sort();
        hits
    };
    assert_eq!(hits(&orchestrator, Some(UMBAU)), new_and_existing);
    assert_eq!(hits(&orchestrator, Some(OVERVIEW)), demolition_and_existing);
    assert_eq!(hits(&orchestrator, None), all);

    assert_accepted(
        &orchestrator
            .change_object_parameters(
                &all.map(str::to_string),
                &[ParameterSetting::number("height", 3.0)],
            )
            .unwrap(),
    );
    let mut compared = |saved_view: Option<&str>| -> Vec<String> {
        let scene = orchestrator
            .compare_scene("storey-ground", &CompareBase::LastCommit, None, saved_view)
            .unwrap();
        scene.marks.into_iter().map(|mark| mark.entity_id).collect()
    };
    assert_eq!(compared(Some(UMBAU)), new_and_existing);
    assert_eq!(compared(Some(OVERVIEW)), demolition_and_existing);
    assert_eq!(compared(None), all);

    let mut laid_over = |saved_view: Option<&str>| {
        orchestrator
            .branch_scene("main", "storey-ground", saved_view)
            .unwrap()
    };
    assert_eq!(walls(&laid_over(Some(UMBAU))), new_and_existing);
    assert_eq!(walls(&laid_over(Some(OVERVIEW))), demolition_and_existing);
    assert_eq!(walls(&laid_over(None)), all);
}

#[test]
fn a_changed_combination_changes_every_view_that_refers_to_it() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = with_saved_views(&user_data, &folder);
    for id in [UMBAU, OVERVIEW] {
        orchestrator.open_saved_view(id).unwrap();
        orchestrator
            .change_saved_view(id, &[filter(NEW_AND_EXISTING), rules(&[GREY])])
            .unwrap();
    }
    let set = |key: &str, value: ParameterValue| ParameterSetting {
        key: key.to_string(),
        value: Some(value),
    };

    let changed = orchestrator
        .change_cad_attributes(&[
            CadAttributeEdit::Change {
                id: NEW_AND_EXISTING.to_string(),
                settings: vec![set("demolish.visible", ParameterValue::Switch(true))],
            },
            CadAttributeEdit::Change {
                id: GREY.to_string(),
                settings: vec![set("color", ParameterValue::Text("#123456".to_string()))],
            },
        ])
        .unwrap();

    assert_accepted(&changed);
    for view in &changed.state.view_scenes {
        assert_eq!(
            colours(&view.scene),
            [
                ("wall-001", "#123456"),
                ("wall-002", "#123456"),
                ("wall-003", "#123456"),
            ],
            "{}",
            view.view_id
        );
    }

    // A rule deleted draws no more, and what was set of a view names it no more.
    let deleted = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Delete {
            id: GREY.to_string(),
        }])
        .unwrap();
    assert_accepted(&deleted);
    let shown = &deleted.state.saved_views[0].shown;
    assert_eq!(shown.override_rules, NONE);
    assert_eq!(shown.combinations[0].id, NEW_AND_EXISTING);
}

/// „Eigene Einstellungen“ and „Als Kombination speichern…“ (#594) are one Undo Step each, and
/// what is edited between them changes no other view and no entry of the project.
#[test]
fn own_values_change_only_their_saved_view_until_they_become_a_combination() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = with_saved_views(&user_data, &folder);
    let kind = CadAttributeKind::RenovationFilter;
    for id in [UMBAU, OVERVIEW] {
        orchestrator.open_saved_view(id).unwrap();
        change(&mut orchestrator, id, filter(NEW_AND_EXISTING));
        assert_accepted(&orchestrator.save_saved_view(id).unwrap());
    }
    let switch = |key: &str, value: bool| ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Switch(value)),
    };
    let own = |settings: Vec<ParameterSetting>| SavedViewSetting::Own {
        kind,
        entries: vec![settings],
    };
    // Without own values there is nothing to edit, and a floor plan View has none.
    let demolished = own(vec![switch("demolish.visible", true)]);
    assert!(
        orchestrator
            .change_saved_view(UMBAU, std::slice::from_ref(&demolished))
            .is_err()
    );
    assert!(orchestrator.use_own_settings("view-001", kind).is_err());
    // What is set but not saved goes into the own values; other settings stay unsaved.
    change(&mut orchestrator, UMBAU, filter(DEMOLITION_AND_EXISTING));
    change(&mut orchestrator, UMBAU, style(DisplayStyle::Wireframe));

    let used = orchestrator.use_own_settings(UMBAU, kind).unwrap();

    assert_accepted(&used);
    assert_eq!(used.state.undo.as_deref(), Some("Eigene Einstellungen"));
    let saved_view = &used.state.saved_views[0];
    assert_eq!(saved_view.saved.combinations, []);
    assert_eq!(saved_view.saved.own.len(), 1);
    assert_eq!(saved_view.shown.display_style, DisplayStyle::Wireframe);
    assert_eq!(saved_view.saved.display_style, DisplayStyle::HiddenLine);
    let existing = ["wall-002", "wall-003"];
    assert_eq!(walls(&used.state.view_scenes[0].scene), existing);

    let edited = change(
        &mut orchestrator,
        UMBAU,
        own(vec![switch("existing.visible", false)]),
    );
    assert!(edited.saved_views[0].unsaved);
    assert_eq!(walls(&edited.view_scenes[0].scene), ["wall-003"]);
    assert_eq!(edited.view_scenes[1], used.state.view_scenes[1]);
    assert_eq!(edited.scenes, used.state.scenes);
    assert_eq!(
        changed_files(folder.path()),
        [
            "saved-views/saved-view-001.json",
            "saved-views/saved-view-002.json"
        ]
    );

    // The unsaved values become the entry; the copy made before keeps its own.
    assert_accepted(&orchestrator.save_saved_view(UMBAU).unwrap());
    assert_accepted(&orchestrator.duplicate_saved_view(UMBAU).unwrap());
    let names = ["Nur Abbruch".to_string()];
    let saved = orchestrator
        .save_as_combination(UMBAU, kind, &names)
        .unwrap();
    assert_accepted(&saved);
    assert_eq!(
        saved.state.undo.as_deref(),
        Some("Als Kombination speichern")
    );
    let shown = &saved.state.saved_views[0].shown;
    assert_eq!(shown.own, []);
    let entry = saved
        .state
        .renovation_filters
        .iter()
        .find(|entry| entry.id == shown.combinations[0].id)
        .unwrap();
    assert_eq!(entry.name, "Nur Abbruch");
    assert_eq!(walls(&saved.state.view_scenes[0].scene), ["wall-003"]);
    assert_eq!(saved.state.saved_views[2].saved.own.len(), 1);

    let undone = orchestrator.undo().unwrap();
    assert_eq!(undone.state.saved_views[0].saved.own.len(), 1);
    assert_eq!(walls(&undone.state.view_scenes[0].scene), ["wall-003"]);
    assert!(
        undone
            .state
            .renovation_filters
            .iter()
            .all(|entry| entry.name != "Nur Abbruch")
    );
}

/// Several settings in one call go one after the other, so two on own values both count; with one
/// the view cannot have, none does.
#[test]
fn settings_of_one_call_build_on_each_other() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = with_saved_views(&user_data, &folder);
    let kind = CadAttributeKind::RenovationFilter;
    orchestrator.open_saved_view(UMBAU).unwrap();
    change(&mut orchestrator, UMBAU, filter(NEW_AND_EXISTING));
    assert_accepted(&orchestrator.use_own_settings(UMBAU, kind).unwrap());
    let hide = |key: &str| SavedViewSetting::Own {
        kind,
        entries: vec![vec![ParameterSetting {
            key: key.to_string(),
            value: Some(ParameterValue::Switch(false)),
        }]],
    };

    let hidden = orchestrator
        .change_saved_view(UMBAU, &[hide("existing.visible"), hide("new.visible")])
        .unwrap();

    assert_eq!(walls(&hidden.view_scenes[0].scene), NONE);
    // The filter takes the place of the own values, so there are none to edit after it.
    let refused = orchestrator.change_saved_view(
        UMBAU,
        &[filter(DEMOLITION_AND_EXISTING), hide("demolish.visible")],
    );
    assert!(refused.is_err());
    assert_eq!(orchestrator.project_state().unwrap(), hidden);
}

/// The preview of an open AI Change Set shows in each view what the view would show of it, also
/// after the view is shown otherwise, opened or closed.
#[test]
fn the_preview_of_the_ai_goes_by_the_view_it_is_seen_in() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = with_saved_views(&user_data, &folder);
    orchestrator.open_saved_view(UMBAU).unwrap();
    change(&mut orchestrator, UMBAU, filter(NEW_AND_EXISTING));
    // The Umbau-Filter of the session, which only 3D goes by.
    orchestrator
        .choose_renovation_filter(DEMOLITION_AND_EXISTING)
        .unwrap();
    let mut orchestrator = propose(
        orchestrator,
        &["wall-001", "wall-003"],
        json!({ "key": "height", "value": 3.0 }),
    );

    let preview = orchestrator.ai_open_set().unwrap().preview;
    assert_eq!(walls(&preview.scenes[0]), ["wall-001", "wall-003"]);
    assert_eq!(previewed(&orchestrator), [(UMBAU, vec!["wall-001"])]);
    let mut in_3d: Vec<&str> = preview
        .all_storeys_scene
        .meshes
        .iter()
        .map(|mesh| mesh.entity_id.as_str())
        .collect();
    in_3d.dedup();
    assert_eq!(in_3d, ["wall-003"]);

    change(&mut orchestrator, UMBAU, filter(DEMOLITION_AND_EXISTING));
    assert_eq!(previewed(&orchestrator), [(UMBAU, vec!["wall-003"])]);

    orchestrator.open_saved_view(OVERVIEW).unwrap();
    assert_eq!(
        previewed(&orchestrator),
        [
            (UMBAU, vec!["wall-003"]),
            (OVERVIEW, vec!["wall-001", "wall-003"]),
        ]
    );
    orchestrator.close_saved_view(UMBAU).unwrap();
    assert_eq!(
        previewed(&orchestrator),
        [(OVERVIEW, vec!["wall-001", "wall-003"])]
    );
}

/// A new Renovation Status takes the wall out of the plan whose Umbau-Filter hides it: there it
/// is about to be hidden (#596), in the others it is changed.
#[test]
fn a_change_after_which_the_filter_hides_a_wall_marks_it_hidden_in_that_view() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = with_saved_views(&user_data, &folder);
    orchestrator.open_saved_view(UMBAU).unwrap();
    change(&mut orchestrator, UMBAU, filter(DEMOLITION_AND_EXISTING));

    let orchestrator = propose(
        orchestrator,
        &["wall-003"],
        json!({ "key": "renovationStatus", "value": "new" }),
    );

    let preview = orchestrator.ai_open_set().unwrap().preview;
    let marks = |scene: &StoreyScene| -> Vec<(String, Option<AiProposed>)> {
        scene
            .walls
            .iter()
            .map(|wall| (wall.entity_id.clone(), wall.proposed))
            .collect()
    };
    let wall = "wall-003".to_string();
    assert_eq!(
        marks(&preview.scenes[0]),
        [(wall.clone(), Some(AiProposed::Updated))]
    );
    assert_eq!(
        marks(&preview.view_scenes[0].scene),
        [(wall, Some(AiProposed::Hidden))]
    );
}

/// `orchestrator` after an order in Approval Mode whose AI proposes `setting` for each of `walls`,
/// one entry per wall.
fn propose(mut orchestrator: Orchestrator, walls: &[&str], setting: Value) -> Orchestrator {
    let calls: Vec<Value> = walls
        .iter()
        .map(|id| {
            json!({ "name": "propose_change", "arguments": { "change": {
                "type": "changeObjectParameters", "entityIds": [id], "settings": [setting]
            } } })
        })
        .collect();
    let script = json!([{ "toolCalls": calls }, { "text": "Vorschlag fertig." }]);
    let provider = ScriptedProvider::from_json(&script.to_string()).unwrap();
    orchestrator.add_ai_provider("fake", "Fake", Arc::new(provider));
    let orchestrator = Mutex::new(orchestrator);
    let order = AiOrder {
        max_rounds: None,
        text: "Ändere die Wände".to_string(),
        mode: AiMode::Approval,
        provider: None,
        model: None,
    };
    let end = run_ai_order(&orchestrator, &order, &AiCancel::new());
    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    orchestrator.into_inner().unwrap()
}

/// The walls the preview of the open AI Change Set shows in each open Saved View.
fn previewed(orchestrator: &Orchestrator) -> Vec<(&'static str, Vec<&'static str>)> {
    let known = |id: &str| {
        [UMBAU, OVERVIEW, "wall-001", "wall-002", "wall-003"]
            .into_iter()
            .find(|known| *known == id)
            .expect("a view or a wall of the project")
    };
    let preview = orchestrator.ai_open_set().unwrap().preview;
    preview
        .view_scenes
        .iter()
        .map(|view| {
            let walls = walls(&view.scene).into_iter().map(known).collect();
            (known(&view.view_id), walls)
        })
        .collect()
}

/// Musterhaus with `wall-001` new, `wall-002` existing and `wall-003` under demolition, the
/// Override-Regeln [`GREY`] and [`BLACK`] and the Saved Views „Umbau 1:50“ and „Übersicht“ of its
/// floor plan in its last Model Commit.
fn with_saved_views(user_data: &UserDataFolder, folder: &ProjectFixture) -> Orchestrator {
    hide_machine_git_configuration();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    for (y, status) in [(0.0, "new"), (3.0, "existing"), (6.0, "demolish")] {
        let mut wall = wall_from([0.0, y], [4.0, y]);
        wall.parameters.push(text("renovationStatus", status));
        assert_accepted(&orchestrator.create_wall(&wall).unwrap());
    }
    let set = |name: &str, field: &str, value: &str| CadAttributeEdit::Create {
        kind: CadAttributeKind::CriteriaSet,
        settings: vec![
            text("name", name),
            ParameterSetting {
                key: "criteria".to_string(),
                value: Some(ParameterValue::Rows(vec![vec![
                    text("field", field),
                    text("operator", "is"),
                    text("value", value),
                ]])),
            },
        ],
    };
    let rule = |name: &str, set: &str, color: &str| CadAttributeEdit::Create {
        kind: CadAttributeKind::OverrideRule,
        settings: vec![
            text("name", name),
            text("criteriaSetRef", set),
            text("color", color),
        ],
    };
    for edits in [
        [
            set("Wände", "type", "wall"),
            set("Bestand", "renovationStatus", "existing"),
        ],
        [
            rule("Wände grau", "criteria-001", "#999999"),
            rule("Bestand schwarz", "criteria-002", "#000000"),
        ],
    ] {
        assert_accepted(&orchestrator.change_cad_attributes(&edits).unwrap());
    }
    for name in ["Umbau 1:50", "Übersicht"] {
        let saved_view = NewSavedView {
            view_id: "view-001".to_string(),
            name: name.to_string(),
            scale: 50.0,
            region: None,
            combinations: Vec::new(),
            override_rules: Vec::new(),
            own_of: None,
            display_style: DisplayStyle::default(),
        };
        assert_accepted(&orchestrator.create_saved_view(&saved_view).unwrap());
    }
    orchestrator.model_commit("Start", "").unwrap();
    orchestrator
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

fn rules(ids: &[&str]) -> SavedViewSetting {
    SavedViewSetting::OverrideRules {
        ids: ids.iter().map(|id| id.to_string()).collect(),
    }
}

fn style(value: DisplayStyle) -> SavedViewSetting {
    SavedViewSetting::Style { value }
}

fn change(orchestrator: &mut Orchestrator, id: &str, setting: SavedViewSetting) -> ProjectState {
    orchestrator.change_saved_view(id, &[setting]).unwrap()
}

fn walls(scene: &StoreyScene) -> Vec<&str> {
    scene
        .walls
        .iter()
        .map(|wall| wall.entity_id.as_str())
        .collect()
}

/// The components of `scene` drawn in a colour of their own, with it.
fn colours(scene: &StoreyScene) -> Vec<(&str, &str)> {
    scene
        .appearances
        .iter()
        .flatten()
        .filter_map(|look| Some((look.entity_id.as_str(), look.color.as_deref()?)))
        .collect()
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
