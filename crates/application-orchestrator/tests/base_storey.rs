//! Bezugsgeschoss von Wand und Decke (#324) at Seam B (ADR 0001): a new `baseStorey` in
//! „Einstellungen ändern“ puts the wall in the scene of the new Storey, as one Undo Step that
//! Rückgängig brings back; the field stands in the parameter list of the wall and not in the
//! Werkzeug-Voreinstellungen.

use application_orchestrator::{ChangeStatus, ParameterSetting, ParameterValue};

mod support;
use support::{FakeEngine, UserDataFolder, orchestrator_with, walls_on};

fn base_storey(storey: &str) -> ParameterSetting {
    ParameterSetting {
        key: "baseStorey".to_string(),
        value: Some(ParameterValue::Text(storey.to_string())),
    }
}

#[test]
fn a_wall_with_a_new_base_storey_stands_in_the_scene_of_that_storey_and_rueckgaengig_brings_it_back()
 {
    let user_data = UserDataFolder::new();
    // wall-001 and wall-003 on the ground Storey, wall-002 on the upper one.
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();

    let changed = orchestrator
        .change_object_parameters(&["wall-003".to_string()], &[base_storey("storey-upper")])
        .unwrap();

    assert_eq!(
        changed.status,
        ChangeStatus::Accepted,
        "{:?}",
        changed.message
    );
    assert_eq!(changed.state.undo.as_deref(), Some("Einstellungen ändern"));
    assert_eq!(walls_on(&changed.state, "storey-ground"), ["wall-001"]);
    assert_eq!(
        walls_on(&changed.state, "storey-upper"),
        ["wall-002", "wall-003"]
    );
    let values = orchestrator
        .object_parameters(&["wall-003".to_string()])
        .unwrap();
    let value = values
        .iter()
        .find(|value| value.key == "baseStorey")
        .unwrap();
    assert_eq!(
        value.value,
        Some(ParameterValue::Text("storey-upper".to_string()))
    );

    let undone = orchestrator.undo().unwrap();

    assert_eq!(undone.status, ChangeStatus::Accepted);
    assert_eq!(undone.state.scenes, opened.scenes);
}

#[test]
fn the_base_storey_is_no_field_of_the_tool_presets() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();

    for tool in ["wall", "slab"] {
        let presets = orchestrator.tool_presets(tool).unwrap();
        assert!(
            presets.iter().all(|preset| preset.key != "baseStorey"),
            "{tool}"
        );
    }
}
