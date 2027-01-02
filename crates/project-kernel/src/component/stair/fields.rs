//! Felder der Treppe als Tabelle (#603, like the slab's of #303 and the door's of #335): one
//! entry per field of the stair, in the order of its parameter list, with its definition, the
//! path of its value in the record and the value of a new stair (a [`SchemaField`]), and how a
//! value is computed that does not stand in the record. The parameter list, reading, writing,
//! the check of a setting and the standard values of a new stair, which the
//! Werkzeug-Voreinstellungen of the tool *Treppe* start with, go through it.
//!
//! The Walking Line is no parameter but the placement (`placement.walkingLine`). A field the
//! record lacks reads as its standard value. A field with a condition applies only where it
//! holds; its value stays in the record when it no longer does. The total height, the number of
//! risers, their height, the going and the length of the runs are computed from the layout
//! (`layout.rs`) and never stored; the number of risers and the going can be overridden.
//!
//! The Building Material of a part stands beside its other values as `…materialRef`, like
//! those of a door.

use std::sync::LazyLock;

use serde_json::Value;

use super::super::contour::{CUT_CONTOUR_LINE_TYPE_REF, CUT_CONTOUR_PEN, contour_fields};
use super::layout::StairLayout;
use super::typed::stair_layout;
use crate::ProjectSnapshot;
use crate::cad_attributes::{CadAttributeKind, wall_layer};
use crate::general_material::general_material;
use crate::object_parameters::{
    ParameterBound, ParameterCondition, ParameterDefinition, ParameterGroup, ParameterKind,
    ParameterOption, ParameterSetting, ParameterValue,
};
use crate::parameter_schema::{EmptyObjects, InitialValue, ParameterSchema, SchemaField};
use crate::storey_move::{BASE_STOREY, TOP_STOREY};

pub(super) const FORM: &str = "form";
pub(super) const WALKING_LINE_SIDE: &str = "walkingLineSide";
pub(super) const WIDTH: &str = "width";
pub(super) const SPIRAL_TURN: &str = "spiral.turn";
pub(super) const SPIRAL_ANGLE: &str = "spiral.angle";
pub(super) const BASE_OFFSET: &str = "baseOffset";
pub(super) const TOP_OFFSET: &str = "topOffset";
pub(super) const RISER_MODE: &str = "riserMode";
pub(super) const TARGET_RISER: &str = "targetRiser";
pub(super) const STEP_RULE: &str = "stepRule";
pub(super) const RISER_COUNT_OVERRIDE: &str = "riserCountOverride";
pub(super) const GOING_OVERRIDE: &str = "goingOverride";
pub(super) const CONSTRUCTION: &str = "construction";
pub(super) const RISER_CLOSED: &str = "riser.closed";
pub(super) const LANDING_LENGTH: &str = "landing.length";
pub(super) const STRINGER_SIDE: &str = "stringer.side";
pub(super) const HANDRAIL: &str = "handrail.enabled";
pub(super) const HANDRAIL_SIDE: &str = "handrail.side";
pub(super) const HANDRAIL_PROFILE: &str = "handrail.profileRef";
pub(super) const PLAN_NUMBERS: &str = "plan.numbers";

/// Clear width of a new stair (metres): usual inside a dwelling.
const STANDARD_WIDTH: f64 = 1.0;
/// How far a new spiral stair turns (degrees): once round its column.
const STANDARD_SPIRAL_ANGLE: f64 = 360.0;
/// The highest riser of a new stair (metres), a comfortable one inside a dwelling.
const STANDARD_TARGET_RISER: f64 = 0.175;
/// Two risers and one going (metres), the length of a pace.
const STANDARD_STEP_RULE: f64 = 0.63;
/// Thickness and nosing of a tread (metres).
const STANDARD_TREAD: [f64; 2] = [0.04, 0.03];
/// Thickness of a closed riser board (metres).
const STANDARD_RISER_THICKNESS: f64 = 0.02;
/// Thickness of a landing and of the waist (Laufplatte) across its slope (metres).
const STANDARD_LANDING_THICKNESS: f64 = 0.2;
const STANDARD_WAIST_THICKNESS: f64 = 0.18;
/// Height and thickness of a stringer (metres).
const STANDARD_STRINGER: [f64; 2] = [0.3, 0.05];
/// Height of the handrail above the front edge of the treads and its distance from the wall
/// (metres).
const STANDARD_HANDRAIL: [f64; 2] = [0.9, 0.05];

