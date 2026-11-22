//! „Öffnung verschieben“ (#337) on the open project, on the common path of every change
//! ([`Orchestrator::apply`] in `changes.rs`).

use project_kernel::ProjectChange;
use serde::Deserialize;

use crate::{ChangeResult, Orchestrator, OrchestratorError};

/// The new centre of a window or door, as the UI sends it; in metres.
#[derive(Debug, Clone, PartialEq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct OpeningMove {
    /// ID of the window or door.
    pub entity_id: String,
    /// The distance of its centre from the start of the axis of its wall, along the axis.
    pub center_distance: f64,
}

impl Orchestrator {
    /// „Öffnung verschieben“: moves the windows and doors `moves` of the open project along
    /// their walls to their new centres, through „Änderung anwenden“ of the Project Kernel;
    /// only the centre of each file changes. One change and one Undo Step, also for several
    /// openings in different walls; the same centres again are none.
    ///
    /// An opening that reaches beyond its wall afterwards is accepted (ADR 0018); one that no
    /// longer touches it or overlaps another opening is a result with
    /// [`crate::ChangeStatus::Blocked`] („Die Öffnung wurde nicht verschoben: …“). An error
    /// means there is no open project, an ID names no window or door, a centre is not
    /// finite, or the kernel could not read or write the project folder.
    pub fn move_openings(
        &mut self,
        moves: &[OpeningMove],
    ) -> Result<ChangeResult, OrchestratorError> {
        let change = ProjectChange::MoveOpenings(
            moves
                .iter()
                .map(|opening| project_kernel::OpeningMove {
                    entity_id: opening.entity_id.clone(),
                    center_distance: opening.center_distance,
                })
                .collect(),
        );
        self.apply(&change)
    }
}
