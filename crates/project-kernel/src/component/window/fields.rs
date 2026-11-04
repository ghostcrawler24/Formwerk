//! Felder des Fensters als Tabelle (#331, like the slab's of #303): one entry per field of
//! the window, in the order of its parameter list, with its definition, the path of its value
//! in the record and the value of a new window (a [`SchemaField`]), and how it is read and
//! written where that is more than at its path. The parameter list, reading, the check of a
//! setting and the standard values of a new window, which the Werkzeug-Voreinstellungen of
//! the tool *Fenster* start with, go through it.
//!
//! The rough opening and the installation in the wall are shared with the door
//! (`opening/fields.rs`); the height above the floor of the wall stays
//! `parameters.sillHeight` until #334 brings the height reference. #333 adds the frame size
//! (Rahmenmaß, computed, never stored), the kind of the window (`standard` or `empty`, the
//! empty window without frame and glass), the frame, the glazing and the two sills, each
//! switched on by itself. A field the record of an older window lacks reads as its standard
//! value, e.g. the exterior side `left` or a frame 7 cm wide.

use serde_json::{Map, Value};

use super::super::opening::fields::{
    installation_fields, installation_gap, reveal_fields, rough_opening_fields,
};
use crate::ProjectSnapshot;
use crate::cad_attributes::{CadAttributeKind, wall_layer};
use crate::numerical_interpretation::round_coordinate;
use crate::object_parameters::{
    ParameterBound, ParameterCondition, ParameterDefinition, ParameterGroup, ParameterKind,
    ParameterOption, ParameterSetting, ParameterValue,
};
use crate::parameter_schema::{EmptyObjects, InitialValue, ParameterSchema, SchemaField};

/// Width and height of the rough opening of a new window without Werkzeug-Voreinstellungen
/// (metres).
const STANDARD_WINDOW_SIZE: [f64; 2] = [1.0, 1.25];

/// Sill height (Brüstungshöhe) of a new window without Werkzeug-Voreinstellungen (metres).
const STANDARD_SILL_HEIGHT: f64 = 0.9;

/// Width (Ansichtsbreite) and depth of the frame of a window without them (metres).
const STANDARD_FRAME: [f64; 2] = [0.07, 0.07];

/// Thickness of the glazing of a window without one (metres), and its number of panes.
const STANDARD_GLAZING: (f64, f64) = (0.024, 2.0);

/// Projection beyond the face of the wall, thickness and side overhang of the inside and of
/// the outside sill without them (metres).
const STANDARD_SILLS: [[f64; 3]; 2] = [[0.03, 0.025, 0.02], [0.05, 0.03, 0.02]];

/// Key of the exterior side of the window, `parameters.exteriorSide`: the side of the wall,
/// `left` or `right` seen from the start of its axis to its end, that faces outside.
pub(crate) const EXTERIOR_SIDE: &str = "exteriorSide";

/// Key of the kind of the window, `parameters.windowKind`: `standard` with frame and glass,
/// `empty` without them (a passage or a niche).
pub(in crate::component) const WINDOW_KIND: &str = "windowKind";

/// Key of the dialog's choice whether the four widths of the frame are one (`coupled`, in
/// `parameters.frame.width`) or one per side (`perSide`, in `parameters.frame.widths`). It is
/// no field of the record: a frame with `widths` is `perSide`, every other `coupled`.
const FRAME_SIDES: &str = "frame.sides";

/// The sides of the frame in `parameters.frame.widths`, seen from outside: the order of
/// [`crate::WindowFrame::widths`].
pub(in crate::component) const FRAME_SIDE_KEYS: [&str; 4] = ["top", "bottom", "left", "right"];

/// The two sills, inside and outside, by their key: `parameters.sillInterior` and
/// `parameters.sillExterior`, each an object while it is switched on.
pub(in crate::component) const SILLS: [&str; 2] = ["sillInterior", "sillExterior"];

/// How a field of the window is read from the record `json`.
type Read = fn(&SchemaField, &Value) -> Option<ParameterValue>;

/// How the value of a field of the window is written into the record `json`; `None` removes
/// it.
type Write = fn(&SchemaField, &mut Value, Option<&ParameterValue>);

/// One field of the window, an entry of the table.
struct WindowField {
    field: SchemaField,
    /// At its path, else its standard value, unless the field says otherwise.
    read: Read,
    /// At its path, unless the field says otherwise.
    write: Write,
    /// Whether the value stands in the record at its path; not for `frame.sides` and the
    /// computed frame size.
    in_record: bool,
}

