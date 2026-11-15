//! „Gefälle setzen“, „Gefälle verschieben“, „Gefälle drehen“ and „Gefälle löschen“ (#314) on
//! the open project, on the common path of every change ([`Orchestrator::apply`] in
//! `changes.rs`): one operation on the slope arrows of a slab, one change and one Undo Step;
//! „Teilungslinie setzen“, „Teilungslinie verschieben“, „Teilungslinie drehen“ and
//! „Teilungslinie löschen“ (#315) are operations of the same change on its slope dividers.

use project_kernel::ProjectChange;
use serde::Deserialize;

use crate::{ChangeResult, Orchestrator, OrchestratorError};

/// Input of the change on the slopes of a slab, as the UI sends it.
#[derive(Debug, Clone, PartialEq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SlabSlopeEdit {
    /// ID of the slab, e.g. `slab-001`.
    pub slab_id: String,
    /// What happens to its slopes.
    pub operation: SlopeOperation,
}

/// An operation on the slope arrows of a slab, or on its slope dividers (#315), by its
/// `kind`; `index` counts the entries of `parameters.slopes`, or of
/// `parameters.slopeDividers`, from 0.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, specta::Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SlopeOperation {
    /// „Gefälle setzen“: `slope` as a new last arrow, or in place of the arrow `index`.
    Set { index: Option<u32>, slope: NewSlope },
    /// „Gefälle verschieben“: the start of the arrow `index` moves by `offset`, `[dx, dy]`
    /// in metres.
    Move { index: u32, offset: [f64; 2] },
    /// „Gefälle drehen“: the arrow `index` points along `direction`, `[dx, dy]` of any
    /// length but 0.
    Turn { index: u32, direction: [f64; 2] },
    /// „Gefälle löschen“: the arrow `index` goes.
    Delete { index: u32 },
    /// „Teilungslinie setzen“: the slope divider from `from` to `to`, `[x, y]` in metres, as a
    /// new last one, or in place of the slope divider `index`.
    SetDivider {
        index: Option<u32>,
        from: [f64; 2],
        to: [f64; 2],
    },
    /// „Teilungslinie verschieben“: both ends of the slope divider `index` move by `offset`,
    /// `[dx, dy]` in metres.
    MoveDivider { index: u32, offset: [f64; 2] },
    /// „Teilungslinie drehen“: the slope divider `index` turns about its end at `centre`,
    /// `[x, y]` in metres, which stays; its other end goes to `to`.
    TurnDivider {
        index: u32,
        centre: [f64; 2],
        to: [f64; 2],
    },
    /// „Teilungslinie löschen“: the slope divider `index` goes.
    DeleteDivider { index: u32 },
}

/// A slope arrow as „Gefälle setzen“ gets it; the UI turns a value in % or ° into the ratio.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct NewSlope {
    /// Start of the arrow in plan, `[x, y]` in metres; there the slab lies as without slope.
    pub start: [f64; 2],
    /// The way the slab falls, `[dx, dy]` of any length but 0.
    pub direction: [f64; 2],
    /// The slope as a ratio of height to length, 0 or more (0.02 is 2 %).
    pub slope: f64,
    /// The number of the layer in slope from the top (1 the topmost); `null` for the whole
    /// slab.
    pub layer: Option<u32>,
}

impl From<NewSlope> for project_kernel::NewSlope {
    fn from(slope: NewSlope) -> Self {
        Self {
            start: slope.start,
            direction: slope.direction,
            slope: slope.slope,
            layer: slope.layer,
        }
    }
}

impl From<SlopeOperation> for project_kernel::SlopeOperation {
    fn from(operation: SlopeOperation) -> Self {
        let index = |index: u32| index as usize;
        match operation {
            SlopeOperation::Set { index: at, slope } => Self::Set {
                index: at.map(index),
                slope: slope.into(),
            },
            SlopeOperation::Move { index: at, offset } => Self::Move {
                index: index(at),
                offset,
            },
            SlopeOperation::Turn {
                index: at,
                direction,
            } => Self::Turn {
                index: index(at),
                direction,
            },
            SlopeOperation::Delete { index: at } => Self::Delete { index: index(at) },
            SlopeOperation::SetDivider {
                index: at,
                from,
                to,
            } => Self::SetDivider {
                index: at.map(index),
                from,
                to,
            },
            SlopeOperation::MoveDivider { index: at, offset } => Self::MoveDivider {
                index: index(at),
                offset,
            },
            SlopeOperation::TurnDivider {
                index: at,
                centre,
                to,
            } => Self::TurnDivider {
                index: index(at),
                centre,
                to,
            },
            SlopeOperation::DeleteDivider { index: at } => Self::DeleteDivider { index: index(at) },
        }
    }
}

impl Orchestrator {
    /// Does the operation of `edit` on the slopes of its slab through „Änderung anwenden“ of
    /// the Project Kernel, then reloads the project through the kernel: one Undo Step named
    /// after the operation, e.g. „Gefälle setzen“, that writes only the slab's record.
    ///
    /// A slope the kernel blocks, e.g. one naming a layer the slab lacks, is a result with
    /// [`crate::ChangeStatus::Blocked`] and the message „Das Gefälle wurde nicht gesetzt: …“;
    /// so is a slope divider outside the outline (#315), „Die Teilungslinie wurde nicht
    /// gesetzt: …“.
    /// An error means there is no open project, the ID is no slab, the index names no slope,
    /// the direction has no length or the slope is negative (the kernel's reason in the
    /// message), or the kernel could not read or write the project folder.
    pub fn edit_slab_slope(
        &mut self,
        edit: &SlabSlopeEdit,
    ) -> Result<ChangeResult, OrchestratorError> {
        self.apply(&ProjectChange::EditSlabSlope(
            project_kernel::SlabSlopeEdit {
                slab_id: edit.slab_id.clone(),
                operation: edit.operation.into(),
            },
        ))
    }
}
