//! The CAD Attributes of the open project and „Attribute ändern“, at Seam B (ADR 0001): the
//! orchestrator hands each kind on with the kernel's parameter list, the values of its
//! entries and how often each is used, keeps an accepted change as the Undo Step „Attribute
//! ändern“, and leaves the components on a hidden Layer out of the scene.

use application_orchestrator::{
    CadAttributeEdit, CadAttributeKind, ChangeStatus, ObjectParameter, OrchestratorError,
    ParameterKind, ParameterSetting, ParameterValue,
};

mod support;
use support::{FakeEngine, UserDataFolder, orchestrator_with};

fn set(key: &str, value: ParameterValue) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(value),
    }
}

/// The files of the project folder without the repository.
fn project_files(folder: &std::path::Path) -> Vec<(String, Vec<u8>)> {
    support::folder_contents(folder)
        .into_iter()
        .filter(|(path, _)| !path.starts_with(".git/"))
        .collect()
}

#[test]
fn the_layers_come_with_their_parameter_list_values_and_usages() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    assert_eq!(
        orchestrator.cad_attributes(),
        Err(OrchestratorError::NoOpenProject)
    );
    orchestrator.open_project(project.path()).unwrap();

    let attributes = orchestrator.cad_attributes().unwrap();

    let layers = attributes
        .iter()
        .find(|list| list.kind == CadAttributeKind::Layer)
        .unwrap();
    assert_eq!(
        layers
            .parameters
            .iter()
            .map(|parameter| (parameter.key.as_str(), parameter.kind))
            .collect::<Vec<_>>(),
        [
            ("name", ParameterKind::Text),
            ("visible", ParameterKind::Switch),
            ("wireframe", ParameterKind::Switch),
            ("intersectionGroup", ParameterKind::Integer),
            ("locked", ParameterKind::Switch),
            ("folder", ParameterKind::Text),
        ]
    );
    assert_eq!(layers.entries.len(), 1);
    let wand = &layers.entries[0];
    assert_eq!(wand.id, "layer-001");
    assert_eq!(wand.name, "Wand");
    assert_eq!(wand.usages, 3, "the three walls of the fixture are on it");
    assert!(wand.values.contains(&ObjectParameter {
        key: "visible".to_string(),
        value: Some(ParameterValue::Switch(true)),
        varied: false,
        origin: None,
    }));
    assert!(layers.new_values.contains(&ObjectParameter {
        key: "name".to_string(),
        value: Some(ParameterValue::Text("Neuer Layer".to_string())),
        varied: false,
        origin: None,
    }));
    // The fixture's Layer has no `locked`: open, like a new one (#171).
    let open = ObjectParameter {
        key: "locked".to_string(),
        value: Some(ParameterValue::Switch(false)),
        varied: false,
        origin: None,
    };
    assert!(wand.values.contains(&open));
    assert!(layers.new_values.contains(&open));
}

#[test]
fn hiding_a_layer_is_one_undo_step_its_walls_leave_the_scene_and_rueckgaengig_restores() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();
    assert!(opened.scenes.iter().any(|scene| !scene.meshes.is_empty()));
    let files_before = project_files(project.path());

    let changed = orchestrator
        .change_cad_attributes(&[
            CadAttributeEdit::Change {
                id: "layer-001".to_string(),
                settings: vec![set("visible", ParameterValue::Switch(false))],
            },
            CadAttributeEdit::Create {
                kind: CadAttributeKind::Layer,
                settings: vec![
                    set("name", ParameterValue::Text("Möbel".to_string())),
                    set("visible", ParameterValue::Switch(true)),
                ],
            },
        ])
        .unwrap();

    assert_eq!(
        changed.status,
        ChangeStatus::Accepted,
        "{:?}",
        changed.message
    );
    assert_eq!(changed.state.undo.as_deref(), Some("Attribute ändern"));
    for scene in &changed.state.scenes {
        assert!(scene.meshes.is_empty(), "{}", scene.storey_id);
        assert!(scene.walls.is_empty(), "{}", scene.storey_id);
        assert!(scene.outlines.is_empty(), "{}", scene.storey_id);
    }
    assert!(changed.state.all_storeys_scene.meshes.is_empty());
    let layers = orchestrator.cad_attributes().unwrap();
    let names: Vec<&str> = layers
        .iter()
        .find(|list| list.kind == CadAttributeKind::Layer)
        .unwrap()
        .entries
        .iter()
        .map(|entry| entry.name.as_str())
        .collect();
    assert_eq!(names, ["Wand", "Möbel"]);

    let undone = orchestrator.undo().unwrap();

    assert_eq!(undone.status, ChangeStatus::Accepted);
    assert_eq!(undone.state.scenes, opened.scenes);
    let after_undo = project_files(project.path());
    // id-counters.json keeps its counter, so no ID comes back; everything else is as before.
    assert_eq!(
        after_undo
            .iter()
            .filter(|(path, _)| path != "id-counters.json")
            .collect::<Vec<_>>(),
        files_before
            .iter()
            .filter(|(path, _)| path != "id-counters.json")
            .collect::<Vec<_>>()
    );
}

