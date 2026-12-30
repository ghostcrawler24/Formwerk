//! Wand (`wall`): its fields as a table (`fields.rs`), „Einstellungen ändern“ and „Wand
//! anlegen“ (`parameters.rs`), its checks (`validation.rs`) and its bounding box and
//! quantities (`outputs.rs`). The typed wall parameters for the geometry (ADR 0004) stay in
//! `derivation.rs`.

pub(crate) mod fields;
mod outputs;
mod parameters;
mod validation;

use std::collections::BTreeMap;

use serde_json::Value;

use super::ComponentModule;
use super::thickness::validate_thickness;
use crate::component_kind::ComponentKind;
use crate::derived_outputs::BoundingBox;
use crate::hatch_orientation::validate_wall_hatch_orientation;
use crate::object_parameters::{ParameterDefinition, ParameterSetting, ParameterValue};
use crate::plan_area::PlanPart;
use crate::polygon::Vertex;
use crate::validation::ValidationDiagnostic;
use crate::{ChangedRecord, DerivedModel, ProjectKernelError, ProjectRecord, ProjectSnapshot};

pub(in crate::component) use outputs::{plan_piece, wall_faces};
pub(crate) use parameters::write_new_wall;

pub(super) struct Wall;

impl ComponentModule for Wall {
    fn kind(&self) -> ComponentKind {
        ComponentKind::Wall
    }

    fn id_prefix(&self) -> &'static str {
        "wall"
    }

    fn rules(&self) -> &'static [&'static str] {
        &[
            "Die Wand steht auf einem Base Storey des Projekts (references.baseStorey), und ihre Achse liegt auf dessen Höhe plus baseOffset.",
            "Mit einem Top Storey (references.topStorey) hat die Wand keine eigene Höhe; ihre Höhe bis zum Top Storey plus topOffset muss grösser als 0 sein.",
            "Die Wand liegt auf einem Layer des Projekts (layerRef), und ihre Verweise auf Baustoff, Aufbau, Linientypen und Oberflächen nennen bestehende Einträge der CAD-Attribute.",
            "Die Wand hat entweder eine Dicke (thickness) oder einen Aufbau (assemblyRef) für Wände, nie beides.",
            "Die Bezugsseite layer braucht einen Aufbau; referenceLayerBoundary ist eine Grenze zwischen zwei seiner Schichten, und referenceOffset liegt zwischen 0 und der Gesamtdicke.",
            "Links und rechts gelten in Richtung der Achse, vom Anfang (placement.axis[0]) zum Ende gesehen: Mit der Bezugsseite left ist die Achse die linke Längsseite und die Wand liegt rechts davon, mit right umgekehrt; die Schichten des Aufbaus liegen von links nach rechts, und referenceLayerBoundary und referenceOffset zählen von links.",
            "Innen und außen: Die Außenseite einer Wand ist die Seite, left oder right gesehen vom Anfang ihrer Achse zum Ende, die vom umschlossenen Bereich weg zeigt. In einem geschlossenen Wandzug, der im Grundriss gegen den Uhrzeigersinn läuft, ist das rechts (right), im Uhrzeigersinn links (left). Fenster und Tür nennen die Außenseite ihrer Wand in der Übersicht als exteriorDirection, einen Einheitsvektor im Grundriss von der Wand nach außen (das Fenster aus seiner exteriorSide, die Tür aus den Wänden um sie).",
            "Eine Verbindung (references.connections) nennt eine andere bestehende Wand, die zurück verbunden ist; verbundene Enden treffen sich im Grundriss, und ein T-Anschluss liegt auf der Bezugslinie zwischen den Enden der anderen Wand.",
        ]
    }

    fn criteria(&self) -> &'static [&'static str] {
        &[
            "assembly",
            "buildingMaterial",
            "height",
            "thickness",
            "connectedTo",
        ]
    }

    fn parameter_list(&self) -> Option<Vec<ParameterDefinition>> {
        Some(fields::parameter_list())
    }

    fn surface_sides(&self) -> &'static [(&'static str, &'static str)] {
        &fields::WALL_SIDES
    }

    fn record_path(&self, key: &str) -> Option<String> {
        fields::record_path(key)
    }

    fn key_values(&self, snapshot: &ProjectSnapshot, json: &Value) -> Vec<(&'static str, Value)> {
        outputs::key_values(snapshot, json)
    }

    fn standard_values(&self, snapshot: &ProjectSnapshot) -> Option<Vec<ParameterSetting>> {
        Some(fields::standard_values(snapshot))
    }

    fn read(&self, snapshot: &ProjectSnapshot, json: &Value, key: &str) -> Option<ParameterValue> {
        fields::value_of(snapshot, key, json)
    }

    fn write(
        &self,
        snapshot: &ProjectSnapshot,
        entity_ids: &[String],
        settings: &[ParameterSetting],
    ) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
        parameters::write_settings(snapshot, entity_ids, settings)
    }

    /// „Dicke oder Aufbau“, axis and height, Reference Side, inclination, connections and the
    /// orientation of the cut hatch, in this order.
    fn validate(
        &self,
        snapshot: &ProjectSnapshot,
        record: &ProjectRecord,
        json: &Value,
    ) -> Vec<ValidationDiagnostic> {
        let mut diagnostics = Vec::new();
        validate_thickness(record, json, &self.kind(), &mut diagnostics);
        validation::validate_axis_and_height(record, json, snapshot, &mut diagnostics);
        validation::validate_reference_side(record, json, snapshot, &mut diagnostics);
        validation::validate_inclination(record, json, &mut diagnostics);
        validation::validate_connections(record, json, snapshot, &mut diagnostics);
        validate_wall_hatch_orientation(record, json, &mut diagnostics);
        diagnostics
    }

    fn bounding_box(&self, snapshot: &ProjectSnapshot, json: &Value) -> Option<BoundingBox> {
        outputs::bounding_box(snapshot, json)
    }

    fn join_plan(&self, snapshot: &ProjectSnapshot, json: &Value) -> Option<Vec<Vec<Vertex>>> {
        Some(
            outputs::plan_footprint(snapshot, json)
                .into_iter()
                .collect(),
        )
    }

    fn plan_parts(&self, snapshot: &ProjectSnapshot, json: &Value) -> Vec<PlanPart> {
        outputs::plan_parts(snapshot, json)
    }

    fn quantities(
        &self,
        snapshot: &ProjectSnapshot,
        json: &Value,
        _derived: &DerivedModel,
    ) -> BTreeMap<String, f64> {
        outputs::quantities(snapshot, json)
    }
}
