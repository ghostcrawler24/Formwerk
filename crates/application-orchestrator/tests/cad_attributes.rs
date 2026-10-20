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
            ("visible", ParameterKind::Switch)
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
    }));
    assert!(layers.new_values.contains(&ObjectParameter {
        key: "name".to_string(),
        value: Some(ParameterValue::Text("Neuer Layer".to_string())),
        varied: false,
    }));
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
