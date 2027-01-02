//! Fenster- und Türtypen (#344) at Seam B (ADR 0001): the Werkzeug-Voreinstellungen of the
//! tool *Fenster* with a type, a type the project lacks falling back with a notice, and the
//! scene built again after a change to the type.

use application_orchestrator::{
    CadAttributeEdit, CadAttributeKind, NewWindow, OpeningAnchor, Orchestrator, ParameterSetting,
    ParameterValue, ProjectState, SceneMesh, StoreyScene, WallSide,
};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, geometry_of, orchestrator_with,
    wall_from,
};

fn set(key: &str, value: Option<ParameterValue>) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value,
    }
}

fn text(value: &str) -> Option<ParameterValue> {
    Some(ParameterValue::Text(value.to_string()))
}

fn number(value: f64) -> Option<ParameterValue> {
    Some(ParameterValue::Number(value))
}

fn ground(state: &ProjectState) -> &StoreyScene {
    state
        .scenes
        .iter()
        .find(|scene| scene.storey_id == "storey-ground")
        .expect("the ground Storey has a scene")
}

/// The meshes of the ground Storey of `entity_id`.
fn meshes_of<'s>(state: &'s ProjectState, entity_id: &str) -> Vec<&'s SceneMesh> {
    ground(state)
        .meshes
        .iter()
        .filter(|mesh| mesh.entity_id == entity_id)
        .collect()
}

/// A new project with `wall-001` from (0, 0) to (4, 0) and the Window Type `window-type-004`
/// „F04“ with a frame 9 cm deep.
fn project(orchestrator: &mut Orchestrator) -> ProjectFixture {
    let folder = ProjectFixture::empty_folder("Musterhaus");
    orchestrator.create_project(folder.path()).unwrap();
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
            .unwrap(),
    );
    assert_accepted(
        &orchestrator
            .change_cad_attributes(&[CadAttributeEdit::Create {
                kind: CadAttributeKind::WindowType,
                settings: vec![
                    set("name", text("Holz-Metall")),
                    set("frame.depth", number(0.09)),
                ],
            }])
            .unwrap(),
    );
    folder
}

/// The window centred 2 m along `wall-001` with `parameters`.
fn window(parameters: Vec<ParameterSetting>) -> NewWindow {
    NewWindow {
        host_ref: "wall-001".to_string(),
        distance: 2.0,
        anchor: OpeningAnchor::Center,
        exterior_side: WallSide::Left,
        parameters,
    }
}

/// The record of `window-001` in `folder`.
fn window_record(folder: &ProjectFixture) -> serde_json::Value {
    serde_json::from_str(
        &std::fs::read_to_string(folder.path().join("objects/wall-001/window-001.json")).unwrap(),
    )
    .unwrap()
}

#[test]
fn the_window_offers_the_types_of_the_project_by_code_and_name() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let _folder = project(&mut orchestrator);

    let list = orchestrator.parameter_list("window").unwrap();

    let type_ref = list
        .iter()
        .find(|parameter| parameter.key == "typeRef")
        .expect("the window has a type");
    assert_eq!(type_ref.attribute_kind, Some(CadAttributeKind::WindowType));
    assert!(type_ref.optional);
    let options: Vec<(&str, &str)> = type_ref
        .options
        .iter()
        .map(|option| (option.value.as_str(), option.label.as_str()))
        .collect();
    // The three of the standard set of a new project (#346), then the one of the test.
    assert_eq!(
        options,
        [
            ("window-type-001", "F01 Holz-Metall 1-flüglig"),
            ("window-type-002", "F02 Holz-Metall 2-flüglig"),
            ("window-type-003", "F03 Festverglasung"),
            ("window-type-004", "F04 Holz-Metall"),
        ]
    );
}

#[test]
fn a_type_of_the_presets_gives_the_new_window_its_values() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let folder = project(&mut orchestrator);
    orchestrator
        .save_tool_presets("window", &[set("typeRef", text("window-type-004"))])
        .unwrap();
    let presets = orchestrator.tool_presets("window").unwrap();
    assert!(presets.contains(&set("typeRef", text("window-type-004"))));

    let result = orchestrator.create_window(&window(presets)).unwrap();

    assert_accepted(&result);
    assert_eq!(result.notice, None);
    let record = window_record(&folder);
    assert_eq!(record["references"]["typeRef"], "window-type-004");
    assert!(record["parameters"].get("frame").is_none(), "{record}");
}

#[test]
fn a_type_of_the_presets_the_project_lacks_falls_back_with_a_notice() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let folder = project(&mut orchestrator);
    orchestrator
        .save_tool_presets("window", &[set("typeRef", text("window-type-099"))])
        .unwrap();
    let presets = orchestrator.tool_presets("window").unwrap();

    let result = orchestrator.create_window(&window(presets)).unwrap();

    assert_accepted(&result);
    assert_eq!(
        result.notice.as_deref(),
        Some(
            "Den Typ „window-type-099“ der Voreinstellung gibt es im Projekt nicht; \
             das Fenster trägt seine Werte selbst."
        )
    );
    let record = window_record(&folder);
    assert!(record["references"].get("typeRef").is_none(), "{record}");
    assert_eq!(record["parameters"]["frame"]["depth"], 0.07);
}

#[test]
fn the_window_is_built_again_after_a_change_to_its_type() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let _folder = project(&mut orchestrator);
    let result = orchestrator
        .create_window(&window(vec![set("typeRef", text("window-type-004"))]))
        .unwrap();
    assert_accepted(&result);
    let store = orchestrator.mesh_store();
    let groups = |state: &ProjectState| -> Vec<String> {
        geometry_of(&store, meshes_of(state, "window-001")[0])
            .groups
            .iter()
            .map(|group| group.name.clone())
            .collect()
    };
    assert!(!groups(&result.state).contains(&"mullion".to_string()));

    let result = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Change {
            id: "window-type-004".to_string(),
            settings: vec![
                set("division", Some(ParameterValue::Switch(true))),
                set(
                    "division.mullions",
                    Some(ParameterValue::Rows(vec![vec![
                        ParameterSetting {
                            key: "position".to_string(),
                            value: number(0.49),
                        },
                        ParameterSetting {
                            key: "width".to_string(),
                            value: number(0.08),
                        },
                    ]])),
                ),
                set("interiorAngle", number(10.0)),
            ],
        }])
        .unwrap();

    assert_accepted(&result);
    // The body of the window with the mullion of its type, the hole with its reveal.
    assert!(
        groups(&result.state).contains(&"mullion".to_string()),
        "{:?}",
        groups(&result.state)
    );
    let opening = ground(&result.state)
        .openings
        .iter()
        .flatten()
        .find(|opening| opening.entity_id == "window-001")
        .unwrap();
    assert_eq!(
        opening.reveal.as_ref().map(|reveal| reveal.interior_angle),
        Some(10.0)
    );
}
