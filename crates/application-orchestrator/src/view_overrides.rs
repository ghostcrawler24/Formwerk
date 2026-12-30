//! The View Overrides (#591) of the open project: how a component is drawn in one floor plan
//! View, in all its Saved Views and in no other View. „Darstellung in View ändern“ and
//! „Darstellung in View zurücksetzen“ go the common path of every change
//! ([`Orchestrator::apply`] in `changes.rs`), each one Undo Step for all components chosen.
//! What an override may say is in `view_override.rs` of the kernel, its place in the order of
//! the drawing in `scene/appearance.rs`, what it hides in `scene/visibility.rs`.

use project_kernel::{ProjectChange, ProjectSnapshot, ViewOverrideReset, ViewOverrideSetting};
use serde::Serialize;

use crate::parameters::definition;
use crate::{ChangeResult, Orchestrator, OrchestratorError, ParameterDefinition, ParameterSetting};

/// A View Override of the open project (#591).
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ProjectViewOverride {
    /// ID of the override, e.g. `override-001`.
    pub id: String,
    /// ID of its View, e.g. `view-001`.
    pub view_id: String,
    /// ID of the component it draws; the project may lack it. `null` if its record names none.
    pub entity_id: Option<String>,
    /// The fields it has, by the keys of [`Orchestrator::view_override_parameters`].
    pub values: Vec<ParameterSetting>,
}

/// The View Overrides of `snapshot`, by path: a later one of the same component in the same
/// View goes before an earlier one.
pub(crate) fn view_overrides_of(snapshot: &ProjectSnapshot) -> Vec<ProjectViewOverride> {
    snapshot
        .view_overrides()
        .iter()
        .map(|view_override| ProjectViewOverride {
            id: view_override.id().to_string(),
            view_id: view_override.view_id().to_string(),
            entity_id: view_override.related_object_reference().map(String::from),
            values: project_kernel::view_override_values(snapshot, view_override)
                .into_iter()
                .filter_map(|setting| {
                    Some(ParameterSetting {
                        value: Some(setting.value?.into()),
                        key: setting.key,
                    })
                })
                .collect(),
        })
        .collect()
}

impl Orchestrator {
    /// The fields of a View Override: Sichtbarkeit, Stift, Farbe, Füllung and Linientyp, each
    /// optional, with the Line Types of the open project as options. An error without an open
    /// project.
    pub fn view_override_parameters(&self) -> Result<Vec<ParameterDefinition>, OrchestratorError> {
        let snapshot = &self.current_project()?.snapshot;
        Ok(project_kernel::view_override_parameter_list()
            .into_iter()
            .map(|parameter| definition(snapshot, parameter))
            .collect())
    }

    /// „Darstellung in View ändern“: draws the components `entity_ids` by `settings` in the
    /// floor plan View `view_id`. A field without a value leaves the override, the other fields
    /// stay; one that keeps no field is removed. Accepted, it is one Undo Step. An error means
    /// there is no open project, the project folder could not be read or written, or the kernel
    /// refuses the change with the reason: a field that is not about the drawing (e.g.
    /// `offset`), an unknown View or component, one on another Storey, or no component.
    pub fn set_view_override(
        &mut self,
        view_id: &str,
        entity_ids: &[String],
        settings: Vec<ParameterSetting>,
    ) -> Result<ChangeResult, OrchestratorError> {
        self.apply(&ProjectChange::SetViewOverride(ViewOverrideSetting {
            view_id: view_id.to_string(),
            entity_ids: entity_ids.to_vec(),
            settings: settings.into_iter().map(Into::into).collect(),
        }))
    }

    /// „Darstellung in View zurücksetzen“: removes the View Overrides `ids` names in the View
    /// `view_id`: by the IDs of their components, or by their own, e.g. where the component is
    /// missing. A component without one stays as it is. Accepted, it is one Undo Step. An error
    /// means there is no open project, or the kernel refuses the change (an unknown View or ID,
    /// no ID).
    pub fn reset_view_overrides(
        &mut self,
        view_id: &str,
        ids: &[String],
    ) -> Result<ChangeResult, OrchestratorError> {
        self.apply(&ProjectChange::ResetViewOverrides(ViewOverrideReset {
            view_id: view_id.to_string(),
            ids: ids.to_vec(),
        }))
    }
}