/// How a computed value of the stair is taken from its layout.
type Compute = fn(&StairLayout) -> f64;

/// One field of the stair, an entry of the table.
struct StairField {
    field: SchemaField,
    /// For a value that does not stand in the record.
    compute: Option<Compute>,
}

/// The fields of the stair as a parameter schema, in the order of its parameter list.
pub(crate) fn stair_fields() -> &'static ParameterSchema {
    static SCHEMA: LazyLock<ParameterSchema> = LazyLock::new(|| {
        ParameterSchema::new(
            "a stair",
            fields().iter().map(|field| field.field.clone()).collect(),
        )
        .with_empty_objects(EmptyObjects::Keep)
    });
    &SCHEMA
}

fn field(key: &str) -> Option<&'static StairField> {
    fields()
        .iter()
        .find(|field| field.field.definition.key == key)
}

/// Where the value of the stair parameter `key` stands in the record, with dots; `None` for a
/// computed value and a key that is no field of the stair.
pub(super) fn record_path(key: &str) -> Option<String> {
    field(key)
        .filter(|field| field.compute.is_none())
        .map(|field| field.field.path.join("."))
}

/// The value of the stair parameter `key` of the stair `json`, a computed one from its layout;
/// `None` for none, for a stair whose layout cannot be made and for a key that is no field.
pub(super) fn value_of(
    snapshot: &ProjectSnapshot,
    key: &str,
    json: &Value,
) -> Option<ParameterValue> {
    let field = field(key)?;
    match field.compute {
        None => field.field.read(json),
        Some(compute) => {
            let layout = stair_layout(snapshot, json).ok()?;
            Some(ParameterValue::Number(compute(&layout)))
        }
    }
}

/// The value of the field `key` in the record `json`, else its standard value; `None` for a
/// computed value.
fn stored(key: &str, json: &Value) -> Option<ParameterValue> {
    field(key)
        .filter(|field| field.compute.is_none())
        .and_then(|field| field.field.read(json))
}

/// The number of the stair `json` at the field `key`, `None` without one.
pub(super) fn number_of(key: &str, json: &Value) -> Option<f64> {
    match stored(key, json) {
        Some(ParameterValue::Number(number)) => Some(number),
        _ => None,
    }
}

/// The length of the stair `json` at the field `key`, which has a standard value.
pub(super) fn length_of(key: &str, json: &Value) -> f64 {
    number_of(key, json).unwrap_or(0.0)
}

/// The text of the stair `json` at the field `key`: a choice or the ID of an entry.
pub(super) fn text_of(key: &str, json: &Value) -> Option<String> {
    match stored(key, json) {
        Some(ParameterValue::Text(text)) => Some(text),
        _ => None,
    }
}

/// Whether the switch `key` of the stair `json` is on.
pub(super) fn is_on(key: &str, json: &Value) -> bool {
    stored(key, json) == Some(ParameterValue::Switch(true))
}

/// The Building Materials of the parts of the stair `json` that it has as it is built, in the
/// order of the fields, for its cache key and the criteria: e.g. of the waist only while it is
/// solid.
pub(super) fn materials(json: &Value) -> Vec<String> {
    material_fields()
        .filter(|field| applies(field, json))
        .filter_map(|field| text_of(&field.definition.key, json))
        .collect()
}

