//! Felder der Wand als Tabelle (#263): one entry per field of the wall, in the order of its
//! parameter list, with its definition and bounds, the path of its value in the record, its
//! standard value while the record does not name it and the value of a new wall (a
//! [`SchemaField`]), and how it is read and written where that is more than at its path.
//!
//! The parameter list, reading, writing, the check of a setting and the standard values of a
//! new wall go through the table, and validation takes the bounds from it, so a new field of
//! the wall is one entry here and its getter in the typed wall parameters (ADR 0004).

use serde_json::Value;

use super::super::thickness::thickness;
use crate::ProjectSnapshot;
use crate::cad_attribute_table::pen;
use crate::cad_attributes::{CadAttributeKind, wall_layer};
use crate::derivation::{DEFAULT_CUT_CONTOUR_PEN, ReferenceSide};
use crate::general_material::general_material;
use crate::hatch_orientation::{HATCH_ORIENTATION, HatchOrientation};
use crate::line_types::{LineTypeKind, derive_line_types};
use crate::numerical_interpretation::{
    json_number, resolved_wall_height, round_coordinate, wall_base_offset, wall_top_storey,
};
use crate::object_parameters::{
    ParameterBound, ParameterCondition, ParameterDefinition, ParameterGroup, ParameterKind,
    ParameterOption, ParameterSetting, ParameterValue, json_value,
};
use crate::parameter_schema::{EmptyObjects, InitialValue, ParameterSchema, SchemaField};
use crate::side_surfaces::{
    ALL_SIDES, SEPARATE_SIDES, separate_sides, side_of_key, side_surface_parameters,
    write_separate_sides, write_side_surface,
};
use crate::storey_move::BASE_STOREY;

/// Height of a new wall without Werkzeug-Voreinstellungen (metres).
const STANDARD_WALL_HEIGHT: f64 = 2.8;

/// Thickness of a new wall without Werkzeug-Voreinstellungen, and of one whose preset
/// Assembly the project lacks (metres).
const STANDARD_WALL_THICKNESS: f64 = 0.24;

/// Key of the wall's choice between direct thickness and Assembly. It is no field of the
/// record: a wall with `parameters.assemblyRef` has `assembly`, every other `thickness`.
pub(super) const STRUCTURE: &str = "structure";

/// Key of the offset of the wall's underside from its Base Storey, `parameters.baseOffset`.
const BASE_OFFSET: &str = "baseOffset";

/// Key of the wall's Top Storey Reference. It lives in `references`, not `parameters`.
const TOP_STOREY: &str = "topStorey";

/// Key of the offset of the wall's top from its Top Storey, `parameters.topOffset`.
const TOP_OFFSET: &str = "topOffset";

/// Key of the pen of the wall's contour, `parameters.cutContourPen`: pen 1 without one.
pub(super) const CUT_CONTOUR_PEN: &str = "cutContourPen";

/// Key of the Line Type of the wall's contour, `parameters.cutContourLineTypeRef`: solid
/// without one.
pub(super) const CUT_CONTOUR_LINE_TYPE_REF: &str = "cutContourLineTypeRef";

/// Key of the pen of every boundary between two layers of the wall, `parameters.boundaryPen`
/// (#180): those of its Assembly without one.
const BOUNDARY_PEN: &str = "boundaryPen";

/// Key of the wall's arc angle, which lives in `placement`, not in `parameters`: 0 for a
/// straight wall, also without the field, which a value of 0 removes.
const ARC_ANGLE: &str = "arcAngle";

/// The magnitude of an arc angle stays below a full circle (degrees).
const FULL_CIRCLE: f64 = 360.0;

/// How a field of the wall is read from the record `json`.
type Read = fn(&SchemaField, &ProjectSnapshot, &Value) -> Option<ParameterValue>;

/// How the value of a field of the wall is written into the record `json` of a wall whose
/// height before the change was `height` (the last argument); `None` removes it.
type Write = fn(&SchemaField, &mut Value, Option<&ParameterValue>, Option<f64>);

