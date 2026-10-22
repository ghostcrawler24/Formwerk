//! „Schnittpunkt“ (until M3.3 „Ecken zusammenfügen“): two walls whose axes are not parallel
//! in plan are lengthened or shortened up to the intersection of their axes and connected
//! there (Verknüpfung, see `connection.rs`). Each wall moves the end of its axis nearer to
//! the intersection, x and y only, rounded to 1e-9 m; z and everything else in its record
//! stay. A moved end leaves the walls it was connected to, so those connections dissolve,
//! in both walls.

use crate::connection::{RecordEdits, WallEnd, WallEndRef};
use crate::numerical_interpretation::round_coordinate;
use crate::{ChangedRecord, ProjectKernelError, ProjectSnapshot};

/// Below this sine of the angle between the two axes they count as parallel. The UI greys
/// „Schnittpunkt“ out by the same rule (`PARALLEL_SINE` in
/// `app/src/workspace/CornerJoin.ts`); change both together.
pub(crate) const PARALLEL_SINE: f64 = 1e-9;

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
        return Err(ProjectKernelError::invalid_change(format!(
            "joining corners needs exactly two walls, not {}",
            wall_ids.len()
        )));
    };
    if first == second {
        return Err(ProjectKernelError::invalid_change(format!(
            "joining corners needs two different walls, not {first} twice"
        )));
    }
    let mut edits = RecordEdits::new(snapshot);
    let axes = [edits.plan_axis(first)?, edits.plan_axis(second)?];
    for wall_id in [first, second] {
        edits.refuse_arc(wall_id, &format!("joining the corner of {wall_id}"))?;
    }
    let Some(corner) = intersection(axes[0], axes[1]) else {
        return Err(ProjectKernelError::invalid_change(format!(
            "the axes of {first} and {second} are parallel and have no corner"
        )));
    };
    let corner = corner.map(round_coordinate);

    let mut moved = Vec::new();
    let joined = [(first, axes[0]), (second, axes[1])].map(|(wall_id, axis)| {
        let own = WallEndRef {
            wall_id: wall_id.clone(),
            end: nearer_end(axis, corner),
        };
        if axis[own.end.index()] != corner {
            edits.set_plan_point(&own, corner);
            moved.push(own.clone());
        }
        own
    });
    edits.dissolve_connections(moved.iter().map(|own| own.wall_id.as_str()), |own, _| {
        moved.contains(own)
    });
    let [a, b] = &joined;
    edits.connect(a, b);
    edits.dissolve_detached_tees([first.as_str(), second.as_str()]);
    Ok(edits.into_changed_records())
}

/// Where the lines through the axes `a` and `b` cross; `None` if they are parallel (or an
/// axis has no length). Also the corner that „Versetzen“ moves a neighbour to, and where
/// „Anpassen“ moves an end.
pub(crate) fn intersection(a: [[f64; 2]; 2], b: [[f64; 2]; 2]) -> Option<[f64; 2]> {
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
pub(crate) fn nearer_end(axis: [[f64; 2]; 2], point: [f64; 2]) -> WallEnd {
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
