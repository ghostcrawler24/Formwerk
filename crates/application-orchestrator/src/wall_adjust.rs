//! „Anpassen“ on the open project, on the common path of every change
//! ([`Orchestrator::apply`] in `changes.rs`): the selected walls lengthened or shortened up to
//! a target wall in one change and one Undo Step, with a notice for the walls parallel to it.

use project_kernel::ProjectChange;
use serde::Deserialize;

use crate::{ChangeResult, Orchestrator, OrchestratorError};

/// Input of „Anpassen“, as the UI sends it.
#[derive(Debug, Clone, PartialEq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct WallAdjust {
    /// IDs of the straight walls that are lengthened or shortened, at least one.
    pub wall_ids: Vec<String>,
    /// ID of the straight wall they go up to (Ziel-Wand), which is not one of them.
    pub target_wall: String,
}

impl Orchestrator {
    /// „Anpassen“: lengthens or shortens each of the straight walls `adjust.wall_ids` of the
    /// open project at its end nearer to the straight wall `adjust.target_wall`, up to the
    /// line through its reference line, through „Änderung anwenden“ of the Project Kernel,
    /// then reloads the project. The end is connected to the target as a T strictly between
    /// its ends, as a corner on one of its ends. An accepted change is the Undo Step
    /// „Anpassen“.
    ///
    /// Walls parallel to the target stay as they are; [`ChangeResult::notice`] names them
    /// („Parallel zur Ziel-Wand und daher nicht angepasst: wall-005.“), also when they are
    /// all there is, which changes no file and is no Undo Step.
    ///
    /// A change the kernel blocks (a window or door in the part cut off) is a result with
    /// [`crate::ChangeStatus::Blocked`] („Die Wände wurden nicht angepasst: …“). An error
    /// means there is no open project, there are no walls, the target is among them, an ID
    /// names no wall, a wall is an arc wall, or the kernel could not read or write the
    /// project folder.
    pub fn adjust_walls(&mut self, adjust: &WallAdjust) -> Result<ChangeResult, OrchestratorError> {
        let adjust = project_kernel::WallAdjust {
            wall_ids: adjust.wall_ids.clone(),
            target_wall: adjust.target_wall.clone(),
        };
        let parallel =
            project_kernel::parallel_to_target(&self.current_project()?.snapshot, &adjust);
        let change = ProjectChange::AdjustWalls(adjust);
        let mut result = self.apply(&change, "Anpassen", "Die Wände wurden nicht angepasst")?;
        if !parallel.is_empty() {
            result.notice = Some(format!(
                "Parallel zur Ziel-Wand und daher nicht angepasst: {}.",
                parallel.join(", ")
            ));
        }
        Ok(result)
    }
}
