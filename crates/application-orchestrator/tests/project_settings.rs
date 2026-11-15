//! The Project Settings of the open project and „Projekt-Einstellungen ändern“, at Seam B
//! (ADR 0001): the orchestrator hands the kernel's parameter list on with the values of
//! the project, shows the units in the project state and keeps an accepted change as the
//! Undo Step „Projekt-Einstellungen ändern“.

use application_orchestrator::{
    AngleUnit, AreaUnit, ChangeStatus, LengthUnit, ObjectParameter, OrchestratorError,
    ParameterGroup, ParameterKind, ParameterSetting, ParameterValue, ProjectUnits, VolumeUnit,
};

mod support;
use support::{FakeEngine, UserDataFolder, orchestrator_with};

fn set(key: &str, value: ParameterValue) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(value),
    }
}

fn text(value: &str) -> ParameterValue {
    ParameterValue::Text(value.to_string())
}

/// The files of the project folder without the repository.
fn project_files(folder: &std::path::Path) -> Vec<(String, Vec<u8>)> {
    support::folder_contents(folder)
        .into_iter()
        .filter(|(path, _)| !path.starts_with(".git/"))
        .collect()
}

#[test]
fn the_project_settings_come_as_parameter_list_with_values_and_the_units_in_the_state() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    assert_eq!(
        orchestrator.project_settings(),
        Err(OrchestratorError::NoOpenProject)
    );
    let opened = orchestrator.open_project(project.path()).unwrap();

    let settings = orchestrator.project_settings().unwrap();

    let length = settings
        .parameters
        .iter()
        .find(|parameter| parameter.key == "units.length")
        .unwrap();
    assert_eq!(length.kind, ParameterKind::Choice);
    assert_eq!(length.group, ParameterGroup::Units);
    assert_eq!(
        length
            .options
            .iter()
            .map(|option| option.value.as_str())
            .collect::<Vec<_>>(),
        ["m", "cm", "mm"]
    );
    let address = settings
        .parameters
        .iter()
        .find(|parameter| parameter.key == "projectInfo.address")
        .unwrap();
    assert_eq!(address.kind, ParameterKind::Text);
    assert!(settings.values.contains(&ObjectParameter {
        key: "units.length".to_string(),
        value: Some(text("m")),
        varied: false,
        origin: None,
    }));
    assert!(settings.values.contains(&ObjectParameter {
        key: "projectInfo.address".to_string(),
        value: None,
        varied: false,
        origin: None,
    }));
    assert_eq!(
        opened.units,
        ProjectUnits {
            length: LengthUnit::M,
            length_decimals: 2,
            area: AreaUnit::M2,
            area_decimals: 2,
            volume: VolumeUnit::M3,
            volume_decimals: 2,
            angle: AngleUnit::Deg,
            angle_decimals: 1,
        }
    );
}

#[test]
fn new_project_settings_are_one_undo_step_that_builds_no_wall_and_rueckgaengig_restores_the_files()
{
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();
    let files_before = project_files(project.path());
    let built_on_opening = engine.built_walls().len();

    let changed = orchestrator
        .change_project_settings(&[
            set("units.length", text("cm")),
            set("units.lengthDecimals", ParameterValue::Number(1.0)),
            set("name", text("Musterhaus")),
        ])
        .unwrap();

    assert_eq!(
        changed.status,
        ChangeStatus::Accepted,
        "{:?}",
        changed.message
    );
    assert_eq!(
        changed.state.undo.as_deref(),
        Some("Projekt-Einstellungen ändern")
    );
    assert_eq!(changed.state.units.length, LengthUnit::Cm);
    assert_eq!(changed.state.units.length_decimals, 1);
    assert_eq!(changed.state.name, "Musterhaus");
    assert_eq!(changed.state.scenes, opened.scenes);
    assert_eq!(
        engine.built_walls().len(),
        built_on_opening,
        "no wall goes to the engine again"
    );
    let changed_files = project_files(project.path())
        .into_iter()
        .filter(|file| !files_before.contains(file))
        .map(|(path, _)| path)
        .collect::<Vec<_>>();
    assert_eq!(changed_files, ["project.json"]);

    let undone = orchestrator.undo().unwrap();

    assert_eq!(undone.status, ChangeStatus::Accepted);
    assert_eq!(undone.state.units, opened.units);
    assert_eq!(project_files(project.path()), files_before);
}

#[test]
fn blocked_project_settings_name_the_kernels_errors_and_are_no_undo_step() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();

    let blocked = orchestrator
        .change_project_settings(&[set("units.areaDecimals", ParameterValue::Number(9.0))])
        .unwrap();

    assert_eq!(blocked.status, ChangeStatus::Blocked);
    assert_eq!(
        blocked.message.as_deref(),
        Some(
            "Die Projekt-Einstellungen wurden nicht geändert: \
             settings.units.areaDecimals must be a whole number from 0 to 6."
        )
    );
    assert_eq!(blocked.state, opened);
}
