//! „Lauflinie bearbeiten“ (#610) on the open project, on the common path of every change
//! ([`Orchestrator::apply`] in `changes.rs`): an operation of the Pet Palette on a point or a
//! piece of the Walking Line of a stair, one change and one Undo Step named after it.

use project_kernel::ProjectChange;
use serde::Deserialize;

use crate::{ChangeResult, Orchestrator, OrchestratorError};

/// Input of „Lauflinie bearbeiten“, as the UI sends it; lengths in metres.
#[derive(Debug, Clone, PartialEq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct WalkingLineEdit {
    /// ID of the stair, e.g. `stair-001`.
    pub stair_id: String,
    /// What is done to its Walking Line.
    pub operation: WalkingLineOperation,
}

/// What „Lauflinie bearbeiten“ does, by its `kind`. Points and pieces are counted from 0, from
/// the Antritt to the Austritt; piece `i` runs from point `i` to point `i + 1`.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, specta::Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum WalkingLineOperation {
    /// „Knick einfügen“: a new point on piece `segment`, at `point`, `[x, y]`.
    InsertPoint { segment: u32, point: [f64; 2] },
    /// „Punkt der Lauflinie verschieben“: point `index` goes to `to`, `[x, y]`.
    MovePoint { index: u32, to: [f64; 2] },
    /// „Knick löschen“: point `index` goes, while two stay.
    DeletePoint { index: u32 },
}

impl From<WalkingLineOperation> for project_kernel::WalkingLineOperation {
    fn from(operation: WalkingLineOperation) -> Self {
        match operation {
            WalkingLineOperation::InsertPoint { segment, point } => Self::InsertPoint {
                segment: segment as usize,
                point,
            },
            WalkingLineOperation::MovePoint { index, to } => Self::MovePoint {
                index: index as usize,
                to,
            },
            WalkingLineOperation::DeletePoint { index } => Self::DeletePoint {
                index: index as usize,
            },
        }
    }
}

impl Orchestrator {
    /// Does the operation of `edit` to the Walking Line of its stair through „Änderung anwenden“
    /// of the Project Kernel, then makes the state after it the open one: one Undo Step named
    /// after the operation („Knick einfügen“, „Punkt der Lauflinie verschieben“, „Knick
    /// löschen“) that writes only the stair's record.
    ///
    /// A Walking Line on which no stair can be built, e.g. one without room for its landings, is
    /// a result with [`crate::ChangeStatus::Blocked`]. An error means there is no open project,
    /// the ID is no stair, its Walking Line lacks the point or piece or would lose one of its
    /// last two points, or the kernel could not read or write the project folder.
    pub fn edit_walking_line(
        &mut self,
        edit: &WalkingLineEdit,
    ) -> Result<ChangeResult, OrchestratorError> {
        self.apply(&ProjectChange::EditWalkingLine(edit.for_kernel()))
    }
}
