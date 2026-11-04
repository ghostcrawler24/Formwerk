//! Felder, die Fenster und Tür teilen (#331): the rough opening (Rohbaumaß) in
//! `parameters.opening` and, since #333, the installation in the wall (gap and position in
//! its depth), as entries of the field table of each kind (see `window/fields.rs`).
//! The distance of its centre along the wall, `parameters.opening.centerDistanceAlongHost`,
//! is no parameter but its place in the wall, like the axis of a wall.

use serde_json::Value;

use crate::object_parameters::{
    ParameterBound, ParameterDefinition, ParameterGroup, ParameterKind, ParameterOption,
    ParameterValue,
};
use crate::parameter_schema::{InitialValue, SchemaField};

/// Installation gap (Einbaufuge) of an opening without one (metres).
const STANDARD_INSTALLATION_GAP: f64 = 0.01;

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

/// The installation in the wall (#333): the installation gap from zero,
/// `parameters.installationGap` (group Maße, standard 1 cm), by which the frame or the door
/// frame sits inside the rough opening on every side; the reference of the installation
/// position in the depth of the wall, `parameters.insetReference` (`exterior`, `interior`,
/// `center`, or `core` for the outside of the core layer; standard `center`), and the
/// distance of the frame from it into the wall, `parameters.insetOffset` (group Lage,
/// standard 0; from the middle towards the inside).
pub(in crate::component) fn installation_fields() -> [SchemaField; 3] {
    let gap = ParameterValue::Number(STANDARD_INSTALLATION_GAP);
    let center = ParameterValue::Text("center".to_string());
    let zero = ParameterValue::Number(0.0);
    [
        SchemaField::new(ParameterDefinition {
            min: Some(ParameterBound {
                value: 0.0,
                inclusive: true,
            }),
            ..ParameterDefinition::new(
                "installationGap",
                "Einbaufuge",
                ParameterGroup::Dimensions,
                ParameterKind::Length,
            )
        })
        .at("parameters.installationGap")
        .standard(gap.clone())
        .initial(InitialValue::Value(gap)),
        SchemaField::new(ParameterDefinition::new(
            "insetReference",
            "Einbauposition",
            ParameterGroup::Placement,
            ParameterKind::Choice(vec![
                ParameterOption::new("exterior", "Außen"),
                ParameterOption::new("interior", "Innen"),
                ParameterOption::new("center", "Mitte"),
                ParameterOption::new("core", "Kernschicht"),
            ]),
        ))
        .at("parameters.insetReference")
        .standard(center.clone())
        .initial(InitialValue::Value(center)),
        SchemaField::new(ParameterDefinition::new(
            "insetOffset",
            "Abstand zur Einbauposition",
            ParameterGroup::Placement,
            ParameterKind::Length,
        ))
        .at("parameters.insetOffset")
        .standard(zero.clone())
        .initial(InitialValue::Value(zero)),
    ]
}

/// The installation gap of the opening `json`; its standard without one or for a value that
/// is no number.
pub(in crate::component) fn installation_gap(json: &Value) -> f64 {
    match installation_fields()[0].read(json) {
        Some(ParameterValue::Number(gap)) => gap,
        _ => STANDARD_INSTALLATION_GAP,
    }
}

/// The reference of the installation position of the opening `json` and the distance of its
/// frame from it (see [`installation_fields`]).
pub(in crate::component) fn installation_position(json: &Value) -> (String, f64) {
    let [_, reference, offset] = installation_fields();
    let reference = match reference.read(json) {
        Some(ParameterValue::Text(reference)) => reference,
        _ => "center".to_string(),
    };
    let offset = match offset.read(json) {
        Some(ParameterValue::Number(offset)) => offset,
        _ => 0.0,
    };
    (reference, offset)
}
