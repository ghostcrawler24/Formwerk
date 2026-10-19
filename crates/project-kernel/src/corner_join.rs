//! „Ecken zusammenfügen“: two walls whose axes are not parallel in plan are lengthened or
//! shortened up to the intersection of their axes and connected there (Verknüpfung, see
//! `connection.rs`). Each wall moves the end of its axis nearer to the intersection, x and
//! y only, rounded to 1e-9 m; z and everything else in its record stay. A moved end leaves
//! the walls it was connected to, so those connections dissolve, in both walls.

use serde_json::{Number, Value};

use crate::connection::{RecordEdits, WallEnd, WallEndRef};
use crate::numerical_interpretation::{round_coordinate, wall_axis};
use crate::{ChangedRecord, ProjectKernelError, ProjectRecord, ProjectSnapshot};

/// Below this sine of the angle between the two axes they count as parallel.
const PARALLEL_SINE: f64 = 1e-9;

/// The records of the walls `wall_ids` joined at the intersection of their axes: the two
/// walls in the order given, then those of the walls that lose a connection to a moved end.
/// A wall whose end lies there already keeps its connections, so walls joined there
/// already change no record. Not exactly two different walls, an ID that is no wall with an axis
/// in plan and parallel axes are a [`ProjectKernelError::InvalidChange`]. A wall that
/// becomes zero long or an opening that no longer fits its wall is up to validation, which
/// blocks it.
pub(crate) fn join_corners(
    snapshot: &ProjectSnapshot,
    wall_ids: &[String],
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    let [first, second] = wall_ids else {
        return Err(invalid(format!(
            "joining corners needs exactly two walls, not {}",
            wall_ids.len()
        )));
    };
    if first == second {
        return Err(invalid(format!(
            "joining corners needs two different walls, not {first} twice"
        )));
    }
    let axes = [plan_axis(snapshot, first)?, plan_axis(snapshot, second)?];
    let Some(corner) = intersection(axes[0], axes[1]) else {
        return Err(invalid(format!(
            "the axes of {first} and {second} are parallel and have no corner"
        )));
    };
    let corner = corner.map(round_coordinate);

    let mut edits = RecordEdits::new(snapshot);
    let mut moved = Vec::new();
    let joined = [(first, axes[0]), (second, axes[1])].map(|(wall_id, axis)| {
        let own = WallEndRef {
            wall_id: wall_id.clone(),
            end: nearer_end(axis, corner),
        };
        if axis[own.end.index()] != corner {
            set_plan_point(&mut edits, &own, corner);
            moved.push(own.clone());
        }
        own
    });
    for own in &moved {
        for partner in edits.connections(&own.wall_id).at(own.end).to_vec() {
            edits.disconnect(own, &partner);
        }
    }
    let [a, b] = &joined;
    edits.connect(a, b);
    Ok(edits.into_changed_records())
}

/// The axis in plan of the wall `wall_id`, `[[x, y]; 2]`.
pub(crate) fn plan_axis(
    snapshot: &ProjectSnapshot,
    wall_id: &str,
) -> Result<[[f64; 2]; 2], ProjectKernelError> {
    let json = snapshot
        .first_object(wall_id)
        .and_then(|object| snapshot.record(object.record_path()))
        .and_then(ProjectRecord::json)
        .filter(|json| json.get("type").and_then(Value::as_str) == Some("wall"))
        .ok_or_else(|| invalid(format!("{wall_id} is no wall of the project")))?;
    let frame = json
        .pointer("/placement/coordinateFrame")
        .and_then(Value::as_str);
    let [[start_x, start_y, _], [end_x, end_y, _]] = wall_axis(json)
        .filter(|_| frame == Some("project"))
        .ok_or_else(|| invalid(format!("{wall_id} has no axis in plan")))?;
    Ok([[start_x, start_y], [end_x, end_y]])
}

/// Where the lines through the axes `a` and `b` cross; `None` if they are parallel (or an
/// axis has no length).
fn intersection(a: [[f64; 2]; 2], b: [[f64; 2]; 2]) -> Option<[f64; 2]> {
    let direction = |[start, end]: [[f64; 2]; 2]| [end[0] - start[0], end[1] - start[1]];
    let cross = |u: [f64; 2], v: [f64; 2]| u[0] * v[1] - u[1] * v[0];
    let (da, db) = (direction(a), direction(b));
    let denominator = cross(da, db);
    if denominator.abs() <= PARALLEL_SINE * da[0].hypot(da[1]) * db[0].hypot(db[1]) {
        return None;
    }
    let along = cross([b[0][0] - a[0][0], b[0][1] - a[0][1]], db) / denominator;
    Some([a[0][0] + along * da[0], a[0][1] + along * da[1]])
}

/// The end of `axis` nearer to `point`; at the same distance the end.
fn nearer_end(axis: [[f64; 2]; 2], point: [f64; 2]) -> WallEnd {
    let distance = |end: WallEnd| {
        let [x, y] = axis[end.index()];
        (x - point[0]).hypot(y - point[1])
    };
    if distance(WallEnd::Start) < distance(WallEnd::End) {
        WallEnd::Start
    } else {
        WallEnd::End
    }
}

/// Gives the axis point of `at` the plan position `point`; z stays.
pub(crate) fn set_plan_point(edits: &mut RecordEdits, at: &WallEndRef, point: [f64; 2]) {
    let Some(coordinates) = edits
        .object_mut(&at.wall_id)
        .and_then(|json| json.pointer_mut("/placement/axis"))
        .and_then(Value::as_array_mut)
        .and_then(|axis| axis.get_mut(at.end.index()))
        .and_then(Value::as_array_mut)
    else {
        return;
    };
    for (coordinate, value) in coordinates.iter_mut().zip(point) {
        *coordinate = Number::from_f64(value).map_or(Value::Null, Value::Number);
    }
}

fn invalid(reason: String) -> ProjectKernelError {
    ProjectKernelError::InvalidChange { reason }
}
