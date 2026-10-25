//! The checks of a wall's record: axis and height, Reference Side, inclination and its
//! connections (Verknüpfungen), after „Dicke oder Aufbau“ (`thickness.rs`) and before the
//! orientation of its cut hatch (`hatch_orientation.rs`).

use serde_json::Value;

use super::fields;
use crate::component_kind::ComponentKind;
use crate::connection::{WallEndRef, on_reference_line, wall_connections};
use crate::derivation::{WallLayer, wall_layers};
use crate::numerical_interpretation::{
    resolved_wall_height, round_coordinate, wall_arc_angle, wall_axis, wall_base_offset,
    wall_inclination, wall_top_storey,
};
use crate::object_parameters::{ParameterBound, ParameterDefinition};
use crate::representation::string_field;
use crate::validation::{CONNECTION_TOLERANCE, ValidationDiagnostic};
use crate::{ProjectRecord, ProjectSnapshot, Storey};

/// How far the z of a wall's axis may be from the elevation of its Base Storey plus its
/// `parameters.baseOffset`, in metres. A height, not plan math, so not `plane::TOLERANCE`:
/// the rounding of a coordinate the kernel writes, like `STOREY_HEIGHT_TOLERANCE`.
const WALL_BASE_TOLERANCE: f64 = 1e-9;

/// Requires the wall shape the Geometry Engine builds: a horizontal axis of two points with
/// a length in plan and an arc angle (`placement.arcAngle`, optional) with a magnitude less
/// than 360 degrees. Sloped axes are errors; minimum and maximum dimensions are checked by
/// the engine only. The axis lies at the elevation of the Base Storey plus
/// `parameters.baseOffset` (missing = 0) within 1e-9 m. The height is, with a Top Storey
/// Reference, one resolved from it (`parameters.topOffset`, missing = 0) and greater than
/// zero, without `parameters.height`; otherwise `parameters.height` greater than zero.
pub(super) fn validate_axis_and_height(
    record: &ProjectRecord,
    json: &Value,
    snapshot: &ProjectSnapshot,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    let id = string_field(json, "id").unwrap_or("<unknown>");
    let error = |message: String| {
        ValidationDiagnostic::error(Some(record.relative_path().to_path_buf()), message)
    };
    let storey_elevation = |storey_id: &str| {
        snapshot
            .storeys()
            .iter()
            .find(|storey| storey.id() == storey_id)
            .map(Storey::elevation)
    };
    let height = fields::height();
    let parameters = json.get("parameters");
    let finite_number = |key: &str| {
        parameters
            .and_then(|parameters| parameters.get(key))
            .is_none_or(|value| value.as_f64().is_some_and(f64::is_finite))
    };

    let axis = wall_axis(json).filter(|axis| axis.iter().flatten().all(|value| value.is_finite()));
    match axis {
        None => diagnostics.push(error(format!(
            "wall {id} placement.axis must contain exactly two points with three finite numbers each"
        ))),
        Some([[start_x, start_y, start_z], [end_x, end_y, end_z]]) => {
            if (end_x - start_x).hypot(end_y - start_y) <= 0.0 {
                diagnostics.push(error(format!(
                    "wall {id} placement.axis must have a length greater than zero in plan"
                )));
            }
            if start_z != end_z {
                diagnostics.push(error(format!(
                    "wall {id} placement.axis endpoints must have the same z coordinate"
                )));
            }
        }
    }

    if wall_arc_angle(json).is_none() {
        diagnostics.push(error(format!(
            "wall {id} placement.arcAngle must be a number of degrees {}",
            fields::arc_angle().bounds_text()
        )));
    }

    if !finite_number("baseOffset") {
        diagnostics.push(error(format!(
            "wall {id} parameters.baseOffset must be a finite number"
        )));
    } else if let (Some([[_, _, z], _]), Some(base_storey), Some(base_offset)) = (
        axis,
        json.get("references")
            .and_then(|references| string_field(references, "baseStorey")),
        wall_base_offset(json),
    ) {
        if let Some(elevation) = storey_elevation(base_storey) {
            let expected = round_coordinate(elevation + base_offset);
            if (z - expected).abs() > WALL_BASE_TOLERANCE {
                diagnostics.push(error(format!(
                    "wall {id} placement.axis must lie at z {expected}, the elevation {elevation} of its Base Storey {base_storey} plus parameters.baseOffset {base_offset}"
                )));
            }
        }
    }

    if let Some(top_storey) = wall_top_storey(json) {
        if parameters.is_some_and(|parameters| parameters.get("height").is_some()) {
            diagnostics.push(error(format!(
                "wall {id} must not declare parameters.height with references.topStorey"
            )));
        }
        if !finite_number("topOffset") {
            diagnostics.push(error(format!(
                "wall {id} parameters.topOffset must be a finite number"
            )));
        } else if storey_elevation(top_storey).is_some()
            && axis.is_some()
            && resolved_wall_height(snapshot, json).is_none_or(|resolved| !height.allows(resolved))
        {
            diagnostics.push(error(format!(
                "wall {id} height from its Top Storey {top_storey} must be {}",
                height.bounds_text()
            )));
        }
        return;
    }

    match parameters.and_then(|parameters| parameters.get("height")) {
        None => diagnostics.push(error(format!("wall {id} must declare parameters.height"))),
        Some(value) if value.as_f64().is_none_or(|value| !height.allows(value)) => {
            diagnostics.push(error(format!(
                "wall {id} parameters.height must be {}",
                height.bounds_text()
            )));
        }
        Some(_) => {}
    }
}