/// One field of the wall, an entry of the table.
pub(super) struct WallField {
    /// The definition with its bounds, the path of the value, the standard value while the
    /// record does not name it and the value of a new wall.
    field: SchemaField,
    /// At its path, else its standard value, unless the field says otherwise.
    read: Read,
    /// At its path, unless the field says otherwise.
    write: Write,
    /// Whether the value stands in the record at its path; not for a choice of the dialog
    /// that follows from other fields, e.g. `structure`.
    in_record: bool,
}

impl WallField {
    fn new(field: SchemaField) -> Self {
        Self {
            field,
            read: read_at_path,
            write: write_at_path,
            in_record: true,
        }
    }

    /// The field is no field of the record: its value follows from others.
    fn not_in_record(self) -> Self {
        Self {
            in_record: false,
            ..self
        }
    }

    fn read_by(self, read: Read) -> Self {
        Self { read, ..self }
    }

    fn written_by(self, write: Write) -> Self {
        Self { write, ..self }
    }

    /// Writing the standard value removes the field, which then reads as it, e.g. an upright
    /// wall without `parameters.inclination`.
    fn omitting_standard(self) -> Self {
        self.written_by(omit_standard)
    }

    /// The value of the field in the record `json`, `None` for none.
    pub(super) fn read(&self, snapshot: &ProjectSnapshot, json: &Value) -> Option<ParameterValue> {
        (self.read)(&self.field, snapshot, json)
    }

    /// Writes `value` into the record `json` of a wall whose height before the change was
    /// `height`.
    pub(super) fn write(
        &self,
        json: &mut Value,
        value: Option<&ParameterValue>,
        height: Option<f64>,
    ) {
        (self.write)(&self.field, json, value, height);
    }
}

/// The fields of the wall as a parameter schema (#263), in the order of its parameter list:
/// the definition, the path, the standard value and the value of a new wall of each.
/// Reading and writing a wall go through its [`ComponentModule`](crate::ComponentModule),
/// which also knows the fields that are no field of the record, e.g. `structure`.
pub fn wall_fields() -> ParameterSchema {
    ParameterSchema::new(
        "a wall",
        fields().into_iter().map(|field| field.field).collect(),
    )
    .with_empty_objects(EmptyObjects::Keep)
}

/// The field `key` of the wall.
pub(super) fn field(key: &str) -> Option<WallField> {
    fields()
        .into_iter()
        .find(|field| field.field.definition.key == key)
}

/// Where the value of the wall parameter `key` stands in the record, with dots, e.g.
/// `references.topStorey`; `None` for `structure` and „Seiten einzeln“, which are no field of
/// the record, and for a key that is no field of the wall.
pub(super) fn record_path(key: &str) -> Option<String> {
    field(key)
        .filter(|field| field.in_record)
        .map(|field| field.field.path.join("."))
}

/// The parameters of the wall, in the order of the dialog, with the group „Oberflächen“
/// last.
pub(super) fn parameter_list() -> Vec<ParameterDefinition> {
    wall_fields().parameter_list()
}

/// The standard value of each parameter of the wall in `snapshot`, in the order of its list,
/// `None` for none: the height 2.80 m, the thickness 0.24 m without Building Material and
/// Assembly, Reference Side centre, straight, upright, without offset and Top Storey, on the
/// Layer „Wand“ of the project, else its first.
pub(super) fn standard_values(snapshot: &ProjectSnapshot) -> Vec<ParameterSetting> {
    wall_fields().initial_values(snapshot)
}

/// The value of the wall parameter `key` in the record `json`, `None` for none and for a key
/// that is no field of the wall.
pub(super) fn value_of(
    snapshot: &ProjectSnapshot,
    key: &str,
    json: &Value,
) -> Option<ParameterValue> {
    field(key)?.read(snapshot, json)
}

/// Writes `setting` into the record `json`, a wall's whose height before the change was
/// `height`; a key that is no field of the wall is passed over.
pub(super) fn write(json: &mut Value, setting: &ParameterSetting, height: Option<f64>) {
    if let Some(field) = field(&setting.key) {
        field.write(json, setting.value.as_ref(), height);
    }
}

