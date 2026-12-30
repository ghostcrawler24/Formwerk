//! The Pen Set of the floor plan of a Storey, at Seam B (ADR 0001), with a fake geometry
//! engine: its scene holds the pens of the Pen Set its View is shown with, of the first one
//! without a choice. The choice holds for the session: it writes nothing and is no Undo Step
//! (#185). A Saved View keeps its Pen Set (#583, `view_scenes.rs`).

use application_orchestrator::{
    CadAttributeEdit, CadAttributeKind, ChangeStatus, NewWall, OrchestratorError, ParameterSetting,
    ParameterValue, ProjectCadAttribute, SavedViewSetting, SceneAppearance, ScenePen, StoreyEntry,
    StoreyScene,
};

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, orchestrator_with, pen_set};

/// A wall of 4 m along x on the ground Storey of a new project.
fn wall() -> NewWall {
    NewWall {
        base_storey: "storey-ground".to_string(),
        start: [0.0, 0.0],
        end: [4.0, 0.0],
        parameters: vec![
            ParameterSetting::number("height", 2.8),
            ParameterSetting::number("thickness", 0.24),
        ],
        connections: Default::default(),
    }
}

fn pen(number: u32, color: &str, width: f64) -> ScenePen {
    ScenePen {
        number,
        color: color.to_string(),
        width,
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
fn the_floor_plan_is_drawn_with_the_pens_of_the_chosen_pen_set_and_without_a_choice_of_the_first() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    assert_eq!(
        orchestrator.change_saved_view("view-001", &[pen_set("pen-set-003")]),
        Err(OrchestratorError::NoOpenProject)
    );
    orchestrator.create_project(folder.path()).unwrap();
    let created = orchestrator.create_wall(&wall()).unwrap().state;
    // The four supplied Pen Sets of a new project, in their order.
    assert_eq!(
        created.pen_sets,
        [
            ProjectCadAttribute {
                id: "pen-set-001".to_string(),
                name: "Standard".to_string(),
            },
            ProjectCadAttribute {
                id: "pen-set-002".to_string(),
                name: "Graustufen".to_string(),
            },
            ProjectCadAttribute {
                id: "pen-set-003".to_string(),
                name: "Entwurf".to_string(),
            },
            ProjectCadAttribute {
                id: "pen-set-004".to_string(),
                name: "Umbau".to_string(),
            },
        ]
    );
    let standard = created.scenes[0].clone();
    assert_eq!(standard.pen_set_id.as_deref(), Some("pen-set-001"));
    assert_eq!(
        standard.pens,
        [pen(1, "#000000", 0.13), pen(9, "#ffffff", 0.1)]
    );
    let files = project_files(folder.path());
    let built = engine.built_walls().len();

    let chosen = orchestrator
        .change_saved_view("view-001", &[pen_set("pen-set-003")])
        .unwrap();

    // Pen 1 of „Entwurf“; nothing else of the scene changes.
    let draft = &chosen.scenes[0];
    assert_eq!(draft.pen_set_id.as_deref(), Some("pen-set-003"));
    assert_eq!(
        draft.pens,
        [pen(1, "#1d4ed8", 0.13), pen(9, "#ffffff", 0.1)]
    );
    assert_eq!(
        StoreyScene {
            pens: standard.pens.clone(),
            pen_set_id: standard.pen_set_id.clone(),
            ..draft.clone()
        },
        standard
    );
    // For the session only: no file written, no Undo Step, no wall built again.
    assert_eq!(project_files(folder.path()), files);
    assert_eq!(chosen.undo_steps, created.undo_steps);
    assert_eq!(engine.built_walls().len(), built);
    assert_eq!(orchestrator.project_state().unwrap(), chosen);

    // Without a choice: the first. A Pen Set the project does not have changes nothing.
    let first = orchestrator.reset_saved_view("view-001").unwrap();
    assert_eq!(first.scenes[0], standard);
    let unknown = orchestrator
        .change_saved_view("view-001", &[pen_set("pen-set-999")])
        .unwrap_err();
    assert_eq!(
        unknown.to_string(),
        "invalid change: pen-set-999 is no Pen Set"
    );
    // Its scale is up to its tab, and it cannot be saved.
    let scale = orchestrator
        .change_saved_view("view-001", &[SavedViewSetting::Scale { value: 50.0 }])
        .unwrap_err();
    let saved = orchestrator.save_saved_view("view-001").unwrap_err();
    assert_eq!(
        [scale.to_string(), saved.to_string()],
        ["invalid change: view-001 is no Saved View"; 2]
    );
    assert_eq!(orchestrator.project_state().unwrap(), first);
}

#[test]
fn the_chosen_pen_set_holds_for_its_storey_through_changes_and_a_changed_pen_shows_without_the_engine()
 {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    let storey = |id: Option<&str>, name: &str, elevation: f64| StoreyEntry {
        id: id.map(str::to_string),
        name: name.to_string(),
        elevation,
        height: 3.0,
    };
    let storeys = orchestrator
        .change_storeys(&[
            storey(Some("storey-ground"), "Erdgeschoss", 0.0),
            storey(None, "Obergeschoss", 3.0),
        ])
        .unwrap();
    assert_eq!(
        storeys.status,
        ChangeStatus::Accepted,
        "{:?}",
        storeys.message
    );
    orchestrator.create_wall(&wall()).unwrap();
    orchestrator
        .change_saved_view("view-001", &[pen_set("pen-set-003")])
        .unwrap();
    let built = engine.built_walls().len();

    // Pen 1 of „Entwurf“ red and 0.5 mm wide.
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
    let changed = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Change {
            id: "pen-set-003".to_string(),
            settings: vec![ParameterSetting {
                key: "pens".to_string(),
                value: Some(ParameterValue::Rows(pens)),
            }],
        }])
        .unwrap();

    assert_eq!(
        changed.status,
        ChangeStatus::Accepted,
        "{:?}",
        changed.message
    );
    let [ground, upper] = &changed.state.scenes[..] else {
        panic!("two Storeys: {:?}", changed.state.scenes);
    };
    assert_eq!(ground.pen_set_id.as_deref(), Some("pen-set-003"));
    assert_eq!(
        ground.pens,
        [pen(1, "#ff0000", 0.5), pen(9, "#ffffff", 0.1)]
    );
    assert_eq!(engine.built_walls().len(), built, "no mesh changes");
    // The other Storey keeps the first Pen Set.
    assert_eq!(upper.pen_set_id.as_deref(), Some("pen-set-001"));

    // Rückgängig is a change too: the choice stays.
    let undone = orchestrator.undo().unwrap();
    assert_eq!(
        undone.state.scenes[0].pen_set_id.as_deref(),
        Some("pen-set-003")
    );
    assert_eq!(
        undone.state.scenes[0].pens,
        [pen(1, "#1d4ed8", 0.13), pen(9, "#ffffff", 0.1)]
    );
}

