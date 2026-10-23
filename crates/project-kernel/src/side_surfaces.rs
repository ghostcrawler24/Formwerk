//! Oberfläche pro Seite (#187): `parameters.sideSurfaces` of a wall gives a side of the
//! wall a Surface of its own instead of the Surfaces of its layers' Building Materials.
//!
//! The record holds an object with a Surface ID per side that has one, in the order of
//! [`WALL_SIDES`], one line per side once written; a side that is missing takes the Surface
//! of its layer's Building Material, and a wall without any override has no object. The
//! sides are named like the faces of the wall's layers in the geometry (ADR 0007): `left` is
//! the left face of the first layer, `right` the right face of the last one, `start`, `end`,
//! `top` and `bottom` those of every layer. Faces inside the wall (`boundary-<n>`, `notch`)
//! keep the Surface of their Building Material.
//!
//! Oberfläche für alle Seiten (#196): `parameters.surface` gives every side the same Surface,
//! one line in the record; a side in `sideSurfaces` goes before it, and without both the side
//! shows the Building Material of its layer. The switch „Seiten einzeln“ (`separateSides`) is
//! no field of the record: a wall with sides has it on. Switched on, the common Surface goes
//! (the dialog fills the sides with it); switched off, the sides go.

use serde_json::{Map, Value};

use crate::cad_attributes::CadAttributeKind;
use crate::object_parameters::{
    ParameterCondition, ParameterDefinition, ParameterGroup, ParameterKind, ParameterValue,
};

/// Name of the object of the sides in `parameters`.
pub(crate) const SIDE_SURFACES: &str = "sideSurfaces";

/// Name of the Surface of all sides in `parameters` (#196).
pub(crate) const ALL_SIDES: &str = "surface";

/// Key of the switch „Seiten einzeln“ (#196), no field of the record: on while the wall has
/// sides in [`SIDE_SURFACES`].
pub(crate) const SEPARATE_SIDES: &str = "separateSides";

/// The sides of a wall that can have a Surface of their own, with the label of their field,
/// in the order of the parameter list and of the record.
pub(crate) const WALL_SIDES: [(&str, &str); 6] = [
    ("left", "Links"),
    ("right", "Rechts"),
    ("start", "Anfang"),
    ("end", "Ende"),
    ("top", "Oben"),
    ("bottom", "Unten"),
];

/// The parameters of the group „Oberflächen“: „Alle Seiten“ ([`ALL_SIDES`]) while
/// „Seiten einzeln“ ([`SEPARATE_SIDES`]) is off, then the switch, then while it is on per side
/// of [`WALL_SIDES`] a field `sideSurfaces.<side>`, each with the ID of a Surface, empty for
/// the Surface of the Building Material. Which side is „außen“ follows the Reference Side;
/// the UI labels them so.
pub(crate) fn side_surface_parameters() -> Vec<ParameterDefinition> {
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
        none_label: None,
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
            WALL_SIDES
                .iter()
                .map(|(side, label)| surface(format!("{SIDE_SURFACES}.{side}"), label, true)),
        )
        .collect()
}

/// Whether the wall `json` has its sides „einzeln“ (#196): some side in [`SIDE_SURFACES`].
pub(crate) fn separate_sides(json: &Value) -> bool {
    json.get("parameters")
        .and_then(|parameters| parameters.get(SIDE_SURFACES))
        .and_then(Value::as_object)
        .is_some_and(|sides| !sides.is_empty())
}

/// „Seiten einzeln“ set to `separate` in `parameters` of a wall (#196): on removes the
/// Surface of all sides, off the sides.
pub(crate) fn write_separate_sides(parameters: &mut Map<String, Value>, separate: bool) {
    parameters.shift_remove(if separate { ALL_SIDES } else { SIDE_SURFACES });
}

/// The ID of the Surface of all sides of the wall `json` (#196), if it names one by a text.
pub(crate) fn all_sides_surface_id(json: &Value) -> Option<&str> {
    json.get("parameters")?.get(ALL_SIDES)?.as_str()
}

/// The side of the parameter `key`, e.g. `left` for `sideSurfaces.left`; `None` for any
/// other key.
pub(crate) fn side_of_key(key: &str) -> Option<&'static str> {
    let side = key.strip_prefix(SIDE_SURFACES)?.strip_prefix('.')?;
    WALL_SIDES
        .iter()
        .map(|(name, _)| *name)
        .find(|name| *name == side)
}

/// The value of the parameter `key` of a side (see [`side_of_key`]) in the record `json` of
/// a wall, as it stands there.
pub(crate) fn side_surface_field<'a>(json: &'a Value, key: &str) -> Option<&'a Value> {
    json.get("parameters")?
        .get(SIDE_SURFACES)?
        .get(side_of_key(key)?)
}

/// The sides of the record `json` of a wall that name a Surface by a text, with that text,
/// in the order of the record. What else stands there is up to validation.
pub(crate) fn side_surface_ids(json: &Value) -> Vec<(&str, &str)> {
    json.get("parameters")
        .and_then(|parameters| parameters.get(SIDE_SURFACES))
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter(|(side, _)| WALL_SIDES.iter().any(|(name, _)| name == side))
        .filter_map(|(side, surface)| Some((side.as_str(), surface.as_str()?)))
        .collect()
}

/// Sets the Surface of `side` in `parameters` of a wall to `surface`, or removes it with
/// `None`: a new side goes before the first side that follows it in [`WALL_SIDES`], so the
/// sides keep their order whichever is set first. The object comes with the first side and
/// goes with the last.
pub(crate) fn write_side_surface(
    parameters: &mut Map<String, Value>,
    side: &str,
    surface: Option<Value>,
) {
    let Some(surface) = surface else {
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
        insert_in_order(sides, side, surface);
    }
}

/// Sets `side` of `sides` to `surface` in its place, or as a new side before the first side
/// that follows it in [`WALL_SIDES`].
fn insert_in_order(sides: &mut Map<String, Value>, side: &str, surface: Value) {
    if let Some(value) = sides.get_mut(side) {
        *value = surface;
        return;
    }
    let order = |name: &str| WALL_SIDES.iter().position(|(side, _)| *side == name);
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
        insert_in_order(sides, "start", surface);
    }
    if let Some(surface) = start {
        insert_in_order(sides, "end", surface);
    }
}
