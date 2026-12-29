//! „Dicke oder Aufbau“ of a wall or slab: `parameters.thickness` or an Assembly
//! (`parameters.assemblyRef`), exactly one of them.

use serde_json::{Value, json};

use crate::cad_attributes::CadAttributeKind;
use crate::component_kind::ComponentKind;
use crate::derivation::{assembly_layers, total_thickness, wall_layers};
use crate::numerical_interpretation::number_field;
use crate::object_parameters::{
    ParameterBound, ParameterDefinition, ParameterGroup, ParameterKind,
};
use crate::representation::string_field;
use crate::validation::ValidationDiagnostic;
use crate::{ProjectRecord, ProjectSnapshot};

use super::CriteriaValues;
use super::shape::round_length;

/// The thickness of a wall or slab, `parameters.thickness`, greater than zero.
pub(super) fn thickness() -> ParameterDefinition {
    ParameterDefinition {
        min: Some(ParameterBound {
            value: 0.0,
            inclusive: false,
        }),
        ..ParameterDefinition::new(
            "thickness",
            "Dicke",
            ParameterGroup::Structure,
            ParameterKind::Length,
        )
    }
}

/// „Dicke oder Aufbau“ of the wall or slab `json` for the Kennwerte of the overview of the
/// AI: `thickness` rounded to the millimetre, else `assembly` with ID and name of its
/// Assembly; none if it has neither (or an Assembly the project lacks).
pub(super) fn thickness_or_assembly(
    snapshot: &ProjectSnapshot,
    json: &Value,
) -> Option<(&'static str, Value)> {
    let parameters = json.get("parameters")?;
    if let Some(thickness) = number_field(parameters, "thickness") {
        return Some(("thickness", json!(round_length(thickness))));
    }
    let assembly = named_cad_attribute(
        snapshot,
        CadAttributeKind::Assembly,
        string_field(parameters, "assemblyRef")?,
    )?;
    Some(("assembly", assembly))
}

/// „Dicke oder Aufbau“ of the wall or slab `json` for the criteria: the total thickness and
/// the Building Materials of its layers; neither if its layers are unreadable.
pub(super) fn thickness_criteria<'j>(
    snapshot: &ProjectSnapshot,
    json: &Value,
) -> CriteriaValues<'j> {
    let layers = wall_layers(snapshot, json);
    CriteriaValues {
        materials: layers
            .iter()
            .flatten()
            .filter_map(|layer| layer.material().map(str::to_string))
            .collect(),
        thickness: layers
            .map(|layers| total_thickness(layers.iter().map(|layer| layer.thickness()))),
        ..CriteriaValues::default()
    }
}

/// The CAD Attribute `id` of the kind `kind` for the Kennwerte, `{ id, name }`; `None` for
/// one the project lacks.
pub(super) fn named_cad_attribute(
    snapshot: &ProjectSnapshot,
    kind: CadAttributeKind,
    id: &str,
) -> Option<Value> {
    let entry = snapshot.cad_attribute_of(kind, id)?;
    Some(json!({ "id": entry.id(), "name": entry.name() }))
}

/// Total thickness of a wall or slab: `parameters.thickness`, or the sum of the layers'
/// thicknesses of its Assembly (`parameters.assemblyRef`).
pub(super) fn object_thickness(snapshot: &ProjectSnapshot, json: &Value) -> Option<f64> {
    let parameters = json.get("parameters")?;
    if let Some(thickness) = number_field(parameters, "thickness") {
        return Some(thickness);
    }
    let assembly = snapshot.cad_attribute_of(
        CadAttributeKind::Assembly,
        string_field(parameters, "assemblyRef")?,
    )?;
    let thicknesses = assembly_layers(assembly)?
        .iter()
        .map(|layer| number_field(layer, "thickness"))
        .collect::<Option<Vec<_>>>()?;
    Some(total_thickness(thicknesses))
}

/// Requires exactly one of `parameters.thickness`, within the bounds of [`thickness`], and
/// `parameters.assemblyRef`, a non-empty text, of `record`, a component of the kind `kind`.
pub(super) fn validate_thickness(
    record: &ProjectRecord,
    json: &Value,
    kind: &ComponentKind,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    let object_type = kind.record_text();
    let id = string_field(json, "id").unwrap_or("<unknown>");
    let parameters = json.get("parameters");
    let thickness = parameters.and_then(|parameters| parameters.get("thickness"));
    let assembly_ref = parameters.and_then(|parameters| string_field(parameters, "assemblyRef"));
    let has_thickness = thickness.is_some();
    let has_assembly_ref = assembly_ref.is_some();

    if has_thickness == has_assembly_ref {
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            format!(
                "{object_type} {id} must declare exactly one of parameters.thickness or parameters.assemblyRef"
            ),
        ));
        return;
    }

    if let Some(value) = thickness {
        let definition = self::thickness();
        if value.as_f64().is_none_or(|value| !definition.allows(value)) {
            diagnostics.push(ValidationDiagnostic::error(
                Some(record.relative_path().to_path_buf()),
                format!(
                    "{object_type} {id} parameters.thickness must be {}",
                    definition.bounds_text()
                ),
            ));
        }
    }

    if assembly_ref == Some("") {
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            format!("{object_type} {id} parameters.assemblyRef must be a non-empty string"),
        ));
    }
}