impl WindowField {
    fn new(field: SchemaField) -> Self {
        Self {
            field,
            read: |field, json| field.read(json),
            write: write_at_path,
            in_record: true,
        }
    }

    fn read_by(self, read: Read) -> Self {
        Self { read, ..self }
    }

    fn written_by(self, write: Write) -> Self {
        Self { write, ..self }
    }

    /// The field is no field of the record: its value follows from others.
    fn not_in_record(self) -> Self {
        Self {
            in_record: false,
            ..self
        }
    }
}

/// The fields of the window as a parameter schema, in the order of its parameter list.
pub(crate) fn window_fields() -> ParameterSchema {
    ParameterSchema::new(
        "a window",
        fields().into_iter().map(|field| field.field).collect(),
    )
    .with_empty_objects(EmptyObjects::Keep)
}

fn field(key: &str) -> Option<WindowField> {
    fields()
        .into_iter()
        .find(|field| field.field.definition.key == key)
}

/// Where the value of the window parameter `key` stands in the record, with dots; `None` for
/// a key that is no field of the record (`frame.sides`, the frame size) or of the window.
pub(super) fn record_path(key: &str) -> Option<String> {
    field(key)
        .filter(|field| field.in_record)
        .map(|field| field.field.path.join("."))
}

/// The standard value of each parameter of the window in `snapshot`, in the order of its
/// list: on the Layer „Wand“ of the project, else its first.
pub(super) fn standard_values(snapshot: &ProjectSnapshot) -> Vec<ParameterSetting> {
    window_fields().initial_values(snapshot)
}

/// The value of the window parameter `key` in the record `json`, `None` for none and for a
/// key that is no field of the window.
pub(in crate::component) fn value_of(key: &str, json: &Value) -> Option<ParameterValue> {
    let field = field(key)?;
    (field.read)(&field.field, json)
}

/// Writes `setting` into the record `json` of a window; a key that is no field is passed
/// over.
pub(crate) fn write(json: &mut Value, setting: &ParameterSetting) {
    if let Some(field) = field(&setting.key) {
        (field.write)(&field.field, json, setting.value.as_ref());
    }
}

