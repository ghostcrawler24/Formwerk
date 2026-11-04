//! Felder der Tür als Tabelle (#335, like the window's of #331/#333): one entry per field of
//! the door, in the order of its parameter list, with its definition, the path of its value
//! in the record and the value of a new door (a [`SchemaField`]), and how it is read where
//! that is more than at its path. The parameter list, reading, the check of a setting and the
//! standard values of a new door, which the Werkzeug-Voreinstellungen of the tool *Tür* start
//! with, go through it.
//!
//! The rough opening and the installation in the wall are shared with the window
//! (`opening/fields.rs`); the height above the floor of the wall stays
//! `parameters.thresholdHeight`. M5 builds the single-leaf hinged door with a plain leaf and a
//! block frame (Blockzarge): its hinge side and swing side, the leaf's thickness and Building
//! Material, the frame's width in the view, depth and Building Material. The clear size
//! (lichtes Maß) and the direction of rotation after DIN are computed, never stored. A field
//! the record of an older door lacks, one with only `opening` and `thresholdHeight`, reads as
//! its standard value.

use serde_json::Value;

use super::super::opening::fields::{
    installation_fields, installation_gap, reveal_fields, rough_opening_fields,
};
use super::super::opening::height::{head_height as head_height_of, height_fields};
use crate::ProjectSnapshot;
use crate::cad_attributes::{CadAttributeKind, wall_layer};
use crate::numerical_interpretation::round_coordinate;
use crate::object_parameters::{
    ParameterBound, ParameterDefinition, ParameterGroup, ParameterKind, ParameterOption,
    ParameterSetting, ParameterValue,
};
use crate::parameter_schema::{EmptyObjects, InitialValue, ParameterSchema, SchemaField};

/// Width and height of the rough opening of a new door without Werkzeug-Voreinstellungen
/// (metres).
const STANDARD_DOOR_SIZE: [f64; 2] = [1.0, 2.1];

/// Thickness of the leaf of a door without one (metres, 40 mm as decided on 13.10.2026).
const STANDARD_LEAF_THICKNESS: f64 = 0.04;

/// Width in the view (Ansichtsbreite) and depth of the block frame of a door without them
/// (metres).
const STANDARD_DOOR_FRAME: [f64; 2] = [0.05, 0.1];

/// Key of the hinge side of the door, `parameters.hingeSide` (Bandseite): `left` for the
/// hinge at the edge of the opening nearer the start of the axis of the wall (its left edge,
/// as of the anchor point), `right` for the one nearer its end.
pub(crate) const HINGE_SIDE: &str = "hingeSide";

/// Key of the swing side of the door, `parameters.swingSide` (Aufschlagseite): the side of the
/// wall, `left` or `right` seen from the start of its axis to its end, to which the leaf
/// opens.
pub(crate) const SWING_SIDE: &str = "swingSide";

/// How a field of the door is read from the record `json`.
type Read = fn(&SchemaField, &Value) -> Option<ParameterValue>;

/// One field of the door, an entry of the table.
struct DoorField {
    field: SchemaField,
    /// At its path, else its standard value, unless the field says otherwise.
    read: Read,
    /// Whether the value stands in the record at its path; not for the computed values.
    in_record: bool,
}

impl DoorField {
    fn new(field: SchemaField) -> Self {
        Self {
            field,
            read: |field, json| field.read(json),
            in_record: true,
        }
    }

    /// The same field read by `read`, though it stands in the record.
    fn read_by(mut self, read: Read) -> Self {
        self.read = read;
        self
    }

    /// A value computed by `read` from the others, shown and never written.
    fn computed(field: SchemaField, read: Read) -> Self {
        Self {
            field,
            read,
            in_record: false,
        }
    }
}

/// The fields of the door as a parameter schema, in the order of its parameter list.
pub(crate) fn door_fields() -> ParameterSchema {
    ParameterSchema::new(
        "a door",
        fields().into_iter().map(|field| field.field).collect(),
    )
    .with_empty_objects(EmptyObjects::Keep)
}

fn field(key: &str) -> Option<DoorField> {
    fields()
        .into_iter()
        .find(|field| field.field.definition.key == key)
}

/// Where the value of the door parameter `key` stands in the record, with dots; `None` for a
/// computed value and a key that is no field of the door.
pub(super) fn record_path(key: &str) -> Option<String> {
    field(key)
        .filter(|field| field.in_record)
        .map(|field| field.field.path.join("."))
}

/// The standard value of each parameter of the door in `snapshot`, in the order of its list:
/// on the Layer „Wand“ of the project, else its first.
pub(super) fn standard_values(snapshot: &ProjectSnapshot) -> Vec<ParameterSetting> {
    door_fields().initial_values(snapshot)
}

