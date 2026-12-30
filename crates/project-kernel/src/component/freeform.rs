//! Freeform (`freeform`, #552): an element no tool draws (ADR 0020). Until its Main Node and
//! nodes come with M11, its shape is a box of `parameters.size`.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::ComponentModule;
use super::shape::{box_quantities, number_array3_field, round_length};
use crate::component_kind::{ComponentKind, ComponentRole};
use crate::derived_outputs::BoundingBox;
use crate::representation::string_field;
use crate::validation::ValidationDiagnostic;
use crate::{DerivedModel, ProjectRecord, ProjectSnapshot};

pub(super) struct Freeform;

impl ComponentModule for Freeform {
    fn kind(&self) -> ComponentKind {
        ComponentKind::Freeform
    }

    fn id_prefix(&self) -> &'static str {
        "freeform"
    }

    fn roles(&self) -> &'static [ComponentRole] {
        &[ComponentRole::Block, ComponentRole::Subblock]
    }

    fn criteria(&self) -> &'static [&'static str] {
        &["host"]
    }

    fn rules(&self) -> &'static [&'static str] {
        &[
            "Die Freiform steht als Block (role block) auf einem Base Storey des Projekts (references.baseStorey) und nennt keinen Host (sonst blockWithHost).",
            "Die Freiform sitzt als Subblock (role subblock) in einem Bauteil beliebiger Art (references.hostRef), ohne eigenen Base Storey; die Datei liegt im Ordner ihres obersten Blocks (sonst subblockOutsideBlockFolder), und die Hosts bilden keine Schleife (sonst hostCycle).",
            "Die Freiform liegt auf einem Layer des Projekts (layerRef).",
            "Die Freiform ist ein Quader: parameters.size nennt Breite, Tiefe und Höhe in Metern, jede größer als 0.",
            "Kein Befehl legt eine Freiform an, verschiebt sie im Grundriss oder ändert ihre Größe; ihr Werkzeug ist noch nicht gebaut. In ein Bauteil aufnehmen und herauslösen geht mit moveIntoBlock.",
        ]
    }

    /// `size`: width, depth and height of its box.
    fn key_values(&self, _snapshot: &ProjectSnapshot, json: &Value) -> Vec<(&'static str, Value)> {
        size(json)
            .map(|size| ("size", json!(size.map(round_length))))
            .into_iter()
            .collect()
    }

    fn validate(
        &self,
        _snapshot: &ProjectSnapshot,
        record: &ProjectRecord,
        json: &Value,
    ) -> Vec<ValidationDiagnostic> {
        let missing = if json.get("parameters").is_none() {
            "parameters"
        } else if size(json).is_none() {
            "parameters.size as width, depth and height greater than 0"
        } else {
            return Vec::new();
        };
        let id = string_field(json, "id").unwrap_or("<unknown>");
        vec![ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            format!("freeform {id} must declare {missing}"),
        )]
    }

    fn bounding_box(&self, _snapshot: &ProjectSnapshot, json: &Value) -> Option<BoundingBox> {
        Some(BoundingBox {
            min: [0.0, 0.0, 0.0],
            max: size(json)?,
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

/// Width, depth and height of the box of the freeform `json` in metres; `None` unless all
/// three are greater than 0.
fn size(json: &Value) -> Option<[f64; 3]> {
    number_array3_field(json.get("parameters")?, "size")
        .filter(|size| size.iter().all(|length| *length > 0.0))
}
