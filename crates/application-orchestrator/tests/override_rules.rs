//! The Override-Regeln of the floor plan (#590), at Seam B (ADR 0001), with a fake geometry
//! engine: each rule draws what its Criteria Set hits; of two on the same wall the later one
//! wins, field by field; a changed Criteria Set shows at once. They hide and show in the plan
//! only, and they never touch a component: every floor plan has its own like its Pen Set (#593);
//! chosen, they write nothing and are no Undo Step.

use std::path::Path;

use application_orchestrator::{
    CadAttributeEdit, CadAttributeKind, Criterion, NewWall, NewWindow, OpeningAnchor, Orchestrator,
    ParameterSetting, ParameterValue, ProjectState, SavedViewSetting, SceneAppearance, StoreyScene,
    WallSide,
};
use serde_json::{Value, json};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, combination, folder_contents,
    orchestrator_with, wall_from,
};

/// The supplied Umbau-Filter „Abbruch und Bestand“, which hides what is new.
const WITHOUT_NEW: &str = "renovation-filter-003";
/// The supplied Modellansichtsoptionen „Übersicht“: no hatches.
const OVERVIEW: &str = "model-view-options-002";
const DASHED: &str = "line-type-002";

fn text(key: &str, value: &str) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Text(value.to_string())),
    }
}

/// The parameter `criteria` with the one criterion `field` is `value`.
fn criteria(field: &str, value: &str) -> ParameterSetting {
    ParameterSetting {
        key: "criteria".to_string(),
        value: Some(ParameterValue::Rows(vec![vec![
            text("field", field),
            text("operator", "is"),
            text("value", value),
        ]])),
    }
}

/// Saves a Criteria Set for the components whose `field` is `value`; its ID.
fn save_set(orchestrator: &mut Orchestrator, field: &str, value: &str) -> String {
    create(
        orchestrator,
        CadAttributeKind::CriteriaSet,
        vec![text("name", value), criteria(field, value)],
    )
}

/// Saves a rule that draws the Criteria Set `set` as `look` says; its ID.
fn save_rule(orchestrator: &mut Orchestrator, set: &str, look: &[ParameterSetting]) -> String {
    let mut settings = vec![text("name", "Regel"), text("criteriaSetRef", set)];
    settings.extend_from_slice(look);
    create(orchestrator, CadAttributeKind::OverrideRule, settings)
}

fn create(
    orchestrator: &mut Orchestrator,
    kind: CadAttributeKind,
    settings: Vec<ParameterSetting>,
) -> String {
    let result = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Create { kind, settings }])
        .unwrap();
    assert_accepted(&result);
    orchestrator
        .cad_attributes()
        .unwrap()
        .into_iter()
        .find(|list| list.kind == kind)
        .and_then(|list| list.entries.last().map(|entry| entry.id.clone()))
        .expect("the new entry is the last of its kind")
}

/// A new project with `wall-001` and `wall-002` on the ground Storey.
fn two_walls() -> (Orchestrator, ProjectFixture, UserDataFolder) {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    for y in [0.0, 3.0] {
        let wall = NewWall {
            base_storey: "storey-ground".to_string(),
            start: [0.0, y],
            end: [4.0, y],
            parameters: vec![
                ParameterSetting::number("height", 2.8),
                ParameterSetting::number("thickness", 0.24),
            ],
            connections: Default::default(),
        };
        assert_accepted(&orchestrator.create_wall(&wall).unwrap());
    }
    (orchestrator, folder, user_data)
}

fn choose(orchestrator: &mut Orchestrator, rules: &[&String]) -> ProjectState {
    let ids = rules.iter().map(|id| id.to_string()).collect();
    show(orchestrator, SavedViewSetting::OverrideRules { ids })
}

/// Shows the floor plan of the ground Storey with `setting`.
fn show(orchestrator: &mut Orchestrator, setting: SavedViewSetting) -> ProjectState {
    orchestrator
        .change_saved_view("view-001", &[setting])
        .unwrap()
}

/// The rules the floor plan of the ground Storey is set to.
fn rules_of(state: &ProjectState) -> &[String] {
    let shown = state.views[0].shown.as_ref();
    shown.map_or(&[], |shown| &shown.override_rules)
}

fn ground(state: &ProjectState) -> &StoreyScene {
    &state.scenes[0]
}

