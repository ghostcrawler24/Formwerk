//! „Dicke oder Aufbau“ of a wall or slab: `parameters.thickness` or an Assembly
//! (`parameters.assemblyRef`), exactly one of them.

use serde_json::Value;

use crate::cad_attributes::CadAttributeKind;
use crate::component_kind::ComponentKind;
use crate::derivation::{assembly_layers, cad_attribute, total_thickness};
use crate::numerical_interpretation::number_field;
use crate::representation::string_field;
use crate::validation::ValidationDiagnostic;
use crate::{ProjectRecord, ProjectSnapshot};

/// Total thickness of a wall or slab: `parameters.thickness`, or the sum of the layers'
/// thicknesses of its Assembly (`parameters.assemblyRef`).
pub(super) fn object_thickness(snapshot: &ProjectSnapshot, json: &Value) -> Option<f64> {
    let parameters = json.get("parameters")?;
    if let Some(thickness) = number_field(parameters, "thickness") {
        return Some(thickness);
    }
    let assembly = cad_attribute(
        snapshot,
        CadAttributeKind::Assembly,
        string_field(parameters, "assemblyRef")?,
    )?;
    let thicknesses = assembly_layers(assembly)?
        .iter()
        .map(|layer| number_field(layer, "thickness"))
        .collect::<Option<Vec<_>>>()?;
    Some(total_thickness(thicknesses))
}

/// Requires exactly one of `parameters.thickness`, greater than zero, and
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

    if let Some(thickness) = thickness {
        if thickness.as_f64().is_none_or(|thickness| thickness <= 0.0) {
            diagnostics.push(ValidationDiagnostic::error(
                Some(record.relative_path().to_path_buf()),
                format!("{object_type} {id} parameters.thickness must be greater than zero"),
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
