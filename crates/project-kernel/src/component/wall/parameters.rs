//! The parameter list of the wall and „Einstellungen ändern“ of walls: where each value
//! lives in the record, how it is read and written, and the standard values of a new wall
//! (moved from `object_parameters.rs` in #261; one table of fields in #263).

use serde_json::{Map, Value};

use super::Wall;
use crate::cad_attributes::{CadAttributeKind, wall_layer};
use crate::connection::RecordEdits;
use crate::derivation::{DEFAULT_CUT_CONTOUR_PEN, ReferenceSide, WallLayer, wall_layers};
use crate::general_material::general_material;
use crate::hatch_orientation::{HATCH_ORIENTATION, HatchOrientation};
use crate::line_types::{LineTypeKind, derive_line_types};
use crate::numerical_interpretation::{
    json_number, reference_side, resolved_wall_height, round_coordinate, wall_base_offset,
    wall_top_storey,
};
use crate::object_parameters::{
    ParameterBound, ParameterCondition, ParameterDefinition, ParameterGroup, ParameterKind,
    ParameterOption, ParameterSetting, ParameterValue, check_condition, check_setting, component,
    json_value, values_of,
};
use crate::reference_side_switch::move_reference_lines;
use crate::side_surfaces::{
    SEPARATE_SIDES, separate_sides, side_of_key, side_surface_field, side_surface_parameters,
    write_separate_sides, write_side_surface,
};
use crate::{ChangedRecord, ProjectKernelError, ProjectSnapshot};

