//! The View Overrides (#591), at Seam B (ADR 0001), with a fake geometry engine and real
//! libgit2: a colour draws one component in one View and in no other, after the
//! Override-Regeln and the Umbau-Filter; setting, changing and removing are one Undo Step each;
//! what is not about the drawing is refused and writes nothing. They hide and show in the plan
//! only. Another state of the project (a commit, a branch) is drawn by its own overrides, a
//! merge without any. Like `merge.rs`, this test program hides the machine's Git configuration.

use application_orchestrator::{
    CadAttributeEdit, CadAttributeKind, ChangeOperation, ChangeResult, ChangeStatus,
    ChangedEntityKind, CompareBase, Criterion, NewSavedView, NewWall, NewWindow, OpeningAnchor,
    Orchestrator, ParameterSetting, ParameterState, ParameterValue, ProjectState, SavedViewSetting,
    StoreyEntry, StoreyScene, WallSide,
};
use serde_json::json;

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, combination, folder_contents,
    hide_machine_git_configuration, orchestrator_with, set_test_author, wall_from,
};

const GROUND: &str = "view-001";
const UPPER: &str = "view-002";
/// The supplied Umbau-Filter „Abbruch und Bestand“, which hides what is new.
const WITHOUT_NEW: &str = "renovation-filter-003";

fn text(key: &str, value: &str) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Text(value.to_string())),
    }
}

fn color(value: &str) -> Vec<ParameterSetting> {
    vec![text("color", value)]
}

/// The setting that draws a view with the Override-Regeln `ids`.
fn rules(ids: &[&str]) -> SavedViewSetting {
    SavedViewSetting::OverrideRules { ids: owned(ids) }
}

/// A new project with `wall-001` with `window-001` and `wall-002` on the ground Storey and
/// `wall-003` on the upper one.
fn two_storeys() -> (Orchestrator, ProjectFixture, UserDataFolder) {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    let storey = |id: Option<&str>, name: &str, elevation: f64| StoreyEntry {
        id: id.map(String::from),
        name: name.to_string(),
        elevation,
        height: 3.0,
    };
    let storeys = [
        storey(Some("storey-ground"), "Erdgeschoss", 0.0),
        storey(None, "Obergeschoss", 3.0),
    ];
    let state = accepted(orchestrator.change_storeys(&storeys).unwrap());
    let views: Vec<&str> = state.views.iter().map(|view| view.id.as_str()).collect();
    assert_eq!(views, [GROUND, UPPER]);
    for y in [0.0, 3.0] {
        accepted(
            orchestrator
                .create_wall(&wall_from([0.0, y], [4.0, y]))
                .unwrap(),
        );
    }
    let upper = NewWall {
        base_storey: state.storeys[1].id.clone(),
        ..wall_from([0.0, 0.0], [4.0, 0.0])
    };
    accepted(orchestrator.create_wall(&upper).unwrap());
    let window = NewWindow {
        host_ref: "wall-001".to_string(),
        distance: 2.0,
        anchor: OpeningAnchor::Center,
        exterior_side: WallSide::Left,
        parameters: Vec::new(),
    };
    accepted(orchestrator.create_window(&window).unwrap());
    (orchestrator, folder, user_data)
}

/// „Saved View anlegen“ of the upper Storey with the standards.
fn saved_view_above() -> NewSavedView {
    NewSavedView {
        view_id: UPPER.to_string(),
        name: "Oben".to_string(),
        scale: 50.0,
        region: None,
        combinations: Vec::new(),
        override_rules: Vec::new(),
        own_of: None,
        display_style: Default::default(),
    }
}

/// The state after the accepted change `result`.
fn accepted(result: ChangeResult) -> ProjectState {
    assert_accepted(&result);
    result.state
}

fn set(
    orchestrator: &mut Orchestrator,
    view: &str,
    ids: &[&str],
    settings: Vec<ParameterSetting>,
) -> ProjectState {
    accepted(
        orchestrator
            .set_view_override(view, &owned(ids), settings)
            .unwrap(),
    )
}

