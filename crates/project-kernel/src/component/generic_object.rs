//! Freeform (`genericObject`): a primitive box of `parameters.size` or an Asset
//! (`parameters.assetRef`) scaled by `parameters.scale`.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use super::ComponentModule;
use super::shape::{box_quantities, number_array3_field};
use crate::component_kind::ComponentKind;
use crate::derived_outputs::BoundingBox;
use crate::representation::string_field;
use crate::validation::ValidationDiagnostic;
use crate::{Asset, DerivedModel, ProjectRecord, ProjectSnapshot};

pub(super) struct GenericObject;

impl ComponentModule for GenericObject {
    fn kind(&self) -> ComponentKind {
        ComponentKind::GenericObject
    }

    fn id_prefix(&self) -> &'static str {
        "generic"
    }

    fn rules(&self) -> &'static [&'static str] {
        &[
            "Die Freeform steht auf einem Base Storey des Projekts (references.baseStorey).",
            "Die Freeform liegt auf einem Layer des Projekts (layerRef).",
            "Eine Freeform aus einem Asset (parameters.kind assetReference) nennt ein bestehendes Asset des Projekts (parameters.assetRef).",
        ]
    }

    fn asset_references(&self, json: &Value) -> Vec<String> {
        json.get("parameters")
            .filter(|parameters| string_field(parameters, "kind") == Some("assetReference"))
            .and_then(|parameters| string_field(parameters, "assetRef"))
            .map(str::to_string)
            .into_iter()
            .collect()
    }

    fn validate(
        &self,
        snapshot: &ProjectSnapshot,
        record: &ProjectRecord,
        json: &Value,
    ) -> Vec<ValidationDiagnostic> {
        let asset_ids = snapshot
            .assets()
            .iter()
            .map(Asset::id)
            .collect::<BTreeSet<_>>();
        let mut diagnostics = Vec::new();
        validate_parameters(record, json, &asset_ids, &mut diagnostics);
        diagnostics
    }

    fn bounding_box(&self, _snapshot: &ProjectSnapshot, json: &Value) -> Option<BoundingBox> {
        let parameters = json.get("parameters")?;

        match string_field(parameters, "kind") {
            Some("primitive") if string_field(parameters, "primitiveType") == Some("box") => {
                let [width, depth, height] = number_array3_field(parameters, "size")?;
                Some(BoundingBox {
                    min: [0.0, 0.0, 0.0],
                    max: [width, depth, height],
                })
            }
            Some("assetReference") => {
                let [width, depth, height] =
                    number_array3_field(parameters, "scale").unwrap_or([1.0, 1.0, 1.0]);
                Some(BoundingBox {
                    min: [0.0, 0.0, 0.0],
                    max: [width, depth, height],
                })
            }
            _ => None,
        }
    }

    fn quantities(
        &self,
        snapshot: &ProjectSnapshot,
        json: &Value,
        _derived: &DerivedModel,
    ) -> BTreeMap<String, f64> {
        self.bounding_box(snapshot, json)
            .map(|bounding_box| box_quantities(&bounding_box))
            .unwrap_or_default()
    }
}

fn validate_parameters(
    record: &ProjectRecord,
    json: &Value,
    asset_ids: &BTreeSet<&str>,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    let id = string_field(json, "id").unwrap_or("<unknown>");
    let Some(parameters) = json.get("parameters") else {
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            format!("genericObject {id} must declare parameters"),
        ));
        return;
    };

    match string_field(parameters, "kind") {
        Some("primitive") => {
            if string_field(parameters, "primitiveType").is_none() {
                diagnostics.push(ValidationDiagnostic::error(
                    Some(record.relative_path().to_path_buf()),
                    format!("genericObject {id} primitive parameters must declare primitiveType"),
                ));
            }
        }
        Some("assetReference") => {
            let Some(asset_ref) = string_field(parameters, "assetRef") else {
                diagnostics.push(ValidationDiagnostic::error(
                    Some(record.relative_path().to_path_buf()),
                    format!("genericObject {id} assetReference parameters must declare assetRef"),
                ));
                return;
            };

            if !asset_ids.contains(asset_ref) {
                diagnostics.push(ValidationDiagnostic::error(
                    Some(record.relative_path().to_path_buf()),
                    format!("genericObject {id} references missing Asset {asset_ref}"),
                ));
            }
        }
        Some(kind) => diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            format!("genericObject {id} parameters.kind {kind} is not part of the MVP scope"),
        )),
        None => diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            format!("genericObject {id} must declare parameters.kind"),
        )),
    }
}
