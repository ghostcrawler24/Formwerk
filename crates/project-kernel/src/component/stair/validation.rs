//! What is wrong with the record of a stair (#603), as Validation Errors: values that are none,
//! Building Materials the project lacks, Storeys that do not lie one above the other, and then
//! what its layout cannot be made from (`layout.rs`).

use serde_json::Value;

use super::fields::{HANDRAIL_PROFILE, named_materials, text_of, value_errors};
use super::layout::{StairLayout, StairLayoutError};
use super::typed::{stair_layout, walking_line};
use crate::cad_attributes::CadAttributeKind;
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
        errors.extend(
            stair_layout(snapshot, json)
                .map(|_: StairLayout| ())
                .err()
                .map(|error| error.to_string()),
        );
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