/// The Building Material of the part of the stair `json` with the field `key`, if it is one of its
/// [`materials`].
pub(super) fn material_of(key: &str, json: &Value) -> Option<String> {
    material_fields()
        .filter(|field| field.definition.key == key && applies(field, json))
        .find_map(|_| text_of(key, json))
}

/// Every Building Material the record `json` of a stair names, by the path of its field.
pub(super) fn named_materials(json: &Value) -> Vec<(String, String)> {
    material_fields()
        .filter_map(|field| {
            let material = text_of(&field.definition.key, json)?;
            Some((field.path.join("."), material))
        })
        .collect()
}

fn material_fields() -> impl Iterator<Item = &'static SchemaField> {
    fields().iter().map(|field| &field.field).filter(|field| {
        field.definition.kind == ParameterKind::CadAttribute(CadAttributeKind::BuildingMaterial)
    })
}

/// Whether `field` applies to the stair `json` with the values its record has.
fn applies(field: &SchemaField, json: &Value) -> bool {
    field
        .definition
        .condition
        .as_ref()
        .is_none_or(|condition| condition.holds(stored(&condition.key, json).as_ref()))
}

/// What the record `json` of a stair holds at the path of a field that is no value of it, as
/// the end of a message after the stair, e.g. `parameters.width must be greater than zero`: a
/// value of another kind, one that is no option, a number outside the bounds. The Storeys, the
/// Layer, the contour and whether an entry exists are checked elsewhere.
pub(super) fn value_errors(json: &Value) -> Vec<String> {
    let mut errors = Vec::new();
    for StairField { field, compute } in fields() {
        let definition = &field.definition;
        let path = field.path.join(".");
        let contour =
            [CUT_CONTOUR_PEN, CUT_CONTOUR_LINE_TYPE_REF].contains(&definition.key.as_str());
        if compute.is_some() || contour || !path.starts_with("parameters.") {
            continue;
        }
        let Some(value) = json.pointer(&format!("/{}", field.path.join("/"))) else {
            continue;
        };
        let expected = match &definition.kind {
            ParameterKind::Choice(options) => {
                let values: Vec<&str> =
                    options.iter().map(|option| option.value.as_str()).collect();
                let known = value.as_str().is_some_and(|value| values.contains(&value));
                (!known).then(|| format!("one of {}", values.join(", ")))
            }
            ParameterKind::Switch => (!value.is_boolean()).then(|| "true or false".to_string()),
            ParameterKind::CadAttribute(kind) => {
                (!value.is_string()).then(|| format!("the ID of a {}", kind.label()))
            }
            ParameterKind::Text => (!value.is_string()).then(|| "a text".to_string()),
            kind => {
                let bounded = definition.min.is_some() || definition.max.is_some();
                match value.as_f64() {
                    None => Some("a finite number".to_string()),
                    Some(number) if bounded && !definition.allows(number) => {
                        Some(definition.bounds_text())
                    }
                    Some(number) if *kind == ParameterKind::Integer && number.fract() != 0.0 => {
                        Some("a whole number".to_string())
                    }
                    Some(_) => None,
                }
            }
        };
        errors.extend(expected.map(|expected| format!("{path} must be {expected}")));
    }
    errors
}

/// The fields of the stair, in the order of the dialog. The table is built once: every value
/// read of a stair goes through it (#496).
fn fields() -> &'static [StairField] {
    static FIELDS: LazyLock<Vec<StairField>> = LazyLock::new(field_table);
    &FIELDS
}

