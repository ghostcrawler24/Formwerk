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
    /// „Kante versetzen“ (#311): edge `edge` goes `distance` across itself, away from the area
    /// the ring encloses for a positive distance; its neighbours follow.
    OffsetEdge { edge: u32, distance: f64 },
    /// „Alle Kanten versetzen“ (#311): every edge goes `distance` across itself, the ring grows
    /// for a positive distance and shrinks for a negative one.
    OffsetAll { distance: f64 },
    /// „Kante krümmen“ (#311): edge `edge` becomes the arc through its ends and `through`,
    /// `[x, y]`, or straight for a point on the chord.
    CurveEdge { edge: u32, through: [f64; 2] },
    /// „Kantenwinkel setzen“ (#313): the face of edge `edge`, a straight one, leans by `angle`
    /// degrees (-80 to 80), positive where its top reaches farther out of the slab; 0 upright.
    SetEdgeAngle { edge: u32, angle: f64 },
    /// „Kantenwinkel setzen“ for several edges at once (#322, the settings dialog of the slab):
    /// all `angles` are set or none; the `ring` of the edit is not read.
    SetEdgeAngles { angles: Vec<EdgeAngleSetting> },
}

/// One edge angle of [`OutlineOperation::SetEdgeAngles`]: edge `edge` of `ring` leans by
/// `angle` degrees (-80 to 80), upright without one.
#[derive(Debug, Clone, PartialEq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct EdgeAngleSetting {
    pub ring: OutlineRing,
    pub edge: u32,
    pub angle: Option<f64>,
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
            OutlineOperation::OffsetEdge { edge, distance } => Self::OffsetEdge {
                edge: edge as usize,
                distance,
            },
            OutlineOperation::OffsetAll { distance } => Self::OffsetAll { distance },
            OutlineOperation::CurveEdge { edge, through } => Self::CurveEdge {
                edge: edge as usize,
                through,
            },
            OutlineOperation::SetEdgeAngle { edge, angle } => Self::SetEdgeAngle {
                edge: edge as usize,
                angle,
            },
            OutlineOperation::SetEdgeAngles { angles } => Self::SetEdgeAngles {
                angles: angles
                    .into_iter()
                    .map(|setting| project_kernel::EdgeAngleSetting {
                        ring: setting.ring.into(),
                        edge: setting.edge as usize,
                        angle: setting.angle,
                    })
                    .collect(),
            },
        }
    }
}

impl Orchestrator {
    /// Does the operation of `edit` to a ring of its slab through „Änderung anwenden“ of the
    /// Project Kernel, then reloads the project through the kernel: one Undo Step named after
    /// the operation („Punkt einfügen“, „Punkt verschieben“, „Punkt löschen“, „Polygon addieren“,
    /// „Polygon abziehen“, „Kante versetzen“, „Alle Kanten versetzen“, „Kante krümmen“,
    /// „Kantenwinkel setzen“) that writes only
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
