//! Felder, die Fenster und Tür teilen (#331): the rough opening (Rohbaumaß) in
//! `parameters.opening`, as entries of the field table of each kind (see `window/fields.rs`).
//! The distance of its centre along the wall, `parameters.opening.centerDistanceAlongHost`,
//! is no parameter but its place in the wall, like the axis of a wall.

use crate::object_parameters::{
    ParameterBound, ParameterDefinition, ParameterGroup, ParameterKind, ParameterValue,
};
use crate::parameter_schema::{InitialValue, SchemaField};

/// The width and the height of the rough opening, greater than zero, with the values of a
/// new opening `width` and `height` (metres).
pub(in crate::component) fn rough_opening_fields(width: f64, height: f64) -> Vec<SchemaField> {
    let greater_than_zero = Some(ParameterBound {
        value: 0.0,
        inclusive: false,
    });
    let length = |key: &str, label: &str, initial: f64| {
        SchemaField::new(ParameterDefinition {
            min: greater_than_zero,
            ..ParameterDefinition::new(
                key,
                label,
                ParameterGroup::Dimensions,
                ParameterKind::Length,
            )
        })
        .at(&format!("parameters.opening.{key}"))
        .initial(InitialValue::Value(ParameterValue::Number(initial)))
    };
    vec![
        length("width", "Breite", width),
        length("height", "Höhe", height),
    ]
}
