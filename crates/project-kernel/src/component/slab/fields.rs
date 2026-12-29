//! Felder der Decke als Tabelle (#303, like the wall's of #263): one entry per field of the
//! slab, in the order of its parameter list, with its definition, the path of its value in
//! the record and the value of a new slab (a [`SchemaField`]), and how it is read and written
//! where that is more than at its path. The parameter list, reading, the check of a setting
//! and the standard values of a new slab, which the Werkzeug-Voreinstellungen of the tool
//! *Decke* start with, go through it.
//!
//! „Dicke oder Aufbau“, Reference Side (`reference.rs`), offset to the Base Storey, function
//! and the Layer (#305); the outline is no parameter but the placement (`outline.rs`). The
//! cover hatch (#320, `cover_hatch.rs`) has four entries after the Layer; the three points of
//! its distorted orientation are no parameter but a field of the record. Then come pen and
//! Line Type of the contour, the wall's (#471, `contour.rs`), and last the Surfaces of the
//! sides (#478, `side_surfaces.rs`), as at the wall.

use std::sync::LazyLock;

use serde_json::Value;

use super::super::contour::contour_fields;
use super::super::thickness::thickness;
use super::cover_hatch::{
    CoverHatchOrientation, ORIENTATION, STANDARD_FOREGROUND_PEN, after_orientation_written,
};
use super::reference::{reference_layer_boundary, reference_offset};
use crate::ProjectSnapshot;
use crate::cad_attribute_table::pen;
use crate::cad_attributes::{CadAttributeKind, wall_layer};
use crate::general_material::GENERAL_MATERIAL_NAME;
use crate::object_parameters::{
    ParameterCondition, ParameterDefinition, ParameterGroup, ParameterKind, ParameterOption,
    ParameterSetting, ParameterValue,
};
use crate::parameter_schema::{EmptyObjects, InitialValue, ParameterSchema, SchemaField};
use crate::side_surfaces::{
    ALL_SIDES, SEPARATE_SIDES, SurfaceSide, separate_sides, side_surface_parameters,
    write_separate_sides, write_side_surface,
};
use crate::storey_move::BASE_STOREY;

/// Thickness of a new slab without Werkzeug-Voreinstellungen, and of one whose preset
/// Assembly the project lacks (metres).
const STANDARD_SLAB_THICKNESS: f64 = 0.25;

/// Key of the slab's choice between direct thickness and Assembly. It is no field of the
/// record: a slab with `parameters.assemblyRef` has `assembly`, every other `thickness`.
const STRUCTURE: &str = "structure";

/// Key of the Reference Side of the slab, `parameters.referenceSide`: `top` without one.
const REFERENCE_SIDE: &str = "referenceSide";

/// Key of the offset of the slab's reference line from its Base Storey,
/// `parameters.baseOffset`.
pub(super) const BASE_OFFSET: &str = "baseOffset";

/// Key of the function of the slab, `parameters.function`: `floor` without one.
const FUNCTION: &str = "function";

/// The sides of a slab that can have a Surface of their own (#478, see `side_surfaces.rs`),
/// with the label of their field, in the order of the parameter list and of the record:
/// `edge` is all faces along the outline and the cut-outs.
pub(super) const SLAB_SIDES: [SurfaceSide; 3] = [
    SurfaceSide {
        name: "top",
        label: "Oben",
    },
    SurfaceSide {
        name: "bottom",
        label: "Unten",
    },
    SurfaceSide {
        name: "edge",
        label: "Kanten",
    },
];

/// How a field of the slab is read from the record `json`.
type Read = fn(&SchemaField, &Value) -> Option<ParameterValue>;

/// How the value of a field of the slab is written into the record `json`; `None` removes it.
type Write = fn(&SchemaField, &mut Value, Option<&ParameterValue>);

/// One field of the slab, an entry of the table.
struct SlabField {
    field: SchemaField,
    /// At its path, else its standard value, unless the field says otherwise.
    read: Read,
    /// At its path, unless the field says otherwise.
    write: Write,
    /// Whether the value stands in the record at its path; not for `structure` and
    /// `separateSides`.
    in_record: bool,
}

impl SlabField {
    fn new(field: SchemaField) -> Self {
        Self {
            field,
            read: |field, json| field.read(json),
            write: write_at_path,
            in_record: true,
        }
    }

    fn written_by(self, write: Write) -> Self {
        Self { write, ..self }
    }
}

