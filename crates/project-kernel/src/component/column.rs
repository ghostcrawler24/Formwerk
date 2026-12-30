//! Stütze (`column`): its profile `parameters.size` (0.3 × 0.3 m without one) around the
//! origin, `parameters.height` high (3 m without one).

use std::collections::BTreeMap;

use serde_json::Value;

use super::ComponentModule;
use super::shape::{box_quantities, profile_size};
use crate::component_kind::ComponentKind;
use crate::derived_outputs::BoundingBox;
use crate::numerical_interpretation::number_field;
use crate::{DerivedModel, ProjectSnapshot};

pub(super) struct Column;

impl ComponentModule for Column {
    fn kind(&self) -> ComponentKind {
        ComponentKind::Column
    }

    fn id_prefix(&self) -> &'static str {
        "column"
    }

    fn rules(&self) -> &'static [&'static str] {
        &[
            "Die Stütze steht auf einem Base Storey des Projekts (references.baseStorey).",
            "Die Stütze liegt auf einem Layer des Projekts (layerRef).",
        ]
    }

    fn criteria(&self) -> &'static [&'static str] {
        &["height"]
    }

    fn bounding_box(&self, _snapshot: &ProjectSnapshot, json: &Value) -> Option<BoundingBox> {
        let parameters = json.get("parameters")?;
        let height = number_field(parameters, "height").unwrap_or(3.0);
        let [width, depth] = profile_size(json).unwrap_or([0.3, 0.3]);

        Some(BoundingBox {
            min: [-width / 2.0, -depth / 2.0, 0.0],
            max: [width / 2.0, depth / 2.0, height],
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