#[test]
fn deleting_a_layer_in_use_is_blocked_with_the_kernels_errors_and_is_no_undo_step() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();

    let blocked = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Delete {
            id: "layer-001".to_string(),
        }])
        .unwrap();

    assert_eq!(blocked.status, ChangeStatus::Blocked);
    assert!(
        blocked
            .message
            .as_deref()
            .unwrap()
            .starts_with("Die Attribute wurden nicht geändert: 3D Object wall-001 layerRef references missing Layer layer-001"),
        "{:?}",
        blocked.message
    );
    assert_eq!(blocked.state, opened);
}

#[test]
fn the_layers_of_an_assembly_come_as_rows_of_a_table_with_its_columns() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-thickness-rules");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();

    let attributes = orchestrator.cad_attributes().unwrap();

    let assemblies = attributes
        .iter()
        .find(|list| list.kind == CadAttributeKind::Assembly)
        .unwrap();
    let layers = &assemblies.parameters[1];
    assert_eq!(
        (layers.key.as_str(), layers.kind),
        ("layers", ParameterKind::Table)
    );
    assert_eq!(
        layers
            .columns
            .iter()
            .map(|column| (column.key.as_str(), column.kind))
            .collect::<Vec<_>>(),
        [
            ("materialRef", ParameterKind::CadAttribute),
            ("thickness", ParameterKind::Length),
            ("kind", ParameterKind::Choice),
            // The boundary and end lines of the layer (#180).
            ("boundaryPen", ParameterKind::Pen),
            ("boundaryLineTypeRef", ParameterKind::CadAttribute),
            ("endPen", ParameterKind::Pen),
            ("endLineTypeRef", ParameterKind::CadAttribute),
            // The orientation of its cut hatch (#195).
            ("hatchOrientation", ParameterKind::Choice)
        ]
    );
    assert_eq!(
        layers.columns[2]
            .options
            .iter()
            .map(|option| (option.value.as_str(), option.label.as_str()))
            .collect::<Vec<_>>(),
        [
            ("core", "Kern"),
            ("other", "andere Schicht"),
            ("finish", "Endbearbeitung")
        ],
        "the Schichtart of a layer (#179)"
    );
    assert_eq!(
        layers.columns[0]
            .options
            .iter()
            .map(|option| option.value.as_str())
            .collect::<Vec<_>>(),
        [
            "material-concrete",
            "material-white-plaster",
            "material-001"
        ],
        "the Building Materials of the project to choose from, with „Allgemein“ (#214) that opening added"
    );
    let Some(ParameterValue::Rows(rows)) = &assemblies.entries[0].values[1].value else {
        panic!("{:?}", assemblies.entries[0].values);
    };
    assert_eq!(rows.len(), 3);
    assert_eq!(
        rows[1][0].value,
        Some(ParameterValue::Text("material-concrete".to_string()))
    );
}

#[test]
fn a_changed_building_material_builds_only_its_walls_again_in_one_undo_step() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-thickness-rules");
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    let built_before = engine.built_walls().len();

    let changed = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Change {
            id: "material-concrete".to_string(),
            settings: vec![
                set(
                    "cutHatchRef",
                    ParameterValue::Text("hatch-solid".to_string()),
                ),
                set("priority", ParameterValue::Number(950.0)),
            ],
        }])
        .unwrap();

    assert_eq!(
        changed.status,
        ChangeStatus::Accepted,
        "{:?}",
        changed.message
    );
    assert_eq!(changed.state.undo.as_deref(), Some("Attribute ändern"));
    assert_eq!(
        engine.built_walls()[built_before..],
        [
            "wall-assembly-001",
            "wall-assembly-001",
            "wall-assembly-001",
            "slab-assembly-001",
            "slab-direct-001"
        ],
        "only the wall whose Assembly has concrete, one solid per layer, and the two slabs with concrete (#303)"
    );
    let concrete_layer = changed.state.scenes[0]
        .cut_polygons
        .iter()
        .find(|polygon| polygon.entity_id == "wall-assembly-001" && polygon.layers == [1])
        .unwrap();
    assert_eq!(concrete_layer.hatch_pattern_id, "hatch-solid");
}

