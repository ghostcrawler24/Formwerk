//! The Werkzeug-Voreinstellungen in the user-local folder and „Wand anlegen“ with them, at
//! Seam B (ADR 0001): the presets live in `tool-presets.json` beside the recently used
//! projects, outlast a new orchestrator, never touch the project, and a reference the open
//! project lacks falls back with a notice instead of blocking the wall.

use std::fs;

use application_orchestrator::{
    ChangeStatus, NewWall, OrchestratorError, ParameterSetting, ParameterValue,
};
use serde_json::{Value, json};

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, orchestrator_with};

fn set(key: &str, value: Option<ParameterValue>) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value,
    }
}

fn number(value: f64) -> Option<ParameterValue> {
    Some(ParameterValue::Number(value))
}

fn text(value: &str) -> Option<ParameterValue> {
    Some(ParameterValue::Text(value.to_string()))
}

/// A wall from (0, 0) to (4, 0) on the ground storey with `parameters`.
fn wall_with(parameters: Vec<ParameterSetting>) -> NewWall {
    NewWall {
        base_storey: "storey-ground".to_string(),
        start: [0.0, 0.0],
        end: [4.0, 0.0],
        parameters,
        connections: Default::default(),
    }
}

/// The parameters of the record of `wall_id` in the project `folder`, with its `layerRef`.
fn wall_record(folder: &std::path::Path, wall_id: &str) -> (Value, Value) {
    let text = fs::read_to_string(folder.join(format!("objects/{wall_id}/object.json"))).unwrap();
    let json: Value = serde_json::from_str(&text).unwrap();
    (json["parameters"].clone(), json["layerRef"].clone())
}

/// The files of the project folder without the repository.
fn project_files(folder: &std::path::Path) -> Vec<(String, Vec<u8>)> {
    support::folder_contents(folder)
        .into_iter()
        .filter(|(path, _)| !path.starts_with(".git/"))
        .collect()
}

#[test]
fn without_saved_presets_the_wall_starts_with_the_standard_values_on_the_layer_wand() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    assert_eq!(
        orchestrator.tool_presets("wall"),
        Err(OrchestratorError::NoOpenProject)
    );
    orchestrator.create_project(folder.path()).unwrap();

    let presets = orchestrator.tool_presets("wall").unwrap();

    let value = |key: &str| {
        presets
            .iter()
            .find(|setting| setting.key == key)
            .unwrap_or_else(|| panic!("the presets have {key}"))
            .value
            .clone()
    };
    assert_eq!(value("height"), number(2.8));
    assert_eq!(value("thickness"), number(0.24));
    assert_eq!(value("structure"), text("thickness"));
    assert_eq!(value("referenceSide"), text("center"));
    assert_eq!(value("arcAngle"), number(0.0));
    assert_eq!(value("materialRef"), text("material-006"), "#214");
    assert_eq!(value("cutContourPen"), number(1.0));
    assert_eq!(value("cutContourLineTypeRef"), text("line-type-001"));
    assert_eq!(value("layerRef"), text("layer-001"));
    assert_eq!(
        orchestrator.tool_presets("column"),
        Err(OrchestratorError::NoParameterList {
            tool: "column".to_string()
        })
    );
}

#[test]
fn whether_presets_are_saved_outlasts_a_restart_and_is_per_tool() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    assert_eq!(orchestrator.has_saved_tool_presets("wall"), Ok(false));

    orchestrator
        .save_tool_presets("wall", &[set("height", number(3.1))])
        .unwrap();

    assert_eq!(orchestrator.has_saved_tool_presets("wall"), Ok(true));
    let restarted = orchestrator_with(FakeEngine::new(), &user_data);
    assert_eq!(restarted.has_saved_tool_presets("wall"), Ok(true));
    assert_eq!(
        restarted.has_saved_tool_presets("column"),
        Err(OrchestratorError::NoParameterList {
            tool: "column".to_string()
        })
    );
}