/// Requires a Reference Side `left`, `right`, `center`, `layer` or `free`, or none, which
/// means `center`; the old name `centered` is an error like every other value. `layer`
/// needs an Assembly and a `referenceLayerBoundary` from 1 to its number of layers − 1,
/// `free` a `referenceOffset` from 0 to the total thickness; each of the two fields only
/// with its Reference Side. A wall whose layers are unreadable has its own Validation Error,
/// so its boundary and offset are not checked against them.
pub(super) fn validate_reference_side(
    record: &ProjectRecord,
    json: &Value,
    snapshot: &ProjectSnapshot,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    let id = string_field(json, "id").unwrap_or("<unknown>");
    let mut error = |message: String| {
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            message,
        ));
    };
    let parameters = json.get("parameters");
    let field = |key: &str| parameters.and_then(|parameters| parameters.get(key));
    let side = match field("referenceSide") {
        None => "center",
        Some(Value::String(side))
            if ["left", "right", "center", "layer", "free"].contains(&side.as_str()) =>
        {
            side.as_str()
        }
        Some(_) => {
            error(format!(
                "wall {id} parameters.referenceSide must be left, right, center, layer or free"
            ));
            return;
        }
    };
    for (key, its_side) in [
        ("referenceLayerBoundary", "layer"),
        ("referenceOffset", "free"),
    ] {
        if field(key).is_some() && side != its_side {
            error(format!(
                "wall {id} parameters.{key} applies only with referenceSide {its_side}"
            ));
        }
    }
    let thicknesses = wall_layers(snapshot, json)
        .map(|layers| layers.iter().map(WallLayer::thickness).collect::<Vec<_>>());
    match side {
        "layer" => {
            if field("assemblyRef").is_none() {
                error(format!(
                    "wall {id} parameters.referenceSide layer needs an Assembly (parameters.assemblyRef)"
                ));
                return;
            }
            let Some(thicknesses) = thicknesses else {
                return;
            };
            let boundaries = up_to(
                fields::reference_layer_boundary(),
                (thicknesses.len() - 1) as f64,
            );
            let boundary = field("referenceLayerBoundary").and_then(Value::as_f64);
            let inside = boundary
                .is_some_and(|boundary| boundary.fract() == 0.0 && boundaries.allows(boundary));
            if !inside {
                error(format!(
                    "wall {id} parameters.referenceLayerBoundary must be a whole number {}, a boundary between two layers of its Assembly",
                    boundaries.bounds_text()
                ));
            }
        }
        "free" => {
            let Some(thicknesses) = thicknesses else {
                return;
            };
            let offsets = up_to(
                fields::reference_offset(),
                round_coordinate(thicknesses.iter().sum()),
            );
            let offset = field("referenceOffset").and_then(Value::as_f64);
            if !offset.is_some_and(|offset| offsets.allows(offset)) {
                error(format!(
                    "wall {id} parameters.referenceOffset must be a number {}, its total thickness",
                    offsets.bounds_text()
                ));
            }
        }
        _ => {}
    }
}

/// Requires an inclination the geometry builds: missing, or a number of degrees whose
/// amount is less than 90, and a lean only on a straight axis (no `placement.arcAngle` other
/// than 0).
pub(super) fn validate_inclination(
    record: &ProjectRecord,
    json: &Value,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    let Some(inclination) = json
        .get("parameters")
        .and_then(|parameters| parameters.get("inclination"))
    else {
        return;
    };
    let id = string_field(json, "id").unwrap_or("<unknown>");
    let error = |message: String| {
        ValidationDiagnostic::error(Some(record.relative_path().to_path_buf()), message)
    };
    if wall_inclination(json).is_none() {
        diagnostics.push(error(format!(
            "wall {id} parameters.inclination must be a number of degrees {}",
            fields::inclination().bounds_text()
        )));
        return;
    }
    let arc_angle = json
        .get("placement")
        .and_then(|placement| placement.get("arcAngle"))
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    if inclination.as_f64() != Some(0.0) && arc_angle != 0.0 {
        diagnostics.push(error(format!(
            "wall {id} parameters.inclination applies to a straight axis only"
        )));
    }
}