fn owned(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| id.to_string()).collect()
}

/// The colour `scene` draws the component `id` in beside its pens.
fn color_in(scene: &StoreyScene, id: &str) -> Option<String> {
    scene
        .appearances
        .iter()
        .flatten()
        .find(|appearance| appearance.entity_id == id)
        .and_then(|appearance| appearance.color.clone())
}

/// The View Overrides of `state`: ID, View and component.
fn overrides(state: &ProjectState) -> Vec<(&str, &str, Option<&str>)> {
    state
        .view_overrides
        .iter()
        .map(|item| {
            (
                item.id.as_str(),
                item.view_id.as_str(),
                item.entity_id.as_deref(),
            )
        })
        .collect()
}

/// The walls the plan of the ground Storey shows.
fn walls(state: &ProjectState) -> Vec<&str> {
    state.scenes[0]
        .walls
        .iter()
        .map(|wall| wall.entity_id.as_str())
        .collect()
}

#[test]
fn a_colour_is_in_the_scene_of_its_view_only_and_each_change_is_one_undo_step() {
    let (mut orchestrator, _folder, _user_data) = two_storeys();
    let before = orchestrator.project_state().unwrap();

    let state = set(&mut orchestrator, GROUND, &["wall-001"], color("#0000ff"));

    assert_eq!(
        overrides(&state),
        [("override-001", GROUND, Some("wall-001"))]
    );
    assert_eq!(state.view_overrides[0].values, color("#0000ff"));
    assert_eq!(state.undo.as_deref(), Some("Darstellung in View ändern"));
    assert_eq!(
        color_in(&state.scenes[0], "wall-001").as_deref(),
        Some("#0000ff")
    );
    assert_eq!(state.scenes[1], before.scenes[1]);
    assert_eq!(state.all_storeys_scene, before.all_storeys_scene);
    assert_eq!(state.scenes[0].walls, before.scenes[0].walls);
    assert_eq!(state.scenes[0].meshes, before.scenes[0].meshes);

    let green = set(&mut orchestrator, GROUND, &["wall-001"], color("#00ff00"));
    assert_eq!(
        color_in(&green.scenes[0], "wall-001").as_deref(),
        Some("#00ff00")
    );
    let reset = accepted(
        orchestrator
            .reset_view_overrides(GROUND, &owned(&["wall-001"]))
            .unwrap(),
    );
    assert_eq!(
        reset.undo.as_deref(),
        Some("Darstellung in View zurücksetzen")
    );
    assert_eq!(overrides(&reset), []);
    assert_eq!(reset.scenes, before.scenes);

    assert_eq!(
        accepted(orchestrator.undo().unwrap()).scenes,
        green.scenes,
        "Rückgängig draws it again"
    );
    assert_eq!(accepted(orchestrator.undo().unwrap()).scenes, state.scenes);
    assert_eq!(accepted(orchestrator.undo().unwrap()).scenes, before.scenes);
    assert_eq!(accepted(orchestrator.redo().unwrap()).scenes, state.scenes);
}

#[test]
fn what_is_not_about_the_drawing_is_refused_with_the_reason_and_writes_nothing() {
    let (mut orchestrator, folder, _user_data) = two_storeys();
    let before = orchestrator.project_state().unwrap();
    let files = folder_contents(folder.path());

    let offset = orchestrator.set_view_override(
        GROUND,
        &owned(&["wall-001"]),
        vec![ParameterSetting::number("offset", 0.1)],
    );
    let other_storey =
        orchestrator.set_view_override(GROUND, &owned(&["wall-003"]), color("#ff0000"));
    let no_color = orchestrator
        .set_view_override(GROUND, &owned(&["wall-001"]), color("rot"))
        .unwrap();

    let reason = offset.unwrap_err().to_string();
    assert!(
        reason.contains("changes only how a component is drawn, never its geometry"),
        "{reason}"
    );
    let reason = other_storey.unwrap_err().to_string();
    assert!(
        reason.contains("wall-003 is not on Storey storey-ground, which View view-001 shows"),
        "{reason}"
    );
    assert_eq!(no_color.status, ChangeStatus::Blocked);
    assert_eq!(
        no_color.message.as_deref(),
        Some(
            "Die Darstellung wurde nicht geändert: View Override override-001 color must be \
             #rrggbb."
        )
    );
    assert_eq!(folder_contents(folder.path()), files);
    let after = orchestrator.project_state().unwrap();
    assert_eq!(after.undo_steps, before.undo_steps);
    assert_eq!(after.scenes, before.scenes);
}

