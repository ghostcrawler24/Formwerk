//! The stair in the views (M24 with M6) at Seam B (ADR 0001), with a fake geometry engine and real
//! libgit2: Umbau-Filter, Override-Regeln, View Overrides, Modellansichtsoptionen, Layer
//! Combinations and the style draw it like every other component, each view with its own, in
//! selection, Compare Mode, „Durchscheinen“ and the preview of the AI too. Of its lines only those
//! up to the break line take a Line Type; the dashes beyond it, the break line, the Walking Line
//! and the dot at the Antritt say what they mean.

use std::sync::{Arc, Mutex};

use ai_provider::ScriptedProvider;
use application_orchestrator::ai::{
    AiCancel, AiMode, AiOrder, AiOrderStatus, AiProposed, run_ai_order,
};
use application_orchestrator::{
    CadAttributeEdit, CadAttributeKind, ChangeResult, CompareBase, DisplayStyle, LineKind,
    NewSavedView, NewStair, Orchestrator, ParameterSetting, ParameterValue, ProjectState,
    SavedViewSetting, SceneAppearance, StoreyEntry, StoreyScene,
};
use serde_json::{Value, json};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, WholeState, assert_accepted, combination,
    hide_machine_git_configuration, orchestrator_with, set_test_author,
};

const STAIR: &str = "stair-001";
const GROUND: &str = "view-001";
const UPPER: &str = "view-002";
const SAVED: &str = "saved-view-001";
/// The supplied Umbau-Filter „Neu und Bestand“, which hides what is demolished.
const WITHOUT_DEMOLISHED: &str = "renovation-filter-002";
const OVERVIEW: &str = "model-view-options-002";
const DASHED: &str = "line-type-002";
/// The Line Type of the lines above the cut plane.
const HIDDEN: &str = "builtin:hidden";

fn setting(key: &str, value: ParameterValue) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(value),
    }
}

fn text(key: &str, value: &str) -> ParameterSetting {
    setting(key, ParameterValue::Text(value.to_string()))
}

fn switch(key: &str, value: bool) -> ParameterSetting {
    setting(key, ParameterValue::Switch(value))
}

/// The state after the accepted change `result`.
fn accepted(result: ChangeResult) -> ProjectState {
    assert_accepted(&result);
    result.state
}

/// A new project with a second Storey, the stair `stair-001` with handrail and numbers up to it,
/// under demolition, and the open Saved View „Umbau“ of the ground Storey in its Model Commit.
fn project_with_stair() -> (Orchestrator, ProjectFixture, UserDataFolder) {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    let storey = |id: Option<&str>, name: &str, elevation: f64| StoreyEntry {
        id: id.map(str::to_string),
        name: name.to_string(),
        elevation,
        height: 2.8,
    };
    let storeys = [
        storey(Some("storey-ground"), "Erdgeschoss", 0.0),
        storey(None, "Obergeschoss", 2.8),
    ];
    accepted(orchestrator.change_storeys(&storeys).unwrap());
    create_stair(&mut orchestrator, 2.0, "demolish");
    let saved_view = NewSavedView {
        view_id: GROUND.to_string(),
        name: "Umbau".to_string(),
        scale: 50.0,
        region: None,
        combinations: Vec::new(),
        override_rules: Vec::new(),
        own_of: None,
        display_style: DisplayStyle::default(),
    };
    accepted(orchestrator.create_saved_view(&saved_view).unwrap());
    orchestrator.open_saved_view(SAVED).unwrap();
    orchestrator.model_commit("Start", "").unwrap();
    (orchestrator, folder, user_data)
}

/// „Treppe anlegen“ along x at `y` with the Renovation Status `status`.
fn create_stair(orchestrator: &mut Orchestrator, y: f64, status: &str) -> ProjectState {
    let mut parameters = orchestrator.tool_presets("stair").unwrap();
    let own = [
        switch("handrail.enabled", true),
        switch("plan.numbers", true),
        text("renovationStatus", status),
    ];
    parameters.retain(|preset| own.iter().all(|own| own.key != preset.key));
    parameters.extend(own);
    let stair = NewStair {
        base_storey: "storey-ground".to_string(),
        top_storey: "storey-001".to_string(),
        walking_line: vec![[1.0, y], [5.2, y]],
        parameters,
    };
    accepted(orchestrator.create_stair(&stair).unwrap())
}

