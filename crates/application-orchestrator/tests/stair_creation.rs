//! „Treppe anlegen“ (#604) at Seam B (ADR 0001): a stair through the orchestrator from one Storey
//! up to the next with the Werkzeug-Voreinstellungen of the tool *Treppe*, one Undo Step, and the
//! common edit actions on it.

use std::path::Path;

use application_orchestrator::{
    ChangeResult, ChangeStatus, NewStair, Orchestrator, ParameterSetting, ParameterValue,
    StoreyEntry,
};
use serde_json::{Value, json};

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, orchestrator_with};

/// A new project with the Storeys `storey-ground` and `storey-001`, 2.8 m above it.
fn two_storeys() -> (Orchestrator, ProjectFixture, UserDataFolder) {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    let storey = |id: Option<&str>, name: &str, elevation: f64| StoreyEntry {
        id: id.map(str::to_string),
        name: name.to_string(),
        elevation,
        height: 2.8,
    };
    assert_accepted(
        &orchestrator
            .change_storeys(&[
                storey(Some("storey-ground"), "Erdgeschoss", 0.0),
                storey(None, "Obergeschoss", 2.8),
            ])
            .unwrap(),
    );
    (orchestrator, folder, user_data)
}

fn setting(key: &str, value: ParameterValue) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(value),
    }
}

/// „Treppe anlegen“ from the ground Storey to `storey-001` along `line`, with the saved presets.
fn create(orchestrator: &mut Orchestrator, line: &[[f64; 2]]) -> ChangeResult {
    let parameters = orchestrator.tool_presets("stair").unwrap();
    orchestrator
        .create_stair(&NewStair {
            base_storey: "storey-ground".to_string(),
            top_storey: "storey-001".to_string(),
            walking_line: line.to_vec(),
            parameters,
        })
        .unwrap()
}

const STRAIGHT: [[f64; 2]; 2] = [[1.0, 2.0], [5.2, 2.0]];

fn record(folder: &Path) -> Value {
    let path = folder.join("objects/stair-001/object.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// The value of the parameter `key` of `stair-001`.
fn value(orchestrator: &Orchestrator, key: &str) -> Option<ParameterValue> {
    orchestrator
        .object_parameters(&["stair-001".to_string()])
        .unwrap()
        .into_iter()
        .find(|parameter| parameter.key == key)
        .unwrap_or_else(|| panic!("a stair has {key}"))
        .value
}

#[test]
fn a_stair_from_one_storey_to_the_next_is_one_undo_step() {
    let (mut orchestrator, folder, _user_data) = two_storeys();

    let result = create(&mut orchestrator, &STRAIGHT);

    assert_accepted(&result);
    assert_eq!(result.notice, None);
    assert_eq!(result.state.undo.as_deref(), Some("Treppe anlegen"));
    assert_eq!(
        result.state.undo_steps,
        ["Treppe anlegen", "Geschosse ändern"]
    );
    let stair = record(folder.path());
    assert_eq!(
        stair["references"],
        json!({ "baseStorey": "storey-ground", "topStorey": "storey-001" })
    );
    assert_eq!(stair["placement"]["walkingLine"], json!(STRAIGHT));
    assert_eq!(
        value(&orchestrator, "riserCount"),
        Some(ParameterValue::Number(16.0))
    );

    let undone = orchestrator.undo().unwrap();
    assert_eq!(undone.state.redo.as_deref(), Some("Treppe anlegen"));
    assert!(!folder.path().join("objects/stair-001").exists());
    orchestrator.redo().unwrap();
    assert_eq!(record(folder.path()), stair);
}

#[test]
fn the_scene_of_its_base_storey_has_the_stair_with_its_walking_line() {
    let (mut orchestrator, _folder, _user_data) = two_storeys();

    let line = [[1.0, 2.0], [3.6, 2.0], [3.6, 4.6]];
    let state = create(&mut orchestrator, &line).state;

    let [ground, upper] = state.scenes.as_slice() else {
        panic!("two Storeys have a scene each");
    };
    assert_eq!(
        serde_json::to_value(&ground.stairs).unwrap(),
        json!([{
            "entityId": "stair-001",
            "walkingLine": line,
            // What decides its layout, for the preview of the Pet Palette (#610).
            "shape": {
                "form": "landing",
                "spiral": null,
                "walkingLineSide": "center",
                "width": 1.0,
                "base": 0.0,
                "top": 2.8,
                "landingLength": null,
                "rise": { "kind": "targetRiser", "length": 0.175 },
                "riserCount": null,
                "going": null
            },
            "locked": false,
            "aiAccess": "free"
        }])
    );
    assert_eq!(upper.stairs, Some(Vec::new()));
}

#[test]
fn a_stair_without_room_for_its_landings_is_blocked_with_the_reason() {
    let (mut orchestrator, folder, _user_data) = two_storeys();

    let result = create(&mut orchestrator, &[[0.0, 0.0], [0.4, 0.0], [0.4, 4.0]]);

    assert_eq!(result.status, ChangeStatus::Blocked);
    let message = result.message.unwrap();
    assert!(
        message.starts_with("Die Treppe wurde nicht angelegt: "),
        "{message}"
    );
    assert!(message.contains("placement.walkingLine"), "{message}");
    assert!(!folder.path().join("objects/stair-001").exists());
}

#[test]
fn a_new_stair_can_be_widened_and_deleted() {
    let (mut orchestrator, folder, _user_data) = two_storeys();
    assert_accepted(&create(&mut orchestrator, &STRAIGHT));
    let stair = ["stair-001".to_string()];

    let widened = orchestrator
        .change_object_parameters(&stair, &[setting("width", ParameterValue::Number(1.4))])
        .unwrap();

    assert_accepted(&widened);
    assert_eq!(
        value(&orchestrator, "width"),
        Some(ParameterValue::Number(1.4))
    );

    assert_accepted(&orchestrator.delete_objects(&stair).unwrap());
    assert!(!folder.path().join("objects/stair-001").exists());
}