/// The height of the wall, greater than zero.
pub(crate) fn height() -> ParameterDefinition {
    ParameterDefinition {
        min: Some(ParameterBound {
            value: 0.0,
            inclusive: false,
        }),
        ..ParameterDefinition::new(
            "height",
            "Höhe",
            ParameterGroup::Geometry,
            ParameterKind::Length,
        )
    }
}

/// The boundary of the Reference Side `layer`, from 1; its upper bound is the number of
/// layers of the wall's Assembly − 1.
pub(crate) fn reference_layer_boundary() -> ParameterDefinition {
    ParameterDefinition {
        min: Some(ParameterBound {
            value: 1.0,
            inclusive: true,
        }),
        ..ParameterDefinition::new(
            "referenceLayerBoundary",
            "Schichtgrenze",
            ParameterGroup::Geometry,
            ParameterKind::Integer,
        )
    }
}

/// The offset of the Reference Side `free` from the left face, from 0; its upper bound is
/// the total thickness of the wall.
pub(crate) fn reference_offset() -> ParameterDefinition {
    ParameterDefinition {
        min: Some(ParameterBound {
            value: 0.0,
            inclusive: true,
        }),
        ..ParameterDefinition::new(
            "referenceOffset",
            "Abstand ab links",
            ParameterGroup::Geometry,
            ParameterKind::Length,
        )
    }
}

/// The arc angle, its magnitude below a full circle.
pub(crate) fn arc_angle() -> ParameterDefinition {
    ParameterDefinition {
        min: Some(ParameterBound {
            value: -FULL_CIRCLE,
            inclusive: false,
        }),
        max: Some(ParameterBound {
            value: FULL_CIRCLE,
            inclusive: false,
        }),
        ..ParameterDefinition::new(
            ARC_ANGLE,
            "Bogenwinkel",
            ParameterGroup::Geometry,
            ParameterKind::Angle,
        )
    }
}

/// The inclination in degrees from the vertical, its amount below 90.
pub(crate) fn inclination() -> ParameterDefinition {
    ParameterDefinition {
        min: Some(ParameterBound {
            value: -90.0,
            inclusive: false,
        }),
        max: Some(ParameterBound {
            value: 90.0,
            inclusive: false,
        }),
        ..ParameterDefinition::new(
            "inclination",
            "Neigung",
            ParameterGroup::Geometry,
            ParameterKind::Angle,
        )
    }
}

