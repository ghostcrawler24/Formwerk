//! „Spritze“ at Seam B (ADR 0001): the Werkzeug-Voreinstellungen of the wall go onto one
//! wall of the open project as „Einstellungen ändern“, without its axis, arc and Storeys, and
//! are one Undo Step „Spritze“.

use std::fs;

use application_orchestrator::{
    ChangeStatus, NewWall, OrchestratorError, ParameterSetting, ParameterValue,
};
use serde_json::{Value, json};

mod support;
use support::{FakeEngine, UserDataFolder, fixture_project, orchestrator_with};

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

/// A wall from (0, 10) to (4, 10) on the ground storey with `parameters`.
fn wall_with(parameters: Vec<ParameterSetting>) -> NewWall {
    NewWall {
        base_storey: "storey-ground".to_string(),
        start: [0.0, 10.0],
        end: [4.0, 10.0],
        parameters,
        connections: Default::default(),
    }
}

fn record(folder: &std::path::Path, wall_id: &str) -> Value {
    let text = fs::read_to_string(folder.join(format!("objects/{wall_id}/object.json"))).unwrap();
    serde_json::from_str(&text).unwrap()
}

/// The presets of the test: other values for every field of the wall.
fn presets() -> Vec<ParameterSetting> {
    vec![
        set("height", number(3.1)),
        set("referenceSide", text("center")),
        set("arcAngle", number(0.0)),
        set("inclination", number(0.0)),
        set("baseOffset", number(0.0)),
        set("topStorey", None),
        set("structure", text("thickness")),
        set("thickness", number(0.175)),
        set("layerRef", text("layer-001")),
    ]
}

#[test]
fn the_syringe_gives_the_wall_the_presets_but_keeps_its_axis_arc_and_storeys() {
    let user_data = UserDataFolder::new();
    let folder = fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(folder.path()).unwrap();
    let created = orchestrator
        .create_wall(&wall_with(vec![
            set("height", number(2.5)),
            set("referenceSide", text("center")),
            set("arcAngle", number(30.0)),
            set("baseOffset", number(0.2)),
            set("thickness", number(0.3)),
        ]))
        .unwrap();
    assert_eq!(
        created.status,
        ChangeStatus::Accepted,
        "{:?}",
        created.message
    );
    let wall_id = "wall-004";
    let before = record(folder.path(), wall_id);
    orchestrator.save_tool_presets("wall", &presets()).unwrap();

    let result = orchestrator.spray_tool_presets(wall_id).unwrap();

    assert_eq!(
        result.status,
        ChangeStatus::Accepted,
        "{:?}",
        result.message
    );
    let after = record(folder.path(), wall_id);
    assert_eq!(after["parameters"]["height"], json!(3.1));
    assert_eq!(after["parameters"]["thickness"], json!(0.175));
    // Axis, arc and the offset from the Base Storey stay.
    assert_eq!(after["placement"], before["placement"]);
    assert_eq!(after["placement"]["arcAngle"], json!(30.0));
    assert_eq!(after["parameters"]["baseOffset"], json!(0.2));
    assert_eq!(after["references"], before["references"]);
    let state = orchestrator.project_state().unwrap();
    assert_eq!(state.undo.as_deref(), Some("Spritze"));

    orchestrator.undo().unwrap();
    assert_eq!(record(folder.path(), wall_id), before);
}