/// Shows the view `id` with `setting`.
fn show(orchestrator: &mut Orchestrator, id: &str, setting: SavedViewSetting) -> ProjectState {
    orchestrator.show_view(id, &[setting]).unwrap()
}

/// A new CAD Attribute of `kind`; its ID.
fn create(
    orchestrator: &mut Orchestrator,
    kind: CadAttributeKind,
    settings: Vec<ParameterSetting>,
) -> String {
    let edit = CadAttributeEdit::Create { kind, settings };
    accepted(orchestrator.change_cad_attributes(&[edit]).unwrap());
    let lists = orchestrator.cad_attributes().unwrap();
    let list = lists.into_iter().find(|list| list.kind == kind).unwrap();
    list.entries.last().unwrap().id.clone()
}

/// An Override-Regel for every stair that draws it as `look` says; the setting that shows it.
fn rule(orchestrator: &mut Orchestrator, look: Vec<ParameterSetting>) -> SavedViewSetting {
    let criterion = vec![
        text("field", "type"),
        text("operator", "is"),
        text("value", "stair"),
    ];
    let set = vec![
        text("name", "Treppen"),
        setting("criteria", ParameterValue::Rows(vec![criterion])),
    ];
    let set = create(orchestrator, CadAttributeKind::CriteriaSet, set);
    let mut settings = vec![text("name", "Treppen"), text("criteriaSetRef", &set)];
    settings.extend(look);
    let rule = create(orchestrator, CadAttributeKind::OverrideRule, settings);
    SavedViewSetting::OverrideRules { ids: vec![rule] }
}

fn override_stair(orchestrator: &mut Orchestrator, look: Vec<ParameterSetting>) -> ProjectState {
    let set = orchestrator.set_view_override(GROUND, &[STAIR.to_string()], look);
    accepted(set.unwrap())
}

fn in_saved_view(state: &ProjectState) -> &StoreyScene {
    &state.view_scenes[0].scene
}

/// The stairs `scene` shows; one it shows has a body, outlines and lines too, any other nothing.
fn stairs(scene: &StoreyScene) -> Vec<&str> {
    let shown: Vec<&str> = scene
        .stairs
        .iter()
        .flatten()
        .map(|stair| stair.entity_id.as_str())
        .collect();
    let mut drawn: [Vec<&str>; 3] = [
        scene.meshes.iter().map(|m| m.entity_id.as_str()).collect(),
        scene
            .outlines
            .iter()
            .map(|o| o.entity_id.as_str())
            .collect(),
        scene.lines.iter().map(|l| l.entity_id.as_str()).collect(),
    ];
    for ids in &mut drawn {
        ids.dedup();
        assert_eq!(*ids, shown);
    }
    shown
}

/// The Line Types of the lines of `kind`, each once.
fn line_types(scene: &StoreyScene, kind: LineKind) -> Vec<Option<&str>> {
    let of_kind = scene.lines.iter().filter(|line| line.kind == kind);
    let mut types: Vec<_> = of_kind.map(|line| line.line_type.as_deref()).collect();
    types.sort_unstable();
    types.dedup();
    types
}

/// Asserts that `scene` draws the stair with pen 2, in `color` and dashed up to the break line,
/// and nothing of its symbols otherwise than `plain`.
fn assert_dashed_with_pen_2(scene: &StoreyScene, plain: &StoreyScene, color: &str) {
    assert!(scene.lines.iter().all(|line| line.pen == 2));
    assert!(scene.outlines.iter().all(|outline| outline.pen == 2));
    let [dot] = scene.cut_polygons.as_slice() else {
        panic!("one dot: {:?}", scene.cut_polygons);
    };
    assert_eq!(dot.foreground_pen, 2);
    let look = SceneAppearance {
        entity_id: STAIR.to_string(),
        color: Some(color.to_string()),
        fill: None,
    };
    assert_eq!(scene.appearances, Some(vec![look]));
    assert_eq!(line_types(scene, LineKind::View), [Some(DASHED)]);
    assert_ne!(line_types(plain, LineKind::View), [Some(DASHED)]);
    assert_eq!(line_types(scene, LineKind::Contour), [None]);
    assert_eq!(line_types(scene, LineKind::Symbol), [None, Some(HIDDEN)]);
    for id in [DASHED, HIDDEN] {
        assert!(scene.line_types.iter().any(|known| known.id == id), "{id}");
    }
    let points = |scene: &StoreyScene| -> Vec<Vec<[f64; 2]>> {
        scene.lines.iter().map(|line| line.points.clone()).collect()
    };
    assert_eq!(points(scene), points(plain));
}

