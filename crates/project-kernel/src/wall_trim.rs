//! „Stutzen“: like in ArchiCAD (Strg+Klick), the part of a straight wall around a point on it
//! is cut off, between the nearest crossings of its reference line (the axis) with the
//! reference lines of other straight walls of its Base Storey, or from the nearest crossing up
//! to its end. A crossing counts strictly between the ends of the trimmed wall and anywhere
//! on the other reference line, its ends included, so that a wall butting against it cuts as
//! well. Only x and y of the moved axis points change, rounded to 1e-9 m.
//!
//! - **Up to an end:** the end moves back to the crossing; its connections dissolve.
//! - **Middle piece:** like „Wand teilen“ (`wall_split.rs`), the wall keeps its ID up to the
//!   first crossing, and a new wall `wall-NNN`, a copy of its record, runs from the second
//!   crossing to the old end, which hands it its connections and the windows and doors whose
//!   centre lies beyond that crossing.
//!
//! A new end that lies on the reference line of the crossing wall strictly between its ends
//! is connected to it as a T; one that lies on an end of it is connected to that end as a
//! corner (L). T joints of other walls whose end no longer lies on the reference line
//! dissolve. Windows and doors keep their place in plan: when the start moves, their distance
//! from it shrinks by as much. One in the part cut off no longer fits, which validation
//! blocks.

use serde_json::Value;

use crate::connection::{RecordEdits, WallEnd, WallEndRef, on_reference_line};
use crate::id_counters::IdAssignment;
use crate::numerical_interpretation::{json_number, round_coordinate, wall_arc_angle, wall_axis};
use crate::representation::block_record_path;
use crate::validation::CONNECTION_TOLERANCE;
use crate::wall_split::move_openings_beyond;
use crate::{ChangedRecord, ProjectKernelError, ProjectSnapshot};

/// Below this sine of the angle between two axes they count as parallel and do not cross.
const PARALLEL_SINE: f64 = 1e-9;

/// Input of „Stutzen“, in metres.
#[derive(Debug, Clone, PartialEq)]
pub struct WallTrim {
    /// ID of the wall that is trimmed.
    pub wall_id: String,
    /// The point clicked on the wall, `[x, y]` in plan: the part around it is cut off. Its
    /// foot on the axis must lie between the ends of the axis.
    pub point: [f64; 2],
}

/// A crossing of the reference line of the trimmed wall with that of another wall.
struct Crossing {
    /// Distance from the start of the trimmed axis, in metres.
    along: f64,
    /// ID of the crossing wall.
    wall_id: String,
}

