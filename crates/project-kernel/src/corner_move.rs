//! „Ecke verschieben“ (Strecken): one end of a wall's axis goes to a target point in plan,
//! the other end stays. Only x and y of that axis point change, rounded to 1e-9 m; z and
//! everything else in the record stay as they were, fields the kernel does not know and
//! their order included. Windows and doors in the wall keep their distance from the start of
//! the axis, since they lie in the coordinate frame of their host; one that no longer
//! touches the wall is a Validation Error that blocks it, one that reaches beyond it is
//! allowed (ADR 0018); a wall of length zero in plan is blocked by validation.
//!
//! The wall ends connected to the moved end (Verknüpfung, see `connection.rs`) go to the
//! target with it, and so do the ends connected to those, so the connection stays; each of
//! those walls changes like the first one. An end that stays in its place changes nothing.
//! At the target, the moved ends can be connected to further wall ends, e.g. the one the
//! pointer snapped to; validation blocks such an end that does not lie at the target.
//! Likewise they can be connected as T to the body of a wall whose reference line the
//! pointer snapped to. A T joint of a changed wall whose end no longer lies on the
//! reference line of the through wall dissolves, in both walls.
//!
//! The ends of the walls the change names as staying (e.g. the partners that are not
//! selected) do not go along, and nothing beyond them. Where a moved end is connected to
//! such an end, that connection dissolves in both walls; but if the moved wall now runs
//! past the end that stays, which lies on its reference line strictly between its ends
//! (the wall was only lengthened in its direction), the L corner becomes a T joint of
//! that end on the body of the moved wall. An arc wall lengthened on its circle stays on
//! it: its arc angle follows. Elsewhere the arc angle stays as it is.

use serde_json::Value;

use crate::axis_arc::AxisArc;
use crate::connection::{RecordEdits, WallEnd, WallEndRef, on_reference_line};
use crate::numerical_interpretation::round_coordinate;
use crate::validation::CONNECTION_TOLERANCE;
use crate::wall_curve::set_arc_angle;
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
    /// IDs of the walls on whose body the moved ends are connected as T at the target,
    /// e.g. the wall whose reference line the pointer snapped to; validation blocks one
    /// whose reference line the target does not lie on between its ends.
    pub bodies: Vec<String>,
    /// IDs of the walls whose ends connected to the moved ends stay where they are, e.g. the
    /// partners that are not selected; none to take every connected end along.
    pub staying: Vec<String>,
}

/// The records of „Ecke verschieben“ `corner_move`: the wall, then the walls whose ends
/// connected to it move along, then the staying walls whose connection to them changes or
/// dissolves, then those connected to them at the target; none if the end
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
        bodies,
        staying,
    } = corner_move;
    let mut edits = RecordEdits::new(snapshot);
    let axis = edits.plan_axis(&corner.wall_id)?;
    let target = target.map(round_coordinate);

    let moved = connected_ends(&edits, corner, staying);
    if axis[corner.end.index()] != target {
        // The ends that stay, connected to a moved end, as (moved end, end that stays).
        let left: Vec<(WallEndRef, WallEndRef)> = moved
            .iter()
            .flat_map(|end| {
                edits
                    .connections(&end.wall_id)
                    .at(end.end)
                    .iter()
                    .filter(|partner| !moved.contains(partner))
                    .map(|partner| (end.clone(), partner.clone()))
                    .collect::<Vec<_>>()
            })
            .collect();
        for end in &moved {
            let on_circle = left
                .iter()
                .any(|(moving, _)| moving == end)
                .then(|| arc_angle_on_circle(&edits, end, target))
                .flatten();
            edits.set_plan_point(end, target);
            if let Some(angle) = on_circle
                && let Some(placement) = edits
                    .object_mut(&end.wall_id)
                    .and_then(|json| json.get_mut("placement"))
                    .and_then(Value::as_object_mut)
            {
                set_arc_angle(placement, angle);
            }
        }
        for (end, partner) in &left {
            edits.disconnect(end, partner);
            let point = edits
                .plan_axis(&partner.wall_id)
                .ok()
                .map(|axis| axis[partner.end.index()]);
            let passes = match (point, edits.object(&end.wall_id)) {
                (Some(point), Some(json)) => on_reference_line(point, json),
                _ => false,
            };
            if passes {
                edits.connect_to_body(partner, &end.wall_id);
            }
        }
    }
    for end in &moved {
        for partner in connections
            .iter()
            .filter(|partner| !moved.contains(partner))
        {
            edits.connect(end, partner);
        }
        for through in bodies.iter().filter(|through| **through != end.wall_id) {
            edits.connect_to_body(end, through);
        }
    }
    let walls: Vec<String> = moved.iter().map(|end| end.wall_id.clone()).collect();
    edits.dissolve_detached_tees(walls.iter().map(String::as_str));
    Ok(edits.into_changed_records())
}

/// `corner` and every wall end connected to it, directly or through other ends, `corner`
/// first; the ends of the walls `staying` and those beyond them are left out. The preview
/// of the UI mirrors it (`connectedEnds` in `app/src/workspace/CornerMode.ts`); change both
/// together.
fn connected_ends(edits: &RecordEdits, corner: &WallEndRef, staying: &[String]) -> Vec<WallEndRef> {
    let mut ends = vec![corner.clone()];
    let mut next = 0;
    while let Some(end) = ends.get(next) {
        let partners = edits.connections(&end.wall_id).at(end.end).to_vec();
        for partner in partners {
            if !ends.contains(&partner) && !staying.contains(&partner.wall_id) {
                ends.push(partner);
            }
        }
        next += 1;
    }
    ends
}

/// The arc angle with which the arc wall of the moved end `end` runs from its end that stays
/// to `target` on the circle it runs on now, through the place of `end`: if `target` lies
/// on that circle beyond the arc, i.e. the wall is only lengthened on its circle. `None` for
/// a straight wall and a target elsewhere.
fn arc_angle_on_circle(edits: &RecordEdits, end: &WallEndRef, target: [f64; 2]) -> Option<f64> {
    let angle = edits.arc_angle(&end.wall_id)?;
    let [start, finish] = edits.plan_axis(&end.wall_id).ok()?;
    let arc = AxisArc::new(start, finish, angle)?;
    let (along, across) = arc.locate(target);
    let circumference = 2.0 * std::f64::consts::PI * arc.radius();
    if round_coordinate(across.abs()) > CONNECTION_TOLERANCE
        || round_coordinate(along - arc.length()) <= CONNECTION_TOLERANCE
        || round_coordinate(circumference - along) <= CONNECTION_TOLERANCE
    {
        return None;
    }
    let (corner, [from, to]) = match end.end {
        WallEnd::Start => (start, [target, finish]),
        WallEnd::End => (finish, [start, target]),
    };
    Some(round_coordinate(AxisArc::angle_through(from, to, corner)))
}