/// How the ground Storey draws its components: ID, colour and fill.
fn looks(state: &ProjectState) -> Vec<(&str, Option<&str>, Option<&str>)> {
    ground(state)
        .appearances
        .iter()
        .flatten()
        .map(
            |SceneAppearance {
                 entity_id,
                 color,
                 fill,
             }| (entity_id.as_str(), color.as_deref(), fill.as_deref()),
        )
        .collect()
}

/// The components the plan of the ground Storey shows and those 3D shows, each once.
fn shown(state: &ProjectState) -> (Vec<&str>, Vec<&str>) {
    let ids = |ids: &mut dyn Iterator<Item = &'_ String>| -> Vec<String> {
        let mut ids: Vec<String> = ids.cloned().collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    };
    let plan = ids(&mut ground(state)
        .outlines
        .iter()
        .map(|outline| &outline.entity_id));
    let model = ids(&mut state
        .all_storeys_scene
        .meshes
        .iter()
        .map(|mesh| &mesh.entity_id));
    let borrowed = |found: Vec<String>, all: &'static [&'static str]| -> Vec<&'static str> {
        assert!(
            found.iter().all(|id| all.contains(&id.as_str())),
            "{found:?}"
        );
        all.iter()
            .copied()
            .filter(|id| found.iter().any(|found| found == id))
            .collect()
    };
    const ALL: &[&str] = &["wall-001", "wall-002", "window-001"];
    (borrowed(plan, ALL), borrowed(model, ALL))
}

/// The files of the 3D Objects of the project in `folder`.
fn objects(folder: &Path) -> Vec<(String, Vec<u8>)> {
    folder_contents(folder)
        .into_iter()
        .filter(|(path, _)| path.starts_with("objects"))
        .collect()
}

#[test]
fn of_two_rules_on_the_same_wall_the_later_one_wins_field_by_field() {
    let (mut orchestrator, folder, _user_data) = two_walls();
    let walls = save_set(&mut orchestrator, "type", "wall");
    let bearing = save_set(&mut orchestrator, "id", "wall-001");
    let grey = save_rule(
        &mut orchestrator,
        &walls,
        &[text("color", "#999999"), text("lineTypeRef", DASHED)],
    );
    let black = save_rule(
        &mut orchestrator,
        &bearing,
        &[text("color", "#000000"), text("fill", "#222222")],
    );
    let before = orchestrator.project_state().unwrap();
    assert_eq!(rules_of(&before), [""; 0]);
    assert_eq!(before.override_rules.len(), 2);
    let base = looks(&before).len();
    let files = folder_contents(folder.path());

    let state = choose(&mut orchestrator, &[&grey, &black]);

    assert_eq!(rules_of(&state), [grey.clone(), black.clone()]);
    assert_eq!(
        looks(&state),
        [
            ("wall-001", Some("#000000"), Some("#222222")),
            ("wall-002", Some("#999999"), None),
        ]
    );
    // „Schwarz“ says nothing of the Line Type, so that of „Grau“ stays.
    let dashed = Some(DASHED.to_string());
    assert!(
        ground(&state)
            .lines
            .iter()
            .all(|line| line.line_type == dashed)
    );

    let swapped = choose(&mut orchestrator, &[&black, &grey]);

    assert_eq!(rules_of(&swapped), [black, grey]);
    assert_eq!(
        looks(&swapped),
        [
            ("wall-001", Some("#999999"), Some("#222222")),
            ("wall-002", Some("#999999"), None),
        ]
    );
    // Only the drawing: no file, no Undo Step, no geometry, and 3D stays.
    assert_eq!(folder_contents(folder.path()), files);
    assert_eq!(swapped.undo_steps, before.undo_steps);
    assert_eq!(ground(&swapped).meshes, ground(&before).meshes);
    assert_eq!(ground(&swapped).walls, ground(&before).walls);
    assert_eq!(swapped.all_storeys_scene, before.all_storeys_scene);

    let none = choose(&mut orchestrator, &[]);
    assert_eq!(looks(&none).len(), base);
    assert_eq!(none.scenes, before.scenes);
}

