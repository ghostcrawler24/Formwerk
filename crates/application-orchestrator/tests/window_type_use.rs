//! Fenster- und Türtypen im Gebrauch (#346) at Seam B (ADR 0001): the standard set of a new
//! project, deleting a used type in one Undo Step, and „nach Kriterien auswählen“ by type.

use application_orchestrator::{
    CadAttributeEdit, CadAttributeKind, Criterion, NewWindow, OpeningAnchor, Orchestrator,
    ParameterSetting, ParameterValue, WallSide,
};
use serde_json::json;

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, geometry_of, orchestrator_with,
    wall_from,
};

fn text(key: &str, value: &str) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Text(value.to_string())),
    }
}

/// A new project with `wall-001` from (0, 0) to (8, 0) and the windows `window-001` (type F01),
/// `window-002` (F01) and `window-003` (F03) in it.
fn project(orchestrator: &mut Orchestrator) -> ProjectFixture {
    let folder = ProjectFixture::empty_folder("Musterhaus");
    orchestrator.create_project(folder.path()).unwrap();
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 0.0], [8.0, 0.0]))
            .unwrap(),
    );
    for (distance, window_type) in [
        (1.5, "window-type-001"),
        (3.5, "window-type-001"),
        (5.5, "window-type-003"),
    ] {
        let result = orchestrator
            .create_window(&NewWindow {
                host_ref: "wall-001".to_string(),
                distance,
                anchor: OpeningAnchor::Center,
                exterior_side: WallSide::Left,
                parameters: vec![
                    ParameterSetting::number("width", 1.0),
                    text("typeRef", window_type),
                ],
            })
            .unwrap();
        assert_accepted(&result);
    }
    folder
}

fn record(folder: &ProjectFixture, id: &str) -> serde_json::Value {
    let text =
        std::fs::read_to_string(folder.path().join(format!("objects/wall-001/{id}.json"))).unwrap();
    serde_json::from_str(&text).unwrap()
}

#[test]
fn a_new_project_lists_the_standard_types_with_the_windows_using_them() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let _folder = project(&mut orchestrator);

    let lists = orchestrator.cad_attributes().unwrap();

    let entries = |kind: CadAttributeKind| {
        lists
            .iter()
            .find(|list| list.kind == kind)
            .expect("the kind has a list")
            .entries
            .iter()
            .map(|entry| (entry.name.clone(), entry.usages))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        entries(CadAttributeKind::WindowType),
        [
            ("Holz-Metall 1-flüglig".to_string(), 2),
            ("Holz-Metall 2-flüglig".to_string(), 0),
            ("Festverglasung".to_string(), 1),
        ]
    );
    assert_eq!(
        entries(CadAttributeKind::DoorType),
        [
            ("Innentür 80/200".to_string(), 0),
            ("Wohnungseingang 90/210".to_string(), 0),
            ("Glastür".to_string(), 0),
        ]
    );
}

#[test]
fn deleting_a_used_type_is_one_undo_step_and_its_windows_keep_the_values() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let folder = project(&mut orchestrator);
    let steps = orchestrator.project_state().unwrap().undo_steps.len();

    let result = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Delete {
            id: "window-type-001".to_string(),
        }])
        .unwrap();

    assert_accepted(&result);
    assert_eq!(result.state.undo_steps.len(), steps + 1);
    let paths: Vec<&str> = result
        .entries
        .iter()
        .map(|entry| entry.record_path.as_str())
        .collect();
    assert!(paths.contains(&"cad/window-types.json"), "{paths:?}");
    assert!(
        paths.contains(&"objects/wall-001/window-001.json"),
        "{paths:?}"
    );
    assert!(
        paths.contains(&"objects/wall-001/window-002.json"),
        "{paths:?}"
    );
    assert!(
        !paths.contains(&"objects/wall-001/window-003.json"),
        "{paths:?}"
    );
    let first = record(&folder, "window-001");
    assert!(first["references"].get("typeRef").is_none(), "{first}");
    assert_eq!(first["parameters"]["frame"]["depth"], 0.08);
    assert_eq!(
        record(&folder, "window-003")["references"]["typeRef"],
        "window-type-003"
    );

    // One step back: the type and the references are there again.
    assert_accepted(&orchestrator.undo().unwrap());
    assert_eq!(
        record(&folder, "window-001")["references"]["typeRef"],
        "window-type-001"
    );
}

#[test]
fn the_criteria_select_the_windows_of_a_type() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let _folder = project(&mut orchestrator);
    let criterion = |field: &str, operator: &str, value: serde_json::Value| Criterion {
        field: field.to_string(),
        operator: operator.to_string(),
        value,
    };

    assert_eq!(
        orchestrator
            .select_by_criteria(
                &[criterion("windowType", "is", json!("window-type-001"))],
                None,
                None
            )
            .unwrap(),
        ["window-001", "window-002"]
    );
    assert_eq!(
        orchestrator
            .select_by_criteria(
                &[
                    criterion("type", "is", json!("window")),
                    criterion("windowType", "isNot", json!("window-type-001")),
                ],
                None,
                None
            )
            .unwrap(),
        ["window-003"]
    );
}

#[test]
fn a_window_of_type_f01_in_a_new_project_has_glass_with_a_transparent_surface() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let _folder = project(&mut orchestrator);

    let state = orchestrator.project_state().unwrap();

    let scene = state
        .scenes
        .iter()
        .find(|scene| scene.storey_id == "storey-ground")
        .expect("the ground Storey has a scene");
    let mesh = scene
        .meshes
        .iter()
        .find(|mesh| mesh.entity_id == "window-001")
        .expect("window-001 has a mesh");
    let geometry = geometry_of(&orchestrator.mesh_store(), mesh);
    let glass = geometry
        .groups
        .iter()
        .find(|group| group.name == "glass")
        .expect("the window has glass");
    let surface = glass
        .surface_id
        .as_deref()
        .expect("the glass has a Surface");
    let transparency = scene
        .surfaces
        .iter()
        .find(|entry| entry.id == surface)
        .unwrap_or_else(|| panic!("{surface} in the scene"))
        .transparency;
    assert!(transparency > 0.5, "{surface}: {transparency}");
}