#[test]
fn an_umbau_filter_a_rule_and_an_override_draw_the_stair_with_pen_colour_and_line_type() {
    let (mut orchestrator, _folder, _user_data) = project_with_stair();
    let plain = orchestrator.project_state().unwrap();
    let look = |prefix: &str, color: &str| {
        vec![
            setting(&format!("{prefix}pen"), ParameterValue::Number(2.0)),
            text(&format!("{prefix}color"), color),
            text(&format!("{prefix}lineTypeRef"), DASHED),
        ]
    };

    let mut settings = vec![text("name", "Abbruch gestrichelt")];
    settings.extend(look("demolish.", "#ffcc00"));
    let filter = create(
        &mut orchestrator,
        CadAttributeKind::RenovationFilter,
        settings,
    );
    let filter = combination(CadAttributeKind::RenovationFilter, &filter);
    let state = show(&mut orchestrator, SAVED, filter);
    assert_dashed_with_pen_2(in_saved_view(&state), &plain.scenes[0], "#ffcc00");
    // Only in this view.
    assert_eq!(state.scenes, plain.scenes);

    let all = combination(CadAttributeKind::RenovationFilter, "renovation-filter-001");
    show(&mut orchestrator, SAVED, all);
    let rule = rule(&mut orchestrator, look("", "#999999"));
    let state = show(&mut orchestrator, SAVED, rule);
    assert_dashed_with_pen_2(in_saved_view(&state), &plain.scenes[0], "#999999");
    assert_eq!(state.scenes, plain.scenes);

    // Of the View, so in its floor plan and in its Saved View, and before the rule.
    let state = override_stair(&mut orchestrator, look("", "#cc0000"));
    assert_dashed_with_pen_2(in_saved_view(&state), &plain.scenes[0], "#cc0000");
    assert_dashed_with_pen_2(&state.scenes[0], &plain.scenes[0], "#cc0000");
    assert_eq!(state.all_storeys_scene, plain.all_storeys_scene);
}

#[test]
fn the_dot_is_no_hatch_and_takes_no_fill_and_the_overview_leaves_out_handrail_and_numbers() {
    let (mut orchestrator, _folder, _user_data) = project_with_stair();
    let plain = orchestrator.project_state().unwrap();
    let detailed = in_saved_view(&plain);

    let options = combination(CadAttributeKind::ModelViewOptions, OVERVIEW);
    let state = show(&mut orchestrator, SAVED, options);
    let simple = in_saved_view(&state);
    assert_eq!(simple.cut_polygons, detailed.cut_polygons);
    assert_eq!(simple.outlines, detailed.outlines);
    assert_eq!(simple.meshes, detailed.meshes);
    // The digits of 15 steps, 9 with one and 6 with two; both rails up to and beyond the break.
    assert!(
        simple
            .lines
            .iter()
            .all(|line| detailed.lines.contains(line))
    );
    let left_out = |kind: LineKind| {
        let count = |scene: &StoreyScene| scene.lines.iter().filter(|l| l.kind == kind).count();
        count(detailed) - count(simple)
    };
    assert!(left_out(LineKind::View) > 0);
    assert!(left_out(LineKind::Symbol) > 21);
    assert_eq!(left_out(LineKind::Contour), 0);
    assert_eq!(state.scenes, plain.scenes);

    let style = SavedViewSetting::Style {
        value: DisplayStyle::Wireframe,
    };
    let state = show(&mut orchestrator, SAVED, style);
    let wireframe = in_saved_view(&state);
    assert_eq!(wireframe.cut_polygons, []);
    assert_eq!(wireframe.lines, simple.lines);
    assert_eq!(wireframe.outlines, simple.outlines);
}

