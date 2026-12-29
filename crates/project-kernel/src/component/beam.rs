//! Unterzug (`beam`): its profile `parameters.size` (0.3 × 0.3 m without one) along its axis
//! `placement.axis` (1 m along x from the origin without one).

use std::collections::BTreeMap;

use serde_json::Value;

use super::ComponentModule;
use super::shape::{box_quantities, profile_size};
use crate::component_kind::ComponentKind;
use crate::derived_outputs::BoundingBox;
use crate::numerical_interpretation::point3;
use crate::{DerivedModel, ProjectSnapshot};

pub(super) struct Beam;

impl ComponentModule for Beam {
    fn kind(&self) -> ComponentKind {
        ComponentKind::Beam
    }

    fn id_prefix(&self) -> &'static str {
        "beam"
    }

    fn rules(&self) -> &'static [&'static str] {
        &[
            "Der Unterzug steht auf einem Base Storey des Projekts (references.baseStorey).",
            "Der Unterzug liegt auf einem Layer des Projekts (layerRef).",
        ]
    }

    fn bounding_box(&self, _snapshot: &ProjectSnapshot, json: &Value) -> Option<BoundingBox> {
        let axis = json
            .get("placement")
            .and_then(|placement| placement.get("axis"))
            .and_then(Value::as_array);
        let (start, end) = axis
            .and_then(|axis| {
                let [start, end] = axis.as_slice() else {
                    return None;
                };
                Some((point3(start)?, point3(end)?))
            })
            .unwrap_or(([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
        let [width, depth] = profile_size(json).unwrap_or([0.3, 0.3]);

        Some(BoundingBox {
            min: [
                start[0].min(end[0]) - width / 2.0,
                start[1].min(end[1]) - width / 2.0,
                start[2].min(end[2]) - depth / 2.0,
            ],
            max: [
                start[0].max(end[0]) + width / 2.0,
                start[1].max(end[1]) + width / 2.0,
                start[2].max(end[2]) + depth / 2.0,
            ],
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