/// The new IDs and the records of „Stutzen“ `trim`: the wall, the new wall of a middle piece,
/// the walls whose connections change, the windows and doors that move or go into the new
/// wall (their old files deleted), and `id-counters.json` with the counter of a new ID.
///
/// An ID that is no wall with an axis in plan, an arc wall (comes later), a point whose foot
/// does not lie between the ends of the axis and a wall that no other wall of its storey
/// crosses are a [`ProjectKernelError::InvalidChange`].
pub(crate) fn trim_wall(
    snapshot: &ProjectSnapshot,
    trim: &WallTrim,
) -> Result<(Vec<String>, Vec<ChangedRecord>), ProjectKernelError> {
    let WallTrim { wall_id, point } = trim;
    let mut edits = RecordEdits::new(snapshot);
    let [start, end] = edits.plan_axis(wall_id)?;
    edits.refuse_arc(wall_id, &format!("trimming {wall_id}"))?;
    let length = (end[0] - start[0]).hypot(end[1] - start[1]);
    let direction = [(end[0] - start[0]) / length, (end[1] - start[1]) / length];
    let at = (point[0] - start[0]) * direction[0] + (point[1] - start[1]) * direction[1];
    if !(at > 0.0 && at < length) {
        return Err(ProjectKernelError::invalid_change(format!(
            "the point ({}, {}) does not lie beside the axis of {wall_id} between its ends",
            point[0], point[1]
        )));
    }
    let crossings = crossings(snapshot, wall_id, [start, end], length);
    let before = crossings
        .iter()
        .map(|crossing| crossing.along)
        .filter(|along| *along < at)
        .reduce(f64::max);
    let beyond = crossings
        .iter()
        .map(|crossing| crossing.along)
        .filter(|along| *along > at)
        .reduce(f64::min);
    let point_at = |along: f64| {
        [
            round_coordinate(start[0] + along * direction[0]),
            round_coordinate(start[1] + along * direction[1]),
        ]
    };
    let crossing_at = |along: f64| {
        crossings
            .iter()
            .filter(move |crossing| (crossing.along - along).abs() <= CONNECTION_TOLERANCE)
            .map(|crossing| crossing.wall_id.as_str())
    };
    let end_of = |wall_id: &str, end| WallEndRef {
        wall_id: wall_id.to_string(),
        end,
    };

    match (before, beyond) {
        (None, None) => Err(ProjectKernelError::invalid_change(format!(
            "no other wall of its storey crosses the reference line of {wall_id}, \
             so there is nothing to trim"
        ))),
        (Some(cut), None) | (None, Some(cut)) => {
            let own = end_of(
                wall_id,
                if beyond.is_none() {
                    WallEnd::End
                } else {
                    WallEnd::Start
                },
            );
            let new_point = point_at(cut);
            edits.set_plan_point(&own, new_point);
            edits.dissolve_connections([wall_id.as_str()], |end, _| *end == own);
            edits.dissolve_tees([wall_id.as_str()], |end, _| *end == own);
            edits.dissolve_detached_tees([wall_id.as_str()]);
            for crossing in crossing_at(cut) {
                connect_at(snapshot, &mut edits, &own, new_point, crossing);
            }
            if own.end == WallEnd::Start {
                shift_openings(snapshot, &mut edits, wall_id, cut);
            }
            Ok((Vec::new(), edits.into_changed_records()))
        }
        (Some(first), Some(second)) => {
            let mut ids = IdAssignment::new(snapshot);
            let new_id = ids.next_id("wall");
            let (old_end, new_start, new_end) = (
                end_of(wall_id, WallEnd::End),
                end_of(&new_id, WallEnd::Start),
                end_of(&new_id, WallEnd::End),
            );
            let mut copy = edits
                .object_mut(wall_id)
                .ok_or_else(|| {
                    ProjectKernelError::invalid_change(format!(
                        "{wall_id} is no wall of the project"
                    ))
                })?
                .clone();
            copy["id"] = Value::from(new_id.as_str());
            if let Some(references) = copy.get_mut("references").and_then(Value::as_object_mut) {
                references.remove("connections");
            }
            edits.add(&new_id, block_record_path(&new_id), copy);
            let (first_point, second_point) = (point_at(first), point_at(second));
            edits.set_plan_point(&old_end, first_point);
            edits.set_plan_point(&new_start, second_point);
            edits.transfer_connections(&old_end, &new_end);
            // The ends on the body beyond the middle piece go over to the new wall.
            for butting in edits.connections(wall_id).body {
                let Ok(axis) = edits.plan_axis(&butting.wall_id) else {
                    continue;
                };
                let [x, y] = axis[butting.end.index()];
                let along = (x - start[0]) * direction[0] + (y - start[1]) * direction[1];
                if along > second + CONNECTION_TOLERANCE {
                    edits.disconnect_from_body(&butting, wall_id);
                    edits.connect_to_body(&butting, &new_id);
                }
            }
            edits.dissolve_detached_tees([wall_id.as_str(), new_id.as_str()]);
            for crossing in crossing_at(first) {
                connect_at(snapshot, &mut edits, &old_end, first_point, crossing);
            }
            for crossing in crossing_at(second) {
                connect_at(snapshot, &mut edits, &new_start, second_point, crossing);
            }
            let moved_files = move_openings_beyond(snapshot, &mut edits, wall_id, second, &new_id);
            let mut records = edits.into_changed_records();
            records.extend(moved_files);
            records.extend(ids.changed_record());
            Ok((vec![new_id], records))
        }
    }
}

