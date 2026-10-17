//! Reads a straight wall from its Project Record the way the Project Kernel interprets
//! axis, height and thickness for bounding boxes and quantities (`wall_axis`,
//! `object_thickness` in `derivation.rs`; `point3`, `wall_height` in
//! `numerical_interpretation.rs`).
//!
//! For P1 the geometry crate reads the parameters itself; the kernel does not offer them
//! typed. This departs from GLOSSARY.md, where the Project Kernel is the only reader of
//! Project Records; ADR 0002 records why and what M1 decides.

use serde_json::Value;

use crate::StraightWall;

/// Thickness of a wall that only references an assembly (kernel:
/// `DEFAULT_ASSEMBLY_THICKNESS`).
const DEFAULT_ASSEMBLY_THICKNESS: f64 = 0.25;

/// The wall from its Project Record, or `None` if axis, height or thickness are missing.
pub(crate) fn straight_wall(entity_id: &str, json: &Value) -> Option<StraightWall> {
    let [axis_start, axis_end] = wall_axis(json)?;
    let parameters = json.get("parameters")?;
    Some(StraightWall {
        entity_id: entity_id.to_string(),
        axis_start,
        axis_end,
        thickness: wall_thickness(parameters)?,
        height: parameters.get("height")?.as_f64()?,
    })
}

/// `placement.axis`: exactly two points of exactly three numbers.
fn wall_axis(json: &Value) -> Option<[[f64; 3]; 2]> {
    let axis = json.get("placement")?.get("axis")?.as_array()?;
    let [start, end] = axis.as_slice() else {
        return None;
    };
    Some([point3(start)?, point3(end)?])
}

fn point3(json: &Value) -> Option<[f64; 3]> {
    let [x, y, z] = json.as_array()?.as_slice() else {
        return None;
    };
    Some([x.as_f64()?, y.as_f64()?, z.as_f64()?])
}

/// `parameters.thickness`, otherwise the default thickness if `parameters.assemblyRef`
/// is a string.
fn wall_thickness(parameters: &Value) -> Option<f64> {
    parameters
        .get("thickness")
        .and_then(Value::as_f64)
        .or_else(|| {
            parameters
                .get("assemblyRef")
                .and_then(Value::as_str)
                .map(|_| DEFAULT_ASSEMBLY_THICKNESS)
        })
}
