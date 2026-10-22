//! „Kante krümmen“ on the open project, on the common path of every change
//! ([`Orchestrator::apply`] in `changes.rs`).

use project_kernel::ProjectChange;
use serde::Deserialize;

use crate::{ChangeResult, Orchestrator, OrchestratorError};

/// Input of „Kante krümmen“, as the UI sends it; in metres.
#[derive(Debug, Clone, PartialEq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct WallCurve {
    /// ID of the wall that is bent.
    pub wall_id: String,
    /// The point in plan, `[x, y]`, through which the arc runs afterwards; one on the chord
    /// between the ends makes the wall straight.
    pub through: [f64; 2],
}

impl Orchestrator {
    /// „Kante krümmen“: bends the wall `wall_curve.wall_id` of the open project so that it
    /// runs on the arc through the ends of its axis and `wall_curve.through`, through
    /// „Änderung anwenden“ of the Project Kernel, which sets `placement.arcAngle` from the
    /// three; a point on the chord makes it straight. The ends and their connections stay; a
    /// T joint on its body whose end leaves the reference line dissolves. An accepted change
    /// is the Undo Step „Kante krümmen“; the same arc again is none.
    ///
    /// A change the kernel blocks (e.g. an opening that no longer fits) is a result with
    /// [`crate::ChangeStatus::Blocked`] („Die Kante wurde nicht gekrümmt: …“). An error means
    /// there is no open project, the ID names no wall, the point lies on the line of the axis
    /// outside the wall, or the kernel could not read or write the project folder.
    pub fn curve_wall(
        &mut self,
        wall_curve: &WallCurve,
    ) -> Result<ChangeResult, OrchestratorError> {
        let change = ProjectChange::CurveWall(project_kernel::WallCurve {
            wall_id: wall_curve.wall_id.clone(),
            through: wall_curve.through,
        });
        self.apply(&change, "Kante krümmen", "Die Kante wurde nicht gekrümmt")
    }
}