#[test]
fn it_goes_before_a_rule_and_the_filter_and_hides_a_wall_with_its_window_in_the_plan_only() {
    let (mut orchestrator, _folder, _user_data) = two_storeys();
    let rows = vec![vec![
        text("field", "type"),
        text("operator", "is"),
        text("value", "wall"),
    ]];
    let create = |kind, settings| CadAttributeEdit::Create { kind, settings };
    accepted(
        orchestrator
            .change_cad_attributes(&[create(
                CadAttributeKind::CriteriaSet,
                vec![
                    text("name", "Wände"),
                    ParameterSetting {
                        key: "criteria".to_string(),
                        value: Some(ParameterValue::Rows(rows)),
                    },
                ],
            )])
            .unwrap(),
    );
    accepted(
        orchestrator
            .change_cad_attributes(&[create(
                CadAttributeKind::OverrideRule,
                vec![
                    text("name", "Grau"),
                    text("criteriaSetRef", "criteria-001"),
                    text("color", "#999999"),
                    text("visibility", "visible"),
                ],
            )])
            .unwrap(),
    );
    let ruled = orchestrator
        .change_saved_view(GROUND, &[rules(&["override-rule-001"])])
        .unwrap();
    assert_eq!(
        color_in(&ruled.scenes[0], "wall-001").as_deref(),
        Some("#999999")
    );

    let drawn = set(&mut orchestrator, GROUND, &["wall-001"], color("#ff0000"));
    assert_eq!(
        color_in(&drawn.scenes[0], "wall-001").as_deref(),
        Some("#ff0000")
    );
    assert_eq!(
        color_in(&drawn.scenes[0], "wall-002").as_deref(),
        Some("#999999")
    );

    let hidden = set(
        &mut orchestrator,
        GROUND,
        &["wall-001"],
        vec![text("visibility", "hidden")],
    );
    assert_eq!(walls(&hidden), ["wall-002"]);
    assert_eq!(hidden.scenes[0].openings.as_deref(), Some(&[][..]));
    assert_eq!(
        hidden.all_storeys_scene.meshes,
        drawn.all_storeys_scene.meshes
    );
    let every: &[Criterion] = &[];
    assert_eq!(
        orchestrator
            .select_by_criteria(every, Some("storey-ground"), None)
            .unwrap(),
        ["wall-002"]
    );

    // It also brings back what the filter hides.
    let filter = combination(CadAttributeKind::RenovationFilter, WITHOUT_NEW);
    let filtered = orchestrator
        .change_saved_view(GROUND, &[rules(&[]), filter])
        .unwrap();
    assert_eq!(walls(&filtered), [""; 0]);
    let shown = set(
        &mut orchestrator,
        GROUND,
        &["wall-002"],
        vec![text("visibility", "visible")],
    );
    assert_eq!(walls(&shown), ["wall-002"]);
}

#[test]
fn the_override_goes_with_its_component_in_the_same_undo_step() {
    let (mut orchestrator, _folder, _user_data) = two_storeys();
    let both = set(
        &mut orchestrator,
        GROUND,
        &["wall-001", "window-001", "wall-002"],
        color("#ff0000"),
    );
    assert_eq!(both.view_overrides.len(), 3);

    let deleted = accepted(orchestrator.delete_objects(&owned(&["wall-001"])).unwrap());
    assert_eq!(
        overrides(&deleted),
        [("override-003", GROUND, Some("wall-002"))]
    );

    let undone = accepted(orchestrator.undo().unwrap());
    assert_eq!(undone.view_overrides, both.view_overrides);
    assert_eq!(undone.scenes, both.scenes);
}

