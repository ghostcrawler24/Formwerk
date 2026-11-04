//! Felder des Fensters als Tabelle (#331, like the slab's of #303): one entry per field of
//! the window, in the order of its parameter list, with its definition, the path of its value
//! in the record and the value of a new window (a [`SchemaField`]). The parameter list,
//! reading, the check of a setting and the standard values of a new window, which the
//! Werkzeug-Voreinstellungen of the tool *Fenster* start with, go through it.
//!
//! The rough opening is shared with the door (`opening/fields.rs`); the height above the
//! floor of the wall stays `parameters.sillHeight` until #334 brings the height reference.
//! A field the record of an older window lacks reads as its standard value, e.g. the exterior
//! side `left`.

use serde_json::Value;

use super::super::opening::fields::rough_opening_fields;
use crate::ProjectSnapshot;
use crate::cad_attributes::{CadAttributeKind, wall_layer};
use crate::object_parameters::{
    ParameterDefinition, ParameterGroup, ParameterKind, ParameterOption, ParameterSetting,
    ParameterValue,
};
use crate::parameter_schema::{EmptyObjects, InitialValue, ParameterSchema, SchemaField};

/// Width and height of the rough opening of a new window without Werkzeug-Voreinstellungen
/// (metres).
const STANDARD_WINDOW_SIZE: [f64; 2] = [1.0, 1.25];

/// Sill height (Brüstungshöhe) of a new window without Werkzeug-Voreinstellungen (metres).
const STANDARD_SILL_HEIGHT: f64 = 0.9;

/// Key of the exterior side of the window, `parameters.exteriorSide`: the side of the wall,
/// `left` or `right` seen from the start of its axis to its end, that faces outside.
pub(crate) const EXTERIOR_SIDE: &str = "exteriorSide";

/// The fields of the window as a parameter schema, in the order of its parameter list.
pub(crate) fn window_fields() -> ParameterSchema {
    let parameter = ParameterDefinition::new;
    let left = ParameterValue::Text("left".to_string());
    let [width, height] = STANDARD_WINDOW_SIZE;
    let mut fields = rough_opening_fields(width, height);
    fields.extend([
        SchemaField::new(parameter(
            "sillHeight",
            "Brüstungshöhe",
            ParameterGroup::Height,
            ParameterKind::Length,
        ))
        .at("parameters.sillHeight")
        .initial(InitialValue::Value(ParameterValue::Number(
            STANDARD_SILL_HEIGHT,
        ))),
        SchemaField::new(parameter(
            EXTERIOR_SIDE,
            "Außenseite",
            ParameterGroup::Placement,
            ParameterKind::Choice(vec![
                ParameterOption::new("left", "Links"),
                ParameterOption::new("right", "Rechts"),
            ]),
        ))
        .at("parameters.exteriorSide")
        .standard(left.clone())
        .initial(InitialValue::Value(left)),
    ]);
    fields.push(
        SchemaField::new(parameter(
            "layerRef",
            "Layer",
            ParameterGroup::Display,
            ParameterKind::CadAttribute(CadAttributeKind::Layer),
        ))
        .initial(InitialValue::FromProject(|snapshot, _| {
            wall_layer(snapshot).map(ParameterValue::Text)
        })),
    );
    ParameterSchema::new("a window", fields).with_empty_objects(EmptyObjects::Keep)
}

/// Where the value of the window parameter `key` stands in the record, with dots; `None`
/// for a key that is no field of the window.
pub(super) fn record_path(key: &str) -> Option<String> {
    window_fields().field(key).map(|field| field.path.join("."))
}

/// The standard value of each parameter of the window in `snapshot`, in the order of its
/// list: on the Layer „Wand“ of the project, else its first.
pub(super) fn standard_values(snapshot: &ProjectSnapshot) -> Vec<ParameterSetting> {
    window_fields().initial_values(snapshot)
}

/// The value of the window parameter `key` in the record `json`, `None` for none and for a
/// key that is no field of the window.
pub(super) fn value_of(key: &str, json: &Value) -> Option<ParameterValue> {
    window_fields().read(json, key)
}