/// The crossings of the axis `axis` (of length `length`) of the wall `wall_id` with the
/// reference lines of the other straight walls in the project's coordinate frame on its Base
/// Storey: strictly between its ends, and on the other reference line or one of its ends.
fn crossings(
    snapshot: &ProjectSnapshot,
    wall_id: &str,
    [start, end]: [[f64; 2]; 2],
    length: f64,
) -> Vec<Crossing> {
    let storey_of = |json: &Value| {
        json.pointer("/references/baseStorey")
            .and_then(Value::as_str)
            .map(str::to_string)
    };
    let record_of = |id: &str| {
        let object = snapshot.first_object(id)?;
        snapshot.record(object.record_path())?.json()
    };
    let Some(storey) = record_of(wall_id).and_then(storey_of) else {
        return Vec::new();
    };
    let cross = |u: [f64; 2], v: [f64; 2]| u[0] * v[1] - u[1] * v[0];
    let own = [end[0] - start[0], end[1] - start[1]];
    snapshot
        .objects()
        .iter()
        .filter(|object| object.object_type() == "wall" && object.id() != wall_id)
        .filter_map(|object| {
            let json = record_of(object.id())?;
            let straight = wall_arc_angle(json) == Some(0.0);
            let in_plan = json
                .pointer("/placement/coordinateFrame")
                .and_then(Value::as_str)
                == Some("project");
            if !straight || !in_plan || storey_of(json).as_deref() != Some(storey.as_str()) {
                return None;
            }
            let [[a_x, a_y, _], [b_x, b_y, _]] = wall_axis(json)?;
            let other = [b_x - a_x, b_y - a_y];
            let other_length = other[0].hypot(other[1]);
            let denominator = cross(own, other);
            if denominator.abs() <= PARALLEL_SINE * length * other_length {
                return None;
            }
            let offset = [a_x - start[0], a_y - start[1]];
            // Shares of the own and of the other axis, from their starts.
            let share = cross(offset, other) / denominator;
            let other_share = cross(offset, own) / denominator;
            let along = round_coordinate(share * length);
            let tolerance = CONNECTION_TOLERANCE / other_length;
            let on_other = other_share >= -tolerance && other_share <= 1.0 + tolerance;
            let inside = along > CONNECTION_TOLERANCE
                && round_coordinate(length - along) > CONNECTION_TOLERANCE;
            (on_other && inside).then(|| Crossing {
                along,
                wall_id: object.id().to_string(),
            })
        })
        .collect()
}

/// Connects the new end `own` at `point` to the crossing wall `crossing`: to one of its ends
/// that lies there as a corner, else to its body as a T if `point` lies on its reference line
/// strictly between its ends.
pub(crate) fn connect_at(
    snapshot: &ProjectSnapshot,
    edits: &mut RecordEdits,
    own: &WallEndRef,
    point: [f64; 2],
    crossing: &str,
) {
    let Some(json) = snapshot
        .first_object(crossing)
        .and_then(|object| snapshot.record(object.record_path()))
        .and_then(|record| record.json())
    else {
        return;
    };
    let Some(axis) = wall_axis(json) else {
        return;
    };
    let corner = WallEnd::BOTH.into_iter().find(|end| {
        let [x, y, _] = axis[end.index()];
        (x - point[0]).hypot(y - point[1]) <= CONNECTION_TOLERANCE
    });
    match corner {
        Some(end) => edits.connect(
            own,
            &WallEndRef {
                wall_id: crossing.to_string(),
                end,
            },
        ),
        None if on_reference_line(point, json) => edits.connect_to_body(own, crossing),
        None => {}
    }
}

/// Keeps the windows and doors of the wall `wall_id` in place in plan when its start moves
/// `by` metres along the axis: their `parameters.opening.centerDistanceAlongHost` shrinks by
/// `by`, rounded to 1e-9 m. One without a readable centre stays as it is.
pub(crate) fn shift_openings(
    snapshot: &ProjectSnapshot,
    edits: &mut RecordEdits,
    wall_id: &str,
    by: f64,
) {
    for object in snapshot
        .objects()
        .iter()
        .filter(|object| object.host_reference() == Some(wall_id))
    {
        const CENTER: &str = "/parameters/opening/centerDistanceAlongHost";
        let readable = snapshot
            .record(object.record_path())
            .and_then(|record| record.json())
            .and_then(|json| json.pointer(CENTER))
            .and_then(Value::as_f64)
            .is_some();
        if !readable {
            continue;
        }
        if let Some(center) = edits
            .object_mut(object.id())
            .and_then(|json| json.pointer_mut(CENTER))
            && let Some(distance) = center.as_f64()
        {
            *center = json_number(round_coordinate(distance - by));
        }
    }
}
