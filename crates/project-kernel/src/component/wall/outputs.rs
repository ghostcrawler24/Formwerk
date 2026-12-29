//! Bounding box and quantities of a wall, for the Derived Outputs.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use crate::ProjectSnapshot;
use crate::component::shape::{
    aabb_from_points, normalized_vector, offset_point, plan_point, round_length, round_quantity,
};
use crate::component::thickness::{object_thickness, thickness_or_assembly};
use crate::connection::{WallConnections, WallEnd, WallEndRef, wall_connections};
use crate::derivation::{WallLayer, faces_across_axis, total_thickness, wall_layers};
use crate::derived_outputs::BoundingBox;
use crate::numerical_interpretation::{
    lean_across_axis, resolved_wall_height, wall_arc_angle, wall_axis, wall_axis_arc,
    wall_axis_length, wall_inclination, wall_reference_side,
};
use crate::plan_area::PlanPart;
use crate::polygon::{Vertex, reversed, signed_area};
use crate::representation::string_field;

pub(super) fn bounding_box(snapshot: &ProjectSnapshot, json: &Value) -> Option<BoundingBox> {
    let [start, end] = wall_axis(json)?;
    let height = resolved_wall_height(snapshot, json)?;
    let [right_face, left_face] = wall_faces(snapshot, json)?;
    if let Some(arc) = wall_axis_arc(json)? {
        // Both long faces are arcs; the ends are radial lines between them.
        let (right_min, right_max) = arc.bounds(right_face);
        let (left_min, left_max) = arc.bounds(left_face);
        let z = start[2];
        return Some(BoundingBox {
            min: [
                right_min[0].min(left_min[0]),
                right_min[1].min(left_min[1]),
                z,
            ],
            max: [
                right_max[0].max(left_max[0]),
                right_max[1].max(left_max[1]),
                z + height,
            ],
        });
    }
    // The top of an inclined wall lies across the axis from its bottom.
    let lean = lean_across_axis(wall_inclination(json)?, height);
    let direction = normalized_vector(start, end)?;
    let normal = [-direction[1], direction[0], 0.0];
    let points = [
        offset_point(start, direction, normal, 0.0, right_face, 0.0),
        offset_point(start, direction, normal, 0.0, left_face, 0.0),
        offset_point(end, direction, normal, 0.0, right_face, 0.0),
        offset_point(end, direction, normal, 0.0, left_face, 0.0),
        offset_point(start, direction, normal, 0.0, right_face + lean, height),
        offset_point(start, direction, normal, 0.0, left_face + lean, height),
        offset_point(end, direction, normal, 0.0, right_face + lean, height),
        offset_point(end, direction, normal, 0.0, left_face + lean, height),
    ];

    Some(aabb_from_points(&points))
}

/// Where the wall `json` stands in plan, as a ring counter-clockwise, for whether it meets a
/// slab (#316): of a straight wall the rectangle along its axis between its faces, reaching
/// across as far as its head leans; of an arc wall the rectangle of its bounding box in plan.
/// `None` where the bounding box is.
pub(crate) fn plan_footprint(snapshot: &ProjectSnapshot, json: &Value) -> Option<Vec<Vertex>> {
    let corners = if wall_axis_arc(json)?.is_some() {
        let BoundingBox { min, max } = bounding_box(snapshot, json)?;
        [
            [min[0], min[1]],
            [max[0], min[1]],
            [max[0], max[1]],
            [min[0], max[1]],
        ]
    } else {
        let [start, end] = wall_axis(json)?;
        let height = resolved_wall_height(snapshot, json)?;
        let [low, high] = reach_across(snapshot, json, [0.0, height])?;
        let direction = normalized_vector(start, end)?;
        let normal = [-direction[1], direction[0], 0.0];
        let at = |point: [f64; 3], lateral: f64| {
            let [x, y, _] = offset_point(point, direction, normal, 0.0, lateral, 0.0);
            [x, y]
        };
        [at(start, low), at(end, low), at(end, high), at(start, high)]
    };
    let ring: Vec<Vertex> = corners
        .into_iter()
        .map(|point| Vertex { point, bulge: 0.0 })
        .collect();
    Some(if signed_area(&ring) < 0.0 {
        reversed(&ring)
    } else {
        ring
    })
}

/// How far the straight wall `json` reaches across its axis, lowest and highest towards its
/// left, between the heights `up` above its foot: its faces, moved as far as it leans there.
fn reach_across(snapshot: &ProjectSnapshot, json: &Value, up: [f64; 2]) -> Option<[f64; 2]> {
    let faces = wall_faces(snapshot, json)?;
    let inclination = wall_inclination(json)?;
    let across = up.map(|height| faces.map(|face| face + lean_across_axis(inclination, height)));
    let across = across.as_flattened().iter().copied();
    Some([
        across.clone().fold(f64::INFINITY, f64::min),
        across.fold(f64::NEG_INFINITY, f64::max),
    ])
}

/// Where the wall `json` lies in plan (#520): between its faces from the start to the end of
/// its axis, along the arc of an arc wall, as far across as its head leans.
pub(super) fn plan_parts(snapshot: &ProjectSnapshot, json: &Value) -> Vec<PlanPart> {
    let outline = match wall_axis_arc(json) {
        Some(Some(arc)) => {
            wall_faces(snapshot, json).map(|faces| arc.sector([0.0, arc.length()], faces))
        }
        _ => plan_footprint(snapshot, json),
    };
    outline
        .map(|outline| PlanPart::new(outline, Vec::new()))
        .into_iter()
        .collect()
}