/// The value of the door parameter `key` in the record `json`, `None` for none and for a key
/// that is no field of the door.
pub(in crate::component) fn value_of(key: &str, json: &Value) -> Option<ParameterValue> {
    let field = field(key)?;
    (field.read)(&field.field, json)
}

/// Writes `setting` into the record `json` of a door at the path of its field, in the objects
/// on the way, which it creates; a computed value and a key that is no field are passed over.
pub(crate) fn write(json: &mut Value, setting: &ParameterSetting) {
    if let Some(field) = field(&setting.key).filter(|field| field.in_record) {
        field
            .field
            .write(json, setting.value.as_ref(), EmptyObjects::Keep);
    }
}

/// The fields of the door, in the order of the dialog.
fn fields() -> Vec<DoorField> {
    let parameter = ParameterDefinition::new;
    let greater_than_zero = Some(ParameterBound {
        value: 0.0,
        inclusive: false,
    });
    let left = ParameterValue::Text("left".to_string());
    let [width, height] = STANDARD_DOOR_SIZE;
    let [frame_width, frame_depth] = STANDARD_DOOR_FRAME;
    // A length greater than zero at `parameters.<key>` with its standard value `standard`.
    let length = |key: &str, label: &str, group: ParameterGroup, standard: f64| {
        DoorField::new(
            SchemaField::new(ParameterDefinition {
                min: greater_than_zero,
                ..parameter(key, label, group, ParameterKind::Length)
            })
            .at(&format!("parameters.{key}"))
            .standard(number(standard))
            .initial(InitialValue::Value(number(standard))),
        )
    };
    // The Building Material of a part at `parameters.<key>`, which it may lack.
    let material = |key: &str, label: &str, group: ParameterGroup| {
        DoorField::new(
            SchemaField::new(ParameterDefinition {
                optional: true,
                ..parameter(
                    key,
                    label,
                    group,
                    ParameterKind::CadAttribute(CadAttributeKind::BuildingMaterial),
                )
            })
            .at(&format!("parameters.{key}")),
        )
    };
    // A side, `left` or `right`, at `parameters.<key>`, standard `left`.
    let side = |key: &str, label: &str, options: [&str; 2]| {
        DoorField::new(
            SchemaField::new(parameter(
                key,
                label,
                ParameterGroup::Swing,
                ParameterKind::Choice(vec![
                    ParameterOption::new("left", options[0]),
                    ParameterOption::new("right", options[1]),
                ]),
            ))
            .at(&format!("parameters.{key}"))
            .standard(left.clone())
            .initial(InitialValue::Value(left.clone())),
        )
    };
    // A value computed from the others, read only.
    let computed = |key: &str, label: &str, group: ParameterGroup, kind: ParameterKind, read| {
        DoorField::computed(
            SchemaField::new(ParameterDefinition {
                read_only: true,
                ..parameter(key, label, group, kind)
            }),
            read,
        )
    };

    let mut fields: Vec<DoorField> = rough_opening_fields(width, height)
        .into_iter()
        .map(DoorField::new)
        .collect();
    let [reference, anchor, threshold_height, head_height] =
        height_fields("thresholdHeight", "Schwellenhöhe", 0.0);
    let [gap, inset_reference, inset_offset] = installation_fields();
    fields.push(DoorField::new(gap));
    fields.extend([
        computed(
            "clearWidth",
            "Lichte Breite",
            ParameterGroup::Dimensions,
            ParameterKind::Length,
            |_, json| clear_size(json).map(|[width, _]| number(width)),
        ),
        computed(
            "clearHeight",
            "Lichte Höhe",
            ParameterGroup::Dimensions,
            ParameterKind::Length,
            |_, json| clear_size(json).map(|[_, height]| number(height)),
        ),
        // The height: reference and anchor, the threshold height (anchor at the bottom) and
        // the head height (anchor at the top), see `opening/height.rs`.
        DoorField::new(reference),
        DoorField::new(anchor),
        DoorField::new(threshold_height),
        DoorField::new(head_height).read_by(|_, json| head_height_of(json).map(number)),
        side(HINGE_SIDE, "Bandseite", ["Links", "Rechts"]),
        side(SWING_SIDE, "Aufschlagseite", ["Links", "Rechts"]),
        computed(
            "handing",
            "Drehrichtung",
            ParameterGroup::Swing,
            ParameterKind::Choice(vec![
                ParameterOption::new("dinLeft", "DIN links"),
                ParameterOption::new("dinRight", "DIN rechts"),
            ]),
            |_, json| Some(ParameterValue::Text(handing(json).to_string())),
        ),
        DoorField::new(inset_reference),
        DoorField::new(inset_offset),
        length(
            "leaf.thickness",
            "Blattdicke",
            ParameterGroup::Leaf,
            STANDARD_LEAF_THICKNESS,
        ),
        material(
            "leaf.materialRef",
            "Baustoff Türblatt",
            ParameterGroup::Leaf,
        ),
        length(
            "doorFrame.width",
            "Ansichtsbreite",
            ParameterGroup::DoorFrame,
            frame_width,
        ),
        length(
            "doorFrame.depth",
            "Zargentiefe",
            ParameterGroup::DoorFrame,
            frame_depth,
        ),
        material(
            "doorFrame.materialRef",
            "Baustoff Zarge",
            ParameterGroup::DoorFrame,
        ),
    ]);
    fields.extend(reveal_fields().into_iter().map(DoorField::new));
    fields.push(DoorField::new(
        SchemaField::new(parameter(
            "layerRef",
            "Layer",
            ParameterGroup::Display,
            ParameterKind::CadAttribute(CadAttributeKind::Layer),
        ))
        .initial(InitialValue::FromProject(|snapshot, _| {
            wall_layer(snapshot).map(ParameterValue::Text)
        })),
    ));
    fields
}

