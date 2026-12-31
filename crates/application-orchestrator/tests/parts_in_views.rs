//! What sits in a window, at any depth (ADR 0022), where a view draws its components otherwise
//! (M24), at Seam B (ADR 0001), with a fake geometry engine: a hidden window takes its promoted
//! frame (`part`) and the Freiformen in it along, whatever hides it, and brings them back; a rule
//! that hits only the `part` changes nothing of the window; and a deleted host takes the View
//! Overrides of all that sat in it along, also in an open Saved View.

use application_orchestrator::{
    CadAttributeEdit, CadAttributeKind, ChangeResult, Criterion, NewSavedView, Orchestrator,
    ParameterSetting, ParameterValue, PartPromotion, ProjectState, SavedViewSetting, SceneMesh,
    SceneMeshPart, StoreyScene,
};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, combination, fixture_project,
    orchestrator_with,
};

const GROUND: &str = "view-001";
/// The supplied Umbau-Filter „Alle“ and „Abbruch und Bestand“, which hides what is new.
const ALL_STATUSES: &str = "renovation-filter-001";
const WITHOUT_NEW: &str = "renovation-filter-003";
/// The wall and what sits in it, at any depth.
const CHAIN: [&str; 5] = [
    "freeform-001",
    "freeform-002",
    "part-001",
    "wall-001",
    "window-001",
];

/// `valid-wall-nested-subblocks`, opened: `wall-001`, existing, with the new `window-001`, in it
/// its promoted frame `part-001` and `freeform-001`, and `freeform-002` in that.
fn project() -> (Orchestrator, ProjectFixture, UserDataFolder) {
    let user_data = UserDataFolder::new();
    let folder = fixture_project("valid-wall-nested-subblocks");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(folder.path()).unwrap();
    accepted(orchestrator.promote_part(&PartPromotion {
        entity_id: "window-001".to_string(),
        part: "frame".to_string(),
    }));
    accepted(orchestrator.change_object_parameters(
        &owned(&["wall-001"]),
        &[text("renovationStatus", "existing")],
    ));
    (orchestrator, folder, user_data)
}

fn accepted<E: std::fmt::Debug>(result: Result<ChangeResult, E>) -> ProjectState {
    let result = result.unwrap();
    assert_accepted(&result);
    result.state
}

fn owned(ids: &[&str]) -> Vec<String> {
    ids.iter().map(ToString::to_string).collect()
}

fn text(key: &str, value: &str) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Text(value.to_string())),
    }
}

/// Creates a CAD Attribute; its ID.
fn create(
    orchestrator: &mut Orchestrator,
    kind: CadAttributeKind,
    settings: Vec<ParameterSetting>,
) -> String {
    accepted(orchestrator.change_cad_attributes(&[CadAttributeEdit::Create { kind, settings }]));
    let lists = orchestrator.cad_attributes().unwrap();
    let list = lists.into_iter().find(|list| list.kind == kind).unwrap();
    list.entries.last().unwrap().id.clone()
}

/// An Override-Regel that draws the components whose `field` is `value` as `look` says, shown in
/// the floor plan of the ground Storey.
fn rule(
    orchestrator: &mut Orchestrator,
    field: &str,
    value: &str,
    look: ParameterSetting,
) -> ProjectState {
    let criteria = ParameterSetting {
        key: "criteria".to_string(),
        value: Some(ParameterValue::Rows(vec![vec![
            text("field", field),
            text("operator", "is"),
            text("value", value),
        ]])),
    };
    let set = create(
        orchestrator,
        CadAttributeKind::CriteriaSet,
        vec![text("name", value), criteria],
    );
    let rule = create(
        orchestrator,
        CadAttributeKind::OverrideRule,
        vec![text("name", value), text("criteriaSetRef", &set), look],
    );
    draw(
        orchestrator,
        SavedViewSetting::OverrideRules { ids: vec![rule] },
    )
}

/// Shows the floor plan of the ground Storey with `setting`.
fn draw(orchestrator: &mut Orchestrator, setting: SavedViewSetting) -> ProjectState {
    orchestrator.change_saved_view(GROUND, &[setting]).unwrap()
}

/// What a selection may take in the floor plan of the ground Storey, sorted.
fn in_plan(orchestrator: &Orchestrator) -> Vec<String> {
    selectable(orchestrator, Some("storey-ground"), None)
}

/// What a selection may take in 3D, sorted.
fn in_3d(orchestrator: &Orchestrator) -> Vec<String> {
    selectable(orchestrator, None, None)
}

