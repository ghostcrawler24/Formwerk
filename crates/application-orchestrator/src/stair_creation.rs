//! „Treppe anlegen“ (#604) on the open project, on the common path of every change
//! ([`Orchestrator::apply`] in `changes.rs`): the Walking Line the stair tool drew, the Storeys
//! it leads between and the Werkzeug-Voreinstellungen of the tool *Treppe*, one change and one
//! Undo Step.

use project_kernel::ProjectChange;
use serde::Deserialize;

use crate::{ChangeResult, Orchestrator, OrchestratorError, ParameterSetting};

/// Input of „Treppe anlegen“, as the UI sends it; lengths in metres.
#[derive(Debug, Clone, PartialEq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct NewStair {
    /// ID of the Storey the stair stands on, e.g. `storey-ground`.
    pub base_storey: String,
    /// ID of the Storey the stair leads to, higher than its Base Storey, e.g. `storey-upper`.
    pub top_storey: String,
    /// The Walking Line in plan: at least two points `[x, y]` from the Antritt at the bottom to
    /// the Austritt at the top, a landing at every corner.
    pub walking_line: Vec<[f64; 2]>,
    /// The settings of the stair, by the keys of its parameter list, e.g. the
    /// Werkzeug-Voreinstellungen: width, riserMode, construction, Layer. `baseStorey` and
    /// `topStorey` among them do not count.
    pub parameters: Vec<ParameterSetting>,
}

impl Orchestrator {
    /// Creates the stair `stair` in the open project through „Änderung anwenden“ of the Project
    /// Kernel, then makes the state after it the open one. An accepted stair is the Undo Step
    /// „Treppe anlegen“.
    ///
    /// A reference the project lacks falls back instead of blocking the stair: a Layer to the
    /// first Layer, the Building Material of a part to none; [`ChangeResult::notice`] says which.
    ///
    /// A stair the kernel blocks, e.g. one whose Walking Line has no room for its landings, is a
    /// result with [`crate::ChangeStatus::Blocked`] and the message „Die Treppe wurde nicht
    /// angelegt: …“. An error means there is no open project, a parameter is unknown, computed or
    /// of the wrong kind, or the kernel could not read or write the project folder.
    pub fn create_stair(&mut self, stair: &NewStair) -> Result<ChangeResult, OrchestratorError> {
        let (stair, notice) = stair.for_kernel(&self.current_project()?.snapshot);
        let mut result = self.apply(&ProjectChange::CreateStair(stair))?;
        result.add_notice(notice);
        Ok(result)
    }
}
