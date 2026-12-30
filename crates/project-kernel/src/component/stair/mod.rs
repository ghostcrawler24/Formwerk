//! Treppe (`stair`, #603): drawn by its Walking Line (Lauflinie, `placement.walkingLine`) from
//! its Base Storey up to its Top Storey, each with an offset. Everything else is a table of
//! fields (`fields.rs`); how the Walking Line splits into runs, landings and steps stands in one
//! place (`layout.rs`), from which the check (`validation.rs`), the Kennwerte, the quantities and
//! the typed parameters for body and plan (`typed.rs`, like the wall's of ADR 0004) read. The
//! parts of its body with their volume follow from these (`parts.rs`, `band.rs`,
//! `handrail.rs`). A stair has no types and stores no height.

mod band;
mod fields;
pub(crate) mod handrail;
pub(crate) mod layout;
mod parameters;
pub(crate) mod parts;
pub(crate) mod typed;
mod validation;

use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::cache_inputs::{
    CacheInput, material_inputs, output_inputs, record_inputs, storey_inputs,
};
use super::contour::contour_key_values;
use super::shape::{aabb_from_points, plan_point, round_length, round_quantity};
use super::{ComponentModule, CriteriaValues};
use crate::component_kind::ComponentKind;
use crate::derived_outputs::BoundingBox;
use crate::numerical_interpretation::round_coordinate;
use crate::object_parameters::{ParameterDefinition, ParameterSetting, ParameterValue};
use crate::plan_area::PlanPart;
use crate::plane::{scale, sub};
use crate::polygon::{Vertex, signed_area};
use crate::representation::string_field;
use crate::validation::ValidationDiagnostic;
use crate::{ChangedRecord, DerivedModel, ProjectKernelError, ProjectRecord, ProjectSnapshot};

pub(crate) use fields::stair_fields;
use handrail::Handrail;
use parts::StairPart;
use typed::{extent, stair_layout, walking_line};

pub(super) struct Stair;

impl ComponentModule for Stair {
    fn kind(&self) -> ComponentKind {
        ComponentKind::Stair
    }