/// The fields of the wall, in the order of the dialog, with the group „Oberflächen“ last.
fn fields() -> Vec<WallField> {
    let only_with_value = |key: &str, value: &str| {
        Some(ParameterCondition {
            key: key.to_string(),
            values: vec![Some(text(value))],
            negated: false,
        })
    };
    // Without a Top Storey the wall has a height of its own, with one an offset at the top.
    let unbound = |negated| {
        Some(ParameterCondition {
            key: TOP_STOREY.to_string(),
            values: vec![None],
            negated,
        })
    };
    let only_with = |value: &str| only_with_value(STRUCTURE, value);
    let parameter = ParameterDefinition::new;
    let entry = |definition: ParameterDefinition, path: &str| {
        WallField::new(SchemaField::new(definition).at(path))
    };
    let zero = ParameterValue::Number(0.0);
    let center = text(ReferenceSide::Center.key());
    let global = text(HatchOrientation::Global.key());
    let mut fields = vec![
        // With a Top Storey, the one resolved from it.
        WallField::new(
            SchemaField::new(ParameterDefinition {
                condition: unbound(false),
                ..height()
            })
            .at("parameters.height")
            .initial(InitialValue::Value(ParameterValue::Number(
                STANDARD_WALL_HEIGHT,
            ))),
        )
        .read_by(read_height),
        // Written with the axis, by `move_reference_lines` (see `parameters.rs`).
        WallField::new(
            SchemaField::new(parameter(
                "referenceSide",
                "Bezugsseite",
                ParameterGroup::Geometry,
                ParameterKind::Choice(vec![
                    ParameterOption::new("left", "Links"),
                    ParameterOption::new("center", "Mitte"),
                    ParameterOption::new("right", "Rechts"),
                    ParameterOption::new("layer", "Schicht"),
                    ParameterOption::new("free", "Frei"),
                ]),
            ))
            .at("parameters.referenceSide")
            .standard(center.clone())
            .initial(InitialValue::Value(center)),
        )
        .written_by(written_with_axis),
        entry(
            ParameterDefinition {
                condition: only_with_value("referenceSide", "layer"),
                ..reference_layer_boundary()
            },
            "parameters.referenceLayerBoundary",
        )
        .written_by(written_with_axis),
        entry(
            ParameterDefinition {
                condition: only_with_value("referenceSide", "free"),
                ..reference_offset()
            },
            "parameters.referenceOffset",
        )
        .written_by(written_with_axis),
        // 0 is a straight wall, like a missing field.
        WallField::new(
            SchemaField::new(arc_angle())
                .at("placement.arcAngle")
                .standard(zero.clone())
                .initial(InitialValue::Value(zero.clone())),
        )
        .omitting_standard(),
        // 0 is an upright wall, like a missing field.
        WallField::new(
            SchemaField::new(inclination())
                .at("parameters.inclination")
                .standard(zero.clone())
                .initial(InitialValue::Value(zero.clone())),
        )
        .omitting_standard(),
        // The wall goes along to a new Base Storey, offset and Top Storey included; written
        // with the settings, not through this table (`parameters.rs`, #324).
        entry(
            parameter(
                BASE_STOREY,
                "Bezugsgeschoss",
                ParameterGroup::Storeys,
                ParameterKind::Storey,
            ),
            "references.baseStorey",
        )
        .written_by(written_with_axis),
        WallField::new(
            SchemaField::new(parameter(
                BASE_OFFSET,
                "Versatz",
                ParameterGroup::Storeys,
                ParameterKind::Length,
            ))
            .at("parameters.baseOffset")
            .standard(zero.clone())
            .initial(InitialValue::Value(zero)),
        )
        .written_by(write_base_offset),
        entry(
            ParameterDefinition {
                optional: true,
                ..parameter(
                    TOP_STOREY,
                    "Oberes Geschoss",
                    ParameterGroup::Storeys,
                    ParameterKind::Storey,
                )
            },
            "references.topStorey",
        )
        .written_by(write_top_storey),
        // None is 0, as in the record.
        entry(
            ParameterDefinition {
                optional: true,
                condition: unbound(true),
                ..parameter(
                    TOP_OFFSET,
                    "Versatz oben",
                    ParameterGroup::Storeys,
                    ParameterKind::Length,
                )
            },
            "parameters.topOffset",
        )
        .read_by(read_top_offset),
        // No field of the record (see `STRUCTURE`).
        WallField::new(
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
        .read_by(read_structure)
        .written_by(write_structure)
        .not_in_record(),
        WallField::new(
            SchemaField::new(ParameterDefinition {
                condition: only_with("thickness"),
                ..thickness()
            })
            .at("parameters.thickness")
            .initial(InitialValue::Value(ParameterValue::Number(
                STANDARD_WALL_THICKNESS,
            ))),
        )
        .written_by(write_thickness),
        WallField::new(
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
                first_wall_material(snapshot).map(ParameterValue::Text)
            })),
        ),
        entry(
            ParameterDefinition {
                condition: only_with("assembly"),
                use_with: Some("wall".to_string()),
                ..parameter(
                    "assemblyRef",
                    "Aufbau",
                    ParameterGroup::Structure,
                    ParameterKind::CadAttribute(CadAttributeKind::Assembly),
                )
            },
            "parameters.assemblyRef",
        )
        .written_by(write_assembly),
        WallField::new(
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
        // #182: global without the field. Only with thickness: with an Assembly each layer has
        // its own (#195, correction of 23.10.2026).
        WallField::new(
            SchemaField::new(ParameterDefinition {
                condition: only_with("thickness"),
                ..parameter(
                    HATCH_ORIENTATION,
                    "Ausrichtung der Schnittschraffur",
                    ParameterGroup::Display,
                    ParameterKind::Choice(
                        HatchOrientation::ALL
                            .map(|orientation| {
                                ParameterOption::new(orientation.key(), orientation.label())
                            })
                            .to_vec(),
                    ),
                )
            })
            .at("parameters.hatchOrientation")
            .standard(global.clone())
            .initial(InitialValue::Value(global)),
        )
        .read_by(read_hatch_orientation)
        .omitting_standard(),
        // Pen and Line Type of the contour, also of the view lines (#178). None is pen 1
        // and solid, as in the record.
        WallField::new(
            SchemaField::new(display(pen(CUT_CONTOUR_PEN, "Konturstift")))
                .at("parameters.cutContourPen")
                .standard(contour_pen())
                .initial(InitialValue::Value(contour_pen())),
        ),
        WallField::new(
            SchemaField::new(display(parameter(
                CUT_CONTOUR_LINE_TYPE_REF,
                "Linientyp der Kontur",
                ParameterGroup::Display,
                ParameterKind::CadAttribute(CadAttributeKind::LineType),
            )))
            .at("parameters.cutContourLineTypeRef")
            .initial(InitialValue::FromProject(|snapshot, _| {
                first_solid_line_type(snapshot).map(ParameterValue::Text)
            })),
        ),
        // Pen and Line Type of every boundary between two layers (#180). None takes those of
        // each layer of the Assembly.
        entry(
            display(pen(BOUNDARY_PEN, "Stift der Schichtlinien")),
            "parameters.boundaryPen",
        ),
        entry(
            display(parameter(
                "boundaryLineTypeRef",
                "Linientyp der Schichtlinien",
                ParameterGroup::Display,
                ParameterKind::CadAttribute(CadAttributeKind::LineType),
            )),
            "parameters.boundaryLineTypeRef",
        ),
    ];
    fields.extend(side_surface_parameters().into_iter().map(surface_field));
    fields
}

