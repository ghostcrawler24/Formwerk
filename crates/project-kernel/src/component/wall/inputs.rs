//! What the shape of a wall depends on beside its own Project Record (#549, see
//! `cache_inputs.rs`): only a wall is connected to others.

use std::collections::BTreeSet;

use serde_json::Value;

use super::super::cache_inputs::{CacheInput, wall_inputs};
use super::super::thickness::object_thickness;
use crate::ProjectSnapshot;
use crate::connection::{WallConnections, WallEnd, wall_connections};
use crate::numerical_interpretation::{wall_arc_angle, wall_axis};
use crate::plane::{cross, distance, sub};
use crate::representation::string_field;

/// The walls the wall `json` is connected to (L and T), each once in the order of its ID: its
/// own values and what they refer to ([`wall_inputs`]), since the shape of a corner depends on
/// both walls, and since #173 on the Layers of both, which decide whether the corner is cut.
/// Then the same of the walls it may cross in a wall it butts into ([`crossing_ids`]), and with
/// which end these stand in which wall. What its partners are joined to besides shapes it not
/// (#633): moving a wall would else build the walls around a whole house again. A partner that
/// does not exist adds nothing, and so do connections that cannot be read.
pub(super) fn connected_inputs(snapshot: &ProjectSnapshot, json: &Value) -> Vec<CacheInput> {
    let connections = wall_connections(json).unwrap_or_default();
    let partners: BTreeSet<&str> = connections.partner_ids().collect();
    let all_crossing = crossing_ids(snapshot, json);
    let crossing = all_crossing
        .iter()
        .map(String::as_str)
        .filter(|id| !partners.contains(id))
        .map(|id| ("crosses", id));
    partners
        .iter()
        .map(|&id| ("partner", id))
        .chain(crossing)
        .flat_map(|(role, id)| wall_inputs(snapshot, role, id))
        .chain(crossing_ends(snapshot, &connections, &all_crossing))
        .collect()
}

/// Which ends of the walls `crossing` stand in each wall `connections` butt into, in the order
/// that wall names them, since a wall crosses only what stands in it.
fn crossing_ends(
    snapshot: &ProjectSnapshot,
    connections: &WallConnections,
    crossing: &BTreeSet<String>,
) -> Vec<CacheInput> {
    connections
        .on_bodies()
        .filter_map(|(_, through)| {
            let body = wall_connections(wall_json(snapshot, through)?).ok()?.body;
            let ends: String = body
                .iter()
                .filter(|other| crossing.contains(&other.wall_id))
                .map(|other| format!(" {} {}", other.wall_id, other.end.key()))
                .collect();
            (!ends.is_empty())
                .then(|| CacheInput::new(through, format!("\n# crossed in {through} by{ends}")))
        })
        .collect()
}

/// The walls that butt into a wall the wall `json` butts into where the two may overlap in it
/// (an X of two T joints, #209): there they are cut against each other, though neither names the
/// other. One whose values do not tell where it lies counts too.
pub(super) fn crossing_ids(snapshot: &ProjectSnapshot, json: &Value) -> BTreeSet<String> {
    let connections = wall_connections(json).unwrap_or_default();
    let own_id = string_field(json, "id");
    let mut ids = BTreeSet::new();
    for (end, through) in connections.on_bodies() {
        let Some(through) = wall_json(snapshot, through) else {
            continue;
        };
        let own = reach_in(snapshot, through, json, end);
        for other in wall_connections(through).unwrap_or_default().body {
            if own_id == Some(other.wall_id.as_str()) {
                continue;
            }
            let reach = wall_json(snapshot, &other.wall_id)
                .and_then(|json| reach_in(snapshot, through, json, other.end));
            let apart = own
                .zip(reach)
                .is_some_and(|(own, other)| distance(own.0, other.0) > own.1 + other.1);
            if !apart {
                ids.insert(other.wall_id);
            }
        }
    }
    ids
}

/// The point of the end `end` of the wall `json` and how far from it, measured along the wall
/// `through` it butts into, it can reach within `through` at most (metres): its whole thickness
/// and that of `through`, by the angle between them. `None` for an arc wall, walls that run
/// parallel and values that cannot be read.
fn reach_in(
    snapshot: &ProjectSnapshot,
    through: &Value,
    json: &Value,
    end: WallEnd,
) -> Option<([f64; 2], f64)> {
    let straight = |json: &Value| {
        let [start, end] = wall_axis(json)?.map(|[x, y, _]| [x, y]);
        (wall_arc_angle(json)? == 0.0).then_some([start, end])
    };
    let (own, along) = (straight(json)?, straight(through)?);
    let sine = cross(sub(own[1], own[0]), sub(along[1], along[0])).abs()
        / (distance(own[0], own[1]) * distance(along[0], along[1]));
    let thickness = object_thickness(snapshot, json)? + object_thickness(snapshot, through)?;
    let reach = thickness / sine;
    reach.is_finite().then_some((own[end.index()], reach))
}

fn wall_json<'s>(snapshot: &'s ProjectSnapshot, id: &str) -> Option<&'s Value> {
    snapshot
        .record(snapshot.first_object(id)?.record_path())?
        .json()
}