/// Requires every connection of a wall (Verknüpfung) to stand in both walls and the
/// connected ends to meet in plan, within 1e-9 m. A connection whose ends do not meet is
/// reported once, by the wall whose end comes first by ID and end; a partner without a
/// readable axis has its own Validation Error. At a T joint the end must lie on the
/// reference line of the through wall, strictly between its ends (1e-9 m), reported by the
/// butting wall.
pub(super) fn validate_connections(
    record: &ProjectRecord,
    json: &Value,
    snapshot: &ProjectSnapshot,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    let id = string_field(json, "id").unwrap_or("<unknown>");
    let error = |message: String| {
        ValidationDiagnostic::error(Some(record.relative_path().to_path_buf()), message)
    };
    let Ok(connections) = wall_connections(json) else {
        diagnostics.push(error(format!(
            "wall {id} references.connections must list, under start, end and body, wall ends with a wallRef and an end of start, end or body (body only under start and end)"
        )));
        return;
    };

    for (end, partner) in connections.iter() {
        let own = WallEndRef {
            wall_id: id.to_string(),
            end,
        };
        let (end, partner_end, partner_id) = (end.key(), partner.end.key(), &partner.wall_id);
        if *partner == own {
            diagnostics.push(error(format!(
                "wall {id} is connected at its {end} to itself"
            )));
            continue;
        }
        let Some(partner_json) = wall_json(snapshot, partner_id) else {
            diagnostics.push(error(format!(
                "wall {id} is connected at its {end} to missing wall {partner_id}"
            )));
            continue;
        };
        let connected_back =
            wall_connections(partner_json).is_ok_and(|back| back.at(partner.end).contains(&own));
        if !connected_back {
            diagnostics.push(error(format!(
                "wall {id} is connected at its {end} to the {partner_end} of wall {partner_id}, which is not connected back"
            )));
            continue;
        }
        if own > *partner {
            continue;
        }
        if let (Some(axis), Some(partner_axis)) = (wall_axis(json), wall_axis(partner_json)) {
            let [x, y, _] = axis[own.end.index()];
            let [partner_x, partner_y, _] = partner_axis[partner.end.index()];
            // Rounded like the coordinates themselves, so that 1e-9 m apart counts as meeting.
            if round_coordinate((partner_x - x).hypot(partner_y - y)) > CONNECTION_TOLERANCE {
                diagnostics.push(error(format!(
                    "wall {id} is connected at its {end} to the {partner_end} of wall {partner_id}, but they do not meet in plan"
                )));
            }
        }
    }

    for (end, through_id) in connections.on_bodies() {
        let own = WallEndRef {
            wall_id: id.to_string(),
            end,
        };
        let end = end.key();
        if through_id == id {
            diagnostics.push(error(format!(
                "wall {id} is connected at its {end} to its own body"
            )));
            continue;
        }
        let Some(through_json) = wall_json(snapshot, through_id) else {
            diagnostics.push(error(format!(
                "wall {id} is connected at its {end} to missing wall {through_id}"
            )));
            continue;
        };
        if !wall_connections(through_json).is_ok_and(|back| back.body.contains(&own)) {
            diagnostics.push(error(format!(
                "wall {id} is connected at its {end} to the body of wall {through_id}, which is not connected back"
            )));
            continue;
        }
        if let Some(axis) = wall_axis(json) {
            let [x, y, _] = axis[own.end.index()];
            if !on_reference_line([x, y], through_json) {
                diagnostics.push(error(format!(
                    "wall {id} is connected at its {end} to the body of wall {through_id}, but the end does not lie on its reference line between its ends"
                )));
            }
        }
    }

    for butting in &connections.body {
        let (end, butting_id) = (butting.end.key(), &butting.wall_id);
        let Some(butting_json) = wall_json(snapshot, butting_id) else {
            diagnostics.push(error(format!(
                "wall {id} is connected at its body to missing wall {butting_id}"
            )));
            continue;
        };
        let connected_back = wall_connections(butting_json).is_ok_and(|back| {
            back.on_body(butting.end)
                .iter()
                .any(|through| through == id)
        });
        if !connected_back {
            diagnostics.push(error(format!(
                "wall {id} is connected at its body to the {end} of wall {butting_id}, which is not connected back"
            )));
        }
    }
}

/// `definition` up to `max`, inclusive: a bound that depends on the wall, e.g. its number
/// of layers.
fn up_to(definition: ParameterDefinition, max: f64) -> ParameterDefinition {
    ParameterDefinition {
        max: Some(ParameterBound {
            value: max,
            inclusive: true,
        }),
        ..definition
    }
}

/// The record of the wall `wall_id`, `None` if there is no wall of this ID.
fn wall_json<'a>(snapshot: &'a ProjectSnapshot, wall_id: &str) -> Option<&'a Value> {
    snapshot
        .last_object(wall_id)
        .filter(|object| object.kind() == &ComponentKind::Wall)
        .and_then(|object| snapshot.record(object.record_path()))
        .and_then(ProjectRecord::json)
}
