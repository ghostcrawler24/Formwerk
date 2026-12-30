//! Oberfläche pro Seite (#187, for the slab #478): `parameters.sideSurfaces` of a wall or
//! slab gives a side of it a Surface of its own instead of the Surfaces of its layers'
//! Building Materials. Which sides there are, the module of the kind says
//! ([`ComponentModule::surface_sides`](crate::component::ComponentModule::surface_sides)).
//!
//! The record holds an object with a Surface ID per side that has one, in the order of the
//! sides of the kind, one line per side once written; a side that is missing takes the
//! Surface of its layer's Building Material, and a component without any override has no
//! object. The sides of the wall are named like the faces of its layers in the geometry (ADR
//! 0007): `left` is the left face of the first layer, `right` the right face of the last one,
//! `start`, `end`, `top` and `bottom` those of every layer. Those of the slab are `top`,
//! `bottom` and `edge`, all faces along its outline and its cut-outs. Faces inside the
//! component (`boundary-<n>`, `notch`, `slope-divider`) keep the Surface of their Building
//! Material.
//!
//! Oberfläche für alle Seiten (#196): `parameters.surface` gives every side the same Surface,
//! one line in the record; a side in `sideSurfaces` goes before it, and without both the side
//! shows the Building Material of its layer. The switch „Seiten einzeln“ (`separateSides`) is
//! no field of the record: a component with sides has it on. Switched on, the common Surface goes
//! (the dialog fills the sides with it); switched off, the sides go.

use serde_json::{Map, Value};

use crate::cad_attributes::CadAttributeKind;
use crate::component::component_module;
use crate::component_kind::ComponentKind;
use crate::object_parameters::{
    ParameterCondition, ParameterDefinition, ParameterGroup, ParameterKind, ParameterValue,
    json_value,
};

/// Name of the object of the sides in `parameters`.
pub(crate) const SIDE_SURFACES: &str = "sideSurfaces";

/// Name of the Surface of all sides in `parameters` (#196).
pub(crate) const ALL_SIDES: &str = "surface";

/// Key of the switch „Seiten einzeln“ (#196), no field of the record: on while the component has
/// sides in [`SIDE_SURFACES`].
pub(crate) const SEPARATE_SIDES: &str = "separateSides";

/// A side of a component that can have a Surface of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SurfaceSide {
    /// Its name in [`SIDE_SURFACES`], e.g. `left`.
    pub name: &'static str,
    /// The label of its field, e.g. „Links“.
    pub label: &'static str,
}

/// The sides of the component `json` that can have a Surface of their own, those of its kind;
/// none for an unknown kind.
pub(crate) fn sides_of(json: &Value) -> &'static [SurfaceSide] {
    component_module(&ComponentKind::of_record(json)).map_or(&[], |module| module.surface_sides())
}

/// The parameters of the group „Oberflächen“: „Alle Seiten“ ([`ALL_SIDES`]) while
/// „Seiten einzeln“ ([`SEPARATE_SIDES`]) is off, then the switch, then while it is on per side
/// of `sides`, those of the kind, a field `sideSurfaces.<side>`, each with the ID of a
/// Surface, empty for the Surface of the Building Material. Which side of a wall is „außen“
/// follows the Reference Side; the UI labels them so.
pub(crate) fn side_surface_parameters(sides: &[SurfaceSide]) -> Vec<ParameterDefinition> {
    let surface = |key: String, label: &str, separate: bool| ParameterDefinition {
        key,
        label: label.to_string(),
        group: ParameterGroup::Surfaces,
        kind: ParameterKind::CadAttribute(CadAttributeKind::Surface),
        optional: true,
        min: None,
        max: None,
        condition: Some(ParameterCondition {
            key: SEPARATE_SIDES.to_string(),
            values: vec![Some(ParameterValue::Switch(true))],
            negated: !separate,
        }),
        use_with: None,
        grid: None,
        detail: false,
        row_label: None,
        read_only: false,
    };
    let switch = ParameterDefinition {
        kind: ParameterKind::Switch,
        optional: false,
        condition: None,
        ..surface(SEPARATE_SIDES.to_string(), "Seiten einzeln", true)
    };
    [surface(ALL_SIDES.to_string(), "Alle Seiten", false), switch]
        .into_iter()
        .chain(
            sides
                .iter()
                .map(|side| surface(format!("{SIDE_SURFACES}.{}", side.name), side.label, true)),
        )
        .collect()
}

