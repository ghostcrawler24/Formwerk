use serde_json::{Number, Value};

use crate::derivation::ReferenceSide;

pub(super) fn number_field(json: &Value, field_name: &str) -> Option<f64> {
    json.get(field_name).and_then(Value::as_f64)
}

pub(super) fn point3(json: &Value) -> Option<[f64; 3]> {
    let values = json.as_array()?;
    if values.len() != 3 {
        return None;
    }
    Some([
        values.first()?.as_f64()?,
        values.get(1)?.as_f64()?,
        values.get(2)?.as_f64()?,
    ])
}

pub(super) fn wall_axis(json: &Value) -> Option<[[f64; 3]; 2]> {
    let axis = json
        .get("placement")
        .and_then(|placement| placement.get("axis"))
        .and_then(Value::as_array)?;
    let [start, end] = axis.as_slice() else {
        return None;
    };

    Some([point3(start)?, point3(end)?])
}

pub(super) fn wall_axis_length(json: &Value) -> Option<f64> {
    let [[start_x, start_y, start_z], [end_x, end_y, end_z]] = wall_axis(json)?;

    Some(((end_x - start_x).powi(2) + (end_y - start_y).powi(2) + (end_z - start_z).powi(2)).sqrt())
}

/// `metres` rounded to 1e-9 m, without −0. For coordinates the kernel computes itself, such
/// as a moved axis point or a z that follows its Storey, so that rests of floating point
/// arithmetic like `0.30000000000000004` do not reach the files.
pub(super) fn round_coordinate(metres: f64) -> f64 {
    (metres * 1e9).round() / 1e9 + 0.0
}

/// `value` as a JSON number for a record; `null` if it is not finite, which validation
/// blocks.
pub(super) fn json_number(value: f64) -> Value {
    Number::from_f64(value).map_or(Value::Null, Value::Number)
}

pub(super) fn wall_height(json: &Value) -> Option<f64> {
    json.get("parameters")
        .and_then(|parameters| number_field(parameters, "height"))
}

/// `parameters.referenceSide` of a wall: [`ReferenceSide::Center`] when it is missing,
/// `None` for every value other than `left`, `right` and `center`.
pub(super) fn wall_reference_side(json: &Value) -> Option<ReferenceSide> {
    let Some(value) = json
        .get("parameters")
        .and_then(|parameters| parameters.get("referenceSide"))
    else {
        return Some(ReferenceSide::Center);
    };
    ReferenceSide::parse(value.as_str()?)
}
