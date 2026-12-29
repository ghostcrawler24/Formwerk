//! Einstellungen der Decke (#305) at Seam B (ADR 0001): „Einstellungen ändern“ of one and of
//! two slabs through the orchestrator, a new Storey height that moves the slab, and the
//! „Spritze“ with the Werkzeug-Voreinstellungen of the tool *Decke*.

use application_orchestrator::{
    ChangeResult, ChangeStatus, NewSlab, OutlinePoint, ParameterSetting, ParameterValue,
    StoreyEntry,
};
use serde_json::{Value, json};

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, orchestrator_with};

const RECTANGLE: [[f64; 2]; 4] = [[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0]];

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

/// A slab on the ground Storey through the rectangle, with a thickness of `thickness`.
fn slab(thickness: f64) -> NewSlab {
    NewSlab {
        base_storey: "storey-ground".to_string(),
        outline: RECTANGLE
            .iter()
            .map(|&point| OutlinePoint {
                point,
                bulge: 0.0,
                edge_angle: None,
            })
            .collect(),
        parameters: vec![
            set("structure", text("thickness")),
            set("thickness", number(thickness)),
        ],
    }
}

fn record(folder: &std::path::Path, id: &str) -> Value {
    let text = std::fs::read_to_string(folder.join(format!("objects/{id}/object.json"))).unwrap();
    serde_json::from_str(&text).unwrap()
}

/// `(thickness, top)` of the slab `id` in the scene of the ground Storey of `result`.
fn scene_slab(result: &ChangeResult, id: &str) -> (f64, f64) {
    let scene = result
        .state
        .scenes
        .iter()
        .find(|scene| scene.storey_id == "storey-ground")
        .expect("the ground Storey has a scene");
    let slab = scene
        .slabs
        .iter()
        .flatten()
        .find(|slab| slab.entity_id == id)
        .unwrap_or_else(|| panic!("{id} stands in the scene"));
    (slab.thickness, slab.top)
}

#[test]
fn the_settings_of_one_slab_change_in_one_undo_step_and_its_scene_follows() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    orchestrator.create_slab(&slab(0.3)).unwrap();

    let result = orchestrator
        .change_object_parameters(
            &["slab-001".to_string()],
            &[
                set("referenceSide", text("bottom")),
                set("function", text("flatRoof")),
                set("thickness", number(0.4)),
            ],
        )
        .unwrap();

    assert_accepted(&result);
    assert_eq!(result.state.undo.as_deref(), Some("Einstellungen ändern"));
    let after = record(folder.path(), "slab-001");
    assert_eq!(after["parameters"]["function"], json!("flatRoof"));
    assert_eq!(after["parameters"]["referenceSide"], json!("bottom"));
    // The body stays: the top was at 0, now the bottom line lies 0.4 m below it.
    assert_eq!(after["parameters"]["baseOffset"], json!(-0.4));
    assert_eq!(scene_slab(&result, "slab-001"), (0.4, 0.0));
    let values = orchestrator
        .object_parameters(&["slab-001".to_string()])
        .unwrap();
    let value = |key: &str| values.iter().find(|value| value.key == key).unwrap();
    assert_eq!(value("referenceSide").value, text("bottom"));
    assert_eq!(value("function").value, text("flatRoof"));

    let undone = orchestrator.undo().unwrap();
    assert_eq!(scene_slab(&undone, "slab-001"), (0.3, 0.0));
}

#[test]
fn two_slabs_change_together_and_show_what_they_do_not_share_as_varied() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    orchestrator.create_slab(&slab(0.3)).unwrap();
    orchestrator.create_slab(&slab(0.2)).unwrap();
    let ids = ["slab-001".to_string(), "slab-002".to_string()];

    let shared = orchestrator.object_parameters(&ids).unwrap();
    assert!(
        shared
            .iter()
            .find(|value| value.key == "thickness")
            .unwrap()
            .varied
    );

    let result = orchestrator
        .change_object_parameters(&ids, &[set("function", text("ceiling"))])
        .unwrap();

    assert_accepted(&result);
    assert_eq!(
        record(folder.path(), "slab-001")["parameters"]["function"],
        json!("ceiling")
    );
    assert_eq!(
        record(folder.path(), "slab-002")["parameters"]["function"],
        json!("ceiling")
    );
    assert_eq!(result.state.undo.as_deref(), Some("Einstellungen ändern"));
    let shared = orchestrator.object_parameters(&ids).unwrap();
    let function = shared.iter().find(|value| value.key == "function").unwrap();
    assert!(!function.varied);
    assert_eq!(function.value, text("ceiling"));
}