#[test]
fn saved_presets_outlast_a_restart_live_in_the_user_folder_and_change_nothing_in_the_project() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    let project_before = project_files(folder.path());
    let undo_before = orchestrator.project_state().unwrap().undo;

    orchestrator
        .save_tool_presets(
            "wall",
            &[
                set("height", number(3.1)),
                set("structure", text("assembly")),
                set("assemblyRef", text("assembly-001")),
            ],
        )
        .unwrap();

    assert_eq!(project_files(folder.path()), project_before);
    assert_eq!(orchestrator.project_state().unwrap().undo, undo_before);
    let file: Value = serde_json::from_str(
        &fs::read_to_string(user_data.path().join("tool-presets.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(file["wall"]["height"], json!(3.1));
    assert_eq!(file["wall"]["assemblyRef"], json!("assembly-001"));

    let mut restarted = orchestrator_with(FakeEngine::new(), &user_data);
    restarted.open_project(folder.path()).unwrap();
    let presets = restarted.tool_presets("wall").unwrap();
    let value = |key: &str| {
        presets
            .iter()
            .find(|setting| setting.key == key)
            .unwrap()
            .value
            .clone()
    };
    assert_eq!(value("height"), number(3.1));
    assert_eq!(value("structure"), text("assembly"));
    assert_eq!(value("assemblyRef"), text("assembly-001"));
    // What was not saved keeps its standard value.
    assert_eq!(value("referenceSide"), text("center"));
}

#[test]
fn presets_with_an_unknown_parameter_or_a_value_of_the_wrong_kind_are_not_saved() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();

    assert_eq!(
        orchestrator.save_tool_presets("wall", &[set("colour", text("rot"))]),
        Err(OrchestratorError::ProjectKernel {
            message: "invalid change: colour is no parameter of a wall".to_string()
        })
    );
    assert_eq!(
        orchestrator.save_tool_presets("wall", &[set("height", text("hoch"))]),
        Err(OrchestratorError::ProjectKernel {
            message: "invalid change: height takes a number".to_string()
        })
    );
    assert!(!user_data.path().join("tool-presets.json").exists());
}

#[test]
fn a_new_wall_takes_every_parameter_of_the_presets() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();

    let result = orchestrator
        .create_wall(&wall_with(vec![
            set("height", number(3.0)),
            set("referenceSide", text("left")),
            set("structure", text("assembly")),
            // Does not apply with an Assembly and is left out.
            set("thickness", number(0.24)),
            set("assemblyRef", text("assembly-002")),
            set("layerRef", text("layer-001")),
        ]))
        .unwrap();

    assert_eq!(
        result.status,
        ChangeStatus::Accepted,
        "{:?}",
        result.message
    );
    assert_eq!(result.notice, None);
    let (parameters, layer) = wall_record(folder.path(), "wall-001");
    assert_eq!(
        parameters,
        json!({
            "height": 3.0,
            "referenceSide": "left",
            "assemblyRef": "assembly-002",
            "cutContourPen": 1,
            "cutContourLineTypeRef": "line-type-001"
        })
    );
    assert_eq!(layer, json!("layer-001"));
}

#[test]
fn a_reference_the_project_lacks_falls_back_and_the_result_says_so() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();

    let result = orchestrator
        .create_wall(&wall_with(vec![
            set("height", number(2.8)),
            set("structure", text("assembly")),
            set("assemblyRef", text("assembly-099")),
            set("layerRef", text("layer-099")),
        ]))
        .unwrap();

    assert_eq!(
        result.status,
        ChangeStatus::Accepted,
        "{:?}",
        result.message
    );
    let (parameters, layer) = wall_record(folder.path(), "wall-001");
    assert_eq!(
        parameters,
        json!({
            "height": 2.8,
            "thickness": 0.24,
            "cutContourPen": 1,
            "cutContourLineTypeRef": "line-type-001",
            "referenceSide": "center"
        })
    );
    assert_eq!(layer, json!("layer-001"));
    assert_eq!(
        result.notice.as_deref(),
        Some(
            "Den Aufbau „assembly-099“ der Voreinstellung gibt es im Projekt nicht; \
             die Wand hat die Dicke 0,24 m ohne Baustoff. \
             Den Layer „layer-099“ der Voreinstellung gibt es im Projekt nicht; \
             die Wand liegt auf „Wand“."
        )
    );
}