#[test]
fn a_changed_criteria_set_and_a_changed_rule_show_at_once() {
    let (mut orchestrator, folder, _user_data) = two_walls();
    show(
        &mut orchestrator,
        combination(CadAttributeKind::RenovationFilter, WITHOUT_NEW),
    );
    orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Change {
            id: WITHOUT_NEW.to_string(),
            settings: vec![
                ParameterSetting {
                    key: "new.visible".to_string(),
                    value: Some(ParameterValue::Switch(true)),
                },
                ParameterSetting {
                    key: "new.color".to_string(),
                    value: None,
                },
            ],
        }])
        .unwrap();
    let set = save_set(&mut orchestrator, "id", "wall-001");
    let rule = save_rule(&mut orchestrator, &set, &[text("color", "#000000")]);
    let chosen = choose(&mut orchestrator, &[&rule]);
    assert_eq!(looks(&chosen), [("wall-001", Some("#000000"), None)]);
    let walls = objects(folder.path());

    let other = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Change {
            id: set,
            settings: vec![criteria("id", "wall-002")],
        }])
        .unwrap();

    assert_eq!(looks(&other.state), [("wall-002", Some("#000000"), None)]);

    let red = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Change {
            id: rule.clone(),
            settings: vec![text("color", "#ff0000")],
        }])
        .unwrap();
    assert_eq!(looks(&red.state), [("wall-002", Some("#ff0000"), None)]);

    // A deleted rule draws no more, and the choice does not name it.
    let deleted = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Delete { id: rule }])
        .unwrap();
    assert_eq!(rules_of(&deleted.state), [""; 0]);
    assert_eq!(looks(&deleted.state), []);
    assert_eq!(objects(folder.path()), walls);
}

#[test]
fn a_rule_hides_a_wall_with_its_window_in_the_plan_only_and_no_selection_takes_them() {
    let (mut orchestrator, _folder, _user_data) = two_walls();
    let window = orchestrator
        .create_window(&NewWindow {
            host_ref: "wall-001".to_string(),
            distance: 2.0,
            anchor: OpeningAnchor::Center,
            exterior_side: WallSide::Left,
            parameters: Vec::new(),
        })
        .unwrap();
    assert_accepted(&window);
    let all = vec!["wall-001", "wall-002", "window-001"];
    let (_, in_model) = shown(&window.state);
    let bearing = save_set(&mut orchestrator, "id", "wall-001");
    let hide = save_rule(&mut orchestrator, &bearing, &[text("visibility", "hidden")]);
    let show = save_rule(
        &mut orchestrator,
        &bearing,
        &[text("visibility", "visible")],
    );

    let state = choose(&mut orchestrator, &[&hide]);

    assert_eq!(shown(&state), (vec!["wall-002"], in_model.clone()));
    assert_eq!(ground(&state).openings.as_deref(), Some(&[][..]));
    // 3D shows the window, so its settings need it.
    let only_in_model: Vec<&str> = state
        .all_storeys_scene
        .plan_hidden_openings
        .iter()
        .map(|opening| opening.entity_id.as_str())
        .collect();
    assert_eq!(only_in_model, ["window-001"]);
    let selected = |orchestrator: &Orchestrator| {
        let every: &[Criterion] = &[];
        orchestrator
            .select_by_criteria(every, Some("storey-ground"), None)
            .unwrap()
    };
    assert_eq!(selected(&orchestrator), ["wall-002"]);

    // A later rule shows them again.
    let both = choose(&mut orchestrator, &[&hide, &show]);
    assert_eq!(shown(&both), (all.clone(), in_model));
    assert_eq!(selected(&orchestrator).len(), all.len());
}

#[test]
fn a_rule_shows_in_the_plan_what_the_filter_hides_but_nothing_on_a_hidden_layer() {
    let (mut orchestrator, _folder, _user_data) = two_walls();
    let bearing = save_set(&mut orchestrator, "id", "wall-001");
    let show_rule = save_rule(
        &mut orchestrator,
        &bearing,
        &[text("visibility", "visible")],
    );
    orchestrator.choose_renovation_filter(WITHOUT_NEW).unwrap();
    let filtered = show(
        &mut orchestrator,
        combination(CadAttributeKind::RenovationFilter, WITHOUT_NEW),
    );
    assert_eq!(shown(&filtered), (vec![], vec![]));

    let state = choose(&mut orchestrator, &[&show_rule]);

    assert_eq!(shown(&state), (vec!["wall-001"], vec![]));

    let hidden = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Change {
            id: "layer-001".to_string(),
            settings: vec![ParameterSetting {
                key: "visible".to_string(),
                value: Some(ParameterValue::Switch(false)),
            }],
        }])
        .unwrap();
    assert_eq!(shown(&hidden.state), (vec![], vec![]));
}

