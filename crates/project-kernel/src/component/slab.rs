//! Decke (`slab`): „Dicke oder Aufbau“ like a wall (see `thickness.rs`), its profile
//! `parameters.size` (1 × 1 m without one) below the origin.

use std::collections::BTreeMap;

use serde_json::Value;

use super::ComponentModule;
use super::shape::{profile_size, round_quantity};
use super::thickness::{object_thickness, validate_thickness};
use crate::component_kind::ComponentKind;
use crate::derived_outputs::BoundingBox;
use crate::validation::ValidationDiagnostic;
use crate::{ProjectRecord, ProjectSnapshot};

pub(super) struct Slab;

impl ComponentModule for Slab {
    fn kind(&self) -> ComponentKind {
        ComponentKind::Slab
    }

    fn rules(&self) -> &'static [&'static str] {
        &[
            "Die Decke steht auf einem Base Storey des Projekts (references.baseStorey).",
            "Die Decke hat entweder eine Dicke (thickness) oder einen Aufbau (assemblyRef) für Decken, nie beides.",
            "Die Decke liegt auf einem Layer des Projekts (layerRef), und ihre Verweise auf Baustoff und Aufbau nennen bestehende Einträge der CAD-Attribute.",
        ]
    }

    fn validate(
        &self,
        _snapshot: &ProjectSnapshot,
        record: &ProjectRecord,
        json: &Value,
    ) -> Vec<ValidationDiagnostic> {
        let mut diagnostics = Vec::new();
        validate_thickness(record, json, &self.kind(), &mut diagnostics);
        diagnostics
    }

    fn bounding_box(&self, snapshot: &ProjectSnapshot, json: &Value) -> Option<BoundingBox> {
        let thickness = object_thickness(snapshot, json)?;
        let [width, depth] = profile_size(json).unwrap_or([1.0, 1.0]);

        Some(BoundingBox {
            min: [0.0, 0.0, -thickness],
            max: [width, depth, 0.0],
        })
    }

    fn quantities(&self, snapshot: &ProjectSnapshot, json: &Value) -> BTreeMap<String, f64> {
        let mut quantities = BTreeMap::new();
        let [width, depth] = profile_size(json).unwrap_or([1.0, 1.0]);
        let area = width * depth;
        quantities.insert("area".to_string(), round_quantity(area));

        if let Some(thickness) = object_thickness(snapshot, json) {
            quantities.insert("thickness".to_string(), round_quantity(thickness));
            quantities.insert("volume".to_string(), round_quantity(area * thickness));
        }
        quantities
    }
}
