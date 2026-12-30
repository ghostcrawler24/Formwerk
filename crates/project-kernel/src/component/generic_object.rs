//! Object (`genericObject`): an imported mesh, the Asset `parameters.assetRef`, scaled by
//! `parameters.scale` (ADR 0020). A box of its own is a Freeform (`freeform.rs`).

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use super::ComponentModule;
use super::shape::{box_quantities, number_array3_field};
use crate::component_kind::{ComponentKind, ComponentRole};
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

    fn roles(&self) -> &'static [ComponentRole] {
        &[ComponentRole::Block, ComponentRole::Subblock]
    }

    fn criteria(&self) -> &'static [&'static str] {
        &["host"]
    }

    fn rules(&self) -> &'static [&'static str] {
        &[
            "Das Objekt steht als Block (role block) auf einem Base Storey des Projekts (references.baseStorey) und nennt keinen Host (sonst blockWithHost).",
            "Das Objekt sitzt als Subblock (role subblock) in einem Bauteil beliebiger Art (references.hostRef), ohne eigenen Base Storey; die Datei liegt im Ordner seines obersten Blocks (sonst subblockOutsideBlockFolder), und die Hosts bilden keine Schleife (sonst hostCycle).",
            "Das Objekt liegt auf einem Layer des Projekts (layerRef).",
            "Das Objekt ist ein importiertes Mesh (parameters.kind assetReference) und nennt ein bestehendes Asset des Projekts (parameters.assetRef); einen Grundkörper (primitive) kennt es nicht, das ist eine Freiform (freeform).",
            "In ein Bauteil aufnehmen und herauslösen geht mit moveIntoBlock.",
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
        (string_field(parameters, "kind") == Some("assetReference")).then(|| BoundingBox {
            min: [0.0, 0.0, 0.0],
            max: number_array3_field(parameters, "scale").unwrap_or([1.0, 1.0, 1.0]),
        })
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
        // The shape of a Freeform before it was a kind of its own (#552).
        Some("primitive") => diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            format!(
                "genericObject {id} must not be a primitive: a box is a freeform with parameters.size"
            ),
        )),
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
