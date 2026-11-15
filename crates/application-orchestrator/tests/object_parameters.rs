//! The parameter list, the values of the selected components and „Einstellungen ändern“ in
//! the open project, at Seam B (ADR 0001): the orchestrator hands the kernel's list on with
//! the project's CAD Attributes as options, merges the values of several walls, and keeps
//! an accepted change as the Undo Step „Einstellungen ändern“.

use application_orchestrator::{
    CadAttributeKind, ChangeStatus, ObjectParameter, OrchestratorError, ParameterKind,
    ParameterOption, ParameterSetting, ParameterValue, ProjectState, SceneWall,
};

mod support;
use support::{FakeEngine, UserDataFolder, orchestrator_with};

fn set(key: &str, value: ParameterValue) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(value),
    }
}

fn ids(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| id.to_string()).collect()
}

/// The files of the project folder without the repository.
fn project_files(folder: &std::path::Path) -> Vec<(String, Vec<u8>)> {
    support::folder_contents(folder)
        .into_iter()
        .filter(|(path, _)| !path.starts_with(".git/"))
        .collect()
}

#[test]
fn the_parameter_list_offers_the_cad_attributes_of_the_project() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    assert_eq!(
        orchestrator.parameter_list("wall"),
        Err(OrchestratorError::NoOpenProject)
    );
    orchestrator.open_project(project.path()).unwrap();

    let list = orchestrator.parameter_list("wall").unwrap();

    let layer = list
        .iter()
        .find(|parameter| parameter.key == "layerRef")
        .unwrap();
    assert_eq!(layer.label, "Layer");
    assert_eq!(layer.kind, ParameterKind::CadAttribute);
    assert_eq!(layer.attribute_kind, Some(CadAttributeKind::Layer));
    assert_eq!(
        layer.options,
        [ParameterOption {
            value: "layer-001".to_string(),
            label: "Wand".to_string(),
        }]
    );
    let side = list
        .iter()
        .find(|parameter| parameter.key == "referenceSide")
        .unwrap();
    assert_eq!(side.kind, ParameterKind::Choice);
    assert_eq!(
        side.options
            .iter()
            .map(|option| option.value.as_str())
            .collect::<Vec<_>>(),
        ["left", "center", "right", "layer", "free"]
    );
    let thickness = list
        .iter()
        .find(|parameter| parameter.key == "thickness")
        .unwrap();
    assert_eq!(
        thickness.condition.as_ref().map(|condition| &condition.key),
        Some(&"structure".to_string())
    );

    assert_eq!(
        orchestrator.parameter_list("chair"),
        Err(OrchestratorError::NoParameterList {
            tool: "chair".to_string()
        })
    );
}

#[test]
fn values_that_differ_between_the_walls_are_varied() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator
        .change_object_parameters(
            &ids(&["wall-003"]),
            &[set("height", ParameterValue::Number(3.0))],
        )
        .unwrap();

    let values = orchestrator
        .object_parameters(&ids(&["wall-001", "wall-003"]))
        .unwrap();

    let value = |key: &str| values.iter().find(|value| value.key == key).unwrap();
    assert_eq!(
        value("height"),
        &ObjectParameter {
            key: "height".to_string(),
            value: None,
            varied: true,
            origin: None,
        }
    );
    assert_eq!(
        value("thickness"),
        &ObjectParameter {
            key: "thickness".to_string(),
            value: Some(ParameterValue::Number(0.24)),
            varied: false,
            origin: None,
        }
    );
    assert_eq!(
        value("materialRef"),
        &ObjectParameter {
            key: "materialRef".to_string(),
            value: None,
            varied: false,
            origin: None,
        },
        "no Building Material on either wall"
    );
}

#[test]
fn new_settings_are_one_undo_step_and_rueckgaengig_restores_the_files_byte_for_byte() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();
    let files_before = project_files(project.path());
    let built_on_opening = engine.built_walls().len();

    let changed = orchestrator
        .change_object_parameters(
            &ids(&["wall-003"]),
            &[
                set("thickness", ParameterValue::Number(0.365)),
                set("height", ParameterValue::Number(3.0)),
            ],
        )
        .unwrap();

    assert_eq!(
        changed.status,
        ChangeStatus::Accepted,
        "{:?}",
        changed.message
    );
    assert_eq!(changed.state.undo.as_deref(), Some("Einstellungen ändern"));
    assert_eq!(wall_of(&changed.state, "wall-003").thickness, 0.365);
    assert_eq!(
        wall_of(&changed.state, "wall-003").axis,
        wall_of(&opened, "wall-003").axis,
        "the reference line stays"
    );
    assert_eq!(
        engine.built_walls()[built_on_opening..],
        ["wall-003"],
        "only the changed wall goes to the engine again"
    );
    // wall-003 runs from (4, 0) to (4, 3), centred on its axis.
    support::assert_footprint(
        engine.last_built_footprint(),
        [4.0 - 0.1825, 0.0],
        [4.0 + 0.1825, 3.0],
    );

    let undone = orchestrator.undo().unwrap();

    assert_eq!(undone.status, ChangeStatus::Accepted);
    assert_eq!(
        (undone.state.undo.as_deref(), undone.state.redo.as_deref()),
        (None, Some("Einstellungen ändern"))
    );
    assert_eq!(undone.state.scenes, opened.scenes);
    assert_eq!(project_files(project.path()), files_before);
}

#[test]
fn blocked_settings_name_the_kernels_errors_and_are_no_undo_step() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();

    let blocked = orchestrator
        .change_object_parameters(
            &ids(&["wall-001"]),
            &[set("thickness", ParameterValue::Number(0.0))],
        )
        .unwrap();

    assert_eq!(blocked.status, ChangeStatus::Blocked);
    assert_eq!(
        blocked.message.as_deref(),
        Some(
            "Die Einstellungen wurden nicht geändert: \
             wall wall-001 parameters.thickness must be greater than zero."
        )
    );
    assert_eq!(blocked.state, opened);
}

/// The wall `entity_id` in plan in the scenes of `state`.
fn wall_of<'a>(state: &'a ProjectState, entity_id: &str) -> &'a SceneWall {
    state
        .scenes
        .iter()
        .flat_map(|scene| &scene.walls)
        .find(|wall| wall.entity_id == entity_id)
        .unwrap_or_else(|| panic!("no wall {entity_id}"))
}