/// The side `key` (`hingeSide` or `swingSide`) of the door `json`: `left` or `right`, `left`
/// without one or for another value.
pub(in crate::component) fn side_of(key: &str, json: &Value) -> &'static str {
    match value_of(key, json) {
        Some(ParameterValue::Text(side)) if side == "right" => "right",
        _ => "left",
    }
}

/// The direction of rotation of the door `json` after DIN (Drehrichtung, seen from its swing
/// side): `dinLeft` with the hinge on the left of whoever stands on the swing side, else
/// `dinRight`. Seen from the left face of the wall its start lies on the right, seen from the
/// right face on the left; so a door is DIN links where its hinge side and its swing side
/// differ.
pub(in crate::component) fn handing(json: &Value) -> &'static str {
    if side_of(HINGE_SIDE, json) == side_of(SWING_SIDE, json) {
        "dinRight"
    } else {
        "dinLeft"
    }
}

/// The clear size (lichtes Maß) of the door `json`, width and height: of a block frame, the
/// rough opening less the installation gap and the frame on either side, and less them at the
/// head (a door has no frame at its threshold), rounded to 1e-9 m; `None` without a rough
/// opening.
pub(in crate::component) fn clear_size(json: &Value) -> Option<[f64; 2]> {
    let opening = json.get("parameters")?.get("opening")?;
    let rough = |key: &str| opening.get(key).and_then(Value::as_f64).unwrap_or(0.0);
    let frame = match value_of("doorFrame.width", json) {
        Some(ParameterValue::Number(width)) => width,
        _ => STANDARD_DOOR_FRAME[0],
    };
    let border = installation_gap(json) + frame;
    Some([
        round_coordinate(rough("width") - 2.0 * border),
        round_coordinate(rough("height") - border),
    ])
}

/// The length of the door `json` at the field `key`: its value, else 0.
pub(in crate::component) fn length_of(key: &str, json: &Value) -> f64 {
    match value_of(key, json) {
        Some(ParameterValue::Number(length)) => length,
        _ => 0.0,
    }
}

/// The Building Material of the door `json` at the field `key`, `None` without one.
pub(in crate::component) fn material_of(key: &str, json: &Value) -> Option<String> {
    match value_of(key, json) {
        Some(ParameterValue::Text(material)) => Some(material),
        _ => None,
    }
}

/// What the record `json` of a door holds outside the bounds of its fields, as the end of a
/// message after the door, e.g. `leaf.thickness must be greater than zero`: each number that
/// stands in the record at the path of a field with bounds, in the order of the fields (the
/// rough opening has its own messages).
pub(super) fn bound_errors(json: &Value) -> Vec<String> {
    let mut errors = Vec::new();
    for field in fields() {
        let definition = &field.field.definition;
        if !field.in_record
            || ["width", "height"].contains(&definition.key.as_str())
            || (definition.min.is_none() && definition.max.is_none())
        {
            continue;
        }
        if let Some(number) = field
            .field
            .path
            .iter()
            .try_fold(json, |json, key| json.get(key))
            .and_then(Value::as_f64)
            && !definition.allows(number)
        {
            errors.push(format!(
                "{} must be {}",
                definition.key,
                definition.bounds_text()
            ));
        }
    }
    errors
}

fn number(value: f64) -> ParameterValue {
    ParameterValue::Number(value)
}
