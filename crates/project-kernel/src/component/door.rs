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

    fn rules(&self) -> &'static [&'static str] {
        &[
            "Die Tür ist ein Subblock einer bestehenden Wand (references.hostRef) und liegt in deren Koordinaten (placement.coordinateFrame host).",
            "Die Öffnung soll ganz in ihrer Wand liegen: ihre Mitte (centerDistanceAlongHost) mindestens die halbe Breite vom Anfang und vom Ende der Achse, Schwellenhöhe (thresholdHeight) ab 0 und plus Höhe nicht höher als die Wand. Ragt sie heraus, ist das nur eine Warnung (Code openingDoesNotFit); die Öffnung bleibt, wie sie ist.",
            "Zwei Öffnungen derselben Wand dürfen sich nicht überschneiden (Fehler, Code openingsOverlap); Öffnungen, die sich nur berühren oder übereinander liegen, sind gültig.",
            "Die Schwellenhöhe (thresholdHeight) misst von der Unterkante der Wand, der Höhe ihrer Achse (Base Storey plus baseOffset), bis zur Unterkante der Öffnung; deren Oberkante liegt um ihre Höhe (opening.height) darüber.",
            "Die Tür liegt auf einem Layer des Projekts (layerRef).",
        ]
    }

    fn key_values(&self, snapshot: &ProjectSnapshot, json: &Value) -> Vec<(&'static str, Value)> {
        opening::key_values(snapshot, json)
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
