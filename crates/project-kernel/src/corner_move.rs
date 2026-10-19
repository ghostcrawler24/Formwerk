//! „Ecke verschieben“ (Strecken): one end of a wall's axis goes to a target point in plan,
//! the other end stays. Only x and y of that axis point change, rounded to 1e-9 m; z and
//! everything else in the record stay as they were, fields the kernel does not know and
//! their order included. Windows and doors in the wall keep their distance from the start of
//! the axis, since they lie in the coordinate frame of their host; validation blocks one that
//! no longer fits into the wall, like a wall of length zero in plan.
//!
//! An end that leaves its place leaves the wall ends connected to it behind: the connection
//! dissolves, in both walls (Verknüpfung, see `connection.rs`), so the partners stay where
//! they are. An end that stays in its place changes nothing.

use crate::connection::{RecordEdits, WallEndRef};
use crate::corner_join::{plan_axis, set_plan_point};
use crate::numerical_interpretation::round_coordinate;
use crate::{ChangedRecord, ProjectKernelError, ProjectSnapshot};

/// Input of „Ecke verschieben“, in metres.
#[derive(Debug, Clone, PartialEq)]
pub struct CornerMove {
    /// The wall end that moves: a wall and the end of its axis.
    pub corner: WallEndRef,
    /// Where it goes in plan, `[x, y]`.
    pub target: [f64; 2],
}

/// The records of „Ecke verschieben“ `corner_move`: the wall, then the walls whose
/// connection to the moved end dissolves; none if the end lies at the target already. An ID
/// that is no wall with an axis in plan is a [`ProjectKernelError::InvalidChange`] naming
/// the ID. A target coordinate that is not finite is written as `null`, which validation
/// blocks.
pub(crate) fn move_corner(
    snapshot: &ProjectSnapshot,
    corner_move: &CornerMove,
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    let CornerMove { corner, target } = corner_move;
    let axis = plan_axis(snapshot, &corner.wall_id)?;
    let target = target.map(round_coordinate);

    let mut edits = RecordEdits::new(snapshot);
    if axis[corner.end.index()] != target {
        set_plan_point(&mut edits, corner, target);
        for partner in edits.connections(&corner.wall_id).at(corner.end).to_vec() {
            edits.disconnect(corner, &partner);
        }
    }
    Ok(edits.into_changed_records())
}
