//! What is wrong with the record of a stair (#603), as Validation Errors: values that are none,
//! Building Materials the project lacks, Storeys that do not lie one above the other, and then
//! what its layout cannot be made from (`layout.rs`).

use serde_json::Value;

use super::fields::{
    CONSTRUCTION, HANDRAIL, HANDRAIL_PROFILE, HANDRAIL_SIDE, RISER_CLOSED, STRINGER_SIDE, WIDTH,
    is_on, length_of, named_materials, text_of, value_errors,
};
use super::handrail::HANDRAIL_DIAMETER;
use super::layout::{StairLayout, StairLayoutError};
use super::parts::stringer_above_steps;
use super::typed::{StairSides, sides, stair_layout, walking_line};
use crate::cad_attributes::CadAttributeKind;
use crate::numerical_interpretation::round_coordinate;
use crate::plane::TOLERANCE;
use crate::representation::{Storey, string_field};
use crate::validation::ValidationDiagnostic;
use crate::{ProjectRecord, ProjectSnapshot};

/// The Validation Errors of the stair `json`. Its layout is checked only once its values and its
/// Storeys are right, so that one mistake is one error; a missing Storey and a missing Base
/// Storey are errors of every component.
pub(super) fn validate_stair(
    snapshot: &ProjectSnapshot,
    record: &ProjectRecord,
    json: &Value,
) -> Vec<ValidationDiagnostic> {
    let id = string_field(json, "id").unwrap_or("<unknown>");
    let mut errors = value_errors(json);
    for (path, material) in named_materials(json) {
        if snapshot
            .cad_attribute_of(CadAttributeKind::BuildingMaterial, &material)
            .is_none()
        {
            errors.push(format!(
                "{path} references missing {} {material}",
                CadAttributeKind::BuildingMaterial.label()
            ));
        }
    }
    if let Some(profile) = text_of(HANDRAIL_PROFILE, json) {
        errors.push(format!(
            "parameters.{HANDRAIL_PROFILE} references missing Profile {profile}"
        ));
    }
    let storey = |key: &str| {
        json.get("references")
            .and_then(|references| string_field(references, key))
    };
    let elevation = |key: &str| {
        storey(key)
            .and_then(|id| snapshot.first_storey(id))
            .map(Storey::elevation)
    };
    if storey("topStorey").is_none() {
        errors.push("must declare references.topStorey".to_string());
    }
    let storeys = [elevation("baseStorey"), elevation("topStorey")];
    if let [Some(base), Some(top)] = storeys
        && top <= base
    {
        errors.push("must have a Top Storey above its Base Storey".to_string());
    }
    if walking_line(json).is_none() {
        errors.push(StairLayoutError::WalkingLine.to_string());
    }
    if errors.is_empty() && storeys.iter().all(Option::is_some) {
        match stair_layout(snapshot, json) {
            Ok(layout) => {
                errors.extend(step_errors(&layout, json));
                errors.extend(handrail_errors(&layout, json));
            }
            Err(error) => errors.push(error.to_string()),
        }
    }
    errors
        .into_iter()
        .map(|message| {
            ValidationDiagnostic::error(
                Some(record.relative_path().to_path_buf()),
                format!("stair {id} {message}"),
            )
        })
        .collect()
}

/// What of the steps of the stair `json` does not fit into its `layout`: a tread that would
/// reach down to the one below it, a riser board as thick as a tread is deep, stringers that
/// leave no width for the steps.
fn step_errors(layout: &StairLayout, json: &Value) -> Vec<String> {
    let closed = is_on(RISER_CLOSED, json);
    let width = length_of(WIDTH, json);
    let (stringer_room, stringer_limit) = match text_of(STRINGER_SIDE, json).as_deref() {
        Some("left" | "right") => ("width", width),
        _ => ("half width", width / 2.0),
    };
    let has_stringers = text_of(CONSTRUCTION, json).as_deref() == Some("stringer");
    [
        (
            "tread.thickness",
            "riser height",
            layout.riser_height(),
            true,
        ),
        ("riser.thickness", "going", layout.going(), closed),
        (
            "stringer.thickness",
            stringer_room,
            stringer_limit,
            has_stringers,
        ),
    ]
    .into_iter()
    .filter(|&(key, _, limit, applies)| applies && length_of(key, json) >= limit - TOLERANCE)
    .map(|(key, what, limit, _)| {
        format!("parameters.{key} must be less than the {what} of {limit} m")
    })
    .collect()
}

/// What of the handrail of the stair `json` does not fit onto its `layout` (#608): one that has no
/// room inside the width of the stair, or that touches the steps or the stringers below it.
fn handrail_errors(layout: &StairLayout, json: &Value) -> Vec<String> {
    if !is_on(HANDRAIL, json) {
        return Vec::new();
    }
    let mut errors = Vec::new();
    let width = length_of(WIDTH, json);
    let handrail = sides(HANDRAIL_SIDE, json);
    let (room, breadth) = match handrail {
        StairSides::Both => ("half width", width / 2.0),
        StairSides::Left | StairSides::Right => ("width", width),
    };
    let offset = length_of("handrail.wallOffset", json);
    let limit = round_coordinate(breadth - HANDRAIL_DIAMETER);
    if offset >= limit - TOLERANCE {
        errors.push(format!(
            "parameters.handrail.wallOffset must be less than the {room} without the handrail of {limit} m"
        ));
    }

    let (riser, going) = (layout.riser_height(), layout.going());
    let rise = riser / going;
    let nosing = length_of("tread.nosing", json);
    let stringer = sides(STRINGER_SIDE, json);
    let above_stringer = text_of(CONSTRUCTION, json).as_deref() == Some("stringer")
        && (handrail.has_left() && stringer.has_left()
            || handrail.has_right() && stringer.has_right())
        && offset < length_of("stringer.thickness", json) - TOLERANCE;
    // How far a stringer below the handrail reaches above the front edges of the steps; at an
    // inner corner its post on the landing ends a riser higher.
    let stringer_above = if above_stringer {
        let board = if is_on(RISER_CLOSED, json) {
            length_of("riser.thickness", json)
        } else {
            0.0
        };
        let post = if layout.landings().is_empty() {
            0.0
        } else {
            riser + nosing * rise
        };
        stringer_above_steps(
            [riser, going],
            [length_of("tread.thickness", json), nosing],
            board,
            length_of("stringer.height", json),
        ) + post
    } else {
        0.0
    };
    let needed = HANDRAIL_DIAMETER * rise.hypot(1.0) + stringer_above.max(0.0);
    let needed = (needed * 1_000.0).ceil() / 1_000.0;
    if length_of("handrail.height", json) < needed - TOLERANCE {
        let below = if stringer_above > 0.0 {
            "stringers"
        } else {
            "steps"
        };
        errors.push(format!(
            "parameters.handrail.height must be at least {needed} m to clear the {below}"
        ));
    }
    errors
}