/// The fields of the slab as a parameter schema, in the order of its parameter list.
pub(super) fn slab_fields() -> ParameterSchema {
    ParameterSchema::new(
        "a slab",
        fields().iter().map(|field| field.field.clone()).collect(),
    )
    .with_empty_objects(EmptyObjects::Keep)
}

fn field(key: &str) -> Option<&'static SlabField> {
    fields()
        .iter()
        .find(|field| field.field.definition.key == key)
}

/// Where the value of the slab parameter `key` stands in the record, with dots; `None` for
/// `structure` and `separateSides`, which are no fields of the record, and for a key that is no field of the slab.
pub(super) fn record_path(key: &str) -> Option<String> {
    field(key)
        .filter(|field| field.in_record)
        .map(|field| field.field.path.join("."))
}

/// The standard value of each parameter of the slab in `snapshot`, in the order of its list,
/// `None` for none: the thickness 0.25 m with the Building Material „Allgemein“ (else the
/// first one for slabs), on the Layer „Wand“ of the project, else its first, its contour in
/// pen 1 with the first solid Line Type.
pub(super) fn standard_values(snapshot: &ProjectSnapshot) -> Vec<ParameterSetting> {
    slab_fields().initial_values(snapshot)
}

/// The value of the slab parameter `key` in the record `json`, `None` for none and for a key
/// that is no field of the slab.
pub(super) fn value_of(key: &str, json: &Value) -> Option<ParameterValue> {
    let field = field(key)?;
    (field.read)(&field.field, json)
}

/// Writes `setting` into the record `json` of a slab; a key that is no field is passed over.
pub(super) fn write(json: &mut Value, setting: &ParameterSetting) {
    if let Some(field) = field(&setting.key) {
        (field.write)(&field.field, json, setting.value.as_ref());
    }
}

/// The fields of the slab, in the order of the dialog. The table is built once: every
/// value read of a slab goes through it (#496).
fn fields() -> &'static [SlabField] {
    static FIELDS: LazyLock<Vec<SlabField>> = LazyLock::new(field_table);
    &FIELDS
}

