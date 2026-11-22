//! „Schnittpunkt“ (until M3.3 „Ecken zusammenfügen“): two walls whose axes are not parallel
//! in plan are lengthened or shortened up to the intersection of their axes and connected
//! there (Verknüpfung, see `connection.rs`). Each wall moves the end of its axis nearer to
//! the intersection, x and y only, rounded to 1e-9 m; z and everything else in its record
//! stay. A moved end leaves the walls it was connected to, so those connections dissolve,
//! in both walls.

use crate::connection::{RecordEdits, WallEnd, WallEndRef};
use crate::numerical_interpretation::round_coordinate;
use crate::plane::line_crossing;
use crate::{ChangedRecord, ProjectKernelError, ProjectSnapshot};

/// The records of the walls `wall_ids` joined at the intersection of their axes: the two
/// walls in the order given, then those of the walls that lose a connection to a moved end.
/// A wall whose end lies there already keeps its connections, so walls joined there
/// already change no record. Not exactly two different walls, an ID that is no wall with an axis
/// in plan and parallel axes are a [`ProjectKernelError::InvalidChange`]. A wall that
/// becomes zero long is up to validation, which
/// blocks it; an opening that no longer touches its wall is a Validation Error that blocks it,
/// one that reaches beyond it is allowed (ADR 0018).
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
    // Parallel by `plane::TOLERANCE`, as the UI greys „Schnittpunkt“ out.
    let Some(corner) = line_crossing(axes[0].into(), axes[1].into()) else {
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
