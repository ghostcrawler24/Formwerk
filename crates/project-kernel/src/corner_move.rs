//! „Ecke verschieben“ (Strecken): one end of a wall's axis goes to a target point in plan,
//! the other end stays. Only x and y of that axis point change, rounded to 1e-9 m; z and
//! everything else in the record stay as they were, fields the kernel does not know and
//! their order included. Windows and doors in the wall keep their distance from the start of
//! the axis, since they lie in the coordinate frame of their host; validation blocks one that
//! no longer fits into the wall, like a wall of length zero in plan.
//!
//! The wall ends connected to the moved end (Verknüpfung, see `connection.rs`) go to the
//! target with it, and so do the ends connected to those, so the connection stays; each of
//! those walls changes like the first one. An end that stays in its place changes nothing.
//! At the target, the moved ends can be connected to further wall ends, e.g. the one the
//! pointer snapped to; validation blocks such an end that does not lie at the target.

use crate::connection::{RecordEdits, WallEndRef};
use crate::numerical_interpretation::round_coordinate;
use crate::{ChangedRecord, ProjectKernelError, ProjectSnapshot};

/// Input of „Ecke verschieben“, in metres.
#[derive(Debug, Clone, PartialEq)]
pub struct CornerMove {
    /// The wall end that moves: a wall and the end of its axis.
    pub corner: WallEndRef,
    /// Where it goes in plan, `[x, y]`.
    pub target: [f64; 2],
    /// The wall ends at the target the moved ends are connected to, e.g. the end snapped to
    /// and the ends connected to it; none to connect to nothing new.
    pub connections: Vec<WallEndRef>,
}

/// The records of „Ecke verschieben“ `corner_move`: the wall, then the walls whose ends
/// connected to it move along, then those connected to them at the target; none if the end
/// lies at the target already and connects to nothing new. An ID that is no wall with an
/// axis in plan is a [`ProjectKernelError::InvalidChange`] naming the ID. A target
/// coordinate that is not finite is written as `null`, which validation blocks.
pub(crate) fn move_corner(
    snapshot: &ProjectSnapshot,
    corner_move: &CornerMove,
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    let CornerMove {
        corner,
        target,
        connections,
    } = corner_move;
    let mut edits = RecordEdits::new(snapshot);
    let axis = edits.plan_axis(&corner.wall_id)?;
    let target = target.map(round_coordinate);

    let moved = connected_ends(&edits, corner);
    if axis[corner.end.index()] != target {
        for end in &moved {
            edits.set_plan_point(end, target);
        }
    }
    for end in &moved {
        for partner in connections
            .iter()
            .filter(|partner| !moved.contains(partner))
        {
            edits.connect(end, partner);
        }
    }
    Ok(edits.into_changed_records())
}

/// `corner` and every wall end connected to it, directly or through other ends, `corner`
/// first. The preview of the UI mirrors it (`connectedEnds` in
/// `app/src/workspace/CornerMode.ts`); change both together.
fn connected_ends(edits: &RecordEdits, corner: &WallEndRef) -> Vec<WallEndRef> {
    let mut ends = vec![corner.clone()];
    let mut next = 0;
    while let Some(end) = ends.get(next) {
        let partners = edits.connections(&end.wall_id).at(end.end).to_vec();
        for partner in partners {
            if !ends.contains(&partner) {
                ends.push(partner);
            }
        }
        next += 1;
    }
    ends
}