/// Asserts that „Umbau“ alone hides the stair: in the plan, in a selection and in the Compare Mode.
fn assert_hidden_in_the_saved_view(orchestrator: &mut Orchestrator, state: &ProjectState) {
    let none: [&str; 0] = [];
    assert_eq!(stairs(in_saved_view(state)), none);
    assert_eq!(stairs(&state.scenes[0]), [STAIR]);
    assert!(!state.all_storeys_scene.meshes.is_empty());
    for (view, found) in [(Some(SAVED), &none[..]), (None, &[STAIR][..])] {
        let hits = orchestrator.select_by_criteria(&[], Some("storey-ground"), view);
        assert_eq!(hits.unwrap(), found, "{view:?}");
        let compared = orchestrator
            .compare_scene("storey-ground", &CompareBase::LastCommit, None, view)
            .unwrap();
        let marks: Vec<_> = compared.marks.iter().map(|mark| &mark.entity_id).collect();
        assert_eq!(marks, found, "{view:?}");
    }
}

#[test]
fn a_view_hides_the_stair_by_filter_rule_and_layer_combination_from_everything_seen_in_it() {
    let (mut orchestrator, _folder, _user_data) = project_with_stair();
    let wider = [setting("width", ParameterValue::Number(1.2))];
    let changed = orchestrator.change_object_parameters(&[STAIR.to_string()], &wider);
    accepted(changed.unwrap());

    let filter = |id: &str| combination(CadAttributeKind::RenovationFilter, id);
    let state = show(&mut orchestrator, SAVED, filter(WITHOUT_DEMOLISHED));
    assert_hidden_in_the_saved_view(&mut orchestrator, &state);
    let state = show(&mut orchestrator, SAVED, filter("renovation-filter-001"));
    assert_eq!(stairs(in_saved_view(&state)), [STAIR]);

    let hide = rule(&mut orchestrator, vec![text("visibility", "hidden")]);
    let state = show(&mut orchestrator, SAVED, hide);
    assert_hidden_in_the_saved_view(&mut orchestrator, &state);
    let no_rule = SavedViewSetting::OverrideRules { ids: Vec::new() };
    let state = show(&mut orchestrator, SAVED, no_rule);
    assert_eq!(stairs(in_saved_view(&state)), [STAIR]);

    let lists = orchestrator.cad_attributes().unwrap();
    let layers = lists
        .iter()
        .find(|list| list.kind == CadAttributeKind::Layer)
        .unwrap();
    let hidden = layers.entries.iter().map(|layer| {
        vec![
            text("layerRef", &layer.id),
            switch("visible", false),
            switch("locked", false),
            switch("wireframe", false),
            setting("intersectionGroup", ParameterValue::Number(1.0)),
        ]
    });
    let nothing = vec![
        text("name", "Nichts"),
        setting("layers", ParameterValue::Rows(hidden.collect())),
    ];
    let nothing = create(
        &mut orchestrator,
        CadAttributeKind::LayerCombination,
        nothing,
    );
    let nothing = combination(CadAttributeKind::LayerCombination, &nothing);
    let state = show(&mut orchestrator, SAVED, nothing);
    assert_hidden_in_the_saved_view(&mut orchestrator, &state);
}

#[test]
fn a_view_override_hides_the_stair_in_its_view_only_and_goes_with_it() {
    let (mut orchestrator, _folder, _user_data) = project_with_stair();
    let none: [&str; 0] = [];

    let state = override_stair(&mut orchestrator, vec![text("visibility", "hidden")]);

    assert_eq!(stairs(&state.scenes[0]), none);
    assert_eq!(stairs(in_saved_view(&state)), none);
    assert!(!state.all_storeys_scene.meshes.is_empty());
    assert_eq!(state.view_overrides.len(), 1);
    // „Durchscheinen“ in the plan above goes by that plan.
    assert_eq!(stairs(&state.scenes_below[0].scene), [STAIR]);
    let filter = combination(CadAttributeKind::RenovationFilter, WITHOUT_DEMOLISHED);
    let state = show(&mut orchestrator, UPPER, filter);
    assert_eq!(stairs(&state.scenes_below[0].scene), none);

    let deleted = orchestrator.delete_objects(&[STAIR.to_string()]).unwrap();
    assert_eq!(accepted(deleted).view_overrides, []);
}

