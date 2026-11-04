//! Tür (`door`): an opening in a wall (see `opening/`), its height above the floor of the
//! wall in `parameters.thresholdHeight` (Schwellenhöhe), its fields as a table (`fields.rs`,
//! #335: hinge side and swing side, leaf, block frame, with the clear size and the direction
//! of rotation after DIN computed from them, their bounds checked here) and „Tür anlegen“
//! (`door_creation.rs`).

pub(crate) mod fields;

use std::collections::BTreeMap;

use serde_json::Value;

use super::{ComponentModule, opening};
use crate::component_kind::ComponentKind;
use crate::connection::RecordEdits;
use crate::derived_outputs::BoundingBox;
use crate::object_parameters::{
    ParameterDefinition, ParameterSetting, ParameterValue, check_condition, component, values_of,
};
use crate::representation::string_field;
use crate::validation::ValidationDiagnostic;
use crate::{ChangedRecord, ProjectKernelError, ProjectRecord, ProjectSnapshot};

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
            "Die Tür ist eine einflügelige Drehflügeltür: die Bandseite (hingeSide) ist die Kante der Öffnung zum Anfang der Wandachse (left) oder zu ihrem Ende (right), die Aufschlagseite (swingSide) die Wandseite, left oder right gesehen vom Anfang der Achse zum Ende, zu der das Türblatt aufgeht; ohne sie je left.",
            "Die Drehrichtung nach DIN (handing, dinLeft oder dinRight, gesehen von der Aufschlagseite) und das lichte Maß (clearWidth, clearHeight: Rohbaumaß minus Einbaufuge und Ansichtsbreite der Blockzarge links, rechts und oben) sind berechnet, nie gespeichert.",
            "Türblatt (leaf.thickness) und Blockzarge (doorFrame.width, doorFrame.depth) sind größer als 0; die Einbauposition (insetReference, insetOffset) legt die Zarge in die Tiefe der Wand.",
            "Die Tür liegt auf einem Layer des Projekts (layerRef).",
        ]
    }

    fn parameter_list(&self) -> Option<Vec<ParameterDefinition>> {
        Some(fields::door_fields().parameter_list())
    }

    fn record_path(&self, key: &str) -> Option<String> {
        fields::record_path(key)
    }

    fn standard_values(&self, snapshot: &ProjectSnapshot) -> Option<Vec<ParameterSetting>> {
        Some(fields::standard_values(snapshot))
    }

    fn read(&self, _snapshot: &ProjectSnapshot, json: &Value, key: &str) -> Option<ParameterValue> {
        fields::value_of(key, json)
    }

    /// The settings written into the records of the doors at the paths of their fields; a
    /// setting whose condition does not hold afterwards is an invalid change.
    fn write(
        &self,
        snapshot: &ProjectSnapshot,
        entity_ids: &[String],
        settings: &[ParameterSetting],
    ) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
        let mut edits = RecordEdits::new(snapshot);
        for id in entity_ids {
            let (_, list, _) = component(snapshot, id)?;
            let json = edits
                .object_mut(id)
                .expect("a component with a readable record can be edited");
            opening::height::keep_fixed_edge(json, settings);
            for setting in settings {
                fields::write(json, setting);
            }
            let values = values_of(self, snapshot, &list, json);
            for setting in settings.iter().filter(|setting| setting.value.is_some()) {
                check_condition(&list, &values, id, &setting.key)?;
            }
        }
        let mut records = edits.into_changed_records();
        records.retain(|record| record.before() != record.after());
        Ok(records)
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
        let mut diagnostics =
            opening::validate(snapshot, record, json, &self.kind(), "thresholdHeight");
        let id = string_field(json, "id").unwrap_or("<unknown>");
        diagnostics.extend(fields::bound_errors(json).into_iter().map(|message| {
            ValidationDiagnostic::error(
                Some(record.relative_path().to_path_buf()),
                format!("door opening {id} {message}"),
            )
        }));
        diagnostics
    }

    fn bounding_box(&self, snapshot: &ProjectSnapshot, json: &Value) -> Option<BoundingBox> {
        opening::bounding_box(snapshot, json)
    }

    fn quantities(&self, snapshot: &ProjectSnapshot, json: &Value) -> BTreeMap<String, f64> {
        opening::quantities(snapshot, json)
    }
}