/// Whether the component `json` has its sides „einzeln“ (#196): some side in [`SIDE_SURFACES`].
pub(crate) fn separate_sides(json: &Value) -> bool {
    json.get("parameters")
        .and_then(|parameters| parameters.get(SIDE_SURFACES))
        .and_then(Value::as_object)
        .is_some_and(|sides| !sides.is_empty())
}

/// „Seiten einzeln“ of the component `json` set to `value` (#196): on removes the Surface of
/// all sides, off the sides.
pub(crate) fn write_separate_sides(json: &mut Value, value: Option<&ParameterValue>) {
    if let (Some(parameters), Some(ParameterValue::Switch(separate))) = (
        json.get_mut("parameters").and_then(Value::as_object_mut),
        value,
    ) {
        parameters.shift_remove(if *separate { ALL_SIDES } else { SIDE_SURFACES });
    }
}

/// The ID of the Surface of all sides of the component `json` (#196), if it names one by a text.
pub(crate) fn all_sides_surface_id(json: &Value) -> Option<&str> {
    json.get("parameters")?.get(ALL_SIDES)?.as_str()
}

/// The sides of the record `json` that its kind has and that name a Surface by a text, with that text,
/// in the order of the record. What else stands there is up to validation.
pub(crate) fn side_surface_ids(json: &Value) -> Vec<(&str, &str)> {
    let known = sides_of(json);
    json.get("parameters")
        .and_then(|parameters| parameters.get(SIDE_SURFACES))
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter(|(side, _)| known.iter().any(|known| known.name == side.as_str()))
        .filter_map(|(side, surface)| Some((side.as_str(), surface.as_str()?)))
        .collect()
}

/// Sets the Surface of the side of the field `key` (`sideSurfaces.<side>`) of the component
/// `json` to `value`, or removes it with `None`: a new side goes before the first side that
/// follows it among those of the kind, so the sides keep their order whichever is set first.
/// The object comes with the first side and goes with the last.
pub(crate) fn write_side_surface(json: &mut Value, key: &str, value: Option<&ParameterValue>) {
    let known = sides_of(json);
    let (Some(side), Some(parameters)) = (
        key.strip_prefix(SIDE_SURFACES)
            .and_then(|side| side.strip_prefix('.')),
        json.get_mut("parameters").and_then(Value::as_object_mut),
    ) else {
        return;
    };
    let kind = ParameterKind::CadAttribute(CadAttributeKind::Surface);
    let Some(surface) = value.map(|value| json_value(value, &kind)) else {
        if let Some(sides) = parameters
            .get_mut(SIDE_SURFACES)
            .and_then(Value::as_object_mut)
        {
            sides.shift_remove(side);
            if sides.is_empty() {
                parameters.shift_remove(SIDE_SURFACES);
            }
        }
        return;
    };
    let sides = parameters
        .entry(SIDE_SURFACES)
        .or_insert_with(|| Value::Object(Map::new()));
    if !sides.is_object() {
        *sides = Value::Object(Map::new());
    }
    if let Some(sides) = sides.as_object_mut() {
        insert_in_order(sides, known, side, surface);
    }
}

/// Sets `side` of `sides` to `surface` in its place, or as a new side before the first side
/// that follows it in `known`, the sides of the kind.
fn insert_in_order(
    sides: &mut Map<String, Value>,
    known: &[SurfaceSide],
    side: &str,
    surface: Value,
) {
    if let Some(value) = sides.get_mut(side) {
        *value = surface;
        return;
    }
    let order = |name: &str| known.iter().position(|side| side.name == name);
    let index = sides
        .keys()
        .position(|name| order(name) > order(side))
        .unwrap_or(sides.len());
    sides.shift_insert(index, side.to_string(), surface);
}

/// „Spiegeln“ of the wall `json`: start and end of its axis swap places, so the Surfaces of
/// `start` and `end` swap along and stay at the same physical end. `left` and `right` stay:
/// the order of the layers stays too, and each override stays with its layer.
pub(crate) fn swap_start_and_end(json: &mut Value) {
    let known = sides_of(json);
    let Some(sides) = json
        .get_mut("parameters")
        .and_then(|parameters| parameters.get_mut(SIDE_SURFACES))
        .and_then(Value::as_object_mut)
    else {
        return;
    };
    let start = sides.shift_remove("start");
    let end = sides.shift_remove("end");
    if let Some(surface) = end {
        insert_in_order(sides, known, "start", surface);
    }
    if let Some(surface) = start {
        insert_in_order(sides, known, "end", surface);
    }
}
