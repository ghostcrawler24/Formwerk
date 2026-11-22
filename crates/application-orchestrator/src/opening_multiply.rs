//! „Öffnung multiplizieren“ (#339) on the open project, on the common path of every change
//! ([`Orchestrator::apply`] in `changes.rs`).

use project_kernel::ProjectChange;
use serde::Deserialize;

use crate::{ChangeResult, Orchestrator, OrchestratorError};

/// A row of copies of a window or door, as the UI sends it; the distance in metres.
#[derive(Debug, Clone, PartialEq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct MultiplyOpening {
    /// ID of the window or door to copy.
    pub entity_id: String,
    /// The number of copies, at least one.
    pub count: u32,
    /// The distance between two copies along the axis of the wall, and from the original to
    /// the first copy; negative towards the start of the axis.
    pub distance: f64,
}

impl Orchestrator {
    /// „Öffnung multiplizieren“: `count` copies of the window or door `entity_id` along its
    /// wall at `distance` from each other, through „Änderung anwenden“ of the Project Kernel;
    /// each copy gets a new ID and a file of its own in the folder of the wall. One change and
    /// one Undo Step.
    ///
    /// A copy that does not touch its wall or overlaps another opening is a Validation Error
    /// and a result with [`crate::ChangeStatus::Blocked`] („Die Öffnung wurde nicht
    /// multipliziert: …“); one that reaches beyond it is allowed (ADR 0018). An error means there is no open project, the
    /// ID names no window or door, there is no copy, the distance is not finite, or the kernel
    /// could not read or write the project folder.
    pub fn multiply_opening(
        &mut self,
        multiply: &MultiplyOpening,
    ) -> Result<ChangeResult, OrchestratorError> {
        let change = ProjectChange::MultiplyOpening(project_kernel::MultiplyOpening {
            entity_id: multiply.entity_id.clone(),
            count: multiply.count,
            distance: multiply.distance,
        });
        self.apply(&change)
    }
}