fn selectable(
    orchestrator: &Orchestrator,
    storey: Option<&str>,
    saved_view: Option<&str>,
) -> Vec<String> {
    let none: [Criterion; 0] = [];
    let mut ids = orchestrator
        .select_by_criteria(&none, storey, saved_view)
        .unwrap();
    ids.sort_unstable();
    ids
}

/// The `parts` of the mesh of `window-001` among `meshes`; `None` without the mesh.
fn frame(meshes: &[SceneMesh]) -> Option<&[SceneMeshPart]> {
    meshes
        .iter()
        .find(|mesh| mesh.entity_id == "window-001")
        .map(|mesh| mesh.parts.as_deref().unwrap_or_default())
}

/// The Mesh Key of `wall-001` among `meshes`.
fn wall_key(meshes: &[SceneMesh]) -> &str {
    let wall = meshes.iter().find(|mesh| mesh.entity_id == "wall-001");
    &wall.unwrap().mesh_key
}

fn has_lines(scene: &StoreyScene, id: &str) -> bool {
    scene.lines.iter().any(|line| line.entity_id == id)
}

#[test]
fn the_filter_hides_a_window_with_all_that_sits_in_it_and_brings_it_back_with_its_part() {
    let (mut orchestrator, _folder, _user_data) = project();
    let all = orchestrator.project_state().unwrap();
    assert_eq!(in_3d(&orchestrator), CHAIN);
    let parts = frame(&all.all_storeys_scene.meshes).unwrap();
    assert_eq!(parts.len(), 1);
    assert_eq!(parts[0].entity_id, "part-001");

    let filtered = orchestrator.choose_renovation_filter(WITHOUT_NEW).unwrap();
    let hidden = &filtered.all_storeys_scene.meshes;
    assert_eq!(frame(hidden), None);
    assert_eq!(in_3d(&orchestrator), ["wall-001"]);
    // The wall is whole there and has a key of its own (#655).
    assert_ne!(wall_key(hidden), wall_key(&all.all_storeys_scene.meshes));
    // The floor plan has its own filter.
    assert_eq!(in_plan(&orchestrator), CHAIN);

    let again = orchestrator.choose_renovation_filter(ALL_STATUSES).unwrap();
    assert_eq!(again.all_storeys_scene.meshes, all.all_storeys_scene.meshes);
    assert_eq!(in_3d(&orchestrator), CHAIN);
}

#[test]
fn a_closed_wall_gets_another_mesh_once_a_detail_of_its_window_is_taken_back() {
    let (mut orchestrator, _folder, _user_data) = project();
    let closed = orchestrator.choose_renovation_filter(WITHOUT_NEW).unwrap();
    let back = accepted(orchestrator.demote_part("part-001"));

    // The records of what sits in the wall are in its cache key (#640), also in the closed one.
    assert_ne!(
        wall_key(&back.all_storeys_scene.meshes),
        wall_key(&closed.all_storeys_scene.meshes)
    );
    let all = orchestrator.choose_renovation_filter(ALL_STATUSES).unwrap();
    assert_eq!(frame(&all.all_storeys_scene.meshes), Some(&[][..]));
}

#[test]
fn a_view_override_or_a_rule_on_the_window_hides_all_that_sits_in_it_in_the_plan_only() {
    let (mut orchestrator, _folder, _user_data) = project();
    let hidden = vec![text("visibility", "hidden")];
    let state = accepted(orchestrator.set_view_override(GROUND, &owned(&["window-001"]), hidden));
    assert_eq!(frame(&state.scenes[0].meshes), None);
    assert_eq!(in_plan(&orchestrator), ["wall-001"]);
    assert_eq!(in_3d(&orchestrator), CHAIN);
    let shown = frame(&state.all_storeys_scene.meshes).unwrap();
    assert_eq!(shown[0].entity_id, "part-001");
    let state = accepted(orchestrator.reset_view_overrides(GROUND, &owned(&["window-001"])));
    assert_eq!(frame(&state.scenes[0].meshes), Some(shown));
    assert_eq!(in_plan(&orchestrator), CHAIN);

    rule(
        &mut orchestrator,
        "id",
        "window-001",
        text("visibility", "hidden"),
    );
    assert_eq!(in_plan(&orchestrator), ["wall-001"]);
    draw(
        &mut orchestrator,
        SavedViewSetting::OverrideRules { ids: Vec::new() },
    );
    assert_eq!(in_plan(&orchestrator), CHAIN);
}

