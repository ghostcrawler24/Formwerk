//! „Kante krümmen“: like in ArchiCAD, a wall's reference line is bent through a point the
//! user drags. The wall then runs on the arc through the two points of its axis and that
//! point; `placement.arcAngle` (see `axis_arc.rs`) follows from the three, rounded to 1e-9°,
//! in its place or added at the end of `placement`. A point on the chord makes the wall
//! straight again: the field goes. Everything else in the record stays, the axis points
//! and the connections at the ends (L corners, and T joints where its own end butts
//! against another wall) included, since the ends do not move.
//!
//! A T joint on the body of the wall whose end no longer lies on the new reference line
//! dissolves, in both walls. Hosted windows and doors keep their distance along the axis;
//! one may reach beyond the wall (ADR 0018); one that no longer touches it is a Validation
//! Error that blocks it.

use serde_json::{Map, Value};

use crate::axis_arc::AxisArc;
use crate::connection::RecordEdits;
use crate::numerical_interpretation::{json_number, round_coordinate, wall_arc_angle};
use crate::{ChangedRecord, ProjectKernelError, ProjectSnapshot};

/// A point closer than this to the line through the axis, in metres, lies on the chord: the
/// wall becomes straight. The tolerance of plan math; the UI and the mock of the backend use
/// the same rule (`PLANE_TOLERANCE` in `app/src/plan/Plane.ts`).
const COLLINEAR_TOLERANCE: f64 = crate::plane::TOLERANCE;

/// Input of „Kante krümmen“, in metres.
#[derive(Debug, Clone, PartialEq)]
pub struct WallCurve {
    /// ID of the wall that is bent.
    pub wall_id: String,
    /// The point in plan, `[x, y]`, through which the arc runs afterwards; on the chord
    /// between the ends for a straight wall.
    pub through: [f64; 2],
}

/// The records of „Kante krümmen“ `curve`: the wall with its new arc angle, then those of
/// the walls whose T joint on its body dissolves. None if the arc angle stays as it is.
///
/// An ID that is no wall with an axis in plan, an axis of length zero in plan, a point that
/// is not finite and a point on the line of the axis that does not lie strictly between its
/// ends (no arc runs through it) are a [`ProjectKernelError::InvalidChange`].
pub(crate) fn curve_wall(
    snapshot: &ProjectSnapshot,
    curve: &WallCurve,
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    let WallCurve { wall_id, through } = curve;
    let mut edits = RecordEdits::new(snapshot);
    let [start, end] = edits.plan_axis(wall_id)?;
    let [x, y] = *through;
    if !(x.is_finite() && y.is_finite()) {
        return Err(ProjectKernelError::invalid_change(format!(
            "the point through which {wall_id} is bent must be finite, not ({x}, {y})"
        )));
    }
    let chord = [end[0] - start[0], end[1] - start[1]];
    let length = chord[0].hypot(chord[1]);
    if length == 0.0 || !length.is_finite() {
        return Err(ProjectKernelError::invalid_change(format!(
            "wall {wall_id} has an axis of length zero in plan, so no arc runs between its ends"
        )));
    }
    let to_point = [x - start[0], y - start[1]];
    let across = (chord[0] * to_point[1] - chord[1] * to_point[0]) / length;
    let along = (chord[0] * to_point[0] + chord[1] * to_point[1]) / length;
    let angle = if across.abs() > COLLINEAR_TOLERANCE {
        round_coordinate(AxisArc::angle_through(start, end, *through))
    } else if along > COLLINEAR_TOLERANCE && along < length - COLLINEAR_TOLERANCE {
        0.0
    } else {
        return Err(ProjectKernelError::invalid_change(format!(
            "no arc of {wall_id} runs through ({x}, {y}): it lies on the line of its axis, \
             but not between its ends"
        )));
    };

    let json = edits
        .object_mut(wall_id)
        .expect("a wall with an axis in plan has a JSON record");
    if wall_arc_angle(json) == Some(angle) {
        return Ok(Vec::new());
    }
    if let Some(placement) = json.get_mut("placement").and_then(Value::as_object_mut) {
        set_arc_angle(placement, angle);
    }
    edits.dissolve_detached_tees([wall_id.as_str()]);
    Ok(edits.into_changed_records())
}

/// `placement.arcAngle` in its place or added at the end; removed for 0, a straight wall.
pub(crate) fn set_arc_angle(placement: &mut Map<String, Value>, angle: f64) {
    if angle == 0.0 {
        placement.shift_remove("arcAngle");
    } else {
        placement.insert("arcAngle".into(), json_number(angle));
    }
}
