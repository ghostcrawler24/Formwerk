//! „In andere Wand verschieben“ (#338) on the open project, on the common path of every change
//! ([`Orchestrator::apply`] in `changes.rs`).

use project_kernel::ProjectChange;
use serde::Deserialize;

use crate::{ChangeResult, Orchestrator, OrchestratorError};

/// The new host and the new centre of a window or door, as the UI sends it; in metres.
#[derive(Debug, Clone, PartialEq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct OpeningRehost {
    /// ID of the window or door.
    pub entity_id: String,
    /// ID of the wall that hosts it from now on.
    pub host_ref: String,
    /// The distance of its centre from the start of the axis of the new wall, along the axis.
    pub center_distance: f64,
}

impl Orchestrator {
    /// „In andere Wand verschieben“: puts the window or door `rehost.entityId` into the wall
    /// `rehost.hostRef` at the new centre, through „Änderung anwenden“ of the Project Kernel.
    /// It keeps its ID and values; its file goes into the folder of the new wall, which Git
    /// shows as a rename. A wall running the other way swaps the sides, so that outside stays
    /// outside. One Undo Step; undoing brings the old path back.
    ///
    /// An opening that does not touch its new wall or overlaps another opening of it is a new
    /// Validation Error and a result with [`crate::ChangeStatus::Blocked`] („Die Öffnung wurde
    /// nicht in die andere Wand verschoben: …“); one that reaches beyond it is allowed (ADR
    /// 0018). An error means there is no open
    /// project, the ID names no window or door, the host no wall, the centre is not finite, or
    /// the kernel could not read or write the project folder.
    pub fn rehost_opening(
        &mut self,
        rehost: &OpeningRehost,
    ) -> Result<ChangeResult, OrchestratorError> {
        let change = ProjectChange::RehostOpening(project_kernel::OpeningRehost {
            entity_id: rehost.entity_id.clone(),
            host_ref: rehost.host_ref.clone(),
            center_distance: rehost.center_distance,
        });
        self.apply(&change)
    }
}
