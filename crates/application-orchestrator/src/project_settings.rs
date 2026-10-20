//! The Project Settings (Projekt-Einstellungen) of the open project: their parameter list
//! with the project's values, for the dialog, the units in the project state, and
//! „Projekt-Einstellungen ändern“ on the path of `changes.rs`. What the settings are and
//! what is valid comes from the Project Kernel.

use project_kernel::ProjectChange;
use serde::Serialize;

use crate::changes::ChangeResult;
use crate::parameters::definition;
use crate::{
    ObjectParameter, Orchestrator, OrchestratorError, ParameterDefinition, ParameterSetting,
    ParameterValue,
};

/// The Project Settings for the dialog: the parameter list and the value of each of its
/// parameters (never `varied`).
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSettings {
    pub parameters: Vec<ParameterDefinition>,
    pub values: Vec<ObjectParameter>,
}

/// The units lengths, areas, volumes and angles are entered and shown in, each with its
/// decimals. Stored is always m, m², m³ and degrees.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ProjectUnits {
    pub length: LengthUnit,
    pub length_decimals: u32,
    pub area: AreaUnit,
    pub area_decimals: u32,
    pub volume: VolumeUnit,
    pub volume_decimals: u32,
    pub angle: AngleUnit,
    pub angle_decimals: u32,
}

/// The unit of lengths: metres, centimetres or millimetres.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum LengthUnit {
    M,
    Cm,
    Mm,
}

/// The unit of areas: square metres.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum AreaUnit {
    M2,
}

/// The unit of volumes: cubic metres.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum VolumeUnit {
    M3,
}

/// The unit of angles: degrees.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum AngleUnit {
    Deg,
}

impl From<project_kernel::ProjectUnits> for ProjectUnits {
    fn from(units: project_kernel::ProjectUnits) -> Self {
        Self {
            length: match units.length {
                project_kernel::LengthUnit::Metre => LengthUnit::M,
                project_kernel::LengthUnit::Centimetre => LengthUnit::Cm,
                project_kernel::LengthUnit::Millimetre => LengthUnit::Mm,
            },
            length_decimals: units.length_decimals,
            area: match units.area {
                project_kernel::AreaUnit::SquareMetre => AreaUnit::M2,
            },
            area_decimals: units.area_decimals,
            volume: match units.volume {
                project_kernel::VolumeUnit::CubicMetre => VolumeUnit::M3,
            },
            volume_decimals: units.volume_decimals,
            angle: match units.angle {
                project_kernel::AngleUnit::Degree => AngleUnit::Deg,
            },
            angle_decimals: units.angle_decimals,
        }
    }
}

impl Orchestrator {
    /// The Project Settings of the open project: the kernel's parameter list (project
    /// name, project info, units, reference elevation) with the value of each parameter,
    /// missing ones as their defaults. An error without an open project.
    pub fn project_settings(&self) -> Result<ProjectSettings, OrchestratorError> {
        let snapshot = &self.current_project()?.snapshot;
        Ok(ProjectSettings {
            parameters: project_kernel::project_settings_parameter_list()
                .into_iter()
                .map(|parameter| definition(snapshot, parameter))
                .collect(),
            values: project_kernel::project_settings(snapshot)
                .values()
                .into_iter()
                .map(|setting| ObjectParameter {
                    key: setting.key,
                    value: setting.value.map(ParameterValue::from),
                    varied: false,
                })
                .collect(),
        })
    }

    /// „Projekt-Einstellungen ändern“: gives `project.json` of the open project the values
    /// of `settings` and nothing else, through „Änderung anwenden“ of the Project Kernel. An
    /// accepted change is one Undo Step „Projekt-Einstellungen ändern“; no component
    /// changes, whatever the units, and no wall goes to the engine again.
    ///
    /// A change the kernel blocks (e.g. 9 decimals) is a result with
    /// [`crate::ChangeStatus::Blocked`] („Die Projekt-Einstellungen wurden nicht geändert:
    /// …“). An error means there is no open project, the kernel refuses the change as
    /// invalid (an unknown key, a value of the wrong kind, an empty project name), or it
    /// could not read or write the project folder.
    pub fn change_project_settings(
        &mut self,
        settings: &[ParameterSetting],
    ) -> Result<ChangeResult, OrchestratorError> {
        let change = ProjectChange::ChangeProjectSettings(
            settings
                .iter()
                .map(|setting| project_kernel::ParameterSetting {
                    key: setting.key.clone(),
                    value: setting.value.clone().map(Into::into),
                })
                .collect(),
        );
        self.apply(
            &change,
            "Projekt-Einstellungen ändern",
            "Die Projekt-Einstellungen wurden nicht geändert",
        )
    }
}