/// Builds the table of [`fields`].
fn field_table() -> Vec<StairField> {
    let parameter = ParameterDefinition::new;
    let from_zero = |inclusive: bool| {
        Some(ParameterBound {
            value: 0.0,
            inclusive,
        })
    };
    let at = |definition: ParameterDefinition| {
        let path = format!("parameters.{}", definition.key);
        SchemaField::new(definition).at(&path)
    };
    // The field with its standard value, which a new stair gets too.
    let with_standard = |definition: ParameterDefinition, standard: ParameterValue| {
        at(definition)
            .standard(standard.clone())
            .initial(InitialValue::Value(standard))
    };
    // A length greater than zero.
    let length = |key: &str, label: &str, group: ParameterGroup, standard: f64| {
        with_standard(
            ParameterDefinition {
                min: from_zero(false),
                ..parameter(key, label, group, ParameterKind::Length)
            },
            number(standard),
        )
    };
    // A length that can be 0.
    let distance = |key: &str, label: &str, group: ParameterGroup, standard: f64| {
        with_standard(
            ParameterDefinition {
                min: from_zero(true),
                ..parameter(key, label, group, ParameterKind::Length)
            },
            number(standard),
        )
    };
    let offset = |key: &str, label: &str| {
        with_standard(
            parameter(key, label, ParameterGroup::Storeys, ParameterKind::Length),
            number(0.0),
        )
    };
    // A choice of `options`, standard the first.
    let choice = |key: &str, label: &str, group: ParameterGroup, options: &[(&str, &str)]| {
        let options: Vec<ParameterOption> = options
            .iter()
            .map(|(value, label)| ParameterOption::new(value, label))
            .collect();
        let first = text(&options[0].value);
        with_standard(
            parameter(key, label, group, ParameterKind::Choice(options)),
            first,
        )
    };
    let switch = |key: &str, label: &str, group: ParameterGroup, standard: bool| {
        with_standard(
            parameter(key, label, group, ParameterKind::Switch),
            ParameterValue::Switch(standard),
        )
    };
    // The Building Material of a part, which it may lack; a new stair has the general one.
    let material = |key: &str, label: &str, group: ParameterGroup| {
        at(ParameterDefinition {
            optional: true,
            ..parameter(
                key,
                label,
                group,
                ParameterKind::CadAttribute(CadAttributeKind::BuildingMaterial),
            )
        })
        .initial(InitialValue::FromProject(|snapshot, _| {
            general_material(snapshot).map(ParameterValue::Text)
        }))
    };
    let storey = |key: &str, label: &str| {
        SchemaField::new(parameter(
            key,
            label,
            ParameterGroup::Storeys,
            ParameterKind::Storey,
        ))
        .at(&format!("references.{key}"))
    };
    // `field`, applying only while the parameter `key` has the value `value`.
    let while_is = |mut field: SchemaField, key: &str, value: ParameterValue| {
        field.definition.condition = Some(ParameterCondition {
            key: key.to_string(),
            values: vec![Some(value)],
            negated: false,
        });
        field
    };
    let solid = |field: SchemaField| while_is(field, CONSTRUCTION, text("solid"));
    let stringer = |field: SchemaField| while_is(field, CONSTRUCTION, text("stringer"));
    let landing = |field: SchemaField| while_is(field, FORM, text("landing"));
    let spiral = |field: SchemaField| while_is(field, FORM, text("spiral"));
    let handrail = |field: SchemaField| while_is(field, HANDRAIL, ParameterValue::Switch(true));
    let record = |field: SchemaField| StairField {
        field,
        compute: None,
    };
    // A value computed from the layout, read only.
    let computed = |key: &str, label: &str, kind: ParameterKind, compute: Compute| StairField {
        field: SchemaField::new(ParameterDefinition {
            read_only: true,
            ..parameter(key, label, ParameterGroup::Rise, kind)
        }),
        compute: Some(compute),
    };
    let [tread_thickness, nosing] = STANDARD_TREAD;
    let [stringer_height, stringer_thickness] = STANDARD_STRINGER;
    let [handrail_height, wall_offset] = STANDARD_HANDRAIL;
    let sides = [
        ("both", "Beidseitig"),
        ("left", "Links"),
        ("right", "Rechts"),
    ];

    let mut fields: Vec<StairField> = [
        choice(
            FORM,
            "Form",
            ParameterGroup::Geometry,
            &[
                ("landing", "Mit Podest"),
                ("winder", "Gewendelt (experimentell)"),
                ("spiral", "Spindel (experimentell)"),
            ],
        ),
        choice(
            WALKING_LINE_SIDE,
            "Lage der Lauflinie",
            ParameterGroup::Geometry,
            &[("center", "Mitte"), ("left", "Links"), ("right", "Rechts")],
        ),
        length(
            WIDTH,
            "Laufbreite",
            ParameterGroup::Geometry,
            STANDARD_WIDTH,
        ),
        // Seen upwards.
        spiral(choice(
            SPIRAL_TURN,
            "Drehsinn",
            ParameterGroup::Geometry,
            &[("left", "Links herum"), ("right", "Rechts herum")],
        )),
        spiral(with_standard(
            ParameterDefinition {
                min: from_zero(false),
                ..parameter(
                    SPIRAL_ANGLE,
                    "Drehwinkel",
                    ParameterGroup::Geometry,
                    ParameterKind::Angle,
                )
            },
            number(STANDARD_SPIRAL_ANGLE),
        )),
        storey(BASE_STOREY, "Bezugsgeschoss"),
        offset(BASE_OFFSET, "Versatz"),
        storey(TOP_STOREY, "Oberes Geschoss"),
        offset(TOP_OFFSET, "Versatz oben"),
        choice(
            RISER_MODE,
            "Steigung nach",
            ParameterGroup::Rise,
            &[
                ("targetRiser", "Zielsteigung"),
                ("stepRule", "Schrittmaßregel"),
            ],
        ),
        while_is(
            length(
                TARGET_RISER,
                "Zielsteigung",
                ParameterGroup::Rise,
                STANDARD_TARGET_RISER,
            ),
            RISER_MODE,
            text("targetRiser"),
        ),
        while_is(
            length(
                STEP_RULE,
                "Schrittmaß",
                ParameterGroup::Rise,
                STANDARD_STEP_RULE,
            ),
            RISER_MODE,
            text("stepRule"),
        ),
        at(ParameterDefinition {
            optional: true,
            min: Some(ParameterBound {
                value: 2.0,
                inclusive: true,
            }),
            ..parameter(
                RISER_COUNT_OVERRIDE,
                "Steigungen überschreiben",
                ParameterGroup::Rise,
                ParameterKind::Integer,
            )
        }),
        at(ParameterDefinition {
            optional: true,
            min: from_zero(false),
            ..parameter(
                GOING_OVERRIDE,
                "Auftritt überschreiben",
                ParameterGroup::Rise,
                ParameterKind::Length,
            )
        }),
    ]
    .into_iter()
    .map(record)
    .collect();
    fields.extend([
        computed(
            "totalHeight",
            "Gesamthöhe",
            ParameterKind::Length,
            StairLayout::height,
        ),
        computed(
            "riserCount",
            "Anzahl Steigungen",
            ParameterKind::Integer,
            |layout| f64::from(layout.riser_count()),
        ),
        computed(
            "riserHeight",
            "Steigungshöhe",
            ParameterKind::Length,
            StairLayout::riser_height,
        ),
        computed(
            "going",
            "Auftritt",
            ParameterKind::Length,
            StairLayout::going,
        ),
        computed(
            "runLength",
            "Lauflänge",
            ParameterKind::Length,
            StairLayout::run_length,
        ),
    ]);
    fields.extend(
        [
            choice(
                CONSTRUCTION,
                "Konstruktionsart",
                ParameterGroup::Construction,
                &[("solid", "Massiv"), ("stringer", "Wangentreppe")],
            ),
            solid(length(
                "waist.thickness",
                "Dicke Laufplatte",
                ParameterGroup::Construction,
                STANDARD_WAIST_THICKNESS,
            )),
            solid(material(
                "waist.materialRef",
                "Baustoff Laufplatte",
                ParameterGroup::Construction,
            )),
            stringer(choice(
                STRINGER_SIDE,
                "Seite der Wange",
                ParameterGroup::Construction,
                &sides,
            )),
            stringer(length(
                "stringer.height",
                "Höhe Wange",
                ParameterGroup::Construction,
                stringer_height,
            )),
            stringer(length(
                "stringer.thickness",
                "Dicke Wange",
                ParameterGroup::Construction,
                stringer_thickness,
            )),
            stringer(material(
                "stringer.materialRef",
                "Baustoff Wange",
                ParameterGroup::Construction,
            )),
            length(
                "tread.thickness",
                "Dicke Trittstufe",
                ParameterGroup::Steps,
                tread_thickness,
            ),
            distance(
                "tread.nosing",
                "Unterschneidung",
                ParameterGroup::Steps,
                nosing,
            ),
            material("tread.materialRef", "Baustoff Stufe", ParameterGroup::Steps),
            switch(
                RISER_CLOSED,
                "Setzstufe geschlossen",
                ParameterGroup::Steps,
                true,
            ),
            while_is(
                length(
                    "riser.thickness",
                    "Dicke Setzstufe",
                    ParameterGroup::Steps,
                    STANDARD_RISER_THICKNESS,
                ),
                RISER_CLOSED,
                ParameterValue::Switch(true),
            ),
            // Without one the width of the stair.
            landing(at(ParameterDefinition {
                optional: true,
                min: from_zero(false),
                ..parameter(
                    LANDING_LENGTH,
                    "Podestlänge",
                    ParameterGroup::Landing,
                    ParameterKind::Length,
                )
            })),
            landing(length(
                "landing.thickness",
                "Dicke Podest",
                ParameterGroup::Landing,
                STANDARD_LANDING_THICKNESS,
            )),
            landing(material(
                "landing.materialRef",
                "Baustoff Podest",
                ParameterGroup::Landing,
            )),
            switch(HANDRAIL, "Handlauf", ParameterGroup::Handrail, false),
            handrail(choice(
                HANDRAIL_SIDE,
                "Seite Handlauf",
                ParameterGroup::Handrail,
                &sides,
            )),
            handrail(length(
                "handrail.height",
                "Höhe Handlauf",
                ParameterGroup::Handrail,
                handrail_height,
            )),
            // Without one the standard profile; a project has no profiles yet.
            handrail(at(ParameterDefinition {
                optional: true,
                ..parameter(
                    HANDRAIL_PROFILE,
                    "Profil Handlauf",
                    ParameterGroup::Handrail,
                    ParameterKind::Text,
                )
            })),
            handrail(distance(
                "handrail.wallOffset",
                "Abstand zur Wand",
                ParameterGroup::Handrail,
                wall_offset,
            )),
            handrail(material(
                "handrail.materialRef",
                "Baustoff Handlauf",
                ParameterGroup::Handrail,
            )),
            switch(
                PLAN_NUMBERS,
                "Stufennummern",
                ParameterGroup::Display,
                false,
            ),
            SchemaField::new(parameter(
                "layerRef",
                "Layer",
                ParameterGroup::Display,
                ParameterKind::CadAttribute(CadAttributeKind::Layer),
            ))
            .initial(InitialValue::FromProject(|snapshot, _| {
                wall_layer(snapshot).map(ParameterValue::Text)
            })),
        ]
        .into_iter()
        .chain(contour_fields())
        .map(record),
    );
    fields
}

/// The standard value of each field in `snapshot`, in their order: what a new stair starts with
/// without Werkzeug-Voreinstellungen.
pub(super) fn standard_values(snapshot: &ProjectSnapshot) -> Vec<ParameterSetting> {
    stair_fields().preset_values(snapshot)
}

fn number(value: f64) -> ParameterValue {
    ParameterValue::Number(value)
}

fn text(text: &str) -> ParameterValue {
    ParameterValue::Text(text.to_string())
}