/// An optional field of the group „Darstellung“.
fn display(definition: ParameterDefinition) -> ParameterDefinition {
    ParameterDefinition {
        group: ParameterGroup::Display,
        optional: true,
        ..definition
    }
}

/// The field of `definition` of the group „Oberflächen“ (see `side_surfaces.rs`): the
/// Surface of all sides, the switch „Seiten einzeln“, which is no field of the record and
/// off for a new wall, or the Surface of a side in `parameters.sideSurfaces`.
fn surface_field(definition: ParameterDefinition) -> WallField {
    let key = definition.key.clone();
    let field = SchemaField::new(definition);
    if key == ALL_SIDES {
        WallField::new(field.at(&format!("parameters.{ALL_SIDES}")))
    } else if key == SEPARATE_SIDES {
        WallField::new(field.initial(InitialValue::Value(ParameterValue::Switch(false))))
            .read_by(|_, _, json| Some(ParameterValue::Switch(separate_sides(json))))
            .written_by(write_separate)
            .not_in_record()
    } else {
        WallField::new(field.at(&format!("parameters.{key}"))).written_by(write_side)
    }
}

fn text(text: &str) -> ParameterValue {
    ParameterValue::Text(text.to_string())
}

/// Pen 1, the pen of a contour without `parameters.cutContourPen`.
fn contour_pen() -> ParameterValue {
    ParameterValue::Number(f64::from(DEFAULT_CUT_CONTOUR_PEN))
}

/// The Building Material „Allgemein“ of the project if it may be used with walls (#214),
/// else the first one, in the order of its file, that may (#210); `None` without one.
fn first_wall_material(snapshot: &ProjectSnapshot) -> Option<String> {
    general_material(snapshot).or_else(|| first_material_for_walls(snapshot))
}