#[test]
fn a_new_stair_shows_in_the_open_saved_view_as_that_draws_it() {
    let (mut orchestrator, _folder, _user_data) = project_with_stair();
    let filter = combination(CadAttributeKind::RenovationFilter, WITHOUT_DEMOLISHED);
    show(&mut orchestrator, SAVED, filter);

    let state = create_stair(&mut orchestrator, 5.0, "new");

    let scene = in_saved_view(&state);
    assert_eq!(stairs(scene), ["stair-002"]);
    let looks = scene.appearances.as_deref().unwrap_or_default();
    assert_eq!(looks[0].color.as_deref(), Some("#ff0000"));
    assert_eq!(stairs(&state.scenes[0]), [STAIR, "stair-002"]);

    let state = create_stair(&mut orchestrator, 8.0, "demolish");
    assert_eq!(stairs(in_saved_view(&state)), ["stair-002"]);
    assert_eq!(state.scenes[0].stairs.as_ref().unwrap().len(), 3);
}

/// `orchestrator` after an order in Approval Mode whose AI proposes `change`.
fn propose(mut orchestrator: Orchestrator, change: Value) -> Orchestrator {
    let call = json!({ "name": "propose_change", "arguments": { "change": change } });
    let script = json!([{ "toolCalls": [call] }, { "text": "Vorschlag fertig." }]);
    let provider = ScriptedProvider::from_json(&script.to_string()).unwrap();
    orchestrator.add_ai_provider("fake", "Fake", Arc::new(provider));
    let orchestrator = Mutex::new(orchestrator);
    let order = AiOrder {
        max_rounds: None,
        text: "Ändere die Treppe".to_string(),
        mode: AiMode::Approval,
        provider: None,
        model: None,
    };
    let end = run_ai_order(&orchestrator, &order, &AiCancel::new());
    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    orchestrator.into_inner().unwrap()
}

/// The marks of the bodies the preview shows in `scene`, which has the lines of each too.
fn marks(scene: &StoreyScene) -> Vec<(&str, Option<AiProposed>)> {
    let bodies = scene.meshes.iter();
    let marks: Vec<_> = bodies
        .map(|mesh| (mesh.entity_id.as_str(), mesh.proposed))
        .collect();
    assert_eq!(scene.lines.is_empty(), marks.is_empty());
    marks
}

#[test]
fn the_preview_of_the_ai_marks_the_stair_in_each_view_as_that_shows_it() {
    let (mut orchestrator, _folder, _user_data) = project_with_stair();
    let without_new = combination(CadAttributeKind::RenovationFilter, "renovation-filter-003");
    show(&mut orchestrator, SAVED, without_new);

    let orchestrator = propose(
        orchestrator,
        json!({
            "type": "changeObjectParameters", "entityIds": [STAIR],
            "settings": [{ "key": "renovationStatus", "value": "new" }]
        }),
    );

    let preview = orchestrator.ai_open_set().unwrap().preview;
    assert_eq!(
        marks(&preview.scenes[0]),
        [(STAIR, Some(AiProposed::Updated))]
    );
    // The filter of this view hides what is new.
    assert_eq!(
        marks(&preview.view_scenes[0].scene),
        [(STAIR, Some(AiProposed::Hidden))]
    );
}

#[test]
fn a_view_override_the_ai_proposes_is_previewed_on_the_stair_in_the_plan_only() {
    let (orchestrator, _folder, _user_data) = project_with_stair();

    let orchestrator = propose(
        orchestrator,
        json!({
            "type": "setViewOverride", "viewId": GROUND, "entityIds": [STAIR],
            "settings": [{ "key": "lineTypeRef", "value": DASHED }]
        }),
    );

    let preview = orchestrator.ai_open_set().unwrap().preview;
    for scene in [&preview.scenes[0], &preview.view_scenes[0].scene] {
        assert_eq!(marks(scene), [(STAIR, Some(AiProposed::Updated))]);
        assert_eq!(line_types(scene, LineKind::View), [Some(DASHED)]);
        assert_eq!(line_types(scene, LineKind::Symbol), [None, Some(HIDDEN)]);
    }
    assert_eq!(preview.all_storeys_scene.meshes, []);
}