#[test]
fn a_wall_with_a_top_storey_keeps_it_and_takes_no_height_of_the_presets() {
    let user_data = UserDataFolder::new();
    let folder = fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(folder.path()).unwrap();
    let created = orchestrator
        .create_wall(&wall_with(vec![
            set("topStorey", text("storey-upper")),
            set("topOffset", number(-0.1)),
            set("thickness", number(0.3)),
        ]))
        .unwrap();
    assert_eq!(
        created.status,
        ChangeStatus::Accepted,
        "{:?}",
        created.message
    );
    let wall_id = "wall-004";
    let before = record(folder.path(), wall_id);
    orchestrator.save_tool_presets("wall", &presets()).unwrap();

    let result = orchestrator.spray_tool_presets(wall_id).unwrap();

    assert_eq!(
        result.status,
        ChangeStatus::Accepted,
        "{:?}",
        result.message
    );
    let after = record(folder.path(), wall_id);
    assert_eq!(after["parameters"]["thickness"], json!(0.175));
    assert_eq!(after["parameters"].get("height"), None);
    assert_eq!(after["parameters"]["topOffset"], json!(-0.1));
    assert_eq!(after["references"], before["references"]);
}

#[test]
fn the_description_of_a_wall_is_no_preset_and_the_syringe_keeps_that_of_the_wall() {
    let user_data = UserDataFolder::new();
    let folder = fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(folder.path()).unwrap();
    orchestrator
        .change_object_parameters(
            &["wall-001".to_string()],
            &[set("description", text("Aussenwand Nord, tragend"))],
        )
        .unwrap();

    assert!(
        orchestrator
            .save_tool_presets("wall", &[set("description", text("tragend"))])
            .is_err(),
        "a description belongs to one wall"
    );
    assert!(
        orchestrator
            .tool_presets("wall")
            .unwrap()
            .iter()
            .all(|setting| setting.key != "description")
    );
    orchestrator.save_tool_presets("wall", &presets()).unwrap();
    let result = orchestrator.spray_tool_presets("wall-001").unwrap();

    assert_eq!(
        result.status,
        ChangeStatus::Accepted,
        "{:?}",
        result.message
    );
    let after = record(folder.path(), "wall-001");
    assert_eq!(after["parameters"]["thickness"], json!(0.175));
    assert_eq!(after["description"], json!("Aussenwand Nord, tragend"));
}

/// The presets of the wall hold the Renovation Status, which every kind has: a component
/// without a tool must not take it from them (#551).
#[test]
fn the_syringe_on_a_component_without_a_tool_is_an_error_and_changes_nothing() {
    for (fixture, id, path, kind) in [
        (
            "valid-freeform",
            "freeform-001",
            "objects/freeform-001/object.json",
            "freeform",
        ),
        (
            "valid-generic-object-asset-reference",
            "generic-chair-001",
            "objects/generic-chair-001/object.json",
            "genericObject",
        ),
        // A Subblock, in the folder of its wall.
        (
            "valid-part",
            "part-001",
            "objects/wall-001/part-001.json",
            "part",
        ),
    ] {
        let user_data = UserDataFolder::new();
        let folder = fixture_project(fixture);
        let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
        orchestrator.open_project(folder.path()).unwrap();
        orchestrator
            .save_tool_presets("wall", &[set("renovationStatus", text("demolish"))])
            .unwrap();
        let before = fs::read_to_string(folder.path().join(path)).unwrap();
        let undo_before = orchestrator.project_state().unwrap().undo;

        let error = orchestrator.spray_tool_presets(id).unwrap_err();

        assert_eq!(
            error,
            OrchestratorError::NoParameterList {
                tool: kind.to_string()
            }
        );
        assert_eq!(
            error.to_string(),
            format!("Das Werkzeug „{kind}“ hat keine Einstellungen.")
        );
        assert_eq!(
            fs::read_to_string(folder.path().join(path)).unwrap(),
            before
        );
        assert_eq!(orchestrator.project_state().unwrap().undo, undo_before);
    }
}

#[test]
fn the_syringe_on_an_id_the_project_lacks_is_the_error_of_the_kernel() {
    let user_data = UserDataFolder::new();
    let folder = fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(folder.path()).unwrap();

    assert_eq!(
        orchestrator.spray_tool_presets("wall-099"),
        Err(OrchestratorError::ProjectKernel {
            message: "invalid change: wall-099 is no 3D Object of the project".to_string()
        })
    );
}