/// The standard value of each parameter of the wall in `snapshot`, in the order of its list,
/// `None` for none: the height 2.80 m, the thickness 0.24 m without Building Material and
/// Assembly, Reference Side centre, straight, upright, without offset and Top Storey, on the
/// Layer „Wand“ of the project, else its first.
pub(super) fn standard_values(snapshot: &ProjectSnapshot) -> Option<Vec<ParameterSetting>> {
    let list = parameter_list();
    let text = |text: &str| Some(ParameterValue::Text(text.to_string()));
    Some(
        list.into_iter()
            .map(|parameter| {
                let value = match parameter.key.as_str() {
                    "height" => Some(ParameterValue::Number(STANDARD_WALL_HEIGHT)),
                    "thickness" => Some(ParameterValue::Number(STANDARD_WALL_THICKNESS)),
                    ARC_ANGLE | "inclination" | BASE_OFFSET => Some(ParameterValue::Number(0.0)),
                    "referenceSide" => text(ReferenceSide::Center.key()),
                    STRUCTURE => text("thickness"),
                    "layerRef" => wall_layer(snapshot).map(ParameterValue::Text),
                    "materialRef" => first_wall_material(snapshot).map(ParameterValue::Text),
                    CUT_CONTOUR_PEN => {
                        Some(ParameterValue::Number(f64::from(DEFAULT_CUT_CONTOUR_PEN)))
                    }
                    CUT_CONTOUR_LINE_TYPE_REF => {
                        first_solid_line_type(snapshot).map(ParameterValue::Text)
                    }
                    HATCH_ORIENTATION => text(HatchOrientation::Global.key()),
                    SEPARATE_SIDES => Some(ParameterValue::Switch(false)),
                    _ => None,
                };
                ParameterSetting {
                    key: parameter.key,
                    value,
                }
            })
            .collect(),
    )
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

/// Height of a new wall without Werkzeug-Voreinstellungen (metres).
const STANDARD_WALL_HEIGHT: f64 = 2.8;

/// Thickness of a new wall without Werkzeug-Voreinstellungen, and of one whose preset
/// Assembly the project lacks (metres).
const STANDARD_WALL_THICKNESS: f64 = 0.24;

/// Key of the wall's choice between direct thickness and Assembly. It is no field of the
/// record: a wall with `parameters.assemblyRef` has `assembly`, every other `thickness`.
const STRUCTURE: &str = "structure";

/// The keys that together give where the reference line lies.
const REFERENCE_LINE: [&str; 3] = ["referenceSide", "referenceLayerBoundary", "referenceOffset"];

/// Key of the offset of the wall's underside from its Base Storey, `parameters.baseOffset`.
const BASE_OFFSET: &str = "baseOffset";

/// Key of the wall's Top Storey Reference. It lives in `references`, not `parameters`.
const TOP_STOREY: &str = "topStorey";

/// Key of the offset of the wall's top from its Top Storey, `parameters.topOffset`.
const TOP_OFFSET: &str = "topOffset";

/// Key of the pen of the wall's contour, `parameters.cutContourPen`: pen 1 without one.
const CUT_CONTOUR_PEN: &str = "cutContourPen";

/// Key of the Line Type of the wall's contour, `parameters.cutContourLineTypeRef`: solid
/// without one.
const CUT_CONTOUR_LINE_TYPE_REF: &str = "cutContourLineTypeRef";

/// Key of the pen of every boundary between two layers of the wall, `parameters.boundaryPen`
/// (#180): those of its Assembly without one.
const BOUNDARY_PEN: &str = "boundaryPen";

/// Key of the wall's arc angle, which lives in `placement`, not in `parameters`: 0 for a
/// straight wall, also without the field, which a value of 0 removes.
const ARC_ANGLE: &str = "arcAngle";

/// The magnitude of an arc angle stays below a full circle (degrees).
const FULL_CIRCLE: f64 = 360.0;

/// The parameters of the wall, in the order of the dialog, with the group „Oberflächen“
/// last.
pub(super) fn parameter_list() -> Vec<ParameterDefinition> {
    let mut list = wall_parameters();
    list.extend(side_surface_parameters());
    list
}

/// The parameters of the wall, in the order of the dialog.
fn wall_parameters() -> Vec<ParameterDefinition> {
    let positive = Some(ParameterBound {
        value: 0.0,
        inclusive: false,
    });
    let only_with_value = |key: &str, value: &str| {
        Some(ParameterCondition {
            key: key.to_string(),
            values: vec![Some(ParameterValue::Text(value.to_string()))],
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
    let from_zero = Some(ParameterBound {
        value: 0.0,
        inclusive: true,
    });
    let parameter = |key: &str, label: &str, group, kind| ParameterDefinition {
        key: key.to_string(),
        label: label.to_string(),
        group,
        kind,
        optional: false,
        min: None,
        max: None,
        condition: None,
        use_with: None,
        grid: None,
    };
    vec![
        ParameterDefinition {
            min: positive,
            condition: unbound(false),
            ..parameter(
                "height",
                "Höhe",
                ParameterGroup::Geometry,
                ParameterKind::Length,
            )
        },
        parameter(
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
        ),
        ParameterDefinition {
            min: Some(ParameterBound {
                value: 1.0,
                inclusive: true,
            }),
            condition: only_with_value("referenceSide", "layer"),
            ..parameter(
                "referenceLayerBoundary",
                "Schichtgrenze",
                ParameterGroup::Geometry,
                ParameterKind::Integer,
            )
        },
        ParameterDefinition {
            min: from_zero,
            condition: only_with_value("referenceSide", "free"),
            ..parameter(
                "referenceOffset",
                "Abstand ab links",
                ParameterGroup::Geometry,
                ParameterKind::Length,
            )
        },
        ParameterDefinition {
            min: Some(ParameterBound {
                value: -FULL_CIRCLE,
                inclusive: false,
            }),
            max: Some(ParameterBound {
                value: FULL_CIRCLE,
                inclusive: false,
            }),
            ..parameter(
                ARC_ANGLE,
                "Bogenwinkel",
                ParameterGroup::Geometry,
                ParameterKind::Angle,
            )
        },
        ParameterDefinition {
            min: Some(ParameterBound {
                value: -90.0,
                inclusive: false,
            }),
            max: Some(ParameterBound {
                value: 90.0,
                inclusive: false,
            }),
            ..parameter(
                "inclination",
                "Neigung",
                ParameterGroup::Geometry,
                ParameterKind::Angle,
            )
        },
        parameter(
            BASE_OFFSET,
            "Versatz",
            ParameterGroup::Storeys,
            ParameterKind::Length,
        ),
        ParameterDefinition {
            optional: true,
            ..parameter(
                TOP_STOREY,
                "Oberes Geschoss",
                ParameterGroup::Storeys,
                ParameterKind::Storey,
            )
        },
        // None is 0, as in the record.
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
        parameter(
            STRUCTURE,
            "Dicke oder Aufbau",
            ParameterGroup::Structure,
            ParameterKind::Choice(vec![
                ParameterOption::new("thickness", "Dicke"),
                ParameterOption::new("assembly", "Aufbau"),
            ]),
        ),
        ParameterDefinition {
            min: positive,
            condition: only_with("thickness"),
            ..parameter(
                "thickness",
                "Dicke",
                ParameterGroup::Structure,
                ParameterKind::Length,
            )
        },
        ParameterDefinition {
            optional: true,
            condition: only_with("thickness"),
            ..parameter(
                "materialRef",
                "Baustoff",
                ParameterGroup::Structure,
                ParameterKind::CadAttribute(CadAttributeKind::BuildingMaterial),
            )
        },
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
        parameter(
            "layerRef",
            "Layer",
            ParameterGroup::Display,
            ParameterKind::CadAttribute(CadAttributeKind::Layer),
        ),
        // #182: global without the field. Only with thickness: with an Assembly each layer has
        // its own (#195, correction of 23.10.2026).
        ParameterDefinition {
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
        },
        // Pen and Line Type of the contour, also of the view lines (#178). None is pen 1
        // and solid, as in the record.
        ParameterDefinition {
            optional: true,
            min: Some(ParameterBound {
                value: 1.0,
                inclusive: true,
            }),
            max: Some(ParameterBound {
                value: 255.0,
                inclusive: true,
            }),
            ..parameter(
                CUT_CONTOUR_PEN,
                "Konturstift",
                ParameterGroup::Display,
                ParameterKind::Pen,
            )
        },
        ParameterDefinition {
            optional: true,
            ..parameter(
                CUT_CONTOUR_LINE_TYPE_REF,
                "Linientyp der Kontur",
                ParameterGroup::Display,
                ParameterKind::CadAttribute(CadAttributeKind::LineType),
            )
        },
        // Pen and Line Type of every boundary between two layers (#180). None takes those of
        // each layer of the Assembly.
        ParameterDefinition {
            optional: true,
            min: Some(ParameterBound {
                value: 1.0,
                inclusive: true,
            }),
            max: Some(ParameterBound {
                value: 255.0,
                inclusive: true,
            }),
            ..parameter(
                BOUNDARY_PEN,
                "Stift der Schichtlinien",
                ParameterGroup::Display,
                ParameterKind::Pen,
            )
        },
        ParameterDefinition {
            optional: true,
            ..parameter(
                "boundaryLineTypeRef",
                "Linientyp der Schichtlinien",
                ParameterGroup::Display,
                ParameterKind::CadAttribute(CadAttributeKind::LineType),
            )
        },
    ]
}

/// The value of the wall parameter `key` in the record `json`. A missing `baseOffset` is 0,
/// and so is a missing `topOffset` of a wall with Top Storey; the height of such a wall is
/// the one resolved from its Top Storey. A missing `cutContourPen` is pen 1. A side's
/// Surface stands in `parameters.sideSurfaces`; „Seiten einzeln“ is on while one does (#196).
pub(super) fn value_of(
    snapshot: &ProjectSnapshot,
    key: &str,
    json: &Value,
) -> Option<ParameterValue> {
    let parameters = json.get("parameters");
    let field = |key: &str| parameters.and_then(|parameters| parameters.get(key));
    let top_storey = wall_top_storey(json);
    let value = match key {
        "height" if top_storey.is_some() => {
            return resolved_wall_height(snapshot, json).map(ParameterValue::Number);
        }
        BASE_OFFSET | TOP_OFFSET
            if field(key).is_none() && (key == BASE_OFFSET || top_storey.is_some()) =>
        {
            return Some(ParameterValue::Number(0.0));
        }
        TOP_STOREY => {
            return top_storey.map(|storey| ParameterValue::Text(storey.to_string()));
        }
        STRUCTURE => {
            let structure = if field("assemblyRef").is_some() {
                "assembly"
            } else {
                "thickness"
            };
            return Some(ParameterValue::Text(structure.to_string()));
        }
        "referenceSide" if field(key).is_none() => {
            return Some(ParameterValue::Text(
                ReferenceSide::Center.key().to_string(),
            ));
        }
        "inclination" if field(key).is_none() => return Some(ParameterValue::Number(0.0)),
        CUT_CONTOUR_PEN if field(key).is_none() => {
            return Some(ParameterValue::Number(f64::from(DEFAULT_CUT_CONTOUR_PEN)));
        }
        "layerRef" => json.get(key),
        // At a wall with Assembly a field counts for nothing, its layers have their own (#195):
        // the standard, ready for a switch to thickness.
        HATCH_ORIENTATION if field(key).is_none() || field("assemblyRef").is_some() => {
            return Some(ParameterValue::Text(
                HatchOrientation::Global.key().to_string(),
            ));
        }
        _ if side_of_key(key).is_some() => side_surface_field(json, key),
        SEPARATE_SIDES => return Some(ParameterValue::Switch(separate_sides(json))),
        ARC_ANGLE => {
            return match json.pointer("/placement/arcAngle") {
                None => Some(ParameterValue::Number(0.0)),
                Some(value) => value.as_f64().map(ParameterValue::Number),
            };
        }
        _ => field(key),
    }?;
    match value {
        Value::Number(number) => number.as_f64().map(ParameterValue::Number),
        Value::String(text) => Some(ParameterValue::Text(text.clone())),
        Value::Bool(switch) => Some(ParameterValue::Switch(*switch)),
        _ => None,
    }
}

/// „Einstellungen ändern“ of the walls `entity_ids`, whose settings fit the list: their
/// records with the parameters of `settings` set and every other field as it was. A new
/// Reference Side, layer boundary or free offset keeps the body where it is, its axis moves
/// across to the new reference line, as with „Bezugsseite umschalten“, and its L corners and
/// T joints follow the new reference line (see `reference_side_switch.rs`); the boundary or
/// offset of another Reference Side is removed. `layer` without a boundary and `free`
/// without an offset are an invalid change; a boundary or offset outside the wall is
/// written with the axis where it was, and validation blocks it. A thickness, or
/// `structure` `thickness`, removes the Assembly; an Assembly, or `structure` `assembly`,
/// removes thickness and Building Material.
pub(super) fn write_settings(
    snapshot: &ProjectSnapshot,
    entity_ids: &[String],
    settings: &[ParameterSetting],
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    let mut edits = RecordEdits::new(snapshot);
    if settings
        .iter()
        .any(|setting| REFERENCE_LINE.contains(&setting.key.as_str()))
    {
        move_reference_lines(snapshot, &mut edits, entity_ids, |wall| {
            let (_, _, json) = component(snapshot, wall.entity_id())?;
            reference_line_after(snapshot, json, settings)
        })?;
    }
    for id in entity_ids {
        let (_, list, before) = component(snapshot, id)?;
        let height = resolved_wall_height(snapshot, before);
        let json = edits
            .object_mut(id)
            .expect("a component with a readable record can be edited");
        for setting in settings {
            write(json, setting, height);
        }
        let values = values_of(&Wall, snapshot, &list, json);
        // Emptying a field never conflicts, e.g. the last side of a wall, which turns
        // „Seiten einzeln“ off (#196).
        for setting in settings.iter().filter(|setting| setting.value.is_some()) {
            check_condition(&list, &values, id, &setting.key)?;
        }
    }
    let mut records = edits.into_changed_records();
    records.retain(|record| record.before() != record.after());
    Ok(records)
}

/// „Wand anlegen“: writes `settings` into `json`, the record of the new wall `id`, in their
/// order. The drawn axis is the reference line of the new wall, so the Reference Side, its
/// layer boundary and its offset are written as they are, `center` without a side. A
/// `baseOffset` raises the axis above the Base Storey. Each setting must be one of the wall's
/// list with a value of its kind and apply with the values written, otherwise it is an
/// invalid change.
pub(crate) fn write_new_wall(
    snapshot: &ProjectSnapshot,
    json: &mut Value,
    id: &str,
    settings: &[ParameterSetting],
) -> Result<(), ProjectKernelError> {
    let list = parameter_list();
    for setting in settings {
        check_setting(&list, setting, "a wall")?;
    }
    // #210: what the settings leave out of material, contour pen and contour Line Type is the
    // standard value of the kernel; a Building Material only beside a direct thickness.
    let assembly = settings.iter().any(|setting| {
        setting.key == STRUCTURE
            && setting.value == Some(ParameterValue::Text("assembly".to_string()))
            || setting.key == "assemblyRef" && setting.value.is_some()
    });
    let defaults = standard_values(snapshot)
        .unwrap_or_default()
        .into_iter()
        .filter(|standard| {
            ["materialRef", CUT_CONTOUR_PEN, CUT_CONTOUR_LINE_TYPE_REF]
                .contains(&standard.key.as_str())
                && standard.value.is_some()
                && !(assembly && standard.key == "materialRef")
                && !settings.iter().any(|setting| setting.key == standard.key)
        });
    let settings = &settings.iter().cloned().chain(defaults).collect::<Vec<_>>();
    for setting in settings {
        if REFERENCE_LINE.contains(&setting.key.as_str()) {
            let value = setting
                .value
                .as_ref()
                .map(|value| json_value(value, &ParameterKind::Number));
            if let Some(parameters) = json.get_mut("parameters").and_then(Value::as_object_mut) {
                put(parameters, &setting.key, value);
            }
        } else {
            write(json, setting, None);
        }
    }
    if let Some(parameters) = json.get_mut("parameters").and_then(Value::as_object_mut)
        && !parameters.contains_key("referenceSide")
    {
        parameters.insert(
            "referenceSide".to_string(),
            Value::String(ReferenceSide::Center.key().to_string()),
        );
    }
    let values = values_of(&Wall, snapshot, &list, json);
    for setting in settings {
        check_condition(&list, &values, id, &setting.key)?;
    }
    Ok(())
}

/// The Reference Side of the wall `json` after `settings`, with the distance of its axis from
/// the left face by the layers after `settings`; `None` for that distance if the boundary or
/// offset lies outside the wall. `layer` without a boundary and `free` without an offset
/// are an invalid change.
fn reference_line_after(
    snapshot: &ProjectSnapshot,
    json: &Value,
    settings: &[ParameterSetting],
) -> Result<(ReferenceSide, Option<f64>), ProjectKernelError> {
    let mut after = json.clone();
    for setting in settings {
        write(&mut after, setting, None);
    }
    let value = |key: &str| match settings.iter().find(|setting| setting.key == key) {
        Some(setting) => setting.value.clone(),
        None => value_of(snapshot, key, json),
    };
    let side = match value("referenceSide") {
        Some(ParameterValue::Text(side)) => side,
        _ => ReferenceSide::Center.key().to_string(),
    };
    let number = |key: &str| match value(key) {
        Some(ParameterValue::Number(number)) => Some(number),
        _ => None,
    };
    let side = reference_side(
        &side,
        number("referenceLayerBoundary"),
        number("referenceOffset"),
    )
    .ok_or_else(|| {
        let needed = if side == "layer" {
            "referenceSide layer needs a referenceLayerBoundary from 1"
        } else {
            "referenceSide free needs a referenceOffset"
        };
        ProjectKernelError::invalid_change(needed.to_string())
    })?;
    let offset = wall_layers(snapshot, &after).and_then(|layers| {
        side.offset_from_left_face(&layers.iter().map(WallLayer::thickness).collect::<Vec<_>>())
    });
    Ok((side, offset))
}

/// Writes `setting` into the record `json`, a wall's whose height before the change was
/// `height`. The Reference Side is written with its axis, by [`move_reference_lines`]. A
/// new `baseOffset` moves the z of the axis by its difference to the old one. A Top Storey
/// removes the height and adds a `topOffset` of 0 where there is none; none removes the
/// `topOffset` and gives a wall without height the one it had. The Surface of a side
/// (`sideSurfaces.<side>`) goes into the object `parameters.sideSurfaces`, in the order of
/// the sides (see `side_surfaces.rs`).
fn write(json: &mut Value, setting: &ParameterSetting, height: Option<f64>) {
    let key = setting.key.as_str();
    if REFERENCE_LINE.contains(&key) {
        return;
    }
    if key == BASE_OFFSET {
        if let (Some(ParameterValue::Number(offset)), Some(before)) =
            (&setting.value, wall_base_offset(json))
        {
            move_axis_up(json, offset - before);
        }
    }
    // A pen without decimals.
    let kind = match key {
        CUT_CONTOUR_PEN | BOUNDARY_PEN => ParameterKind::Pen,
        _ => ParameterKind::Number,
    };
    let value = setting.value.as_ref().map(|value| json_value(value, &kind));
    let Some(object) = json.as_object_mut() else {
        return;
    };
    if key == "layerRef" {
        put(object, key, value);
        return;
    }
    if let Some(side) = side_of_key(key) {
        if let Some(parameters) = object.get_mut("parameters").and_then(Value::as_object_mut) {
            write_side_surface(parameters, side, value);
        }
        return;
    }
    if key == SEPARATE_SIDES {
        if let (Some(parameters), Some(ParameterValue::Switch(separate))) = (
            object.get_mut("parameters").and_then(Value::as_object_mut),
            &setting.value,
        ) {
            write_separate_sides(parameters, *separate);
        }
        return;
    }
    if key == TOP_STOREY {
        let bound = value.is_some();
        if let Some(references) = object.get_mut("references").and_then(Value::as_object_mut) {
            put(references, key, value);
        }
        let Some(parameters) = object.get_mut("parameters").and_then(Value::as_object_mut) else {
            return;
        };
        if bound {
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
        return;
    }
    // 0 is a straight or upright wall, like a missing field: the field goes.
    let zero = setting
        .value
        .as_ref()
        .is_none_or(|value| *value == ParameterValue::Number(0.0));
    if key == ARC_ANGLE {
        if let Some(placement) = object.get_mut("placement").and_then(Value::as_object_mut) {
            put(placement, key, value.filter(|_| !zero));
        }
        return;
    }
    let value = value.filter(|_| !(key == "inclination" && zero));
    // Global is the standard, like a missing field: the field goes (#182).
    let value = value.filter(|value| {
        !(key == HATCH_ORIENTATION && value.as_str() == Some(HatchOrientation::Global.key()))
    });
    let Some(parameters) = object.get_mut("parameters").and_then(Value::as_object_mut) else {
        return;
    };
    let structure = match key {
        STRUCTURE => match &setting.value {
            Some(ParameterValue::Text(structure)) => structure.as_str(),
            _ => return,
        },
        "thickness" => "thickness",
        "assemblyRef" => "assembly",
        _ => "",
    };
    match structure {
        "thickness" => {
            parameters.shift_remove("assemblyRef");
        }
        "assembly" => {
            parameters.shift_remove("thickness");
            parameters.shift_remove("materialRef");
            // The layers of the Assembly have their own (#195).
            parameters.shift_remove(HATCH_ORIENTATION);
        }
        _ => {}
    }
    if key != STRUCTURE {
        put(parameters, key, value);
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

/// Sets `key` of `object` to `value` in its place, or at the end; `None` removes it.
fn put(object: &mut Map<String, Value>, key: &str, value: Option<Value>) {
    match value {
        Some(value) => {
            object.insert(key.to_string(), value);
        }
        None => {
            object.shift_remove(key);
        }
    }
}
