//! Wand (`wall`): its fields as a table (`fields.rs`), „Einstellungen ändern“ and „Wand
//! anlegen“ (`parameters.rs`), its checks (`validation.rs`), its bounding box and quantities
//! (`outputs.rs`) and the connected walls in its cache key (`inputs.rs`). The typed wall
//! parameters for the geometry (ADR 0004) stay in `derivation.rs`.

pub(crate) mod fields;
mod inputs;
mod outputs;
mod parameters;
mod validation;

use std::collections::BTreeMap;

use serde_json::Value;

use super::cache_inputs::{
    CacheInput, hosted_ids, hosted_inputs, met_inputs, record_inputs, storey_output_inputs,
};
use super::opening::inputs::{leg_ids, leg_inputs};
use super::thickness::{thickness_criteria, validate_thickness};
use super::{ComponentModule, CriteriaValues};
use crate::component_kind::ComponentKind;
use crate::derived_outputs::BoundingBox;
use crate::hatch_orientation::validate_wall_hatch_orientation;
use crate::numerical_interpretation::resolved_wall_height;
use crate::object_parameters::{ParameterDefinition, ParameterSetting, ParameterValue};
use crate::plan_area::PlanPart;
use crate::polygon::Vertex;
use crate::representation::string_field;
use crate::side_surfaces::{SurfaceSide, swap_start_and_end};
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

    fn surface_sides(&self) -> &'static [SurfaceSide] {
        &fields::WALL_SIDES
    }

    fn record_path(&self, key: &str) -> Option<String> {
        fields::record_path(key)
    }

    fn key_values(&self, snapshot: &ProjectSnapshot, json: &Value) -> Vec<(&'static str, Value)> {
        outputs::key_values(snapshot, json)
    }

    fn criteria_values<'j>(
        &self,
        snapshot: &ProjectSnapshot,
        json: &'j Value,
    ) -> CriteriaValues<'j> {
        CriteriaValues {
            height: resolved_wall_height(snapshot, json),
            ..thickness_criteria(snapshot, json)
        }
    }

    fn has_connections(&self) -> bool {
        true
    }

    /// Start and end of the axis swap places, so that the left side becomes the right one
    /// twice over and the Reference Side, the order of the layers and the sign of the arc
    /// angle stay valid for the mirror image; the Surfaces of the sides `start` and `end`
    /// swap along, while `left` and `right` stay with their layers (#187).
    fn mirror(&self, json: &mut Value) {
        if let Some(axis) = json
            .pointer_mut("/placement/axis")
            .and_then(Value::as_array_mut)
        {
            axis.reverse();
        }
        swap_start_and_end(json);
    }

    fn standard_values(&self, snapshot: &ProjectSnapshot) -> Option<Vec<ParameterSetting>> {
        Some(fields::standard_values(snapshot))
    }

    fn keeps_preset_thickness(&self) -> bool {
        true
    }

    fn without_line_type(&self, key: &str) -> Option<&'static str> {
        (key == fields::BOUNDARY_LINE_TYPE_REF).then_some("haben den Linientyp ihres Aufbaus")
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

    /// A wall whose foot or head lies in a slab (#316).
    fn cut_against(&self) -> &'static [ComponentKind] {
        static CUT_AGAINST: [ComponentKind; 1] = [ComponentKind::Slab];
        &CUT_AGAINST
    }

    /// What its record refers to and the walls it is connected to, since its corners shape it.
    fn shape_inputs(&self, snapshot: &ProjectSnapshot, json: &Value) -> Vec<CacheInput> {
        let mut inputs = record_inputs(snapshot, json);
        inputs.extend(inputs::connected_inputs(snapshot, json));
        inputs
    }

    /// Its shape, the slabs it is cut against, the openings it hosts (#331) and the second legs of
    /// corner windows in it (#440).
    fn cache_inputs(
        &self,
        snapshot: &ProjectSnapshot,
        json: &Value,
        partners: &[String],
    ) -> Vec<CacheInput> {
        let mut inputs = self.shape_inputs(snapshot, json);
        inputs.extend(met_inputs(snapshot, partners));
        inputs.extend(hosted_inputs(snapshot, json));
        if let Some(id) = string_field(json, "id") {
            inputs.extend(leg_inputs(snapshot, id));
        }
        inputs
    }

    /// The openings it hosts, the corner windows whose second leg lies in it, both with what in
    /// them changes their shape, and the walls it may cross in a third.
    fn searched_components(&self, snapshot: &ProjectSnapshot, json: &Value) -> Option<Vec<String>> {
        let id = string_field(json, "id")?;
        let mut found = hosted_ids(snapshot, id);
        found.push(String::new());
        found.extend(leg_ids(snapshot, id));
        found.push(String::new());
        found.extend(inputs::crossing_ids(snapshot, json));
        Some(found)
    }

    /// Its z and height follow its Storeys too.
    fn output_inputs(&self, snapshot: &ProjectSnapshot, json: &Value) -> Vec<CacheInput> {
        storey_output_inputs(snapshot, json)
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