#[test]
fn a_line_type_the_project_lacks_falls_back_and_the_wall_is_still_created() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    orchestrator
        .save_tool_presets(
            "wall",
            &[
                set("structure", text("assembly")),
                set("assemblyRef", text("assembly-002")),
                set("cutContourLineTypeRef", text("line-type-099")),
                set("boundaryLineTypeRef", text("line-type-098")),
            ],
        )
        .unwrap();
    let presets = orchestrator.tool_presets("wall").unwrap();

    let result = orchestrator.create_wall(&wall_with(presets)).unwrap();

    assert_eq!(
        result.status,
        ChangeStatus::Accepted,
        "{:?}",
        result.message
    );
    assert_eq!(
        result.notice.as_deref(),
        Some(
            "Den Linientyp „line-type-099“ der Voreinstellung gibt es im Projekt nicht; \
             die Kontur der Wand hat „Durchgezogen“. \
             Den Linientyp „line-type-098“ der Voreinstellung gibt es im Projekt nicht; \
             die Schichtlinien der Wand haben den Linientyp ihres Aufbaus."
        )
    );
    let (parameters, _) = wall_record(folder.path(), "wall-001");
    assert_eq!(parameters["cutContourLineTypeRef"], "line-type-001");
    assert_eq!(parameters.get("boundaryLineTypeRef"), None);
}

#[test]
fn a_preset_offset_raises_the_new_wall_and_a_missing_top_storey_is_left_out() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();

    let result = orchestrator
        .create_wall(&wall_with(vec![
            set("height", number(2.5)),
            set("baseOffset", number(0.5)),
            set("topStorey", text("storey-099")),
            set("thickness", number(0.24)),
        ]))
        .unwrap();

    assert_eq!(
        result.status,
        ChangeStatus::Accepted,
        "{:?}",
        result.message
    );
    let text = fs::read_to_string(folder.path().join("objects/wall-001/object.json")).unwrap();
    let json: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        json["placement"]["axis"],
        json!([[0.0, 0.0, 0.5], [4.0, 0.0, 0.5]])
    );
    assert_eq!(json["parameters"]["baseOffset"], json!(0.5));
    assert_eq!(json["parameters"]["height"], json!(2.5));
    assert_eq!(json["references"].get("topStorey"), None);
    assert_eq!(
        result.notice.as_deref(),
        Some(
            "Das Geschoss „storey-099“ der Voreinstellung gibt es im Projekt nicht; \
             die Wand hat kein oberes Geschoss."
        )
    );
}

#[test]
fn a_preset_with_the_renovation_status_makes_a_new_wall_with_that_status() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    let standard = orchestrator.tool_presets("wall").unwrap();
    assert_eq!(
        standard
            .iter()
            .find(|setting| setting.key == "renovationStatus")
            .and_then(|setting| setting.value.clone()),
        text("new"),
        "new is the standard of the presets"
    );

    orchestrator
        .save_tool_presets("wall", &[set("renovationStatus", text("demolish"))])
        .unwrap();
    assert_eq!(
        orchestrator.save_tool_presets("wall", &[set("renovationStatus", text("ruin"))]),
        Err(OrchestratorError::ProjectKernel {
            message: "invalid change: renovationStatus takes one of existing, demolish, new"
                .to_string()
        })
    );
    // The UI sends the presets as the parameters of the new wall.
    let presets = orchestrator.tool_presets("wall").unwrap();
    let result = orchestrator.create_wall(&wall_with(presets)).unwrap();

    assert_eq!(
        result.status,
        ChangeStatus::Accepted,
        "{:?}",
        result.message
    );
    let record = fs::read_to_string(folder.path().join("objects/wall-001/object.json")).unwrap();
    let json: Value = serde_json::from_str(&record).unwrap();
    assert_eq!(json["renovationStatus"], json!("demolish"));
    assert!(json["parameters"].get("renovationStatus").is_none());
    let file: Value = serde_json::from_str(
        &fs::read_to_string(user_data.path().join("tool-presets.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(file["wall"]["renovationStatus"], json!("demolish"));
}

/// Every parameter of the presets of the window and the door that always applies and cannot be
/// empty has a value in a new project, so that OK of the dialog is not blocked by an empty
/// required field before anything is changed (#446: anchor of the height, the angles and the
/// rebate of the reveal of the door had none).
#[test]
fn a_new_project_gives_the_window_and_the_door_a_value_for_every_required_preset() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();

    for tool in ["window", "door"] {
        let presets = orchestrator.tool_presets(tool).unwrap();
        let empty: Vec<String> = project_kernel::preset_parameter_list(tool)
            .unwrap()
            .into_iter()
            .filter(|parameter| !parameter.optional && parameter.condition.is_none())
            .filter(|parameter| {
                presets
                    .iter()
                    .find(|setting| setting.key == parameter.key)
                    .is_none_or(|setting| setting.value.is_none())
            })
            .map(|parameter| parameter.key)
            .collect();
        assert!(empty.is_empty(), "{tool}: no value for {empty:?}");
    }
}
