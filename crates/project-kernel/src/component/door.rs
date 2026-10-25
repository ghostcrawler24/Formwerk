//! Tür (`door`): an opening in a wall (see `opening.rs`), its height above the floor of the
//! wall in `parameters.thresholdHeight` (Schwellenhöhe).

use std::collections::BTreeMap;

use serde_json::Value;

use super::{ComponentModule, opening};
use crate::component_kind::ComponentKind;
use crate::derived_outputs::BoundingBox;
use crate::validation::ValidationDiagnostic;
use crate::{ProjectRecord, ProjectSnapshot};

pub(super) struct Door;

impl ComponentModule for Door {
    fn kind(&self) -> ComponentKind {
        ComponentKind::Door
    }

    fn validate(
        &self,
        snapshot: &ProjectSnapshot,
        record: &ProjectRecord,
        json: &Value,
    ) -> Vec<ValidationDiagnostic> {
        opening::validate(snapshot, record, json, &self.kind(), "thresholdHeight")
    }

    fn bounding_box(&self, snapshot: &ProjectSnapshot, json: &Value) -> Option<BoundingBox> {
        opening::bounding_box(snapshot, json)
    }

    fn quantities(&self, snapshot: &ProjectSnapshot, json: &Value) -> BTreeMap<String, f64> {
        opening::quantities(snapshot, json)
    }
}
