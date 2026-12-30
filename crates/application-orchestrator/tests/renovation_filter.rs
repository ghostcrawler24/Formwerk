//! The Umbau-Filter of the floor plan (#326), at Seam B (ADR 0001), with a fake geometry
//! engine: with „Neu und Bestand“ the scenes hold no component under demolition, with
//! „Abbruch und Bestand“ no new one, in 2D and in 3D; a component without the field is new.
//! Every floor plan has its own like its Pen Set, and 3D has that of the session (#593); chosen,
//! it writes nothing and is no Undo Step, and it is independent of the Layers. What it hides no
//! selection takes.

use application_orchestrator::{
    CadAttributeEdit, CadAttributeKind, Criterion, NewSlab, NewWall, Orchestrator, OutlinePoint,
    ParameterSetting, ParameterValue, ProjectState,
};
use serde_json::json;

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, combination, orchestrator_with,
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
