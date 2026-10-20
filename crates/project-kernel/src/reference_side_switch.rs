//! „Bezugsseite umschalten“: each wall named goes to the next Reference Side, `left` to
//! `center` to `right` and back to `left`; `layer` and `free` go to `left`. Its body stays
//! where it is: the axis jumps across to the new reference line, rounded to 1e-9 m;
//! z and everything else in the record stay as they were. Hosted windows and doors are
//! placed along the axis, so they stay at their place in the body without a change to their
//! records.
//!
//! A connection (Verknüpfung) of a switched wall stays. At an L corner, both ends go along
//! their axes to where the reference lines of the two walls cross now: the end of the
//! partner wall along its unchanged axis, the end of the switched wall along its new one.
//! At a T joint, the butting end goes along its axis onto the reference line of the through
//! wall, whichever of the two was switched. Only where the lines do not cross (walls in
//! line, one of them switched) or one of the walls runs on an arc, the connection stays only
//! if its ends still meet, and a T joint only if the end still lies on the reference line
//! between the ends of the through wall; otherwise it dissolves, in both walls.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use crate::axis_arc::AxisArc;
use crate::connection::{RecordEdits, WallEndRef};
use crate::derivation::ReferenceSide;
use crate::numerical_interpretation::{json_number, round_coordinate};
use crate::validation::CONNECTION_TOLERANCE;
use crate::{
    ChangedRecord, ProjectKernelError, ProjectSnapshot, WallParameters, derive_wall_parameters,
};

/// The records of the walls `wall_ids` with the next Reference Side and the axis on its new
/// reference line, a wall named twice switched once; after them those of the walls that lose
/// a connection to one of them. An empty list, an ID that is no wall, a wall without a
/// readable axis, thickness and Reference Side and one with an axis of length zero are a
/// [`ProjectKernelError::InvalidChange`] naming the ID. A coordinate that is not finite
/// afterwards is written as `null`, which validation blocks.
pub(crate) fn switch_reference_sides(
    snapshot: &ProjectSnapshot,
    wall_ids: &[String],
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    if wall_ids.is_empty() {
        return Err(ProjectKernelError::invalid_change(
            "switching the Reference Side needs at least one wall".to_string(),
        ));
    }
    let mut edits = RecordEdits::new(snapshot);
    move_reference_lines(snapshot, &mut edits, wall_ids, |wall| {
        let next = next_side(wall.reference_side());
        let thicknesses = wall
            .layers()
            .iter()
            .map(|layer| layer.thickness())
            .collect::<Vec<_>>();
        Ok((next, next.offset_from_left_face(&thicknesses)))
    })?;
    Ok(edits.into_changed_records())
}