#[test]
fn a_fill_stays_without_hatches_and_a_pen_takes_the_colour_below() {
    let (mut orchestrator, _folder, _user_data) = two_walls();
    let bearing = save_set(&mut orchestrator, "id", "wall-001");
    let fill = save_rule(
        &mut orchestrator,
        &bearing,
        &[text("color", "#ff0000"), text("fill", "#eeeeee")],
    );
    let pen = save_rule(
        &mut orchestrator,
        &bearing,
        &[ParameterSetting::number("pen", 7.0)],
    );
    let plain = show(
        &mut orchestrator,
        combination(CadAttributeKind::ModelViewOptions, OVERVIEW),
    );
    assert_eq!(ground(&plain).cut_polygons, []);

    let state = choose(&mut orchestrator, &[&fill, &pen]);

    let scene = ground(&state);
    assert!(!scene.cut_polygons.is_empty());
    assert!(
        scene
            .cut_polygons
            .iter()
            .all(|area| area.entity_id == "wall-001" && area.foreground_pen == 7)
    );
    let of_bearing = looks(&state)
        .into_iter()
        .find(|(id, _, _)| *id == "wall-001");
    assert_eq!(of_bearing, Some(("wall-001", None, Some("#eeeeee"))));
    assert!(
        scene
            .lines
            .iter()
            .filter(|line| line.entity_id == "wall-001")
            .all(|line| line.pen == 7)
    );
}

#[test]
fn a_criterion_finds_a_wall_by_the_branch_id_it_had() {
    let (mut orchestrator, folder, _user_data) = two_walls();
    let set = save_set(&mut orchestrator, "id", "wall~DV-7f3k9q");
    let rule = save_rule(&mut orchestrator, &set, &[text("fill", "#112233")]);
    orchestrator.close_project();
    let path = folder.path().join("objects/wall-002/object.json");
    let mut wall: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    wall["branchId"] = json!("wall~DV-7f3k9q");
    std::fs::write(&path, serde_json::to_vec_pretty(&wall).unwrap()).unwrap();
    orchestrator.open_project(folder.path()).unwrap();

    let state = choose(&mut orchestrator, &[&rule]);

    let filled: Vec<&str> = looks(&state)
        .into_iter()
        .filter_map(|(id, _, fill)| fill.map(|_| id))
        .collect();
    assert_eq!(filled, ["wall-002"]);
}

#[test]
fn the_choice_holds_through_a_change_and_ends_with_the_project() {
    let (mut orchestrator, folder, _user_data) = two_walls();
    let walls = save_set(&mut orchestrator, "type", "wall");
    let rule = save_rule(&mut orchestrator, &walls, &[text("fill", "#eeeeee")]);

    // Twice the same rule counts once, one the project does not have is refused.
    let state = choose(&mut orchestrator, &[&rule, &rule]);
    let unknown = SavedViewSetting::OverrideRules {
        ids: vec![rule.clone(), "override-rule-099".to_string()],
    };
    let error = orchestrator
        .change_saved_view("view-001", &[unknown])
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        "invalid change: override-rule-099 is no Override Rule"
    );
    assert_eq!(rules_of(&state), [rule.as_str()]);

    let created = orchestrator.create_wall(&wall_from([0.0, 6.0], [4.0, 6.0]));
    let undone = orchestrator.undo();
    let redone = orchestrator.redo();
    for result in [created, undone, redone] {
        let state = result.unwrap().state;
        assert_eq!(rules_of(&state), [rule.as_str()]);
        assert!(looks(&state).iter().all(|(_, _, fill)| fill.is_some()));
    }

    // A rule that is gone is switched off, and stays so when it comes back.
    orchestrator.undo().unwrap();
    let without_rule = orchestrator.undo().unwrap().state;
    assert_eq!(rules_of(&without_rule), [""; 0]);
    let with_rule = orchestrator.redo().unwrap().state;
    assert_eq!(rules_of(&with_rule), [""; 0]);
    assert_eq!(rules_of(&choose(&mut orchestrator, &[&rule])), [rule]);

    orchestrator.close_project();
    let reopened = orchestrator.open_project(folder.path()).unwrap();
    assert_eq!(rules_of(&reopened), [""; 0]);
    assert!(looks(&reopened).iter().all(|(_, _, fill)| fill.is_none()));

    orchestrator.close_project();
    assert!(orchestrator.change_saved_view("view-001", &[]).is_err());
}
