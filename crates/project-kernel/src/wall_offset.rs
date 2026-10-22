//! „Versetzen“: one wall goes across its axis by a distance, positive to the left of the
//! axis seen from its start to its end. A straight wall goes in parallel, an arc wall
//! concentrically: both axis points go across the arc at their place and the arc angle
//! stays. x and y are rounded to 1e-9 m; z, the thickness and everything else in the record
//! stay (the thickness changes only in the settings).
//!
//! At each end, the straight neighbours connected there (L corner) that are not parallel
//! follow: the end of the offset wall and the neighbour's end go to where the two lines
//! cross now, as with „Ecken zusammenfügen“, and stay connected. At an end of an arc wall
//! the end stays where the arc puts it, and a straight neighbour follows only if its line
//! runs through that point (radial). Any other connection whose ends no longer meet
//! dissolves, in both walls, and so does each T joint whose end no longer lies on the
//! reference line of its through wall, e.g. a wall that butted against the offset wall.

use crate::axis_arc::AxisArc;
use crate::connection::{RecordEdits, WallEnd, WallEndRef};
use crate::corner_join::intersection;
use crate::numerical_interpretation::round_coordinate;
use crate::validation::CONNECTION_TOLERANCE;
use crate::{ChangedRecord, ProjectKernelError, ProjectSnapshot};

/// How far the end of an offset arc wall may lie beside the line of a straight neighbour
/// for the neighbour to follow it, in metres: rests of the arc's trigonometry, not a
/// tolerance for drawing.
const RADIAL_TOLERANCE: f64 = 1e-6;

/// The records of the wall `wall_id` offset by `distance` metres to its left (negative: to
/// its right), first; then those of the neighbours that follow it to a new corner, then
/// those that lose a connection. A distance of 0 changes no record. A distance that is not
/// finite, an ID that is no wall with an axis in plan, an axis of length zero and an arc
/// wall offset onto or past the centre of its arc are a [`ProjectKernelError::InvalidChange`].
pub(crate) fn offset_wall(
    snapshot: &ProjectSnapshot,
    wall_id: &str,
    distance: f64,
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    if !distance.is_finite() {
        return Err(ProjectKernelError::invalid_change(format!(
            "offsetting {wall_id} needs a finite distance, not {distance}"
        )));
    }
    let mut edits = RecordEdits::new(snapshot);
    let [start, end] = edits.plan_axis(wall_id)?;
    let arc_angle = edits.arc_angle(wall_id).ok_or_else(|| {
        ProjectKernelError::invalid_change(format!("wall {wall_id} has no readable arc angle"))
    })?;
    let length = (end[0] - start[0]).hypot(end[1] - start[1]);
    if length == 0.0 || !length.is_finite() {
        return Err(ProjectKernelError::invalid_change(format!(
            "wall {wall_id} has an axis of length zero in plan and so no sides"
        )));
    }
    if distance == 0.0 {
        return Ok(Vec::new());
    }

    // The unit vector to the left of the axis at each end.
    let arc = AxisArc::new(start, end, arc_angle);
    let lefts = match arc {
        Some(arc) => {
            if arc.radius_across(distance) <= CONNECTION_TOLERANCE {
                return Err(ProjectKernelError::invalid_change(format!(
                    "offsetting the arc wall {wall_id} by {distance} m reaches the centre of its arc"
                )));
            }
            [arc.left_at(0.0), arc.left_at(arc.length())]
        }
        None => [[-(end[1] - start[1]) / length, (end[0] - start[0]) / length]; 2],
    };
    let mut axis = [start, end];
    for (point, left) in axis.iter_mut().zip(lefts) {
        *point = [
            round_coordinate(point[0] + left[0] * distance),
            round_coordinate(point[1] + left[1] * distance),
        ];
    }

    // The corners: each straight neighbour, with the point its end goes to.
    let connections = edits.connections(wall_id);
    let mut followers = Vec::<(WallEndRef, [f64; 2])>::new();
    for own in WallEnd::BOTH {
        let mut placed = false;
        for partner in connections.at(own) {
            if partner.wall_id == wall_id || edits.arc_angle(&partner.wall_id) != Some(0.0) {
                continue;
            }
            let Ok(line) = edits.plan_axis(&partner.wall_id) else {
                continue;
            };
            let corner = match arc {
                None => intersection(axis, line).map(|point| point.map(round_coordinate)),
                Some(_) => {
                    let point = axis[own.index()];
                    (distance_from_line(point, line) <= RADIAL_TOLERANCE).then_some(point)
                }
            };
            let Some(corner) = corner else {
                continue;
            };
            // The first neighbour places the end; another one at the same end follows only
            // where its line runs through it, else its connection dissolves below.
            if !placed {
                axis[own.index()] = corner;
                placed = true;
            }
            followers.push((partner.clone(), corner));
        }
    }

    for own in WallEnd::BOTH {
        edits.set_plan_point(&wall_end(wall_id, own), axis[own.index()]);
    }
    let mut moved = vec![wall_id.to_string()];
    for (partner, corner) in &followers {
        let Ok(line) = edits.plan_axis(&partner.wall_id) else {
            continue;
        };
        if line[partner.end.index()] != *corner {
            edits.set_plan_point(partner, *corner);
            if !moved.contains(&partner.wall_id) {
                moved.push(partner.wall_id.clone());
            }
        }
    }

    // The connections whose ends no longer meet, in both walls.
    let parted = moved
        .iter()
        .flat_map(|id| {
            edits
                .connections(id)
                .iter()
                .map(|(end, partner)| (wall_end(id, end), partner.clone()))
                .collect::<Vec<_>>()
        })
        .filter(|(own, partner)| !meet(&edits, own, partner))
        .collect::<Vec<_>>();
    for (own, partner) in parted {
        edits.disconnect(&own, &partner);
    }
    edits.dissolve_detached_tees(moved.iter().map(String::as_str));
    Ok(edits.into_changed_records())
}

fn wall_end(wall_id: &str, end: WallEnd) -> WallEndRef {
    WallEndRef {
        wall_id: wall_id.to_string(),
        end,
    }
}

/// Whether the wall ends `a` and `b` lie at the same point as edited so far; a side that is
/// no wall with an axis in plan counts as meeting, which validation reports.
fn meet(edits: &RecordEdits<'_>, a: &WallEndRef, b: &WallEndRef) -> bool {
    let (Ok(a_axis), Ok(b_axis)) = (edits.plan_axis(&a.wall_id), edits.plan_axis(&b.wall_id))
    else {
        return true;
    };
    let ([ax, ay], [bx, by]) = (a_axis[a.end.index()], b_axis[b.end.index()]);
    round_coordinate((bx - ax).hypot(by - ay)) <= CONNECTION_TOLERANCE
}

/// How far `point` lies from the straight line through `line`; infinite for a line of
/// length zero.
fn distance_from_line(point: [f64; 2], [a, b]: [[f64; 2]; 2]) -> f64 {
    let direction = [b[0] - a[0], b[1] - a[1]];
    let length = direction[0].hypot(direction[1]);
    if length == 0.0 {
        return f64::INFINITY;
    }
    ((point[0] - a[0]) * direction[1] - (point[1] - a[1]) * direction[0]).abs() / length
}
