//! Felder des Fensters als Tabelle (#331, like the slab's of #303): one entry per field of
//! the window, in the order of its parameter list, with its definition, the path of its value
//! in the record and the value of a new window (a [`SchemaField`]), and how it is read and
//! written where that is more than at its path. The parameter list, reading, the check of a
//! setting and the standard values of a new window, which the Werkzeug-Voreinstellungen of
//! the tool *Fenster* start with, go through it.
//!
//! The rough opening and the installation in the wall are shared with the door
//! (`opening/fields.rs`); the height above the floor of the wall stays
//! `parameters.sillHeight` or, with the anchor at the top, `headHeight` (#334). #333 adds the frame size
//! (Rahmenmaß, computed, never stored), the kind of the window (`standard` or `empty`, the
//! empty window without frame and glass), the frame, the glazing and the two sills, each
//! switched on by itself. A field the record of an older window lacks reads as its standard
//! value, e.g. the exterior side `left` or a frame 7 cm wide.

use std::sync::LazyLock;

use serde_json::{Map, Value};

use super::super::opening::details::FRAME;
use super::super::opening::fields::{
    installation_fields, installation_gap, reveal_fields, rough_opening_fields, type_field,
};
use super::super::opening::height::{head_height as head_height_of, height_fields};
use super::super::opening::shape::shape_fields;
use super::super::types::TYPE_REF;
use crate::cad_attributes::{CadAttributeKind, wall_layer};
use crate::numerical_interpretation::{json_number, round_coordinate};
use crate::object_parameters::{
    ParameterBound, ParameterCondition, ParameterDefinition, ParameterGroup, ParameterKind,
    ParameterOption, ParameterSetting, ParameterValue, ROW, json_rows,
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

/// Key of the division of the window (Teilung, #341), `parameters.division`: on while the
/// record has its object, with the tables `mullions`, `transoms` and `fields` in it.
const DIVISION: &str = "division";

/// The tables of the mullions (Pfosten) and of the transoms (Kämpfer) of the division, each
/// row `{position, width}`: the position of the middle of a mullion from the left of the
/// frame seen from outside, of a transom above the bottom of the frame (metres, in the frame
/// size).
const BARS: [&str; 2] = ["division.mullions", "division.transoms"];

/// The table of the fields of the division, `parameters.division.fields`: in the record a
/// grid, a row of fields between two transoms from the bottom, each field
/// `{operation, hinge}` from the left seen from outside; in the parameter list one row per
/// field, row by row. A division without it has only fixed fields.
const FIELDS: &str = "division.fields";

/// How a field of the window is read from the record `json`.
type Read = fn(&SchemaField, &Value) -> Option<ParameterValue>;

/// How the value of a field of the window is written into the record `json`, what it holds
/// before read from the record `reads` (the window as its values resolve with its type, #345);
/// `None` removes it.
type Write = fn(&SchemaField, &mut Value, &Value, Option<&ParameterValue>);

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
pub(crate) fn window_fields() -> &'static ParameterSchema {
    static SCHEMA: LazyLock<ParameterSchema> = LazyLock::new(|| {
        ParameterSchema::new(
            "a window",
            fields().iter().map(|field| field.field.clone()).collect(),
        )
        .with_empty_objects(EmptyObjects::Keep)
    });
    &SCHEMA
}

fn field(key: &str) -> Option<&'static WindowField> {
    fields()
        .iter()
        .find(|field| field.field.definition.key == key)
}

/// Where the value of the window parameter `key` stands in the record, with dots; `None` for
/// a key that is no field of the record (`frame.sides`, the frame size) or of the window.
pub(super) fn record_path(key: &str) -> Option<String> {
    field(key)
        .filter(|field| field.in_record)
        .map(|field| field.field.path.join("."))
}

/// The value of the window parameter `key` in the record `json`, `None` for none and for a
/// key that is no field of the window.
pub(in crate::component) fn value_of(key: &str, json: &Value) -> Option<ParameterValue> {
    let field = field(key)?;
    (field.read)(&field.field, json)
}

/// The Building Materials of the parts of the window `json`, in the order frame, glazing, sill
/// inside, sill outside, for its cache key; those of the frame and the glazing not for an empty
/// window, that of a sill only while it is there.
pub(super) fn materials(json: &Value) -> Vec<String> {
    let standard = value_of(WINDOW_KIND, json) != Some(text("empty"));
    let sills = SILLS
        .into_iter()
        .filter(|sill| value_of(sill, json) == Some(ParameterValue::Switch(true)));
    ["frame", "glazing"]
        .into_iter()
        .filter(|_| standard)
        .chain(sills)
        .filter_map(
            |part| match value_of(&format!("{part}.materialRef"), json) {
                Some(ParameterValue::Text(material)) => Some(material),
                _ => None,
            },
        )
        .collect()
}

