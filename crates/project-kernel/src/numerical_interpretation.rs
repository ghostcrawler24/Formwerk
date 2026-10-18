use serde_json::Value;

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

pub(super) fn wall_height(json: &Value) -> Option<f64> {
    json.get("parameters")
        .and_then(|parameters| number_field(parameters, "height"))
}
