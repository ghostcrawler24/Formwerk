//! Box arithmetic the modules share for bounding boxes and quantities.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::derivation::number_array2_field;
use crate::derived_outputs::BoundingBox;

/// `parameters.size` of a slab, column or beam, else `parameters.profileSize`.
pub(super) fn profile_size(json: &Value) -> Option<[f64; 2]> {
    let parameters = json.get("parameters")?;
    number_array2_field(parameters, "size")
        .or_else(|| number_array2_field(parameters, "profileSize"))
}

pub(super) fn number_array3_field(json: &Value, field_name: &str) -> Option<[f64; 3]> {
    let values = json.get(field_name)?.as_array()?;
    if values.len() != 3 {
        return None;
    }

    Some([
        values.first()?.as_f64()?,
        values.get(1)?.as_f64()?,
        values.get(2)?.as_f64()?,
    ])
}

pub(super) fn normalized_vector(start: [f64; 3], end: [f64; 3]) -> Option<[f64; 3]> {
    let vector = [end[0] - start[0], end[1] - start[1], end[2] - start[2]];
    let length = (vector[0].powi(2) + vector[1].powi(2) + vector[2].powi(2)).sqrt();

    if length <= f64::EPSILON {
        return None;
    }

    Some([vector[0] / length, vector[1] / length, vector[2] / length])
}

pub(super) fn offset_point(
    center: [f64; 3],
    direction: [f64; 3],
    normal: [f64; 3],
    along: f64,
    lateral: f64,
    z_offset: f64,
) -> [f64; 3] {
    [
        center[0] + direction[0] * along + normal[0] * lateral,
        center[1] + direction[1] * along + normal[1] * lateral,
        center[2] + z_offset,
    ]
}

pub(super) fn aabb_from_points(points: &[[f64; 3]]) -> BoundingBox {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];

    for point in points {
        for index in 0..3 {
            min[index] = min[index].min(point[index]);
            max[index] = max[index].max(point[index]);
        }
    }

    BoundingBox { min, max }
}

/// The volume of `bounding_box`, for a component that fills its box.
pub(super) fn box_quantities(bounding_box: &BoundingBox) -> BTreeMap<String, f64> {
    let width = bounding_box.max[0] - bounding_box.min[0];
    let depth = bounding_box.max[1] - bounding_box.min[1];
    let height = bounding_box.max[2] - bounding_box.min[2];
    BTreeMap::from([("volume".to_string(), round_quantity(width * depth * height))])
}

/// A length rounded to the millimetre, for the Kennwerte of the overview of the AI.
pub(super) fn round_length(value: f64) -> f64 {
    (value * 1_000.0).round() / 1_000.0
}

/// A point in plan as `[x, y]` in metres, each rounded to the millimetre (and -0 to 0), for
/// the Kennwerte of the overview of the AI.
pub(super) fn plan_point([x, y]: [f64; 2]) -> Value {
    json!([round_length(x) + 0.0, round_length(y) + 0.0])
}

pub(super) fn round_quantity(value: f64) -> f64 {
    (value * 1_000_000.0).round() / 1_000_000.0
}