/// Writes `setting` into the record `json` of a window, what it holds before read from
/// `reads`: the window as its values resolve with its type (#345), so that a value of a sill,
/// a division or a frame per side that the type switches on is written at the window. A key
/// that is no field is passed over.
pub(super) fn write(json: &mut Value, setting: &ParameterSetting, reads: &Value) {
    if let Some(field) = field(&setting.key) {
        (field.write)(&field.field, json, reads, setting.value.as_ref());
    }
}

/// The fields of the window, in the order of the dialog. The table is built once: every
/// value read of a window goes through it (#496).
fn fields() -> &'static [WindowField] {
    static FIELDS: LazyLock<Vec<WindowField>> = LazyLock::new(field_table);
    &FIELDS
}

/// Builds the table of [`fields`].
fn field_table() -> Vec<WindowField> {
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
    let [reference, anchor, sill_height, head_height] =
        height_fields("sillHeight", "Brüstungshöhe", STANDARD_SILL_HEIGHT);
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
        .written_by(|_, _, _, _| {})
        .not_in_record()
    };
    fields.extend([
        computed("frameWidth", "Rahmenmaß Breite", |_, json| {
            built_frame_size(json).map(|[width, _]| number(width))
        }),
        computed("frameHeight", "Rahmenmaß Höhe", |_, json| {
            built_frame_size(json).map(|[_, height]| number(height))
        }),
    ]);
    // The shape (#439): rectangle, arches or round, with the rise of a segmental arch.
    fields.extend(shape_fields().into_iter().map(WindowField::new));
    fields.extend([
        // The height: reference and anchor, the sill height (anchor at the bottom) and the
        // head height (anchor at the top), see `opening/height.rs`.
        WindowField::new(reference),
        WindowField::new(anchor),
        WindowField::new(sill_height),
        WindowField::new(head_height).read_by(|_, json| head_height_of(json).map(number)),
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
    ]);
    fields.extend(division_fields(&standard_window));
    fields.extend([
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
    fields.extend(corner_fields());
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
    fields.push(WindowField::new(type_field(&super::TYPES)));
    fields
}

/// The fields of the division of a window (#341), which a standard window (`standard_window`)
/// has: its switch, the tables of its mullions and transoms and the table of its fields, the
/// tables only while it is on.
fn division_fields(standard_window: &Option<ParameterCondition>) -> Vec<WindowField> {
    let parameter = ParameterDefinition::new;
    let group = ParameterGroup::Division;
    let divided = Some(ParameterCondition {
        key: DIVISION.to_string(),
        values: vec![Some(ParameterValue::Switch(true))],
        negated: false,
    });
    let no_rows = || InitialValue::Value(ParameterValue::Rows(Vec::new()));
    let bar = |key: &str, label: &str, position: &str| {
        WindowField::new(
            SchemaField::new(ParameterDefinition {
                condition: divided.clone(),
                row_label: Some(label.to_string()),
                ..parameter(
                    key,
                    label,
                    group,
                    ParameterKind::Table(vec![
                        parameter("position", position, group, ParameterKind::Length),
                        ParameterDefinition {
                            min: Some(ParameterBound {
                                value: 0.0,
                                inclusive: false,
                            }),
                            ..parameter("width", "Breite", group, ParameterKind::Length)
                        },
                    ]),
                )
            })
            .at(&format!("parameters.{key}"))
            .standard(ParameterValue::Rows(Vec::new()))
            .initial(no_rows()),
        )
        .written_by(write_bars)
    };
    let [mullions, transoms] = BARS;
    let choice = |options: &[(&str, &str)]| {
        ParameterKind::Choice(
            options
                .iter()
                .map(|(value, label)| ParameterOption::new(value, label))
                .collect(),
        )
    };
    vec![
        // On while the record has the object of the division, like a sill.
        WindowField::new(
            SchemaField::new(ParameterDefinition {
                condition: standard_window.clone(),
                ..parameter(DIVISION, "Teilung", group, ParameterKind::Switch)
            })
            .at("parameters.division")
            .standard(ParameterValue::Switch(false))
            .initial(InitialValue::Value(ParameterValue::Switch(false))),
        )
        .read_by(|field, json| {
            Some(ParameterValue::Switch(
                field_at(json, &field.path).is_some_and(Value::is_object),
            ))
        })
        .written_by(write_sill_switch),
        bar(mullions, "Pfosten", "Lage von links"),
        bar(transoms, "Kämpfer", "Lage von unten"),
        WindowField::new(
            SchemaField::new(ParameterDefinition {
                condition: divided.clone(),
                row_label: Some("Feld".to_string()),
                ..parameter(
                    FIELDS,
                    "Felder",
                    group,
                    ParameterKind::Table(vec![
                        parameter(
                            "operation",
                            "Öffnungsart",
                            group,
                            choice(&[
                                ("fixed", "Fest"),
                                ("turn", "Dreh"),
                                ("tiltTurn", "Drehkipp"),
                                ("tilt", "Kipp"),
                            ]),
                        ),
                        ParameterDefinition {
                            optional: true,
                            ..parameter(
                                "hinge",
                                "Anschlag",
                                group,
                                choice(&[("left", "Links"), ("right", "Rechts")]),
                            )
                        },
                    ]),
                )
            })
            .at("parameters.division.fields")
            .initial(no_rows()),
        )
        .read_by(read_fields)
        .written_by(write_fields),
    ]
}

/// Key of the corner of a corner window (Eckfenster, #440), `parameters.corner`: on while the
/// record has its object, with `end`, `legWidth`, `post` and `division` in it.
pub(in crate::component) const CORNER: &str = "corner";

/// Key of the division of the second leg of a corner window (#441), `parameters.corner.division`:
/// on while the corner has its object, with the tables `mullions` and `transoms` in it.
const CORNER_DIVISION: &str = "corner.division";

/// Width of the second leg of a corner window without one (metres).
pub(in crate::component) const STANDARD_LEG_WIDTH: f64 = 1.0;

/// Width of the corner post (Eckpfosten) of a corner window without one (metres).
pub(in crate::component) const STANDARD_POST_WIDTH: f64 = 0.1;

/// The fields of the corner of a corner window (#440, group Eckfenster, values of the window
/// and not of its type): its switch, the end of the axis of its wall at which the corner lies
/// (`corner.end`, `start` or `end`), the width of the second leg in the partner wall
/// (`corner.legWidth`), and whether the legs meet at a corner post (`corner.post`, an object
/// with its width, standard) or all of glass (`null`). The division of the second leg
/// (`corner.division` with its tables `corner.division.mullions` and `.transoms`, like
/// `division`, all its fields fixed) is a switch of its own (#441).
fn corner_fields() -> Vec<WindowField> {
    let parameter = ParameterDefinition::new;
    let group = ParameterGroup::Corner;
    let only_with = |key: &str| {
        Some(ParameterCondition {
            key: key.to_string(),
            values: vec![Some(ParameterValue::Switch(true))],
            negated: false,
        })
    };
    let greater_than_zero = Some(ParameterBound {
        value: 0.0,
        inclusive: false,
    });
    vec![
        // On while the record has the object of the corner, like a sill.
        WindowField::new(
            SchemaField::new(parameter(
                CORNER,
                "Eckfenster",
                group,
                ParameterKind::Switch,
            ))
            .at("parameters.corner")
            .standard(ParameterValue::Switch(false))
            .initial(InitialValue::Value(ParameterValue::Switch(false))),
        )
        .read_by(|field, json| {
            Some(ParameterValue::Switch(
                field_at(json, &field.path).is_some_and(Value::is_object),
            ))
        })
        .written_by(write_corner_switch),
        WindowField::new(
            SchemaField::new(ParameterDefinition {
                condition: only_with(CORNER),
                ..parameter(
                    "corner.end",
                    "Ecke am Wandende",
                    group,
                    ParameterKind::Choice(vec![
                        ParameterOption::new("start", "Anfang"),
                        ParameterOption::new("end", "Ende"),
                    ]),
                )
            })
            .at("parameters.corner.end")
            .standard(text("end")),
        )
        .written_by(write_into_existing),
        WindowField::new(
            SchemaField::new(ParameterDefinition {
                condition: only_with(CORNER),
                min: greater_than_zero,
                ..parameter(
                    "corner.legWidth",
                    "Breite Schenkel Partnerwand",
                    group,
                    ParameterKind::Length,
                )
            })
            .at("parameters.corner.legWidth")
            .standard(number(STANDARD_LEG_WIDTH)),
        )
        .written_by(write_into_existing),
        // On (a corner post) unless the record has `null` for it (all of glass).
        WindowField::new(
            SchemaField::new(ParameterDefinition {
                condition: only_with(CORNER),
                ..parameter("corner.post", "Eckpfosten", group, ParameterKind::Switch)
            })
            .at("parameters.corner.post")
            .standard(ParameterValue::Switch(true)),
        )
        .read_by(|field, json| {
            json.pointer("/parameters/corner")?.as_object()?;
            Some(ParameterValue::Switch(
                !field_at(json, &field.path).is_some_and(Value::is_null),
            ))
        })
        .written_by(write_post_switch),
        WindowField::new(
            SchemaField::new(ParameterDefinition {
                condition: only_with("corner.post"),
                min: greater_than_zero,
                ..parameter(
                    "corner.post.width",
                    "Breite Eckpfosten",
                    group,
                    ParameterKind::Length,
                )
            })
            .at("parameters.corner.post.width")
            .standard(number(STANDARD_POST_WIDTH)),
        )
        .written_by(write_post_width),
        // On while the object of the division of the second leg is in the corner.
        WindowField::new(
            SchemaField::new(ParameterDefinition {
                condition: only_with(CORNER),
                ..parameter(
                    CORNER_DIVISION,
                    "Teilung zweiter Schenkel",
                    group,
                    ParameterKind::Switch,
                )
            })
            .at("parameters.corner.division")
            .standard(ParameterValue::Switch(false))
            .initial(InitialValue::Value(ParameterValue::Switch(false))),
        )
        // Off without a corner, like the division: the presets of the window name it off.
        .read_by(|field, json| {
            Some(ParameterValue::Switch(
                field_at(json, &field.path).is_some_and(Value::is_object),
            ))
        })
        .written_by(write_corner_division_switch),
        corner_bar(
            "corner.division.mullions",
            "Pfosten zweiter Schenkel",
            "Lage von links",
        ),
        corner_bar(
            "corner.division.transoms",
            "Kämpfer zweiter Schenkel",
            "Lage von unten",
        ),
    ]
}

/// The table of the mullions or transoms of the division of the second leg of a corner window,
/// rows `{position, width}` like those of `division`, while its division is on. The fields of
/// the second leg are all fixed, it has no grid.
fn corner_bar(key: &str, label: &str, position: &str) -> WindowField {
    let parameter = ParameterDefinition::new;
    let group = ParameterGroup::Corner;
    WindowField::new(
        SchemaField::new(ParameterDefinition {
            condition: Some(ParameterCondition {
                key: CORNER_DIVISION.to_string(),
                values: vec![Some(ParameterValue::Switch(true))],
                negated: false,
            }),
            row_label: Some(label.to_string()),
            ..parameter(
                key,
                label,
                group,
                ParameterKind::Table(vec![
                    parameter("position", position, group, ParameterKind::Length),
                    ParameterDefinition {
                        min: Some(ParameterBound {
                            value: 0.0,
                            inclusive: false,
                        }),
                        ..parameter("width", "Breite", group, ParameterKind::Length)
                    },
                ]),
            )
        })
        .at(&format!("parameters.{key}"))
        .standard(ParameterValue::Rows(Vec::new()))
        .initial(InitialValue::Value(ParameterValue::Rows(Vec::new()))),
    )
    .written_by(write_into_existing)
}

/// On adds the object of the division of the second leg, with no bars, off removes it with
/// them; only into the corner of a corner window.
fn write_corner_division_switch(
    field: &SchemaField,
    json: &mut Value,
    reads: &Value,
    value: Option<&ParameterValue>,
) {
    let Some(corner) = json
        .pointer_mut("/parameters/corner")
        .and_then(Value::as_object_mut)
    else {
        return;
    };
    match value {
        Some(ParameterValue::Switch(true)) => {
            if !field_at(reads, &field.path).is_some_and(Value::is_object) {
                corner.insert("division".to_string(), Value::Object(Map::new()));
            }
        }
        _ => {
            corner.shift_remove("division");
        }
    }
}

/// On adds the object of the corner, with no values of its own, which read as the standard
/// ones; off removes it with them.
fn write_corner_switch(
    field: &SchemaField,
    json: &mut Value,
    reads: &Value,
    value: Option<&ParameterValue>,
) {
    let Some(parameters) = json.get_mut("parameters").and_then(Value::as_object_mut) else {
        return;
    };
    match value {
        Some(ParameterValue::Switch(true)) => {
            if !field_at(reads, &field.path).is_some_and(Value::is_object) {
                parameters.insert(CORNER.to_string(), Value::Object(Map::new()));
            }
        }
        _ => {
            parameters.shift_remove(CORNER);
        }
    }
}

/// On gives the corner a corner post, with the width it had, off makes it all of glass
/// (`null`); only into the corner of a corner window.
fn write_post_switch(
    _field: &SchemaField,
    json: &mut Value,
    _reads: &Value,
    value: Option<&ParameterValue>,
) {
    let Some(corner) = json
        .pointer_mut("/parameters/corner")
        .and_then(Value::as_object_mut)
    else {
        return;
    };
    match value {
        Some(ParameterValue::Switch(false)) => {
            corner.insert("post".to_string(), Value::Null);
        }
        _ => {
            if !corner.get("post").is_some_and(Value::is_object) {
                corner.insert("post".to_string(), Value::Object(Map::new()));
            }
        }
    }
}

/// Writes the width of the corner post into the corner of a corner window that has a post.
fn write_post_width(
    field: &SchemaField,
    json: &mut Value,
    reads: &Value,
    value: Option<&ParameterValue>,
) {
    let all_glass = reads
        .pointer("/parameters/corner/post")
        .is_some_and(Value::is_null);
    if reads
        .pointer("/parameters/corner")
        .is_some_and(Value::is_object)
        && !all_glass
    {
        write_at_path(field, json, reads, value);
    }
}

/// The rows `{position, width}` of the mullions (`mullions`) or transoms (`transoms`) of the
/// division of the window `json`, in their order; none without a division. A value that is
/// no number reads as 0.
pub(in crate::component) fn division_bars(json: &Value, key: &str) -> Vec<[f64; 2]> {
    json.pointer(&format!("/parameters/division/{key}"))
        .and_then(Value::as_array)
        .map(|bars| {
            bars.iter()
                .map(|bar| {
                    ["position", "width"]
                        .map(|key| bar.get(key).and_then(Value::as_f64).unwrap_or(0.0))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Whether the window `json` is divided: whether the record has the object of its division.
pub(in crate::component) fn is_divided(json: &Value) -> bool {
    json.pointer("/parameters/division")
        .is_some_and(Value::is_object)
}

/// The grid of fields of the division of the window `json` as it stands in the record, its
/// rows from the bottom; `None` without one.
pub(in crate::component) fn division_grid(json: &Value) -> Option<&Vec<Value>> {
    json.pointer("/parameters/division/fields")?.as_array()
}

/// How many rows and how many fields per row the division of `json` has: one more than it
/// has transoms and mullions.
fn grid_size(json: &Value) -> [usize; 2] {
    [
        division_bars(json, "transoms"),
        division_bars(json, "mullions"),
    ]
    .map(|bars| bars.len() + 1)
}

/// A field that does not open.
fn fixed_field() -> Value {
    serde_json::json!({ "operation": "fixed" })
}

/// The fields of the division, one row of the table per field, row by row from the bottom:
/// those of the grid in the record, each with its position in the rows of the record read
/// flat, or without one a fixed field for each place of the grid.
fn read_fields(field: &SchemaField, json: &Value) -> Option<ParameterValue> {
    let ParameterKind::Table(columns) = &field.definition.kind else {
        return None;
    };
    let cells: Vec<Value> = match division_grid(json) {
        Some(grid) => grid
            .iter()
            .flat_map(|row| row.as_array().cloned().unwrap_or_default())
            .collect(),
        None => {
            let [rows, per_row] = grid_size(json);
            vec![fixed_field(); rows * per_row]
        }
    };
    Some(ParameterValue::Rows(
        cells
            .iter()
            .enumerate()
            .map(|(position, cell)| {
                columns
                    .iter()
                    .map(|column| ParameterSetting {
                        key: column.key.clone(),
                        value: cell.get(&column.key).and_then(Value::as_str).map(text),
                    })
                    .chain([ParameterSetting::number(ROW, position as f64)])
                    .collect()
            })
            .collect(),
    ))
}

/// Writes the fields of the division, one row per field, into its grid, as many to a row as
/// it has places between its mullions, while it is on; places for which there are too few
/// fixed, too many left as they are (an error of the grid). No rows remove the grid, so that
/// every field is fixed. A row with its position keeps the other fields of that field in the
/// record.
fn write_fields(
    field: &SchemaField,
    json: &mut Value,
    reads: &Value,
    value: Option<&ParameterValue>,
) {
    let [row_count, per_row] = grid_size(reads);
    let flat = Value::Array(
        division_grid(reads)
            .map(|grid| {
                grid.iter()
                    .flat_map(|row| row.as_array().cloned().unwrap_or_default())
                    .collect()
            })
            .unwrap_or_default(),
    );
    // Into the division of the window, which it gets if it is its type's (#345).
    if !is_divided(reads) {
        return;
    }
    let Some(division) = json
        .get_mut("parameters")
        .and_then(Value::as_object_mut)
        .map(|parameters| {
            parameters
                .entry(DIVISION)
                .or_insert_with(|| Value::Object(Map::new()))
        })
        .and_then(Value::as_object_mut)
    else {
        return;
    };
    match (value, &field.definition.kind) {
        (Some(ParameterValue::Rows(rows)), ParameterKind::Table(columns)) if !rows.is_empty() => {
            let cells = match json_rows(rows, columns, Some(&flat)) {
                Value::Array(cells) => cells,
                _ => Vec::new(),
            };
            let mut grid: Vec<Value> = cells
                .chunks(per_row)
                .map(|row| {
                    let mut row = row.to_vec();
                    row.resize_with(per_row, fixed_field);
                    Value::Array(row)
                })
                .collect();
            // Fewer fields than places, e.g. one row from before a new mullion: the other
            // places fixed.
            if grid.len() < row_count {
                grid.resize_with(row_count, || Value::Array(vec![fixed_field(); per_row]));
            }
            division.insert("fields".to_string(), Value::Array(grid));
        }
        _ => {
            division.shift_remove("fields");
        }
    }
}

/// Writes the mullions or transoms of the division while it is on, and fits its grid of fields
/// to them: a fixed field for each new place, the fields of a place that is gone with it. A
/// grid the window takes from its type becomes its own with the bars (#345).
fn write_bars(
    field: &SchemaField,
    json: &mut Value,
    reads: &Value,
    value: Option<&ParameterValue>,
) {
    let parent = &field.path[..field.path.len() - 1];
    if !field_at(reads, parent).is_some_and(Value::is_object) {
        return;
    }
    write_at_path(field, json, reads, value);
    let mut after = reads.clone();
    write_at_path(field, &mut after, reads, value);
    let [rows, per_row] = grid_size(&after);
    if json.pointer("/parameters/division/fields").is_none()
        && let (Some(grid), Some(division)) = (
            division_grid(reads),
            json.pointer_mut("/parameters/division")
                .and_then(Value::as_object_mut),
        )
    {
        division.insert("fields".to_string(), Value::Array(grid.clone()));
    }
    if let Some(grid) = json
        .pointer_mut("/parameters/division/fields")
        .and_then(Value::as_array_mut)
    {
        grid.resize_with(rows, || Value::Array(Vec::new()));
        for row in grid.iter_mut() {
            if !row.is_array() {
                *row = Value::Array(Vec::new());
            }
            if let Value::Array(fields) = row {
                fields.resize_with(per_row, fixed_field);
            }
        }
    }
}

/// What the division of the window `json` holds that does not fit its frame (#341), as the
/// ends of messages like those of [`bound_errors`]: each mullion and transom without a width
/// greater than zero or outside the frame, then, while they all lie inside it, each field
/// between them and the frame that is not wider (higher) than zero, in the order of the
/// record, then a grid of fields that has not one row more than transoms and not one field per
/// row more than mullions. Nothing for a window without division or an empty one.
pub(in crate::component) fn division_errors(json: &Value) -> Vec<String> {
    let mut errors = Vec::new();
    if !is_divided(json) || value_of(WINDOW_KIND, json) == Some(text("empty")) {
        return errors;
    }
    let Some([frame_width, frame_height]) = frame_size(json) else {
        return errors;
    };
    let width_of = |side: &str| match value_of(&format!("frame.widths.{side}"), json) {
        Some(ParameterValue::Number(width)) => width,
        _ => 0.0,
    };
    let clear = [
        [width_of("left"), frame_width - width_of("right")],
        [width_of("bottom"), frame_height - width_of("top")],
    ]
    .map(|edges| edges.map(round_coordinate));
    for ((key, [from, to]), (place, wide)) in BARS
        .into_iter()
        .zip(clear)
        .zip([("column", "wider"), ("row", "higher")])
    {
        let bars = division_bars(json, key.trim_start_matches("division."));
        let mut inside = true;
        for (number, [position, width]) in bars.iter().enumerate() {
            let [start, end] =
                [position - width / 2.0, position + width / 2.0].map(round_coordinate);
            if *width <= 0.0 {
                errors.push(format!(
                    "{key} {} width must be greater than zero",
                    number + 1
                ));
                inside = false;
            } else if start < from || end > to {
                errors.push(format!(
                    "{key} {} must lie inside the frame from {from} to {to}",
                    number + 1
                ));
                inside = false;
            }
        }
        if !inside {
            continue;
        }
        let mut edge = from;
        let ends = bars
            .iter()
            .map(|[position, width]| {
                [position - width / 2.0, position + width / 2.0].map(round_coordinate)
            })
            .chain([[to, to]]);
        for (number, [start, end]) in ends.enumerate() {
            if round_coordinate(start - edge) <= 0.0 {
                errors.push(format!(
                    "{FIELDS} {place} {} must be {wide} than zero",
                    number + 1
                ));
            }
            edge = end;
        }
    }
    if let Some(grid) = division_grid(json) {
        let [rows, per_row] = grid_size(json);
        let fits = grid.len() == rows
            && grid
                .iter()
                .all(|row| row.as_array().is_some_and(|fields| fields.len() == per_row));
        if !fits {
            errors.push(format!(
                "{FIELDS} must be a grid of {rows} × {per_row} fields (rows × columns)"
            ));
        }
    }
    errors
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

/// What of the window `json`, with the values of its type, changes when it is mirrored left to
/// right, as seen from outside (#342): each field with its mirrored value, `None` for one it
/// then has none in. The frame widths of the left and right side swap, the mullions (Pfosten)
/// stand the same distance from the right edge of the frame as they stood from the left
/// (ascending again), and the fields of every row swap places and their hinge (Anschlag).
pub(in crate::component) fn mirrored_values(json: &Value) -> Vec<(&'static str, Option<Value>)> {
    let mut values = Vec::new();
    if let Some(widths) = frame_widths(json) {
        // `null` is no width: it switches one of the type off (see `types::set_resolved`).
        let [left, right] = ["left", "right"]
            .map(|side| widths.get(side).filter(|width| !width.is_null()).cloned());
        values.push(("frame.widths.left", right));
        values.push(("frame.widths.right", left));
    }
    let division = json
        .get("parameters")
        .and_then(|parameters| parameters.get(DIVISION));
    if let Some(mullions) = division.and_then(|division| division.get("mullions"))
        && let Some([width, _]) = built_frame_size(json)
    {
        values.push((BARS[0], Some(mirrored_mullions(mullions, width))));
    }
    if let Some(fields) = division.and_then(|division| division.get("fields")) {
        values.push((FIELDS, Some(mirrored_fields(fields))));
    }
    values
}

/// The size of the frame of the window `json` as it is built, along which its mullions count and
/// which the settings show: the frame size ([`frame_size`]); of a corner window that of its own
/// leg, which has a gap at the wall only and runs up to the corner.
fn built_frame_size(json: &Value) -> Option<[f64; 2]> {
    let [width, height] = frame_size(json)?;
    let width = if corner_of(json).is_some() {
        round_coordinate(width + installation_gap(json))
    } else {
        width
    };
    Some([width, height])
}

/// `parameters.corner` of the window `json`, if it is a corner window.
fn corner_of(json: &Value) -> Option<&Value> {
    json.get("parameters")?
        .get(CORNER)
        .filter(|corner| corner.is_object())
}

/// What of the corner of the window `json` changes when its wall is mirrored, like
/// [`mirrored_values`]: the corner lies at the other end of the axis, which now runs the other
/// way, and the mullions of the second leg stand mirrored in its frame, which reaches from its
/// gap to the corner, too.
pub(in crate::component) fn mirrored_corner_values(
    json: &Value,
) -> Vec<(&'static str, Option<Value>)> {
    let Some(corner) = corner_of(json) else {
        return Vec::new();
    };
    let end = match corner.get("end").and_then(Value::as_str) {
        Some("start") => "end",
        _ => "start",
    };
    let mut values = vec![("corner.end", Some(Value::from(end)))];
    if let Some(mullions) = corner
        .get("division")
        .and_then(|division| division.get("mullions"))
    {
        let leg_width = corner
            .get("legWidth")
            .and_then(Value::as_f64)
            .unwrap_or(STANDARD_LEG_WIDTH);
        let width = round_coordinate(leg_width - installation_gap(json));
        values.push((
            "corner.division.mullions",
            Some(mirrored_mullions(mullions, width)),
        ));
    }
    values
}

/// The mullions `mullions` in a frame `frame_width` wide, mirrored left to right.
fn mirrored_mullions(mullions: &Value, frame_width: f64) -> Value {
    let mut mirrored = mullions.clone();
    if let Some(mullions) = mirrored.as_array_mut() {
        for mullion in mullions.iter_mut() {
            if let Some(position) = mullion.get_mut("position")
                && let Some(from_left) = position.as_f64()
            {
                *position = json_number(round_coordinate(frame_width - from_left));
            }
        }
        mullions.reverse();
    }
    mirrored
}

/// The rows of fields `fields` of a division, mirrored left to right.
fn mirrored_fields(fields: &Value) -> Value {
    let mut mirrored = fields.clone();
    for row in mirrored
        .as_array_mut()
        .into_iter()
        .flatten()
        .filter_map(Value::as_array_mut)
    {
        row.reverse();
        for hinge in row.iter_mut().filter_map(|field| field.get_mut("hinge")) {
            match hinge.as_str() {
                Some("left") => *hinge = Value::from("right"),
                Some("right") => *hinge = Value::from("left"),
                _ => {}
            }
        }
    }
    mirrored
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
/// width of its top and removes those of the sides; the same choice again changes nothing. A
/// window with a type overrides widths per side with `null` (#345), so that it stays coupled.
fn write_frame_sides(
    _field: &SchemaField,
    json: &mut Value,
    reads: &Value,
    value: Option<&ParameterValue>,
) {
    let typed = has_type(json);
    let widths = frame_widths(reads).cloned();
    let coupled = coupled_width(reads).cloned();
    let Some(frame) = FRAME.values_or_new(json) else {
        return;
    };
    let standard = Value::from(STANDARD_FRAME[0]);
    match value {
        Some(ParameterValue::Text(sides)) if sides == "perSide" && widths.is_none() => {
            let width = frame.shift_remove("width").or(coupled).unwrap_or(standard);
            let widths = FRAME_SIDE_KEYS
                .iter()
                .map(|side| (side.to_string(), width.clone()))
                .collect();
            frame.insert("widths".to_string(), Value::Object(widths));
        }
        Some(ParameterValue::Text(sides)) if sides == "coupled" => {
            if let Some(widths) = widths {
                let width = widths.get("top").cloned().unwrap_or(standard);
                frame.shift_remove("widths");
                if typed {
                    frame.insert("widths".to_string(), Value::Null);
                }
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
        .or_else(|| coupled_width(json).and_then(Value::as_f64))
        .map(number)
        .or_else(|| field.standard.clone())
}

/// `parameters.frame.widths` of the window `json`, if it is an object.
fn frame_widths(json: &Value) -> Option<&Map<String, Value>> {
    FRAME.values(json)?.get("widths")?.as_object()
}

/// `parameters.frame.width` of the window `json`, if it has one.
fn coupled_width(json: &Value) -> Option<&Value> {
    FRAME.values(json)?.get("width")
}

/// On adds the object of the sill, with no values of its own, which read as the standard
/// ones; off removes it with them. A window with a type is off with `null` (#345), which
/// overrides a sill of its type.
fn write_sill_switch(
    field: &SchemaField,
    json: &mut Value,
    reads: &Value,
    value: Option<&ParameterValue>,
) {
    let typed = has_type(json);
    let Some(parameters) = json.get_mut("parameters").and_then(Value::as_object_mut) else {
        return;
    };
    let key = field.path.last().expect("the path of a sill has its key");
    match value {
        Some(ParameterValue::Switch(true)) => {
            if !field_at(reads, &field.path).is_some_and(Value::is_object) {
                parameters.insert(key.clone(), Value::Object(Map::new()));
            }
        }
        _ if typed => {
            parameters.insert(key.clone(), Value::Null);
        }
        _ => {
            parameters.shift_remove(key);
        }
    }
}

/// Writes at the path of the field only into the object it belongs to, if the window has it
/// (in `reads`, also from its type, #345): a width of a side into `parameters.frame.widths`
/// while the widths are set per side, a value of a sill into the sill while it is switched on.
/// So the standard values of a new window, which name every field, leave the widths coupled
/// and the sills off.
fn write_into_existing(
    field: &SchemaField,
    json: &mut Value,
    reads: &Value,
    value: Option<&ParameterValue>,
) {
    let parent = &field.path[..field.path.len() - 1];
    if field_at(reads, parent).is_some_and(Value::is_object) {
        write_at_path(field, json, reads, value);
    }
}

/// Writes at the path of the field, in the objects on the way, which it creates (see
/// [`ParameterSchema::write`]).
fn write_at_path(
    field: &SchemaField,
    json: &mut Value,
    _reads: &Value,
    value: Option<&ParameterValue>,
) {
    field.write(json, value, EmptyObjects::Keep);
}

/// Whether the record `json` of a window names a type (#344).
fn has_type(json: &Value) -> bool {
    json.get("references")
        .and_then(|references| references.get(TYPE_REF))
        .is_some_and(Value::is_string)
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
/// rough opening and the rise of an arch have their own messages), then each width of the
/// frame of a standard window that is not less than half the frame size across it, the widths
/// of the left and the right side against the frame width, those of the top and the bottom
/// against its height.
pub(in crate::component) fn bound_errors(json: &Value) -> Vec<String> {
    let mut errors = Vec::new();
    for field in fields() {
        let definition = &field.field.definition;
        if !field.in_record
            // The rough opening and the rise of the arch (#439, `opening/shape.rs`) have
            // their own messages.
            || ["width", "height", "archRise"].contains(&definition.key.as_str())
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
    let Some([frame_width, frame_height]) = built_frame_size(json).filter(|_| {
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