/// Builds the table of [`fields`].
fn field_table() -> Vec<SlabField> {
    let only_with = |value: &str| {
        Some(ParameterCondition {
            key: STRUCTURE.to_string(),
            values: vec![Some(text(value))],
            negated: false,
        })
    };
    let only_with_side = |value: &str| {
        Some(ParameterCondition {
            key: REFERENCE_SIDE.to_string(),
            values: vec![Some(text(value))],
            negated: false,
        })
    };
    let parameter = ParameterDefinition::new;
    let zero = ParameterValue::Number(0.0);
    let top = text("top");
    let floor = text("floor");
    let [contour_pen, contour_line_type] = contour_fields();
    let mut fields = vec![
        // Which line lies on the height; the body stays where it is when it changes, the
        // `baseOffset` follows (see `parameters.rs`).
        SlabField::new(
            SchemaField::new(parameter(
                REFERENCE_SIDE,
                "Bezugsseite",
                ParameterGroup::Geometry,
                ParameterKind::Choice(vec![
                    ParameterOption::new("top", "Oben"),
                    ParameterOption::new("bottom", "Unten"),
                    ParameterOption::new("center", "Mitte"),
                    ParameterOption::new("layer", "Schicht"),
                    ParameterOption::new("free", "Frei"),
                ]),
            ))
            .at("parameters.referenceSide")
            .standard(top.clone())
            .initial(InitialValue::Value(top)),
        ),
        SlabField::new(
            SchemaField::new(ParameterDefinition {
                condition: only_with_side("layer"),
                ..reference_layer_boundary()
            })
            .at("parameters.referenceLayerBoundary"),
        ),
        SlabField::new(
            SchemaField::new(ParameterDefinition {
                condition: only_with_side("free"),
                ..reference_offset()
            })
            .at("parameters.referenceOffset"),
        ),
        // The slab goes along to a new Base Storey with its offset; written with the
        // settings, not through this table (`parameters.rs`, #324).
        SlabField::new(
            SchemaField::new(parameter(
                BASE_STOREY,
                "Bezugsgeschoss",
                ParameterGroup::Storeys,
                ParameterKind::Storey,
            ))
            .at("references.baseStorey"),
        )
        .written_by(|_, _, _| {}),
        // The height of the reference line above its Base Storey; the slab follows a new
        // height of the Storey because it is never stored.
        SlabField::new(
            SchemaField::new(parameter(
                BASE_OFFSET,
                "Versatz",
                ParameterGroup::Storeys,
                ParameterKind::Length,
            ))
            .at("parameters.baseOffset")
            .standard(zero.clone())
            .initial(InitialValue::Value(zero)),
        ),
        // Only for filtering (and later the IFC export).
        SlabField::new(
            SchemaField::new(parameter(
                FUNCTION,
                "Funktion",
                ParameterGroup::General,
                ParameterKind::Choice(vec![
                    ParameterOption::new("floor", "Boden"),
                    ParameterOption::new("ceiling", "Decke"),
                    ParameterOption::new("baseSlab", "Bodenplatte"),
                    ParameterOption::new("flatRoof", "Flachdach"),
                ]),
            ))
            .at("parameters.function")
            .standard(floor.clone())
            .initial(InitialValue::Value(floor)),
        ),
        // No field of the record (see `STRUCTURE`).
        SlabField {
            in_record: false,
            read: |_, json| {
                Some(text(if has_assembly(json) {
                    "assembly"
                } else {
                    "thickness"
                }))
            },
            ..SlabField::new(
                SchemaField::new(parameter(
                    STRUCTURE,
                    "Dicke oder Aufbau",
                    ParameterGroup::Structure,
                    ParameterKind::Choice(vec![
                        ParameterOption::new("thickness", "Dicke"),
                        ParameterOption::new("assembly", "Aufbau"),
                    ]),
                ))
                .initial(InitialValue::Value(text("thickness"))),
            )
        }
        .written_by(write_structure),
        SlabField::new(
            SchemaField::new(ParameterDefinition {
                condition: only_with("thickness"),
                ..thickness()
            })
            .at("parameters.thickness")
            .initial(InitialValue::Value(ParameterValue::Number(
                STANDARD_SLAB_THICKNESS,
            ))),
        )
        .written_by(write_thickness),
        SlabField::new(
            SchemaField::new(ParameterDefinition {
                optional: true,
                condition: only_with("thickness"),
                ..parameter(
                    "materialRef",
                    "Baustoff",
                    ParameterGroup::Structure,
                    ParameterKind::CadAttribute(CadAttributeKind::BuildingMaterial),
                )
            })
            .at("parameters.materialRef")
            .initial(InitialValue::FromProject(|snapshot, _| {
                first_slab_material(snapshot).map(ParameterValue::Text)
            })),
        ),
        SlabField::new(
            SchemaField::new(ParameterDefinition {
                condition: only_with("assembly"),
                use_with: Some("slab".to_string()),
                ..parameter(
                    "assemblyRef",
                    "Aufbau",
                    ParameterGroup::Structure,
                    ParameterKind::CadAttribute(CadAttributeKind::Assembly),
                )
            })
            .at("parameters.assemblyRef"),
        )
        .written_by(write_assembly),
        SlabField::new(
            SchemaField::new(parameter(
                "layerRef",
                "Layer",
                ParameterGroup::Display,
                ParameterKind::CadAttribute(CadAttributeKind::Layer),
            ))
            .initial(InitialValue::FromProject(|snapshot, _| {
                wall_layer(snapshot).map(ParameterValue::Text)
            })),
        ),
        // The cover hatch in plan (#320): none without a pattern, pen 1 and a transparent
        // background without pens, global without an orientation.
        SlabField::new(
            SchemaField::new(ParameterDefinition {
                optional: true,
                use_with: Some("cover".to_string()),
                ..parameter(
                    "coverHatchRef",
                    "Deckschraffur",
                    ParameterGroup::Display,
                    ParameterKind::CadAttribute(CadAttributeKind::HatchPattern),
                )
            })
            .at("parameters.coverHatchRef"),
        ),
        SlabField::new(
            SchemaField::new(ParameterDefinition {
                ..pen("coverForegroundPen", "Vordergrundstift")
            })
            .at("parameters.coverForegroundPen")
            .standard(ParameterValue::Number(f64::from(STANDARD_FOREGROUND_PEN))),
        ),
        SlabField::new(
            SchemaField::new(ParameterDefinition {
                optional: true,
                ..pen("coverBackgroundPen", "Hintergrundstift")
            })
            .at("parameters.coverBackgroundPen"),
        ),
        SlabField::new(
            SchemaField::new(ParameterDefinition {
                ..parameter(
                    ORIENTATION,
                    "Ausrichtung der Deckschraffur",
                    ParameterGroup::Display,
                    ParameterKind::Choice(
                        CoverHatchOrientation::ALL
                            .map(|orientation| {
                                ParameterOption::new(orientation.key(), orientation.label())
                            })
                            .to_vec(),
                    ),
                )
            })
            .at("parameters.coverHatchOrientation")
            .standard(text(CoverHatchOrientation::Global.key())),
        )
        .written_by(write_orientation),
        // Pen and Line Type of the contour in plan, of the outline and the cut-outs (#471).
        SlabField::new(contour_pen),
        SlabField::new(contour_line_type),
    ];
    fields.extend(
        side_surface_parameters(&SLAB_SIDES)
            .into_iter()
            .map(surface_field),
    );
    fields
}

