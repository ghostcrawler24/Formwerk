//! Die Bezugsseite der Decke (#305): which line of the slab lies on its height
//! (`referenceSide` `top`, `bottom`, `center`, `layer` with `referenceLayerBoundary`, `free`
//! with `referenceOffset` from the top), as the distance of that line below the top face.
//! The rule is the wall's ([`ReferenceSide::offset_from_left_face`]): the top plays the left
//! face, the layers run from the top down.

use serde_json::Value;

use crate::derivation::{ReferenceSide, WallLayer, wall_layers};
use crate::numerical_interpretation::{reference_side, round_coordinate};
use crate::object_parameters::{
    ParameterBound, ParameterDefinition, ParameterGroup, ParameterKind,
};
use crate::representation::string_field;
use crate::validation::ValidationDiagnostic;
use crate::{ProjectRecord, ProjectSnapshot};

/// The values of `referenceSide`.
const SIDES: [&str; 5] = ["top", "bottom", "center", "layer", "free"];

/// The boundary of the Reference Side `layer`, from 1; its upper bound is the number of
/// layers of the slab's Assembly − 1.
pub(super) fn reference_layer_boundary() -> ParameterDefinition {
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

/// The offset of the Reference Side `free` from the top face, from 0; its upper bound is the
/// total thickness of the slab.
pub(super) fn reference_offset() -> ParameterDefinition {
    ParameterDefinition {
        min: Some(ParameterBound {
            value: 0.0,
            inclusive: true,
        }),
        ..ParameterDefinition::new(
            "referenceOffset",
            "Abstand ab Oberkante",
            ParameterGroup::Geometry,
            ParameterKind::Length,
        )
    }
}

/// The Reference Side of the slab `json` as the wall's rule has it (`left` is the top,
/// `right` the bottom); `None` for none the slab can have: another value, `layer` without a
/// whole boundary, `free` without an offset. Missing is `top`.
pub(super) fn slab_reference_side(json: &Value) -> Option<ReferenceSide> {
    let parameters = json.get("parameters");
    let field = |key: &str| parameters.and_then(|parameters| parameters.get(key));
    let side = match field("referenceSide") {
        None => "top",
        Some(Value::String(side)) => side.as_str(),
        Some(_) => return None,
    };
    let key = match side {
        "top" => "left",
        "bottom" => "right",
        "center" | "layer" | "free" => side,
        _ => return None,
    };
    reference_side(
        key,
        field("referenceLayerBoundary").and_then(Value::as_f64),
        field("referenceOffset").and_then(Value::as_f64),
    )
}

/// How far the reference line of the slab `json` lies below its top face (metres), rounded to
/// 1e-9 m: 0 for `top`, the thickness for `bottom`. `None` for a Reference Side the slab
/// cannot have, a boundary or offset outside the slab and unreadable layers; validation
/// blocks those.
pub(crate) fn slab_reference_offset(snapshot: &ProjectSnapshot, json: &Value) -> Option<f64> {
    let layers = wall_layers(snapshot, json)?;
    slab_reference_side(json)?
        .offset_from_left_face(&layers.iter().map(WallLayer::thickness).collect::<Vec<_>>())
}

/// Requires a Reference Side `top`, `bottom`, `center`, `layer` or `free`, or none, which
/// means `top`. `layer` needs an Assembly and a `referenceLayerBoundary` from 1 to its number
/// of layers − 1, `free` a `referenceOffset` from 0 to the total thickness; each of the two
/// fields only with its Reference Side. A slab whose layers are unreadable has its own
/// Validation Error, so its boundary and offset are not checked against them.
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
        None => "top",
        Some(Value::String(side)) if SIDES.contains(&side.as_str()) => side.as_str(),
        Some(_) => {
            error(format!(
                "slab {id} parameters.referenceSide must be top, bottom, center, layer or free"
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
                "slab {id} parameters.{key} applies only with referenceSide {its_side}"
            ));
        }
    }
    let thicknesses = wall_layers(snapshot, json)
        .map(|layers| layers.iter().map(WallLayer::thickness).collect::<Vec<_>>());
    match side {
        "layer" => {
            if field("assemblyRef").is_none() {
                error(format!(
                    "slab {id} parameters.referenceSide layer needs an Assembly (parameters.assemblyRef)"
                ));
                return;
            }
            let Some(thicknesses) = thicknesses else {
                return;
            };
            let boundaries = up_to(
                reference_layer_boundary(),
                thicknesses.len().saturating_sub(1) as f64,
            );
            let boundary = field("referenceLayerBoundary").and_then(Value::as_f64);
            let inside = boundary
                .is_some_and(|boundary| boundary.fract() == 0.0 && boundaries.allows(boundary));
            if !inside {
                error(format!(
                    "slab {id} parameters.referenceLayerBoundary must be a whole number {}, a boundary between two layers of its Assembly",
                    boundaries.bounds_text()
                ));
            }
        }
        "free" => {
            let Some(thicknesses) = thicknesses else {
                return;
            };
            let offsets = up_to(
                reference_offset(),
                round_coordinate(thicknesses.iter().sum()),
            );
            let offset = field("referenceOffset").and_then(Value::as_f64);
            if !offset.is_some_and(|offset| offsets.allows(offset)) {
                error(format!(
                    "slab {id} parameters.referenceOffset must be a number {}, its total thickness",
                    offsets.bounds_text()
                ));
            }
        }
        _ => {}
    }
}

/// `definition` up to `max`, inclusive: a bound that depends on the slab, e.g. its number of
/// layers.
fn up_to(definition: ParameterDefinition, max: f64) -> ParameterDefinition {
    ParameterDefinition {
        max: Some(ParameterBound {
            value: max,
            inclusive: true,
        }),
        ..definition
    }
}