/// Gives each wall of `wall_ids` the Reference Side `side_after` gives for it, with its
/// `referenceLayerBoundary` or `referenceOffset` and without the other, and puts its axis on
/// the new reference line, so that its left face stays where it is; a wall named twice is
/// moved once. `side_after` also gives the new distance of the axis from the left face;
/// without one (a boundary or offset outside the wall) the axis stays and validation blocks
/// the record. Then the L corners and T joints of the moved walls follow, see the module
/// documentation, and each connection whose ends no longer meet dissolves, in both walls.
/// The errors are those of [`switch_reference_sides`]. Shared by
/// „Bezugsseite umschalten“ and „Einstellungen ändern“.
pub(crate) fn move_reference_lines(
    snapshot: &ProjectSnapshot,
    edits: &mut RecordEdits<'_>,
    wall_ids: &[String],
    side_after: impl Fn(&WallParameters) -> Result<(ReferenceSide, Option<f64>), ProjectKernelError>,
) -> Result<(), ProjectKernelError> {
    let walls = derive_wall_parameters(snapshot);
    // The axes in plan after the change, of the switched walls and of the others.
    let mut axes = walls
        .iter()
        .map(|wall| {
            let [[start_x, start_y, _], [end_x, end_y, _]] = wall.axis();
            (wall.entity_id(), [[start_x, start_y], [end_x, end_y]])
        })
        .collect::<BTreeMap<_, _>>();
    let mut switched = Vec::<&str>::new();
    for id in wall_ids {
        if switched.contains(&id.as_str()) {
            continue;
        }
        let Some(wall) = walls.iter().find(|wall| wall.entity_id() == id) else {
            return Err(ProjectKernelError::invalid_change(
                match snapshot.first_object(id) {
                    Some(object) if object.object_type() == "wall" => {
                        format!("wall {id} has no readable axis, thickness and Reference Side")
                    }
                    Some(_) => format!("{id} is no wall and has no Reference Side"),
                    None => format!("{id} is no 3D Object of the project"),
                },
            ));
        };
        let [[start_x, start_y], [end_x, end_y]] = axes[wall.entity_id()];
        let length = (end_x - start_x).hypot(end_y - start_y);
        if length == 0.0 || !length.is_finite() {
            return Err(ProjectKernelError::invalid_change(format!(
                "wall {id} has an axis of length zero in plan and so no sides"
            )));
        }
        let (next, offset) = side_after(wall)?;
        // The left long face lies where it was: as far across the new axis as the old.
        let shift = offset.map_or(0.0, |offset| wall.reference_offset() - offset);
        // The unit vector to the left of the axis at each end, looking from its start to its
        // end point; across the arc for an arc wall, which keeps its arc angle and so runs
        // on the concentric arc through the new end points.
        let chord_left = [-(end_y - start_y) / length, (end_x - start_x) / length];
        let lefts = match AxisArc::new([start_x, start_y], [end_x, end_y], wall.arc_angle()) {
            Some(arc) => [arc.left_at(0.0), arc.left_at(arc.length())],
            None => [chord_left; 2],
        };

        let json = edits
            .object_mut(id)
            .expect("a wall with parameters has a JSON record");
        let mut new_axis = [[0.0; 2]; 2];
        if let Some(axis) = json
            .pointer_mut("/placement/axis")
            .and_then(Value::as_array_mut)
        {
            for ((point, new_point), left) in axis
                .iter_mut()
                .filter_map(Value::as_array_mut)
                .zip(&mut new_axis)
                .zip(lefts)
            {
                // x and y; z stays.
                for ((coordinate, across), new_coordinate) in
                    point.iter_mut().zip(left).zip(new_point.iter_mut())
                {
                    if let Some(value) = coordinate.as_f64() {
                        *new_coordinate = round_coordinate(value + across * shift);
                        *coordinate = json_number(*new_coordinate);
                    }
                }
            }
        }
        if let Some(parameters) = json.get_mut("parameters").and_then(Value::as_object_mut) {
            // In its place, or added at the end.
            parameters.insert("referenceSide".into(), Value::from(next.key()));
            match next {
                ReferenceSide::Layer(boundary) => {
                    parameters.insert("referenceLayerBoundary".into(), Value::from(boundary));
                }
                ReferenceSide::Free(offset) => {
                    parameters.insert("referenceOffset".into(), json_number(offset));
                }
                _ => {}
            }
            if !matches!(next, ReferenceSide::Layer(_)) {
                parameters.shift_remove("referenceLayerBoundary");
            }
            if !matches!(next, ReferenceSide::Free(_)) {
                parameters.shift_remove("referenceOffset");
            }
        }
        axes.insert(wall.entity_id(), new_axis);
        switched.push(wall.entity_id());
    }

    // The corners follow the new reference lines.
    let arcs = walls
        .iter()
        .filter(|wall| wall.arc_angle() != 0.0)
        .map(|wall| wall.entity_id())
        .collect::<BTreeSet<_>>();
    let crossing = |axes: &BTreeMap<&str, [[f64; 2]; 2]>, a: &str, b: &str| {
        if arcs.contains(a) || arcs.contains(b) {
            return None;
        }
        lines_crossing(*axes.get(a)?, *axes.get(b)?)
    };
    let mut followers = Vec::<String>::new();
    for &id in &switched {
        let connections = edits.connections(id);
        // (end that goes to the crossing, the wall whose line it goes to, an end that goes
        // along with it).
        let mut corners = Vec::<(WallEndRef, String, Option<WallEndRef>)>::new();
        for (end, partner) in connections.iter() {
            let own = WallEndRef {
                wall_id: id.to_string(),
                end,
            };
            corners.push((own, partner.wall_id.clone(), Some(partner.clone())));
        }
        for (end, through) in connections.on_bodies() {
            let own = WallEndRef {
                wall_id: id.to_string(),
                end,
            };
            corners.push((own, through.to_string(), None));
        }
        for butting in &connections.body {
            corners.push((butting.clone(), id.to_string(), None));
        }
        for (end, line, along) in corners {
            let Some(point) = crossing(&axes, &end.wall_id, &line) else {
                continue;
            };
            let point = point.map(round_coordinate);
            for end in std::iter::once(&end).chain(along.as_ref()) {
                let Some(axis) = axes.get_mut(end.wall_id.as_str()) else {
                    continue;
                };
                if axis[end.end.index()] != point {
                    axis[end.end.index()] = point;
                    edits.set_plan_point(end, point);
                    if !followers.contains(&end.wall_id) {
                        followers.push(end.wall_id.clone());
                    }
                }
            }
        }
    }

    edits.dissolve_connections(switched.iter().copied(), |own, partner| {
        let [x, y] = axes[own.wall_id.as_str()][own.end.index()];
        // A partner that is no wall keeps the connection, which validation reports.
        let meets = axes
            .get(partner.wall_id.as_str())
            .is_none_or(|partner_axis| {
                let [partner_x, partner_y] = partner_axis[partner.end.index()];
                round_coordinate((partner_x - x).hypot(partner_y - y)) <= CONNECTION_TOLERANCE
            });
        !meets
    });
    edits.dissolve_detached_tees(
        switched
            .iter()
            .copied()
            .chain(followers.iter().map(String::as_str)),
    );
    Ok(())
}

/// Where the straight lines through the axes `a` and `b` cross in plan; `None` for lines
/// in parallel, or an axis of length zero.
fn lines_crossing(a: [[f64; 2]; 2], b: [[f64; 2]; 2]) -> Option<[f64; 2]> {
    let [[ax, ay], [ax2, ay2]] = a;
    let [[bx, by], [bx2, by2]] = b;
    let (dx, dy) = (ax2 - ax, ay2 - ay);
    let (ex, ey) = (bx2 - bx, by2 - by);
    let cross = dx * ey - dy * ex;
    let lengths = dx.hypot(dy) * ex.hypot(ey);
    if lengths.is_nan() || lengths <= 0.0 || (cross / lengths).abs() < 1e-9 {
        return None;
    }
    let t = ((bx - ax) * ey - (by - ay) * ex) / cross;
    Some([ax + t * dx, ay + t * dy])
}

/// The Reference Side after `side`: `left`, `center`, `right`, then `left` again; `left`
/// after `layer` and `free`.
fn next_side(side: ReferenceSide) -> ReferenceSide {
    match side {
        ReferenceSide::Left => ReferenceSide::Center,
        ReferenceSide::Center => ReferenceSide::Right,
        ReferenceSide::Right | ReferenceSide::Layer(_) | ReferenceSide::Free(_) => {
            ReferenceSide::Left
        }
    }
}