fn first_material_for_walls(snapshot: &ProjectSnapshot) -> Option<String> {
    snapshot
        .cad_attributes()
        .iter()
        .find(|entry| {
            entry.kind() == CadAttributeKind::BuildingMaterial && entry.is_used_with("wall")
        })
        .map(|entry| entry.id().to_string())
}

/// The first solid Line Type of the project, in the order of its file (#210); `None` without
/// one, which draws solid as well.
fn first_solid_line_type(snapshot: &ProjectSnapshot) -> Option<String> {
    derive_line_types(snapshot)
        .into_iter()
        .find(|line_type| line_type.kind() == LineTypeKind::Solid)
        .map(|line_type| line_type.id().to_string())
}

fn read_at_path(
    field: &SchemaField,
    _snapshot: &ProjectSnapshot,
    json: &Value,
) -> Option<ParameterValue> {
    field.read(json)
}

/// The height of a wall with Top Storey is the one resolved from it.
fn read_height(
    field: &SchemaField,
    snapshot: &ProjectSnapshot,
    json: &Value,
) -> Option<ParameterValue> {
    if wall_top_storey(json).is_some() {
        return resolved_wall_height(snapshot, json).map(ParameterValue::Number);
    }
    field.read(json)
}

/// A missing `topOffset` of a wall with Top Storey is 0.
fn read_top_offset(
    field: &SchemaField,
    _snapshot: &ProjectSnapshot,
    json: &Value,
) -> Option<ParameterValue> {
    field
        .read(json)
        .or_else(|| wall_top_storey(json).map(|_| ParameterValue::Number(0.0)))
}

fn read_structure(
    _field: &SchemaField,
    _snapshot: &ProjectSnapshot,
    json: &Value,
) -> Option<ParameterValue> {
    let structure = if has_assembly(json) {
        "assembly"
    } else {
        "thickness"
    };
    Some(text(structure))
}

/// At a wall with Assembly a field counts for nothing, its layers have their own (#195):
/// the standard, ready for a switch to thickness.
fn read_hatch_orientation(
    field: &SchemaField,
    _snapshot: &ProjectSnapshot,
    json: &Value,
) -> Option<ParameterValue> {
    if has_assembly(json) {
        return field.standard.clone();
    }
    field.read(json)
}

fn has_assembly(json: &Value) -> bool {
    json.pointer("/parameters/assemblyRef").is_some()
}

/// Only into the object the field lives in, e.g. `parameters`, where the record has it.
fn write_at_path(
    field: &SchemaField,
    json: &mut Value,
    value: Option<&ParameterValue>,
    _height: Option<f64>,
) {
    let parent = match field.path.as_slice() {
        [first, _, ..] => json.get(first),
        _ => Some(&*json),
    };
    if parent.is_some_and(Value::is_object) {
        field.write(json, value, EmptyObjects::Keep);
    }
}

/// The standard value, like a missing field: the field goes.
fn omit_standard(
    field: &SchemaField,
    json: &mut Value,
    value: Option<&ParameterValue>,
    _height: Option<f64>,
) {
    let value = value.filter(|value| Some(*value) != field.standard.as_ref());
    write_at_path(field, json, value, None);
}

/// The Reference Side, its layer boundary and its offset are written with the axis, by
/// `move_reference_lines` (see `parameters.rs`).
fn written_with_axis(
    _field: &SchemaField,
    _json: &mut Value,
    _value: Option<&ParameterValue>,
    _height: Option<f64>,
) {
}

/// A new `baseOffset` moves the z of the axis by its difference to the old one.
fn write_base_offset(
    field: &SchemaField,
    json: &mut Value,
    value: Option<&ParameterValue>,
    _height: Option<f64>,
) {
    if let (Some(ParameterValue::Number(offset)), Some(before)) = (value, wall_base_offset(json)) {
        move_axis_up(json, offset - before);
    }
    write_at_path(field, json, value, None);
}

