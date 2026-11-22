//! „Tür anlegen“ (#335) on the open project, on the common path of every change
//! ([`Orchestrator::apply`] in `changes.rs`), like „Fenster anlegen“ (`window_creation.rs`): the
//! place the door tool chose in a wall, its anchor point and the quadrant of the second click
//! as hinge side and swing side, with the Werkzeug-Voreinstellungen of the tool *Tür*, one
//! change and one Undo Step.

use project_kernel::ProjectChange;
use serde::Deserialize;

use crate::tool_presets::new_parameters;
use crate::{
    ChangeResult, OpeningAnchor, Orchestrator, OrchestratorError, ParameterSetting, WallSide,
};

/// Input of „Tür anlegen“, as the UI sends it; lengths in metres.
#[derive(Debug, Clone, PartialEq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct NewDoor {
    /// ID of the wall the door goes into.
    pub host_ref: String,
    /// Distance of the anchor point along the axis of the wall from its start, as the
    /// tracker shows it.
    pub distance: f64,
    /// Which point of the door `distance` gives, from the Infobox.
    pub anchor: OpeningAnchor,
    /// The edge with the hinge, from the quadrant of the second click: `left` the one nearer
    /// the start of the axis, `right` the one nearer its end.
    pub hinge_side: WallSide,
    /// The side of the wall the leaf opens to, from the quadrant of the second click.
    pub swing_side: WallSide,
    /// The parameters of the door's Main Node, by the keys of its parameter list, e.g. the
    /// Werkzeug-Voreinstellungen: width, height, leaf, frame, Layer.
    pub parameters: Vec<ParameterSetting>,
}

impl Orchestrator {
    /// Creates the door `door` in the open project through „Änderung anwenden“ of the Project
    /// Kernel, then reloads the project through the kernel. An accepted door is the Undo Step
    /// „Tür anlegen“; its wall is built again with its hole.
    ///
    /// A Layer the project lacks falls back to the first Layer instead of blocking the door;
    /// [`ChangeResult::notice`] says so.
    ///
    /// A door the kernel blocks, e.g. one over another opening of the wall or one that does
    /// not touch it (a Validation Error; reaching beyond it is allowed, ADR 0018), is a result
    /// with
    /// [`crate::ChangeStatus::Blocked`] and the message „Die Tür wurde nicht angelegt: …“. An
    /// error means there is no open project, the host is no wall, a parameter is unknown or
    /// of the wrong kind, or the kernel could not read or write the project folder.
    pub fn create_door(&mut self, door: &NewDoor) -> Result<ChangeResult, OrchestratorError> {
        let snapshot = &self.current_project()?.snapshot;
        let (parameters, notice) = new_parameters(snapshot, "door", &door.parameters);
        let change = ProjectChange::CreateDoor(project_kernel::NewDoor {
            host_ref: door.host_ref.clone(),
            distance: door.distance,
            anchor: door.anchor.into(),
            hinge_side: door.hinge_side.into(),
            swing_side: door.swing_side.into(),
            parameters: parameters.into_iter().map(Into::into).collect(),
        });
        let mut result = self.apply(&change)?;
        result.add_notice(notice);
        Ok(result)
    }
}