    fn id_prefix(&self) -> &'static str {
        "stair"
    }

    fn rules(&self) -> &'static [&'static str] {
        &[
            "Die Treppe steht auf einem Base Storey des Projekts (references.baseStorey plus baseOffset) und führt zu einem Top Storey (references.topStorey plus topOffset), der höher liegt; ihre Höhe folgt daraus und wird nie gespeichert.",
            "Die Lauflinie (placement.walkingLine) hat mindestens zwei Punkte [x, y] vom Antritt unten zum Austritt oben, keiner auf dem vorigen; walkingLineSide sagt, wo sie im Lauf liegt, aufwärts gesehen: center in der Mitte, left an seiner linken Kante (die Treppe liegt rechts von ihr), right an seiner rechten.",
            "Die Laufbreite (width) ist größer als 0.",
            "Die Anzahl Steigungen folgt aus riserMode: targetRiser nimmt so viele, dass keine höher ist als targetRiser (aufgerundet), stepRule die Anzahl, bei der 2 Steigungen + 1 Auftritt am nächsten bei stepRule liegen (Standard 0.63 m); riserCountOverride (ganze Zahl ab 2) gewinnt.",
            "Alle Steigungen sind gleich hoch (riserHeight = totalHeight / riserCount); die letzte führt auf das obere Geschoss, eine Treppe hat darum eine Trittstufe weniger als Steigungen, und jedes Podest ersetzt eine weitere.",
            "Der Auftritt (going) ist die Länge der Läufe ohne Podeste (runLength) durch die Anzahl Trittstufen, für alle Stufen gleich; goingOverride (größer als 0, bei stepRule kleiner als stepRule) gewinnt, und der letzte Lauf endet dann, wo seine Stufen enden, vor oder nach dem gezeichneten Austritt.",
            "An jedem Knick der Lauflinie liegt ein Podest; es ist an seiner Außenkante landing.length lang (ohne: so lang wie die Laufbreite) und reicht mindestens bis zur Innenecke. Ein Lauf zwischen zwei Podesten hat mindestens drei Steigungen; ist dafür kein Platz, sind beide ein Podest (Halbpodest der U-Treppe).",
            "Jedes Stück der Lauflinie braucht Platz für die Podeste an seinen Enden, die Lauflinie läuft nicht auf sich selbst zurück, und neben den Podesten bleibt Länge für die Stufen.",
            "Die Form (form) ist landing (Podest an jedem Knick); winder (gewendelt) und spiral (Spindel) sind experimentell und noch nicht gebaut, eine solche Treppe ist ein Fehler.",
            "Die Konstruktionsart (construction) ist solid mit Laufplatte (waist) oder stringer mit Wangen (stringer); die Werte von waist gelten nur bei solid, die von stringer nur bei stringer, riser.thickness nur mit riser.closed und die übrigen von handrail nur mit handrail.enabled.",
            "Wangen (stringer) liegen innerhalb der Laufbreite, links, rechts oder beidseitig (stringer.side, aufwärts gesehen); Stufen und Podeste liegen zwischen ihnen. stringer.height misst quer zur Neigung, stringer.thickness quer zum Lauf: eine Wange ist dünner als width, zwei zusammen auch.",
            "Dicken und Höhen von waist, stringer, tread, riser, landing und handrail sind größer als 0, tread.nosing (Unterschneidung) und handrail.wallOffset mindestens 0; tread.thickness ist kleiner als die Steigungshöhe (riserHeight), riser.thickness einer geschlossenen Setzstufe kleiner als der Auftritt (going).",
            "Der Handlauf (handrail) ist ein Rundrohr von 0.042 m Durchmesser, links, rechts oder beidseitig (handrail.side, aufwärts gesehen), innerhalb der Laufbreite: handrail.wallOffset ist der lichte Abstand zur Kante der Treppe und lässt ihm Platz in width, beidseitig in der halben. handrail.height misst senkrecht von der Vorderkante der Stufen und vom Podest bis zu seiner Oberkante und reicht, dass er Stufen und Wangen nicht berührt.",
            "Die Treppe liegt auf einem Layer des Projekts (layerRef), und die Baustoffe ihrer Teile (materialRef von tread, landing, waist, stringer und handrail) nennen bestehende Einträge; Profile gibt es im Projekt noch nicht, handrail.profileRef bleibt darum leer (Standardprofil).",
            "Die Übersicht nennt bei der Treppe baseStorey und topStorey (mit baseOffset und topOffset, wenn nicht 0), walkingLine, walkingLineSide, form, construction, width und berechnet totalHeight, riserCount, riserHeight, going, runLength (Lauflänge ohne Podeste) und landings (Anzahl Podeste); die Länge der gezeichneten Lauflinie ist ohne goingOverride runLength plus die Podeste.",
            "createStair legt eine Treppe aus Lauflinie, Base Storey und Top Storey an, ihre übrigen Werte sind Parameter. changeObjectParameters ändert ihre Werte, nicht die Lauflinie; editWalkingLine ändert die Lauflinie: insertPoint setzt einen Knick auf das Stück segment, movePoint verschiebt den Punkt index, deletePoint löscht ihn, solange zwei Punkte bleiben (von 0 ab dem Antritt gezählt). Verschieben, Drehen und Spiegeln nehmen die Lauflinie mit, Spiegeln tauscht dabei links und rechts (walkingLineSide, stringer.side, handrail.side).",
            "Normwerte prüft Formwerk nicht: Steile Steigungen und schmale Läufe sind weder Fehler noch Warnung. Den Ausschnitt in der Decke darüber macht die Treppe nicht, er ist eine Aussparung der Decke.",
        ]
    }

    fn parameter_list(&self) -> Option<Vec<ParameterDefinition>> {
        Some(stair_fields().parameter_list())
    }

    fn record_path(&self, key: &str) -> Option<String> {
        fields::record_path(key)
    }

    fn criteria(&self) -> &'static [&'static str] {
        &["buildingMaterial", "height"]
    }

    /// What the overview of the AI names of the stair: its Storeys with its offsets from them,
    /// its Walking Line as drawn, width, form and construction, the riser ratio (`riserCount`
    /// risers of `riserHeight` to one `going`), the total height and the length of the runs
    /// without the landings, how many landings it has, and the pen and Line Type of its lines in
    /// plan like those of a wall. Lengths rounded to the millimetre; what follows from the layout
    /// is left out where that cannot be made.
    fn key_values(&self, snapshot: &ProjectSnapshot, json: &Value) -> Vec<(&'static str, Value)> {
        let mut values = Vec::new();
        for (storey, offset) in [
            ("baseStorey", fields::BASE_OFFSET),
            ("topStorey", fields::TOP_OFFSET),
        ] {
            if let Some(id) = json
                .get("references")
                .and_then(|references| string_field(references, storey))
            {
                values.push((storey, json!(id)));
            }
            let length = round_length(fields::length_of(offset, json));
            if length != 0.0 {
                values.push((offset, json!(length)));
            }
        }
        if let Some(line) = walking_line(json) {
            values.push(("walkingLine", line.into_iter().map(plan_point).collect()));
        }
        for key in [
            fields::WALKING_LINE_SIDE,
            fields::FORM,
            fields::CONSTRUCTION,
        ] {
            if let Some(choice) = fields::text_of(key, json) {
                values.push((key, json!(choice)));
            }
        }
        values.push((
            fields::WIDTH,
            json!(round_length(fields::length_of(fields::WIDTH, json))),
        ));
        if let Ok(layout) = stair_layout(snapshot, json) {
            values.extend([
                ("totalHeight", json!(round_length(layout.height()))),
                ("riserCount", json!(layout.riser_count())),
                ("riserHeight", json!(round_length(layout.riser_height()))),
                ("going", json!(round_length(layout.going()))),
                ("runLength", json!(round_length(layout.run_length()))),
                ("landings", json!(layout.landings().len())),
            ]);
        }
        values.extend(contour_key_values(snapshot, json));
        values
    }

    /// Its total height and the Building Materials of the parts it has.
    fn criteria_values<'j>(
        &self,
        snapshot: &ProjectSnapshot,
        json: &'j Value,
    ) -> CriteriaValues<'j> {
        CriteriaValues {
            height: extent(snapshot, json).map(|[base, top]| round_coordinate(top - base)),
            materials: fields::materials(json),
            ..CriteriaValues::default()
        }
    }

    fn named_part_materials(&self, json: &Value) -> Vec<String> {
        fields::named_materials(json)
            .into_iter()
            .map(|(_, material)| material)
            .collect()
    }

    /// The Walking Line keeps its order from the Antritt to the Austritt, so what is on its left
    /// is on its right afterwards: the side of the Walking Line, the stringer and the handrail.
    fn mirror(&self, json: &mut Value) {
        for key in [
            fields::WALKING_LINE_SIDE,
            fields::STRINGER_SIDE,
            fields::HANDRAIL_SIDE,
        ] {
            let pointer = format!("/parameters/{}", key.replace('.', "/"));
            if let Some(side) = json.pointer_mut(&pointer) {
                match side.as_str() {
                    Some("left") => *side = json!("right"),
                    Some("right") => *side = json!("left"),
                    _ => {}
                }
            }
        }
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

    fn validate(
        &self,
        snapshot: &ProjectSnapshot,
        record: &ProjectRecord,
        json: &Value,
    ) -> Vec<ValidationDiagnostic> {
        validation::validate_stair(snapshot, record, json)
    }

    /// Its runs and landings in plan with the nosing of every tread, from its base to its top or
    /// to that of its handrail, which stays inside them in plan.
    fn bounding_box(&self, snapshot: &ProjectSnapshot, json: &Value) -> Option<BoundingBox> {
        let layout = stair_layout(snapshot, json).ok()?;
        let nosing = fields::length_of("tread.nosing", json);
        let noses = layout.runs().iter().flat_map(|run| {
            let back = scale(run.direction(), nosing);
            let fronts = run.steps().iter().flat_map(|step| {
                let [right, _, _, left] = *step.outline();
                [right, left]
            });
            fronts.map(move |front| sub(front, back).map(round_coordinate))
        });
        let steps = layout.steps().flat_map(|step| *step.outline());
        let landings = layout
            .landings()
            .iter()
            .flat_map(|landing| landing.outline().iter().copied());
        let top = Handrail::of(&layout, json)
            .map(|handrail| handrail.rails())
            .unwrap_or_default()
            .iter()
            .map(|rail| round_coordinate(rail.top()))
            .fold(layout.top(), f64::max);
        let points: Vec<[f64; 3]> = steps
            .chain(noses)
            .chain(landings)
            .flat_map(|[x, y]| [[x, y, layout.base()], [x, y, top]])
            .collect();
        Some(aabb_from_points(&points))
    }

    /// Each run with the nosing of its first tread and each landing (#520); the eye between the
    /// runs of a U-shaped stair is no part of it.
    fn plan_parts(&self, snapshot: &ProjectSnapshot, json: &Value) -> Vec<PlanPart> {
        let Ok(layout) = stair_layout(snapshot, json) else {
            return Vec::new();
        };
        let nosing = fields::length_of("tread.nosing", json);
        let runs = layout.runs().iter().filter_map(|run| {
            let [right, _, _, left] = *run.steps().first()?.outline();
            let [_, right_end, left_end, _] = *run.steps().last()?.outline();
            let back = scale(run.direction(), nosing);
            Some(vec![sub(right, back), right_end, left_end, sub(left, back)])
        });
        let landings = layout
            .landings()
            .iter()
            .map(|landing| landing.outline().to_vec());
        runs.chain(landings)
            .map(|outline| {
                let corners = outline
                    .into_iter()
                    .map(|point| Vertex { point, bulge: 0.0 });
                PlanPart::new(corners.collect(), Vec::new())
            })
            .collect()
    }

    /// Its record with what every component refers to, then the Building Materials of its
    /// parts.
    fn shape_inputs(&self, snapshot: &ProjectSnapshot, json: &Value) -> Vec<CacheInput> {
        let mut inputs = record_inputs(snapshot, json);
        inputs.extend(material_inputs(snapshot, fields::materials(json)));
        inputs
    }

    /// Bounding box and quantities follow its Storeys, not its Building Materials.
    fn output_inputs(&self, snapshot: &ProjectSnapshot, json: &Value) -> Vec<CacheInput> {
        let mut inputs = output_inputs(snapshot, json);
        inputs.extend(storey_inputs(snapshot, json));
        inputs
    }

    /// `riserCount`, `runLength` (without the landings), `treadArea` (the going of every tread
    /// times its breadth, the width less the stringers, without the nosing), `landingArea`
    /// (between the stringers as well), `height` (the total height) and `volume`, that of all its
    /// parts (`parts.rs`); none for a stair whose layout cannot be made.
    fn quantities(
        &self,
        _snapshot: &ProjectSnapshot,
        json: &Value,
        derived: &DerivedModel,
    ) -> BTreeMap<String, f64> {
        let Some(stair) = string_field(json, "id").and_then(|id| derived.stair(id)) else {
            return BTreeMap::new();
        };
        let layout = stair.layout();
        let between = stair.step_edge_distances();
        let landing_area: f64 = layout
            .landings()
            .iter()
            .map(|landing| {
                let ring: Vec<Vertex> = landing
                    .outline_between(between)
                    .into_iter()
                    .map(|point| Vertex { point, bulge: 0.0 })
                    .collect();
                signed_area(&ring)
            })
            .sum();
        [
            ("riserCount", f64::from(layout.riser_count())),
            ("runLength", layout.run_length()),
            ("treadArea", layout.run_length() * (between[0] + between[1])),
            ("landingArea", landing_area),
            ("height", layout.height()),
            ("volume", stair.parts().iter().map(StairPart::volume).sum()),
        ]
        .into_iter()
        .map(|(name, value)| (name.to_string(), round_quantity(value)))
        .collect()
    }

    fn lists_quantities(&self) -> bool {
        true
    }
}
