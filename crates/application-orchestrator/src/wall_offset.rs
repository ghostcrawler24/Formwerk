//! „Versetzen“, on the path of `changes.rs`: the Project Kernel's `OffsetWall` with the
//! Undo Step „Versetzen“.

use project_kernel::ProjectChange;

use crate::{ChangeResult, Orchestrator, OrchestratorError};

impl Orchestrator {
    /// „Versetzen“: the wall `wall_id` goes `distance` metres across its axis, positive to
    /// its left seen from its start to its end, in parallel or, on an arc, concentrically.
    /// Straight neighbours at its corners follow to the new intersection and stay
    /// connected; T joints whose end leaves the reference line dissolve. The thickness
    /// stays. A distance of 0 changes nothing and is no Undo Step; a distance that is not
    /// finite, an ID that is no wall and an arc offset onto its centre are an error.
    pub fn offset_wall(
        &mut self,
        wall_id: &str,
        distance: f64,
    ) -> Result<ChangeResult, OrchestratorError> {
        let change = ProjectChange::OffsetWall {
            wall_id: wall_id.to_string(),
            distance,
        };
        self.apply(&change, "Versetzen", "Die Wand wurde nicht versetzt")
    }
}
