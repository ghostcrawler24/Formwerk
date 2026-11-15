//! „Fenster anlegen“ (#331) on the open project, on the common path of every change
//! ([`Orchestrator::apply`] in `changes.rs`): the place the window tool chose in a wall, its
//! anchor point and exterior side, with the Werkzeug-Voreinstellungen of the tool *Fenster*,
//! one change and one Undo Step.

use project_kernel::ProjectChange;
use serde::{Deserialize, Serialize};

use crate::tool_presets::new_parameters;
use crate::{ChangeResult, Orchestrator, OrchestratorError, ParameterSetting};

/// Which point of a window or door its distance along the wall gives: its edge nearer the
/// start of the axis (`left`), its centre or its edge nearer the end (`right`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum OpeningAnchor {
    Left,
    Center,
    Right,
}

impl From<OpeningAnchor> for project_kernel::OpeningAnchor {
    fn from(anchor: OpeningAnchor) -> Self {
        match anchor {
            OpeningAnchor::Left => Self::Left,
            OpeningAnchor::Center => Self::Center,
            OpeningAnchor::Right => Self::Right,
        }
    }
}

/// A side of a wall, seen from the start of its axis to its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum WallSide {
    Left,
    Right,
}

impl From<WallSide> for project_kernel::WallSide {
    fn from(side: WallSide) -> Self {
        match side {
            WallSide::Left => Self::Left,
            WallSide::Right => Self::Right,
        }
    }
}

impl From<project_kernel::WallSide> for WallSide {
    fn from(side: project_kernel::WallSide) -> Self {
        match side {
            project_kernel::WallSide::Left => Self::Left,
            project_kernel::WallSide::Right => Self::Right,
        }
    }
}

/// Input of „Fenster anlegen“, as the UI sends it; lengths in metres.
#[derive(Debug, Clone, PartialEq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct NewWindow {
    /// ID of the wall the window goes into.
    pub host_ref: String,
    /// Distance of the anchor point along the axis of the wall from its start, as the
    /// tracker shows it.
    pub distance: f64,
    /// Which point of the window `distance` gives, from the Infobox.
    pub anchor: OpeningAnchor,
    /// The side of the wall that faces outside, from the second click.
    pub exterior_side: WallSide,
    /// The parameters of the window's Main Node, by the keys of its parameter list, e.g. the
    /// Werkzeug-Voreinstellungen: width, height, sill height, Layer.
    pub parameters: Vec<ParameterSetting>,
}

impl Orchestrator {
    /// Creates the window `window` in the open project through „Änderung anwenden“ of the
    /// Project Kernel, then reloads the project through the kernel. An accepted window is the
    /// Undo Step „Fenster anlegen“; its wall is built again with its hole.
    ///
    /// A Layer the project lacks falls back to the first Layer instead of blocking the
    /// window; [`ChangeResult::notice`] says so. A window reaching beyond its wall goes
    /// through with a Validation Warning.
    ///
    /// A window the kernel blocks, e.g. one over another opening of the wall, is a result
    /// with [`crate::ChangeStatus::Blocked`] and the message „Das Fenster wurde nicht
    /// angelegt: …“. An error means there is no open project, the host is no wall, a
    /// parameter is unknown or of the wrong kind, or the kernel could not read or write the
    /// project folder.
    pub fn create_window(&mut self, window: &NewWindow) -> Result<ChangeResult, OrchestratorError> {
        let snapshot = &self.current_project()?.snapshot;
        let (parameters, notice) = new_parameters(snapshot, "window", &window.parameters);
        let change = ProjectChange::CreateWindow(project_kernel::NewWindow {
            host_ref: window.host_ref.clone(),
            distance: window.distance,
            anchor: window.anchor.into(),
            exterior_side: window.exterior_side.into(),
            parameters: parameters.into_iter().map(Into::into).collect(),
        });
        let mut result = self.apply(&change)?;
        result.notice = notice;
        Ok(result)
    }
}
