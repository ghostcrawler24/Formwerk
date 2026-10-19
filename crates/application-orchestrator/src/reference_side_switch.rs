//! „Bezugsseite umschalten“ on the open project, on the common path of every change
//! ([`Orchestrator::apply`] in `changes.rs`).

use project_kernel::ProjectChange;

use crate::{ChangeResult, Orchestrator, OrchestratorError};

impl Orchestrator {
    /// Gives each of the walls `wall_ids` of the open project the next Reference Side
    /// (`left`, `center`, `right`, then `left` again) through „Änderung anwenden“ of the
    /// Project Kernel, then reloads the project. The body of each wall stays where it is;
    /// its axis jumps to the new reference line. An accepted change is one Undo Step
    /// „Bezugsseite ändern“ for all of them.
    ///
    /// A change the kernel blocks is a result with [`crate::ChangeStatus::Blocked`] and the
    /// message „Die Bezugsseite wurde nicht geändert: …“. An error means there is no open
    /// project, no ID, an ID that names no wall with readable parameters, or the kernel
    /// could not read or write the project folder.
    pub fn switch_reference_sides(
        &mut self,
        wall_ids: &[String],
    ) -> Result<ChangeResult, OrchestratorError> {
        let change = ProjectChange::SwitchReferenceSides(wall_ids.to_vec());
        self.apply(
            &change,
            "Bezugsseite ändern",
            "Die Bezugsseite wurde nicht geändert",
        )
    }
}
