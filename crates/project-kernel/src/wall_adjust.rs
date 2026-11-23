//! „Anpassen“: like in ArchiCAD, straight walls are lengthened or shortened up to a straight
//! target wall. The end of each wall nearer to the line through the target's reference line
//! (its axis) goes onto that line, where the two axes cross, like „Schnittpunkt“
//! (`corner_join.rs`) does it for two walls; only x and y of that axis point change, rounded
//! to 1e-9 m, and the target stays as it is.
//!
//! The end is connected to the target as a T if it lies on its reference line strictly
//! between its ends, as a corner (L) if it lies on one of its ends, and else not at all, as
//! „Stutzen“ connects a new end (`wall_trim.rs`). An end that moves leaves the walls it was
//! connected to, in both walls; T joints of other walls whose end no longer lies on the
//! reference line of an adjusted wall dissolve. An end that lies on the line already keeps its
//! connections. When the start moves, the windows and doors keep their place in plan; one in
//! the part cut off may reach beyond the wall (ADR 0018); one that no longer touches it is a
//! Validation Error that blocks the change.
//!
//! A wall parallel to the target has no such end and stays as it is; [`parallel_to_target`]
//! names it, so that the caller can tell.

use crate::connection::{RecordEdits, WallEnd, WallEndRef};
use crate::corner_join::nearer_end;
use crate::numerical_interpretation::round_coordinate;
use crate::plane::line_crossing;
use crate::wall_trim::{connect_at, shift_openings};
use crate::{ChangedRecord, ProjectKernelError, ProjectSnapshot};

/// Input of „Anpassen“.
#[derive(Debug, Clone, PartialEq)]
pub struct WallAdjust {
    /// IDs of the straight walls that are lengthened or shortened, at least one.
    pub wall_ids: Vec<String>,
    /// ID of the straight wall they go up to (Ziel-Wand), which is not one of them.
    pub target_wall: String,
}

/// The records of „Anpassen“ `adjust`: the walls whose end moves or is connected anew, in
/// the order given, then the walls that lose a connection to a moved end, the target and the
/// windows and doors that keep their place. None if every end lies on the target's line,
/// connected to it, already, or every wall is parallel to it.
///
/// No wall, the target among the walls, an ID that is no wall with an axis in plan and an arc
/// wall, the target included (comes later), are a [`ProjectKernelError::InvalidChange`].
pub(crate) fn adjust_walls(
    snapshot: &ProjectSnapshot,
    adjust: &WallAdjust,
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    let WallAdjust {
        wall_ids,
        target_wall,
    } = adjust;
    if wall_ids.is_empty() {
        return Err(ProjectKernelError::invalid_change(
            "adjusting needs at least one wall",
        ));
    }
    let mut edits = RecordEdits::new(snapshot);
    let target = edits.plan_axis(target_wall)?;
    edits.refuse_arc(target_wall, &format!("adjusting to {target_wall}"))?;
    for wall_id in wall_ids {
        if wall_id == target_wall {
            return Err(ProjectKernelError::invalid_change(format!(
                "{wall_id} is the target wall and cannot be adjusted to itself"
            )));
        }
        edits.plan_axis(wall_id)?;
        edits.refuse_arc(wall_id, &format!("adjusting {wall_id}"))?;
    }

    let mut moved = Vec::new();
    let mut adjusted = Vec::new();
    // The walls whose start moves, and how far along the axis, towards the end.
    let mut moved_starts = Vec::new();
    for wall_id in wall_ids {
        let axis @ [start, end] = edits.plan_axis(wall_id)?;
        let Some(point) = line_crossing(axis.into(), target.into()) else {
            continue;
        };
        let point = point.map(round_coordinate);
        let own = WallEndRef {
            wall_id: wall_id.clone(),
            end: nearer_end(axis, point),
        };
        if axis[own.end.index()] != point {
            edits.set_plan_point(&own, point);
            if own.end == WallEnd::Start {
                let length = (end[0] - start[0]).hypot(end[1] - start[1]);
                let by = ((point[0] - start[0]) * (end[0] - start[0])
                    + (point[1] - start[1]) * (end[1] - start[1]))
                    / length;
                moved_starts.push((wall_id, by));
            }
            moved.push(own.clone());
        }
        adjusted.push((own, point));
    }
    let moved_walls = moved.iter().map(|own| own.wall_id.as_str());
    edits.dissolve_connections(moved_walls.clone(), |own, _| moved.contains(own));
    edits.dissolve_tees(moved_walls, |end, _| moved.contains(end));
    edits.dissolve_detached_tees(adjusted.iter().map(|(own, _)| own.wall_id.as_str()));
    for (own, point) in &adjusted {
        connect_at(snapshot, &mut edits, own, *point, target_wall);
    }
    for (wall_id, by) in moved_starts {
        shift_openings(snapshot, &mut edits, wall_id, by);
    }
    Ok(edits.into_changed_records())
}

/// The IDs of the walls of `adjust` whose axis is parallel to that of the target wall, in
/// their order: „Anpassen“ leaves them as they are. An ID that is no wall with an axis in plan
/// is none of them.
pub fn parallel_to_target(snapshot: &ProjectSnapshot, adjust: &WallAdjust) -> Vec<String> {
    let edits = RecordEdits::new(snapshot);
    let Ok(target) = edits.plan_axis(&adjust.target_wall) else {
        return Vec::new();
    };
    adjust
        .wall_ids
        .iter()
        .filter(|wall_id| {
            edits
                .plan_axis(wall_id)
                .is_ok_and(|axis| line_crossing(axis.into(), target.into()).is_none())
        })
        .cloned()
        .collect()
}