#[test]
fn the_working_changes_name_the_component_and_the_field() {
    let (mut orchestrator, _folder, _user_data) = two_storeys();
    set(&mut orchestrator, GROUND, &["wall-001"], color("#ff0000"));
    orchestrator.model_commit("Rot", "").unwrap();
    set(&mut orchestrator, GROUND, &["wall-001"], color("#00ff00"));

    let changes = orchestrator.working_changes().unwrap();

    let [change] = &changes.entries[..] else {
        panic!("{:?}", changes.entries);
    };
    assert_eq!(change.entity_id, "override-001");
    assert_eq!(change.entity_kind, ChangedEntityKind::ViewOverride);
    assert_eq!(change.name, "View Override wall-001");
    assert_eq!(change.operation, ChangeOperation::Updated);
    let [parameter] = &change.parameters[..] else {
        panic!("{:?}", change.parameters);
    };
    assert_eq!(parameter.path, "parameters.color");
    assert_eq!(parameter.label.as_deref(), Some("Farbe"));
    assert_eq!(
        (&parameter.before, &parameter.after),
        (
            &ParameterState::Set {
                value: json!("#ff0000")
            },
            &ParameterState::Set {
                value: json!("#00ff00")
            },
        )
    );
    // The component itself did not change, so the Compare Mode marks nothing.
    let compared = orchestrator
        .compare_scene("storey-ground", &CompareBase::LastCommit, None, None)
        .unwrap();
    assert_eq!(compared.changes, changes.entries);
    assert_eq!(compared.marks, []);
}

#[test]
fn another_state_is_drawn_by_its_own_overrides_and_a_merge_without_any() {
    let (mut orchestrator, _folder, _user_data) = two_storeys();
    orchestrator.model_commit("Start", "").unwrap();
    orchestrator.create_branch("variante", None).unwrap();
    set(&mut orchestrator, GROUND, &["wall-001"], color("#0000ff"));
    set(
        &mut orchestrator,
        GROUND,
        &["wall-002"],
        vec![text("visibility", "hidden")],
    );
    orchestrator.model_commit("Blau", "").unwrap();
    let main = orchestrator.switch_branch("main", None).unwrap();
    assert_eq!(walls(&main), ["wall-001", "wall-002"]);
    assert_eq!(color_in(&main.scenes[0], "wall-001"), None);

    let branch = orchestrator
        .branch_scene("variante", "storey-ground", None)
        .unwrap();
    assert_eq!(color_in(&branch, "wall-001").as_deref(), Some("#0000ff"));
    assert!(branch.walls.iter().all(|wall| wall.entity_id != "wall-002"));

    orchestrator.merge_start("variante").unwrap();
    orchestrator.merge_keep_all().unwrap();
    let merge = orchestrator.merge_take_all_without_conflict().unwrap();
    let mut names: Vec<&str> = merge
        .step2
        .iter()
        .map(|entry| entry.name.as_str())
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["View Override wall-001", "View Override wall-002"]);
    let scenes = orchestrator.merge_scene("storey-ground").unwrap();
    let result = scenes.result.expect("both steps are done").scene;
    assert_eq!(result.walls.len(), 2, "the merge shows everything");
    assert_eq!(color_in(&result, "wall-001"), None);

    let merged = orchestrator.merge_finish().unwrap();
    let mut drawn = overrides(&merged);
    drawn.sort_unstable_by_key(|(_, _, entity_id)| *entity_id);
    assert_eq!(
        drawn
            .iter()
            .map(|(_, view, entity_id)| (*view, *entity_id))
            .collect::<Vec<_>>(),
        [(GROUND, Some("wall-001")), (GROUND, Some("wall-002"))]
    );
    assert!(
        drawn
            .iter()
            .all(|(id, _, _)| ["override-001", "override-002"].contains(id)),
        "{drawn:?}"
    );
    assert_eq!(walls(&merged), ["wall-001"]);
}

