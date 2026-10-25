use serde_json::{Number, Value};

use crate::ProjectSnapshot;
use crate::axis_arc::AxisArc;
use crate::component::wall::fields::{arc_angle, inclination};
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

/// Length of a wall's axis, its reference line: of the arc for an arc wall, else of the
/// straight line between its points; `None` if the axis or the arc angle is unreadable.
pub(super) fn wall_axis_length(json: &Value) -> Option<f64> {
    let [[start_x, start_y, start_z], [end_x, end_y, end_z]] = wall_axis(json)?;
    if let Some(arc) = wall_axis_arc(json)? {
        return Some(arc.length());
    }

    Some(((end_x - start_x).powi(2) + (end_y - start_y).powi(2) + (end_z - start_z).powi(2)).sqrt())
}

/// `placement.arcAngle` of a wall in degrees: 0 when it is missing, `None` for a value
/// that is no finite number within the bounds of its field, a magnitude less than 360.
pub(super) fn wall_arc_angle(json: &Value) -> Option<f64> {
    let Some(value) = json
        .get("placement")
        .and_then(|placement| placement.get("arcAngle"))
    else {
        return Some(0.0);
    };
    value.as_f64().filter(|angle| arc_angle().allows(*angle))
}

/// The arc of a wall's axis in plan: `Some(None)` for a straight wall (no arc angle, or 0,
/// or an axis of length zero), `None` if the axis or the arc angle is unreadable.
pub(super) fn wall_axis_arc(json: &Value) -> Option<Option<AxisArc>> {
    let [[start_x, start_y, _], [end_x, end_y, _]] = wall_axis(json)?;
    let arc_angle = wall_arc_angle(json)?;
    Some(AxisArc::new([start_x, start_y], [end_x, end_y], arc_angle))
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

/// `parameters.inclination` of a wall in degrees from the vertical: 0 when it is missing,
/// `None` for a value that is no number or beyond the bounds of its field, an amount of 90
/// or more.
pub(super) fn wall_inclination(json: &Value) -> Option<f64> {
    let Some(value) = json
        .get("parameters")
        .and_then(|parameters| parameters.get("inclination"))
    else {
        return Some(0.0);
    };
    value
        .as_f64()
        .filter(|degrees| inclination().allows(*degrees))
}

/// How far the top of a wall of `height` with the inclination `degrees` lies across its axis
/// towards its left, from its bottom (metres): a positive inclination tilts the top to the
/// right, so the offset is negative.
pub(super) fn lean_across_axis(degrees: f64, height: f64) -> f64 {
    -degrees.to_radians().tan() * height
}

/// `references.topStorey` of a wall, if it has one.
pub(super) fn wall_top_storey(json: &Value) -> Option<&str> {
    json.get("references")?.get("topStorey")?.as_str()
}

/// The height of the wall `json`: with a Top Storey Reference the elevation of that Storey
/// plus `parameters.topOffset` (missing = 0) minus the z of the axis, rounded to 1e-9 m;
/// otherwise `parameters.height`. `None` if a value it needs is missing or no number.
pub(super) fn resolved_wall_height(snapshot: &ProjectSnapshot, json: &Value) -> Option<f64> {
    let Some(top_storey) = wall_top_storey(json) else {
        return wall_height(json);
    };
    let elevation = snapshot
        .storeys()
        .iter()
        .find(|storey| storey.id() == top_storey)?
        .elevation();
    let top_offset = match json
        .get("parameters")
        .and_then(|parameters| parameters.get("topOffset"))
    {
        None => 0.0,
        Some(offset) => offset.as_f64()?,
    };
    let [[_, _, z], _] = wall_axis(json)?;
    Some(round_coordinate(elevation + top_offset - z))
}

/// `parameters.baseOffset` of a wall: 0 when it is missing, `None` if it is no number.
pub(super) fn wall_base_offset(json: &Value) -> Option<f64> {
    match json
        .get("parameters")
        .and_then(|parameters| parameters.get("baseOffset"))
    {
        None => Some(0.0),
        Some(offset) => offset.as_f64(),
    }
}

/// `parameters.referenceSide` of a wall: [`ReferenceSide::Center`] when it is missing,
/// `None` for every value other than `left`, `right`, `center`, `layer` and `free`, for
/// `layer` without a whole `referenceLayerBoundary` from 0 and for `free` without a number
/// `referenceOffset`. Whether the boundary or offset lies inside the wall is
/// [`ReferenceSide::offset_from_left_face`]'s.
pub(super) fn wall_reference_side(json: &Value) -> Option<ReferenceSide> {
    let parameters = json.get("parameters");
    let Some(value) = parameters.and_then(|parameters| parameters.get("referenceSide")) else {
        return Some(ReferenceSide::Center);
    };
    let field = |key: &str| parameters.and_then(|parameters| number_field(parameters, key));
    reference_side(
        value.as_str()?,
        field("referenceLayerBoundary"),
        field("referenceOffset"),
    )
}

/// The Reference Side `key` names, with `boundary` for `layer` and `offset` for `free`;
/// `None` for another key, a boundary that is no whole number from 0 or a missing offset.
pub(super) fn reference_side(
    key: &str,
    boundary: Option<f64>,
    offset: Option<f64>,
) -> Option<ReferenceSide> {
    match key {
        "left" => Some(ReferenceSide::Left),
        "right" => Some(ReferenceSide::Right),
        "center" => Some(ReferenceSide::Center),
        "layer" => {
            let boundary = boundary.filter(|boundary| {
                boundary.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(boundary)
            })?;
            // A whole number in the range of u32, checked above.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            Some(ReferenceSide::Layer(boundary as u32))
        }
        "free" => offset
            .filter(|offset| offset.is_finite())
            .map(ReferenceSide::Free),
        _ => None,
    }
}