#[test]
fn a_changed_pen_or_hatch_pattern_changes_the_floor_plan_without_the_engine() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-thickness-rules");
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    let built_before = engine.built_walls().len();
    // All 255 pens, pen 1 red and 0.5 mm wide.
    let attributes = orchestrator.cad_attributes().unwrap();
    let Some(ParameterValue::Rows(mut pens)) = attributes
        .iter()
        .find(|list| list.kind == CadAttributeKind::PenSet)
        .and_then(|list| {
            list.entries[0]
                .values
                .iter()
                .find(|value| value.key == "pens")
        })
        .and_then(|value| value.value.clone())
    else {
        panic!("the Pen Set has pens");
    };
    pens[0] = vec![
        set("number", ParameterValue::Number(1.0)),
        set("color", ParameterValue::Text("#ff0000".to_string())),
        set("width", ParameterValue::Number(0.5)),
    ];

    let changed = orchestrator
        .change_cad_attributes(&[
            CadAttributeEdit::Change {
                id: "pen-set-001".to_string(),
                settings: vec![set("pens", ParameterValue::Rows(pens))],
            },
            CadAttributeEdit::Change {
                id: "hatch-diagonal".to_string(),
                settings: vec![set("opacity", ParameterValue::Number(50.0))],
            },
        ])
        .unwrap();

    assert_eq!(
        changed.status,
        ChangeStatus::Accepted,
        "{:?}",
        changed.message
    );
    assert_eq!(engine.built_walls().len(), built_before, "no mesh changes");
    let scene = &changed.state.scenes[0];
    assert_eq!(scene.pens[0].color, "#ff0000");
    assert_eq!(scene.pens[0].width, 0.5);
    let diagonal = scene
        .hatch_patterns
        .iter()
        .find(|pattern| pattern.id == "hatch-diagonal")
        .unwrap();
    assert_eq!(diagonal.opacity, 50.0);
}

#[test]
fn a_new_pen_set_starts_from_one_of_the_supplied_ones() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-thickness-rules");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    let attributes = orchestrator.cad_attributes().unwrap();
    let pen_sets = attributes
        .iter()
        .find(|list| list.kind == CadAttributeKind::PenSet)
        .unwrap();
    assert_eq!(
        pen_sets
            .supplied
            .iter()
            .map(|supplied| supplied.name.as_str())
            .collect::<Vec<_>>(),
        ["Standard", "Graustufen", "Entwurf", "Umbau"]
    );
    assert!(
        attributes
            .iter()
            // The Surfaces bring the Oberflächen-Katalog (#189).
            .filter(|list| !matches!(
                list.kind,
                CadAttributeKind::PenSet | CadAttributeKind::Surface
            ))
            .all(|list| list.supplied.is_empty())
    );
    let settings = pen_sets.supplied[1]
        .values
        .iter()
        .map(|value| ParameterSetting {
            key: value.key.clone(),
            value: value.value.clone(),
        })
        .collect();

    let created = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Create {
            kind: CadAttributeKind::PenSet,
            settings,
        }])
        .unwrap();

    assert_eq!(
        created.status,
        ChangeStatus::Accepted,
        "{:?}",
        created.message
    );
    let attributes = orchestrator.cad_attributes().unwrap();
    let new = attributes
        .iter()
        .find(|list| list.kind == CadAttributeKind::PenSet)
        .and_then(|list| list.entries.last())
        .unwrap();
    assert_eq!(new.name, "Graustufen");
    let Some(ParameterValue::Rows(pens)) = new
        .values
        .iter()
        .find(|value| value.key == "pens")
        .and_then(|value| value.value.clone())
    else {
        panic!("a Pen Set has pens: {:?}", new.values);
    };
    assert_eq!(pens.len(), 255);
    let grey = |pen: &Vec<ParameterSetting>| match pen
        .iter()
        .find(|cell| cell.key == "color")
        .and_then(|cell| cell.value.clone())
    {
        Some(ParameterValue::Text(color)) => {
            color[1..3] == color[3..5] && color[3..5] == color[5..7]
        }
        _ => false,
    };
    assert!(pens.iter().all(grey), "{pens:?}");
}

#[test]
fn a_pen_number_used_twice_is_blocked_with_the_kernels_message() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-thickness-rules");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();
    let pen = |number: f64| {
        vec![
            set("number", ParameterValue::Number(number)),
            set("color", ParameterValue::Text("#000000".to_string())),
            set("width", ParameterValue::Number(0.25)),
        ]
    };

    let blocked = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Change {
            id: "pen-set-001".to_string(),
            settings: vec![set(
                "pens",
                ParameterValue::Rows(vec![pen(1.0), pen(1.0), pen(9.0)]),
            )],
        }])
        .unwrap();

    assert_eq!(blocked.status, ChangeStatus::Blocked);
    assert!(
        blocked.message.as_deref().unwrap().starts_with(
            "Die Attribute wurden nicht geändert: Pen Set pen-set-001 pen number 1 is used twice"
        ),
        "{:?}",
        blocked.message
    );
    assert_eq!(blocked.state, opened);
}