/// „Durchscheinen“ (#85) is part of the view above: the Storey below is drawn as that view draws
/// its own, so what is set or chosen for the View of the Storey below is not seen there.
#[test]
fn what_shows_through_has_no_override_and_no_choice_of_the_view_below() {
    let (mut orchestrator, _folder, _user_data) = two_storeys();
    accepted(orchestrator.create_saved_view(&saved_view_above()).unwrap());
    let plain = orchestrator.open_saved_view("saved-view-001").unwrap();
    // Without an override or a choice it is the floor plan below, which the state has already.
    assert_eq!(plain.scenes_below, []);
    assert_eq!(plain.view_scenes[0].scene_below, None);
    let ground = plain.scenes[0].clone();

    // An override of the upper View changes nothing below.
    let above = set(&mut orchestrator, UPPER, &["wall-003"], color("#00ff00"));
    assert_eq!(above.scenes_below, []);
    assert_eq!(above.view_scenes[0].scene_below, None);

    set(&mut orchestrator, GROUND, &["wall-001"], color("#ff0000"));
    let hidden = vec![text("visibility", "hidden")];
    let state = set(&mut orchestrator, GROUND, &["wall-002"], hidden);
    assert_eq!(
        color_in(&state.scenes[0], "wall-001").as_deref(),
        Some("#ff0000")
    );
    assert_eq!(walls(&state), ["wall-001"]);
    // The floor plan above and the Saved View of it: the Storey below without either.
    let [below] = state.scenes_below.as_slice() else {
        panic!("one Storey has one below: {:?}", state.scenes_below);
    };
    assert_eq!(below.storey_id, state.storeys[1].id);
    assert_eq!(below.scene, ground);
    assert_eq!(state.view_scenes[0].scene_below.as_ref(), Some(&ground));

    let entries = ["wall-001", "wall-002"];
    let reset = orchestrator
        .reset_view_overrides(GROUND, &owned(&entries))
        .unwrap();
    assert_eq!(accepted(reset).scenes_below, []);

    // A choice for the session at the floor plan below stays there too …
    let filter = [combination(CadAttributeKind::RenovationFilter, WITHOUT_NEW)];
    let state = orchestrator.change_saved_view(GROUND, &filter).unwrap();
    assert_eq!(walls(&state), Vec::<&str>::new());
    assert_eq!(state.scenes_below[0].scene, ground);
    assert_eq!(state.view_scenes[0].scene_below.as_ref(), Some(&ground));
    // … and one at the floor plan above holds for what shows through it.
    let state = orchestrator.change_saved_view(UPPER, &filter).unwrap();
    assert_eq!(state.scenes_below, []);
    assert_eq!(state.view_scenes[0].scene_below.as_ref(), Some(&ground));
}

#[test]
fn what_shows_through_is_drawn_with_the_pen_set_of_the_view_above() {
    let (mut orchestrator, _folder, _user_data) = two_storeys();
    let pen_set = |id: &str| [combination(CadAttributeKind::PenSet, id)];

    orchestrator
        .change_saved_view(GROUND, &pen_set("pen-set-002"))
        .unwrap();
    let state = orchestrator
        .change_saved_view(UPPER, &pen_set("pen-set-003"))
        .unwrap();

    let pen_sets = [
        &state.scenes[0],
        &state.scenes[1],
        &state.scenes_below[0].scene,
    ]
    .map(|scene| scene.pen_set_id.as_deref());
    assert_eq!(
        pen_sets,
        [
            Some("pen-set-002"),
            Some("pen-set-003"),
            Some("pen-set-003")
        ]
    );
    accepted(orchestrator.create_saved_view(&saved_view_above()).unwrap());
    let state = orchestrator.open_saved_view("saved-view-001").unwrap();
    let below = state.view_scenes[0].scene_below.as_ref().unwrap();
    assert_eq!(below.pen_set_id.as_deref(), Some("pen-set-001"));
}
