//! „Umriss bearbeiten“ (#309) on the open project, on the common path of every change
//! ([`Orchestrator::apply`] in `changes.rs`): an operation of the Pet Palette on a point or an
//! edge of the outline or a cut-out of a slab, one change and one Undo Step named after it.

use project_kernel::ProjectChange;
use serde::Deserialize;

use crate::slab_creation::OutlinePoint;
use crate::{ChangeResult, Orchestrator, OrchestratorError};

/// Input of „Umriss bearbeiten“, as the UI sends it; lengths in metres.
#[derive(Debug, Clone, PartialEq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SlabOutlineEdit {
    /// ID of the slab, e.g. `slab-001`.
    pub slab_id: String,
    /// The ring edited: the outline or a cut-out.
    pub ring: OutlineRing,
    /// What is done to the ring.
    pub operation: OutlineOperation,
}

/// A ring of a slab, by its `kind`: its outline, or the cut-out at `index` of
/// `placement.cutouts`, from 0 (cut-out k = index + 1).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, specta::Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum OutlineRing {
    Outline,
    Cutout { index: u32 },
}

/// What „Umriss bearbeiten“ does to a ring, by its `kind`. Points and edges are counted from 0
/// in the order of the ring; edge `i` runs from point `i` to the next one.
#[derive(Debug, Clone, PartialEq, Deserialize, specta::Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum OutlineOperation {
    /// „Punkt einfügen“: a new point after point `edge`, at `point`, `[x, y]`.
    InsertPoint { edge: u32, point: [f64; 2] },
    /// „Punkt verschieben“: point `index` goes to `to`, `[x, y]`.
    MovePoint { index: u32, to: [f64; 2] },
    /// „Punkt löschen“: point `index` goes, while three stay.
    DeletePoint { index: u32 },
    /// „Polygon addieren“ (#310): the polygon `ring`, in the format of the outline, is united
    /// with the ring.
    AddPolygon { ring: Vec<OutlinePoint> },
    /// „Polygon abziehen“ (#310): the polygon `ring` is taken from the ring.
    SubtractPolygon { ring: Vec<OutlinePoint> },
}

impl From<OutlineRing> for project_kernel::OutlineRing {
    fn from(ring: OutlineRing) -> Self {
        match ring {
            OutlineRing::Outline => Self::Outline,
            OutlineRing::Cutout { index } => Self::Cutout(index as usize),
        }
    }
}

impl From<OutlineOperation> for project_kernel::OutlineOperation {
    fn from(operation: OutlineOperation) -> Self {
        match operation {
            OutlineOperation::InsertPoint { edge, point } => Self::InsertPoint {
                edge: edge as usize,
                point,
            },
            OutlineOperation::MovePoint { index, to } => Self::MovePoint {
                index: index as usize,
                to,
            },
            OutlineOperation::DeletePoint { index } => Self::DeletePoint {
                index: index as usize,
            },
            OutlineOperation::AddPolygon { ring } => Self::AddPolygon {
                ring: ring.iter().map(Into::into).collect(),
            },
            OutlineOperation::SubtractPolygon { ring } => Self::SubtractPolygon {
                ring: ring.iter().map(Into::into).collect(),
            },
        }
    }
}

impl Orchestrator {
    /// Does the operation of `edit` to a ring of its slab through „Änderung anwenden“ of the
    /// Project Kernel, then reloads the project through the kernel: one Undo Step named after
    /// the operation („Punkt einfügen“, „Punkt verschieben“, „Punkt löschen“, „Polygon addieren“,
    /// „Polygon abziehen“) that writes only
    /// the slab's record. The kernel normalises the result like a new cut-out: a cut-out
    /// brought onto or beyond the outline becomes an indentation of it.
    ///
    /// An error means there is no open project, the ID is no slab, the slab lacks the ring,
    /// point or edge, the ring would cross itself or lose one of its last three points (the
    /// kernel's reason in the message), or the kernel could not read or write the project
    /// folder.
    pub fn edit_slab_outline(
        &mut self,
        edit: &SlabOutlineEdit,
    ) -> Result<ChangeResult, OrchestratorError> {
        self.apply(&ProjectChange::EditSlabOutline(
            project_kernel::SlabOutlineEdit {
                slab_id: edit.slab_id.clone(),
                ring: edit.ring.into(),
                operation: edit.operation.clone().into(),
            },
        ))
    }
}