/// A Top Storey removes the height and adds a `topOffset` of 0 where there is none; none
/// removes the `topOffset` and gives a wall without height the one it had (`height`).
fn write_top_storey(
    field: &SchemaField,
    json: &mut Value,
    value: Option<&ParameterValue>,
    height: Option<f64>,
) {
    write_at_path(field, json, value, None);
    let Some(parameters) = json.get_mut("parameters").and_then(Value::as_object_mut) else {
        return;
    };
    if value.is_some() {
        parameters.shift_remove("height");
        if !parameters.contains_key(TOP_OFFSET) {
            parameters.insert(TOP_OFFSET.to_string(), Value::from(0.0));
        }
    } else {
        parameters.shift_remove(TOP_OFFSET);
        if let (false, Some(height)) = (parameters.contains_key("height"), height) {
            parameters.insert("height".to_string(), json_number(height));
        }
    }
}

/// `structure` `thickness` removes the Assembly, `assembly` thickness and Building Material;
/// it is no field of the record itself.
fn write_structure(
    _field: &SchemaField,
    json: &mut Value,
    value: Option<&ParameterValue>,
    _height: Option<f64>,
) {
    match value {
        Some(ParameterValue::Text(structure)) if structure == "thickness" => {
            remove_assembly(json);
        }
        Some(ParameterValue::Text(structure)) if structure == "assembly" => {
            remove_thickness(json);
        }
        _ => {}
    }
}

/// A thickness removes the Assembly.
fn write_thickness(
    field: &SchemaField,
    json: &mut Value,
    value: Option<&ParameterValue>,
    _height: Option<f64>,
) {
    remove_assembly(json);
    write_at_path(field, json, value, None);
}

/// An Assembly removes thickness and Building Material.
fn write_assembly(
    field: &SchemaField,
    json: &mut Value,
    value: Option<&ParameterValue>,
    _height: Option<f64>,
) {
    remove_thickness(json);
    write_at_path(field, json, value, None);
}

fn remove_assembly(json: &mut Value) {
    if let Some(parameters) = json.get_mut("parameters").and_then(Value::as_object_mut) {
        parameters.shift_remove("assemblyRef");
    }
}

fn remove_thickness(json: &mut Value) {
    if let Some(parameters) = json.get_mut("parameters").and_then(Value::as_object_mut) {
        parameters.shift_remove("thickness");
        parameters.shift_remove("materialRef");
        // The layers of the Assembly have their own (#195).
        parameters.shift_remove(HATCH_ORIENTATION);
    }
}

/// „Seiten einzeln“ on removes the Surface of all sides, off the sides (#196).
fn write_separate(
    _field: &SchemaField,
    json: &mut Value,
    value: Option<&ParameterValue>,
    _height: Option<f64>,
) {
    if let (Some(parameters), Some(ParameterValue::Switch(separate))) = (
        json.get_mut("parameters").and_then(Value::as_object_mut),
        value,
    ) {
        write_separate_sides(parameters, *separate);
    }
}

/// The Surface of a side (`sideSurfaces.<side>`) goes into the object
/// `parameters.sideSurfaces`, in the order of the sides (see `side_surfaces.rs`).
fn write_side(
    field: &SchemaField,
    json: &mut Value,
    value: Option<&ParameterValue>,
    _height: Option<f64>,
) {
    let Some(side) = side_of_key(&field.definition.key) else {
        return;
    };
    let value = value.map(|value| json_value(value, &field.definition.kind));
    if let Some(parameters) = json.get_mut("parameters").and_then(Value::as_object_mut) {
        write_side_surface(parameters, side, value);
    }
}

/// Moves every point of the axis of the wall `json` up by `difference`, rounded to 1e-9 m.
fn move_axis_up(json: &mut Value, difference: f64) {
    let Some(axis) = json
        .get_mut("placement")
        .and_then(|placement| placement.get_mut("axis"))
        .and_then(Value::as_array_mut)
    else {
        return;
    };
    for z in axis.iter_mut().filter_map(|point| point.get_mut(2)) {
        if let Some(before) = z.as_f64() {
            *z = json_number(round_coordinate(before + difference));
        }
    }
}