/// The fields of the window, in the order of the dialog.
fn fields() -> Vec<WindowField> {
    let parameter = ParameterDefinition::new;
    let only_with = |key: &str, value: ParameterValue| {
        Some(ParameterCondition {
            key: key.to_string(),
            values: vec![Some(value)],
            negated: false,
        })
    };
    let standard_window = only_with(WINDOW_KIND, text("standard"));
    let bound = |value: f64, inclusive: bool| Some(ParameterBound { value, inclusive });
    let left = text("left");
    let [width, height] = STANDARD_WINDOW_SIZE;
    let [frame_width, frame_depth] = STANDARD_FRAME;
    let (glass_thickness, panes) = STANDARD_GLAZING;
    // A length of the window at `parameters.<key>`, greater than zero or from zero, applying
    // while `condition` holds.
    let length = |key: &str,
                  label: &str,
                  group: ParameterGroup,
                  from_zero: bool,
                  condition: &Option<ParameterCondition>| {
        SchemaField::new(ParameterDefinition {
            min: bound(0.0, from_zero),
            condition: condition.clone(),
            ..parameter(key, label, group, ParameterKind::Length)
        })
        .at(&format!("parameters.{key}"))
    };
    // The Building Material of a part at `parameters.<key>`, which it may lack.
    let material =
        |key: &str, label: &str, group: ParameterGroup, condition: &Option<ParameterCondition>| {
            WindowField::new(
                SchemaField::new(ParameterDefinition {
                    optional: true,
                    condition: condition.clone(),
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

    let mut fields: Vec<WindowField> = rough_opening_fields(width, height)
        .into_iter()
        .map(WindowField::new)
        .collect();
    let [gap, inset_reference, inset_offset] = installation_fields();
    fields.push(WindowField::new(gap));
    // The frame size (Rahmenmaß): the rough opening less the installation gap on every side.
    let computed = |key: &str, label: &str, read: Read| {
        WindowField::new(SchemaField::new(ParameterDefinition {
            read_only: true,
            ..parameter(
                key,
                label,
                ParameterGroup::Dimensions,
                ParameterKind::Length,
            )
        }))
        .read_by(read)
        .written_by(|_, _, _| {})
        .not_in_record()
    };
    fields.extend([
        computed("frameWidth", "Rahmenmaß Breite", |_, json| {
            frame_size(json).map(|[width, _]| number(width))
        }),
        computed("frameHeight", "Rahmenmaß Höhe", |_, json| {
            frame_size(json).map(|[_, height]| number(height))
        }),
    ]);
    fields.extend([
        WindowField::new(
            SchemaField::new(parameter(
                "sillHeight",
                "Brüstungshöhe",
                ParameterGroup::Height,
                ParameterKind::Length,
            ))
            .at("parameters.sillHeight")
            .initial(InitialValue::Value(number(STANDARD_SILL_HEIGHT))),
        ),
        WindowField::new(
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
        ),
        WindowField::new(inset_reference),
        WindowField::new(inset_offset),
        WindowField::new(
            SchemaField::new(parameter(
                WINDOW_KIND,
                "Art",
                ParameterGroup::Frame,
                ParameterKind::Choice(vec![
                    ParameterOption::new("standard", "Fenster"),
                    ParameterOption::new("empty", "Leeres Fenster"),
                ]),
            ))
            .at("parameters.windowKind")
            .standard(text("standard"))
            .initial(InitialValue::Value(text("standard"))),
        ),
        // No field of the record (see `FRAME_SIDES`); an empty window has no frame.
        WindowField::new(
            SchemaField::new(ParameterDefinition {
                condition: standard_window.clone(),
                ..parameter(
                    FRAME_SIDES,
                    "Ansichtsbreiten",
                    ParameterGroup::Frame,
                    ParameterKind::Choice(vec![
                        ParameterOption::new("coupled", "Gekoppelt"),
                        ParameterOption::new("perSide", "Je Seite"),
                    ]),
                )
            })
            .initial(InitialValue::Value(text("coupled"))),
        )
        .read_by(read_frame_sides)
        .written_by(write_frame_sides)
        .not_in_record(),
        WindowField::new(
            length(
                "frame.width",
                "Ansichtsbreite",
                ParameterGroup::Frame,
                false,
                &only_with(FRAME_SIDES, text("coupled")),
            )
            .standard(number(frame_width))
            .initial(InitialValue::Value(number(frame_width))),
        ),
    ]);
    for (side, label) in FRAME_SIDE_KEYS.into_iter().zip([
        "Ansichtsbreite oben",
        "Ansichtsbreite unten",
        "Ansichtsbreite links",
        "Ansichtsbreite rechts",
    ]) {
        let key = format!("frame.widths.{side}");
        fields.push(
            WindowField::new(
                length(
                    &key,
                    label,
                    ParameterGroup::Frame,
                    false,
                    &only_with(FRAME_SIDES, text("perSide")),
                )
                .standard(number(frame_width))
                .initial(InitialValue::Value(number(frame_width))),
            )
            .read_by(read_frame_side)
            .written_by(write_into_existing),
        );
    }
    fields.extend([
        WindowField::new(
            length(
                "frame.depth",
                "Rahmentiefe",
                ParameterGroup::Frame,
                false,
                &standard_window,
            )
            .standard(number(frame_depth))
            .initial(InitialValue::Value(number(frame_depth))),
        ),
        material(
            "frame.materialRef",
            "Baustoff Rahmen",
            ParameterGroup::Frame,
            &standard_window,
        ),
        WindowField::new(
            length(
                "glazing.thickness",
                "Glasdicke",
                ParameterGroup::Glazing,
                false,
                &standard_window,
            )
            .standard(number(glass_thickness))
            .initial(InitialValue::Value(number(glass_thickness))),
        ),
        material(
            "glazing.materialRef",
            "Baustoff Glas",
            ParameterGroup::Glazing,
            &standard_window,
        ),
        // How many panes, as information only.
        WindowField::new(
            SchemaField::new(ParameterDefinition {
                condition: standard_window,
                min: bound(1.0, true),
                max: bound(3.0, true),
                ..parameter(
                    "glazing.panes",
                    "Scheiben",
                    ParameterGroup::Glazing,
                    ParameterKind::Integer,
                )
            })
            .at("parameters.glazing.panes")
            .standard(number(panes))
            .initial(InitialValue::Value(number(panes))),
        ),
    ]);
    for (sill, (side, [projection, thickness, overhang])) in SILLS
        .into_iter()
        .zip(["innen", "außen"].into_iter().zip(STANDARD_SILLS))
    {
        let label = format!("Fensterbank {side}");
        let switched_on = only_with(sill, ParameterValue::Switch(true));
        let part = |key: &str, label: &str, from_zero: bool, standard: f64| {
            WindowField::new(
                length(
                    &format!("{sill}.{key}"),
                    &format!("{label} {side}"),
                    ParameterGroup::Sill,
                    from_zero,
                    &switched_on,
                )
                .standard(number(standard))
                .initial(InitialValue::Value(number(standard))),
            )
            .written_by(write_into_existing)
        };
        fields.extend([
            // On while the record has the object of the sill.
            WindowField::new(
                SchemaField::new(parameter(
                    sill,
                    &label,
                    ParameterGroup::Sill,
                    ParameterKind::Switch,
                ))
                .at(&format!("parameters.{sill}"))
                .standard(ParameterValue::Switch(false))
                .initial(InitialValue::Value(ParameterValue::Switch(false))),
            )
            .read_by(|field, json| {
                Some(ParameterValue::Switch(
                    field_at(json, &field.path).is_some_and(Value::is_object),
                ))
            })
            .written_by(write_sill_switch),
            part("projection", "Ausladung", true, projection),
            part("thickness", "Dicke", false, thickness),
            part("sideOverhang", "Seitlicher Überstand", true, overhang),
            material(
                &format!("{sill}.materialRef"),
                &format!("Baustoff {side}"),
                ParameterGroup::Sill,
                &switched_on,
            ),
        ]);
    }
    fields.extend(reveal_fields().into_iter().map(WindowField::new));
    fields.push(WindowField::new(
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

/// The frame size (Rahmenmaß) of the window `json`, width and height: its rough opening less
/// the installation gap on every side, rounded to 1e-9 m; `None` without a rough opening.
pub(in crate::component) fn frame_size(json: &Value) -> Option<[f64; 2]> {
    let opening = json.get("parameters")?.get("opening")?;
    let gap = installation_gap(json);
    Some(["width", "height"].map(|key| {
        let rough = opening.get(key).and_then(Value::as_f64).unwrap_or(0.0);
        round_coordinate(rough - 2.0 * gap)
    }))
}

/// `frame.sides`: `perSide` for a frame with `parameters.frame.widths`, else `coupled`; none
/// for an empty window, which has no frame.
fn read_frame_sides(_field: &SchemaField, json: &Value) -> Option<ParameterValue> {
    if value_of(WINDOW_KIND, json) == Some(text("empty")) {
        return None;
    }
    Some(text(if frame_widths(json).is_some() {
        "perSide"
    } else {
        "coupled"
    }))
}

/// `perSide` gives every side the coupled width and removes it, `coupled` gives the frame the
/// width of its top and removes those of the sides; the same choice again changes nothing.
fn write_frame_sides(_field: &SchemaField, json: &mut Value, value: Option<&ParameterValue>) {
    let Some(frame) = json
        .get_mut("parameters")
        .and_then(Value::as_object_mut)
        .map(|parameters| {
            parameters
                .entry("frame")
                .or_insert_with(|| Value::Object(Map::new()))
        })
        .and_then(Value::as_object_mut)
    else {
        return;
    };
    let standard = Value::from(STANDARD_FRAME[0]);
    match value {
        Some(ParameterValue::Text(sides))
            if sides == "perSide" && !frame.contains_key("widths") =>
        {
            let width = frame.shift_remove("width").unwrap_or(standard);
            let widths = FRAME_SIDE_KEYS
                .iter()
                .map(|side| (side.to_string(), width.clone()))
                .collect();
            frame.insert("widths".to_string(), Value::Object(widths));
        }
        Some(ParameterValue::Text(sides)) if sides == "coupled" => {
            if let Some(widths) = frame.shift_remove("widths") {
                let width = widths.get("top").cloned().unwrap_or(standard);
                frame.insert("width".to_string(), width);
            }
        }
        _ => {}
    }
}

/// The width of one side of the frame: its own in `parameters.frame.widths`, else the coupled
/// one, else the standard.
fn read_frame_side(field: &SchemaField, json: &Value) -> Option<ParameterValue> {
    field_at(json, &field.path)
        .and_then(Value::as_f64)
        .or_else(|| {
            json.pointer("/parameters/frame/width")
                .and_then(Value::as_f64)
        })
        .map(number)
        .or_else(|| field.standard.clone())
}

/// `parameters.frame.widths` of the window `json`, if it is an object.
fn frame_widths(json: &Value) -> Option<&Map<String, Value>> {
    json.pointer("/parameters/frame/widths")?.as_object()
}

/// On adds the object of the sill, with no values of its own, which read as the standard
/// ones; off removes it with them.
fn write_sill_switch(field: &SchemaField, json: &mut Value, value: Option<&ParameterValue>) {
    let Some(parameters) = json.get_mut("parameters").and_then(Value::as_object_mut) else {
        return;
    };
    let key = field.path.last().expect("the path of a sill has its key");
    match value {
        Some(ParameterValue::Switch(true)) => {
            if !parameters.get(key).is_some_and(Value::is_object) {
                parameters.insert(key.clone(), Value::Object(Map::new()));
            }
        }
        _ => {
            parameters.shift_remove(key);
        }
    }
}

/// Writes at the path of the field only into the object it belongs to, if the record has it:
/// a width of a side into `parameters.frame.widths` while the widths are set per side, a value
/// of a sill into the sill while it is switched on. So the standard values of a new window,
/// which name every field, leave the widths coupled and the sills off.
fn write_into_existing(field: &SchemaField, json: &mut Value, value: Option<&ParameterValue>) {
    let parent = &field.path[..field.path.len() - 1];
    if field_at(json, parent).is_some_and(Value::is_object) {
        write_at_path(field, json, value);
    }
}

/// Writes at the path of the field, in the objects on the way, which it creates (see
/// [`ParameterSchema::write`]).
fn write_at_path(field: &SchemaField, json: &mut Value, value: Option<&ParameterValue>) {
    field.write(json, value, EmptyObjects::Keep);
}

/// The value at `path` below `json`.
fn field_at<'v>(json: &'v Value, path: &[String]) -> Option<&'v Value> {
    path.iter().try_fold(json, |json, key| json.get(key))
}

fn number(value: f64) -> ParameterValue {
    ParameterValue::Number(value)
}

fn text(text: &str) -> ParameterValue {
    ParameterValue::Text(text.to_string())
}

/// What the record `json` of a window holds outside the bounds of its fields, as the end of a
/// message after the window, e.g. `frame.width must be greater than zero`: each number that
/// stands in the record at the path of a field with bounds, in the order of the fields (the
/// rough opening has its own messages), then each width of the frame of a standard window
/// that is not less than half the frame size across it, the widths of the left and the right
/// side against the frame width, those of the top and the bottom against its height.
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
        if let Some(number) = field_at(json, &field.field.path).and_then(Value::as_f64)
            && !definition.allows(number)
        {
            errors.push(format!(
                "{} must be {}",
                definition.key,
                definition.bounds_text()
            ));
        }
    }
    if value_of(WINDOW_KIND, json) == Some(text("empty")) {
        return errors;
    }
    // Without a rough opening greater than zero the opening has its own errors.
    let Some([frame_width, frame_height]) = frame_size(json).filter(|_| {
        ["width", "height"].iter().all(|key| {
            json.pointer(&format!("/parameters/opening/{key}"))
                .and_then(Value::as_f64)
                .is_some_and(|rough| rough > 0.0)
        })
    }) else {
        return errors;
    };
    let coupled = value_of(FRAME_SIDES, json) == Some(text("coupled"));
    let width_of = |key: &str| match value_of(key, json) {
        Some(ParameterValue::Number(width)) => width,
        _ => 0.0,
    };
    let checks: Vec<(String, f64, &str, f64)> = if coupled {
        let width = width_of("frame.width");
        vec![
            ("frame.width".to_string(), width, "width", frame_width),
            ("frame.width".to_string(), width, "height", frame_height),
        ]
    } else {
        FRAME_SIDE_KEYS
            .iter()
            .map(|side| {
                let key = format!("frame.widths.{side}");
                let width = width_of(&key);
                match *side {
                    "left" | "right" => (key, width, "width", frame_width),
                    _ => (key, width, "height", frame_height),
                }
            })
            .collect()
    };
    let mut named = Vec::new();
    for (key, width, across, size) in checks {
        if width > 0.0 && width >= size / 2.0 && !named.contains(&key) {
            errors.push(format!(
                "{key} must be less than half the frame {across} {size}"
            ));
            named.push(key);
        }
    }
    errors
}