/// Where the piece of the wall `json` from `along[0]` to `along[1]` metres along its axis and
/// between the heights `up` above its foot lies in plan, e.g. an opening in it (#520).
pub(in crate::component) fn plan_piece(
    snapshot: &ProjectSnapshot,
    json: &Value,
    along: [f64; 2],
    up: [f64; 2],
) -> Option<PlanPart> {
    let outline = if let Some(arc) = wall_axis_arc(json)? {
        arc.sector(along, wall_faces(snapshot, json)?)
    } else {
        let [start, end] = wall_axis(json)?;
        let [low, high] = reach_across(snapshot, json, up)?;
        let direction = normalized_vector(start, end)?;
        let normal = [-direction[1], direction[0], 0.0];
        [
            (along[0], low),
            (along[1], low),
            (along[1], high),
            (along[0], high),
        ]
        .map(|(along, across)| {
            let [x, y, _] = offset_point(start, direction, normal, along, across, 0.0);
            Vertex {
                point: [x, y],
                bulge: 0.0,
            }
        })
        .to_vec()
    };
    Some(PlanPart::new(outline, Vec::new()))
}

pub(super) fn quantities(snapshot: &ProjectSnapshot, json: &Value) -> BTreeMap<String, f64> {
    let mut quantities = BTreeMap::new();
    let Some(length) = wall_axis_length(json) else {
        return quantities;
    };
    quantities.insert("length".to_string(), round_quantity(length));

    if let Some(height) = resolved_wall_height(snapshot, json) {
        quantities.insert("height".to_string(), round_quantity(height));
        quantities.insert("grossSideArea".to_string(), round_quantity(length * height));

        if let Some(thickness) = object_thickness(snapshot, json) {
            quantities.insert("thickness".to_string(), round_quantity(thickness));
            // An arc wall's footprint is a ring sector, larger outside the bend.
            let footprint = match (wall_axis_arc(json).flatten(), wall_faces(snapshot, json)) {
                (Some(arc), Some([right_face, left_face])) => {
                    arc.area_between(right_face, left_face)
                }
                _ => length * thickness,
            };
            quantities.insert("volume".to_string(), round_quantity(footprint * height));
        }
    }
    quantities
}

/// Length, height, the position of the axis (`start` and `end` as `[x, y]`, with `arcAngle`
/// if the wall is curved), thickness or Assembly (ID and name), Reference Side and the
/// connections ([`connections_value`]) of the wall `json`, for the overview of the AI.
pub(super) fn key_values(snapshot: &ProjectSnapshot, json: &Value) -> Vec<(&'static str, Value)> {
    let mut values = Vec::new();
    if let Some(length) = wall_axis_length(json) {
        values.push(("length", json!(round_length(length))));
    }
    if let Some(height) = resolved_wall_height(snapshot, json) {
        values.push(("height", json!(round_length(height))));
    }
    if let Some([start, end]) = wall_axis(json) {
        values.push(("start", plan_point([start[0], start[1]])));
        values.push(("end", plan_point([end[0], end[1]])));
        if let Some(angle) = wall_arc_angle(json).filter(|angle| *angle != 0.0) {
            values.push(("arcAngle", json!(angle)));
        }
    }
    values.extend(thickness_or_assembly(snapshot, json));
    let parameters = json.get("parameters");
    values.push((
        "referenceSide",
        json!(
            parameters
                .and_then(|parameters| string_field(parameters, "referenceSide"))
                .unwrap_or("center")
        ),
    ));
    if let Ok(connections) = wall_connections(json)
        && !connections.is_empty()
    {
        values.push(("connections", connections_value(&connections)));
    }
    values
}

/// `connections` for the overview of the AI (#520): by where on the wall they are (`start`,
/// `end`, or `body` between them) and by their kind the IDs of the walls there: `corner`, end
/// to end, or `tJoint`, where the end of one wall meets the body of the other. A place and a
/// kind without a wall are left out.
fn connections_value(connections: &WallConnections) -> Value {
    let mut places = Map::new();
    let mut add = |place: &str, kind: &str, ids: Vec<&str>| {
        if !ids.is_empty() {
            let kinds = places.entry(place).or_insert_with(|| json!({}));
            kinds[kind] = json!(ids);
        }
    };
    for end in WallEnd::BOTH {
        add(end.key(), "corner", wall_ids(connections.at(end)));
        let through = connections.on_body(end).iter().map(String::as_str);
        add(end.key(), "tJoint", through.collect());
    }
    add("body", "tJoint", wall_ids(&connections.body));
    Value::Object(places)
}

/// The IDs of the walls whose ends `ends` are.
fn wall_ids(ends: &[WallEndRef]) -> Vec<&str> {
    ends.iter().map(|end| end.wall_id.as_str()).collect()
}

/// [`faces_across_axis`] of the wall `json` by its layers and its Reference Side; `None`
/// if they are unreadable or the reference line lies outside the wall.
pub(in crate::component) fn wall_faces(
    snapshot: &ProjectSnapshot,
    json: &Value,
) -> Option<[f64; 2]> {
    let thicknesses = wall_layers(snapshot, json)?
        .iter()
        .map(WallLayer::thickness)
        .collect::<Vec<_>>();
    let offset = wall_reference_side(json)?.offset_from_left_face(&thicknesses)?;
    Some(faces_across_axis(
        total_thickness(thicknesses.iter().copied()),
        offset,
    ))
}