#[test]
fn a_project_opened_anew_draws_with_the_first_pen_set_again() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    orchestrator.create_wall(&wall()).unwrap();
    orchestrator
        .change_saved_view("view-001", &[pen_set("pen-set-003")])
        .unwrap();

    let opened = orchestrator.open_project(folder.path()).unwrap();

    assert_eq!(opened.scenes[0].pen_set_id.as_deref(), Some("pen-set-001"));
    assert_eq!(
        opened.scenes[0].pens,
        [pen(1, "#000000", 0.13), pen(9, "#ffffff", 0.1)]
    );
}

/// A wall of 4 m along x at the height `y` with the Renovation Status `status`, none for `None`.
fn wall_with_status(y: f64, status: Option<&str>) -> NewWall {
    let mut wall = wall();
    wall.start[1] = y;
    wall.end[1] = y;
    if let Some(status) = status {
        wall.parameters.push(ParameterSetting {
            key: "renovationStatus".to_string(),
            value: Some(ParameterValue::Text(status.to_string())),
        });
    }
    wall
}

fn color(entity_id: &str, color: &str) -> SceneAppearance {
    SceneAppearance {
        entity_id: entity_id.to_string(),
        color: Some(color.to_string()),
        fill: None,
    }
}

#[test]
fn the_pen_set_umbau_colours_the_floor_plan_by_the_renovation_status_and_keeps_the_pens() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    // No status is new, so is the default; one of each other status.
    orchestrator
        .create_wall(&wall_with_status(0.0, None))
        .unwrap();
    orchestrator
        .create_wall(&wall_with_status(1.0, Some("demolish")))
        .unwrap();
    orchestrator
        .create_wall(&wall_with_status(2.0, Some("existing")))
        .unwrap();
    // „Alle“ without its colours (#587), so that only the Pen Set says them.
    let without_colours = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Change {
            id: "renovation-filter-001".to_string(),
            settings: ["existing.color", "demolish.color", "new.color"]
                .map(|key| ParameterSetting {
                    key: key.to_string(),
                    value: None,
                })
                .to_vec(),
        }])
        .unwrap();
    assert_eq!(without_colours.status, ChangeStatus::Accepted);
    let standard = without_colours.state.scenes[0].clone();
    // The other Pen Sets draw by their pens.
    assert_eq!(standard.appearances, None);
    let built = engine.built_walls().len();

    let chosen = orchestrator
        .change_saved_view("view-001", &[pen_set("pen-set-004")])
        .unwrap();

    // Red new, yellow demolish, black existing, each component by its status.
    let umbau = &chosen.scenes[0];
    assert_eq!(umbau.pen_set_id.as_deref(), Some("pen-set-004"));
    assert_eq!(
        umbau.appearances,
        Some(vec![
            color("wall-001", "#ff0000"),
            color("wall-002", "#ffcc00"),
            color("wall-003", "#000000"),
        ])
    );
    // Widths and Line Types stay those of the pens, 3D stays as it is.
    assert_eq!(umbau.pens, standard.pens);
    assert_eq!(umbau.lines, standard.lines);
    assert_eq!(umbau.meshes, standard.meshes);
    assert_eq!(engine.built_walls().len(), built);

    // Another Pen Set again draws by its pens.
    let back = orchestrator
        .change_saved_view("view-001", &[pen_set("pen-set-001")])
        .unwrap();
    assert_eq!(back.scenes[0], standard);
}