#[test]
fn a_reference_side_the_kernel_blocks_is_a_result_and_changes_nothing() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    orchestrator.create_slab(&slab(0.3)).unwrap();
    let before = record(folder.path(), "slab-001");

    let result = orchestrator
        .change_object_parameters(
            &["slab-001".to_string()],
            &[
                set("referenceSide", text("free")),
                set("referenceOffset", number(0.5)),
            ],
        )
        .unwrap();

    assert_eq!(result.status, ChangeStatus::Blocked);
    assert!(
        result
            .message
            .as_deref()
            .unwrap()
            .contains("slab slab-001 parameters.referenceOffset must be a number from 0 to 0.3"),
        "{:?}",
        result.message
    );
    assert_eq!(record(folder.path(), "slab-001"), before);
}

#[test]
fn a_new_height_of_the_storey_moves_the_slab_with_it() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    orchestrator.create_slab(&slab(0.3)).unwrap();
    orchestrator
        .change_object_parameters(&["slab-001".to_string()], &[set("baseOffset", number(0.1))])
        .unwrap();
    let state = orchestrator.project_state().unwrap();
    let ground = &state.storeys[0];
    let entry = StoreyEntry {
        id: Some(ground.id.clone()),
        name: ground.name.clone(),
        elevation: 1.5,
        height: ground.height,
    };

    let result = orchestrator.change_storeys(&[entry]).unwrap();

    assert_accepted(&result);
    // Never stored: the record still has its offset, the top follows the Storey.
    assert_eq!(
        record(folder.path(), "slab-001")["parameters"]["baseOffset"],
        json!(0.1)
    );
    assert_eq!(scene_slab(&result, "slab-001"), (0.3, 1.6));
}

#[test]
fn the_syringe_gives_the_slab_the_presets_of_the_tool_but_keeps_its_outline_and_body() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    orchestrator.create_slab(&slab(0.3)).unwrap();
    let before = record(folder.path(), "slab-001");
    orchestrator
        .save_tool_presets(
            "slab",
            &[
                set("referenceSide", text("bottom")),
                set("function", text("baseSlab")),
                set("structure", text("thickness")),
                set("thickness", number(0.5)),
                set("baseOffset", number(2.0)),
                set("cutContourPen", number(5.0)),
                set("cutContourLineTypeRef", text("line-type-002")),
                set("surface", text("surface-002")),
            ],
        )
        .unwrap();

    let result = orchestrator.spray_tool_presets("slab-001").unwrap();

    assert_accepted(&result);
    assert_eq!(result.state.undo.as_deref(), Some("Spritze"));
    let after = record(folder.path(), "slab-001");
    assert_eq!(after["parameters"]["thickness"], json!(0.5));
    assert_eq!(after["parameters"]["function"], json!("baseSlab"));
    assert_eq!(after["parameters"]["referenceSide"], json!("bottom"));
    assert_eq!(after["parameters"]["cutContourPen"], json!(5));
    assert_eq!(
        after["parameters"]["cutContourLineTypeRef"],
        json!("line-type-002")
    );
    assert_eq!(after["parameters"]["surface"], json!("surface-002"));
    // Outline and Base Storey stay, and so does the top: the offset of the presets is the
    // place of the next slab, not of this one; the bottom line follows the body.
    assert_eq!(after["placement"], before["placement"]);
    assert_eq!(after["references"], before["references"]);
    assert_eq!(after["parameters"]["baseOffset"], json!(-0.5));
    assert_eq!(scene_slab(&result, "slab-001"), (0.5, 0.0));

    // A slab that has them already changes nothing.
    let again = orchestrator.spray_tool_presets("slab-001").unwrap();
    assert_accepted(&again);
    assert_eq!(again.state.undo.as_deref(), Some("Spritze"));

    orchestrator.undo().unwrap();
    assert_eq!(record(folder.path(), "slab-001"), before);
}
