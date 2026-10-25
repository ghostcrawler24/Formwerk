//! Bounding box and quantities of a wall, for the Derived Outputs.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::ProjectSnapshot;
use crate::component::shape::{aabb_from_points, normalized_vector, offset_point, round_quantity};
use crate::component::thickness::object_thickness;
use crate::derivation::{WallLayer, faces_across_axis, total_thickness, wall_layers};
use crate::derived_outputs::BoundingBox;
use crate::numerical_interpretation::{
    lean_across_axis, resolved_wall_height, wall_axis, wall_axis_arc, wall_axis_length,
    wall_inclination, wall_reference_side,
};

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