/// The field of `definition` of the group „Oberflächen“ (#478): the Surface of all sides, the
/// switch „Seiten einzeln“, which is no field of the record and off for a new slab, or the
/// Surface of a side in `parameters.sideSurfaces`.
fn surface_field(definition: ParameterDefinition) -> SlabField {
    let key = definition.key.clone();
    let field = SchemaField::new(definition);
    if key == SEPARATE_SIDES {
        return SlabField {
            in_record: false,
            read: |_, json| Some(ParameterValue::Switch(separate_sides(json))),
            write: |_, json, value| write_separate_sides(json, value),
            ..SlabField::new(field.initial(InitialValue::Value(ParameterValue::Switch(false))))
        };
    }
    let field = SlabField::new(field.at(&format!("parameters.{key}")));
    if key == ALL_SIDES {
        return field;
    }
    // Into its object, in the order of the sides (see `side_surfaces.rs`).
    field.written_by(|field, json, value| write_side_surface(json, &field.definition.key, value))
}

/// The orientation, and with it the points of a distorted one (see `cover_hatch.rs`).
fn write_orientation(field: &SchemaField, json: &mut Value, value: Option<&ParameterValue>) {
    write_at_path(field, json, value);
    let key = match value {
        Some(ParameterValue::Text(key)) => Some(key.as_str()),
        _ => None,
    };
    after_orientation_written(json, key);
}

fn text(text: &str) -> ParameterValue {
    ParameterValue::Text(text.to_string())
}

fn has_assembly(json: &Value) -> bool {
    json.pointer("/parameters/assemblyRef").is_some()
}

/// The Building Material „Allgemein“ of the project if it may be used with slabs, else the
/// first one, in the order of its file, that may; `None` without one.
fn first_slab_material(snapshot: &ProjectSnapshot) -> Option<String> {
    let materials = || {
        snapshot.cad_attributes().iter().filter(|entry| {
            entry.kind() == CadAttributeKind::BuildingMaterial && entry.is_used_with("slab")
        })
    };
    materials()
        .find(|entry| entry.name() == GENERAL_MATERIAL_NAME)
        .or_else(|| materials().next())
        .map(|entry| entry.id().to_string())
}

/// Only into the object the field lives in, e.g. `parameters`, where the record has it.
fn write_at_path(field: &SchemaField, json: &mut Value, value: Option<&ParameterValue>) {
    let parent = match field.path.as_slice() {
        [first, _, ..] => json.get(first),
        _ => Some(&*json),
    };
    if parent.is_some_and(Value::is_object) {
        field.write(json, value, EmptyObjects::Keep);
    }
}

/// `structure` `thickness` removes the Assembly, `assembly` thickness and Building Material;
/// it is no field of the record itself.
fn write_structure(_field: &SchemaField, json: &mut Value, value: Option<&ParameterValue>) {
    match value {
        Some(ParameterValue::Text(structure)) if structure == "thickness" => {
            remove(json, &["assemblyRef"]);
        }
        Some(ParameterValue::Text(structure)) if structure == "assembly" => {
            remove(json, &["thickness", "materialRef"]);
        }
        _ => {}
    }
}

/// A thickness removes the Assembly.
fn write_thickness(field: &SchemaField, json: &mut Value, value: Option<&ParameterValue>) {
    remove(json, &["assemblyRef"]);
    write_at_path(field, json, value);
}

/// An Assembly removes thickness and Building Material.
fn write_assembly(field: &SchemaField, json: &mut Value, value: Option<&ParameterValue>) {
    remove(json, &["thickness", "materialRef"]);
    write_at_path(field, json, value);
}

/// Removes the fields `keys` of `parameters` of the record `json`.
fn remove(json: &mut Value, keys: &[&str]) {
    if let Some(parameters) = json.get_mut("parameters").and_then(Value::as_object_mut) {
        for key in keys {
            parameters.shift_remove(*key);
        }
    }
}