#[test]
fn a_rule_that_shows_a_filtered_window_shows_its_part_too() {
    let (mut orchestrator, _folder, _user_data) = project();
    draw(
        &mut orchestrator,
        combination(CadAttributeKind::RenovationFilter, WITHOUT_NEW),
    );
    assert_eq!(in_plan(&orchestrator), ["wall-001"]);

    let state = rule(
        &mut orchestrator,
        "id",
        "window-001",
        text("visibility", "visible"),
    );

    // The part has the status of its window, not one the filter could hide by itself; the
    // Freiformen in the window are new themselves.
    assert!(frame(&state.scenes[0].meshes).is_some());
    assert_eq!(
        in_plan(&orchestrator),
        ["part-001", "wall-001", "window-001"]
    );
}

#[test]
fn a_hidden_layer_hides_the_part_of_its_window() {
    let (mut orchestrator, _folder, _user_data) = project();
    let off = ParameterSetting {
        key: "visible".to_string(),
        value: Some(ParameterValue::Switch(false)),
    };
    let layer = create(
        &mut orchestrator,
        CadAttributeKind::Layer,
        vec![text("name", "Fenster"), off],
    );
    let state = accepted(
        orchestrator.change_object_parameters(&owned(&["window-001"]), &[text("layerRef", &layer)]),
    );

    assert_eq!(frame(&state.all_storeys_scene.meshes), None);
    // A Freiform always has its own Layer (ADR 0022).
    let left = ["freeform-001", "freeform-002", "wall-001"];
    assert_eq!(in_3d(&orchestrator), left);
    assert_eq!(in_plan(&orchestrator), left);
}

#[test]
fn a_rule_that_hits_only_a_part_leaves_the_drawing_of_its_window_alone() {
    let (mut orchestrator, _folder, _user_data) = project();
    let plain = orchestrator.project_state().unwrap().scenes[0].clone();
    assert!(has_lines(&plain, "window-001"));

    // A plan draws a window as a whole, so there is nothing of the frame alone to colour.
    let coloured = rule(&mut orchestrator, "part", "frame", text("color", "#cc0000"));
    assert_eq!(coloured.scenes[0].appearances, plain.appearances);
    assert_eq!(coloured.scenes[0].lines, plain.lines);

    // Hidden, the detail is no longer selected there, and the window stays as it is.
    let hidden = rule(
        &mut orchestrator,
        "part",
        "frame",
        text("visibility", "hidden"),
    );
    assert_eq!(hidden.scenes[0].lines, plain.lines);
    assert_eq!(
        in_plan(&orchestrator),
        ["freeform-001", "freeform-002", "wall-001", "window-001"]
    );

    // By their Block all of them go.
    let block = rule(
        &mut orchestrator,
        "block",
        "wall-001",
        text("visibility", "hidden"),
    );
    assert!(!has_lines(&block.scenes[0], "window-001"));
    assert_eq!(in_plan(&orchestrator), Vec::<String>::new());
}

#[test]
fn a_deleted_host_takes_the_overrides_of_all_that_sat_in_it_out_of_an_open_saved_view() {
    let (mut orchestrator, _folder, _user_data) = project();
    let new = NewSavedView {
        view_id: GROUND.to_string(),
        name: "Umbau".to_string(),
        scale: 50.0,
        region: None,
        combinations: Vec::new(),
        override_rules: Vec::new(),
        own_of: None,
        display_style: Default::default(),
    };
    let state = accepted(orchestrator.create_saved_view(&new));
    let saved_view = state.saved_views[0].id.clone();
    orchestrator.open_saved_view(&saved_view).unwrap();
    // The Storey of a component is that of its topmost Block, at any depth.
    let red = vec![text("color", "#cc0000")];
    let before = accepted(orchestrator.set_view_override(GROUND, &owned(&CHAIN), red));
    assert_eq!(before.view_overrides.len(), CHAIN.len());
    assert_eq!(selectable(&orchestrator, None, Some(&saved_view)), CHAIN);

    let after = accepted(orchestrator.delete_objects(&owned(&["window-001"])));
    let left: Vec<_> = after
        .view_overrides
        .iter()
        .map(|item| item.entity_id.as_deref())
        .collect();
    assert_eq!(left, [Some("wall-001")]);
    let scene = &after.view_scenes[0].scene;
    assert_eq!(frame(&scene.meshes), None);
    assert!(!has_lines(scene, "window-001"));
    assert_eq!(
        selectable(&orchestrator, None, Some(&saved_view)),
        ["wall-001"]
    );
    let messages: Vec<_> = after
        .diagnostics
        .iter()
        .map(|found| &found.message)
        .collect();
    assert!(messages.is_empty(), "{messages:?}");

    let undone = accepted(orchestrator.undo());
    assert_eq!(undone.view_overrides, before.view_overrides);
    let part = frame(&undone.view_scenes[0].scene.meshes).unwrap();
    assert_eq!(part[0].entity_id, "part-001");
}
