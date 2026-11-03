//! Decke (`slab`): its outline as a ring of points with bulges (`outline.rs`, ADR 0013),
//! its cut-outs in the same format (`cutouts.rs`, #307), „Dicke oder Aufbau“ like a wall (see
//! `thickness.rs`) and its Layer as a table of fields (`fields.rs`), „Decke anlegen“
//! (`parameters.rs`) and the typed slab parameters for the geometry (`typed.rs`, like the
//! wall's of ADR 0004). Its reference line lies on its Base Storey plus
//! `parameters.baseOffset`, the Reference Side (`reference.rs`, #305) says which line of the
//! slab that is; the old rectangle `parameters.size` still reads as an outline
//! from the origin.

pub(crate) mod cover_hatch;
pub(crate) mod cutouts;
pub(crate) mod edge_angle;
mod fields;
pub(crate) mod outline;
mod parameters;
pub(crate) mod reference;
pub(crate) mod slopes;
pub(crate) mod typed;

use std::collections::BTreeMap;

use serde_json::Value;

use super::ComponentModule;
use super::shape::{aabb_from_points, round_quantity};
use super::thickness::{object_thickness, validate_thickness};
use crate::component_kind::ComponentKind;
use crate::derivation::wall_layers;
use crate::derived_outputs::BoundingBox;
use crate::object_parameters::{ParameterDefinition, ParameterSetting, ParameterValue};
use crate::validation::ValidationDiagnostic;
use crate::{ChangedRecord, ProjectKernelError, ProjectRecord, ProjectSnapshot};

use crate::polygon::outer_points;
use cutouts::{slab_cutouts, validate_cutouts};
use edge_angle::{prism_volume, ring_at_depth, validate_edge_angles};
use outline::{outline_area, outline_extent, slab_outline, validate_outline, vertices};
pub(crate) use parameters::write_new_slab;
use typed::slab_top;

pub(super) struct Slab;

impl ComponentModule for Slab {
    fn kind(&self) -> ComponentKind {
        ComponentKind::Slab
    }

    fn rules(&self) -> &'static [&'static str] {
        &[
            "Die Decke steht auf einem Base Storey des Projekts (references.baseStorey); ihre Bezugslinie liegt auf dessen Höhe plus baseOffset, und die Bezugsseite sagt, welche Fläche der Decke das ist.",
            "Die Bezugsseite der Decke ist top, bottom, center, layer oder free (fehlt sie: top); layer braucht einen Aufbau, referenceLayerBoundary ist eine Grenze zwischen zwei seiner Schichten (von oben gezählt), und referenceOffset liegt zwischen 0 und der Gesamtdicke, gemessen ab der Oberkante.",
            "Der Umriss (placement.outline) ist ein geschlossener Ring aus mindestens drei Punkten mit Fläche, je mit point [x, y] und bulge des Abschnitts zum nächsten Punkt (0 gerade, sonst ein Bogen: Tangens eines Viertels des Zentriwinkels, positiv gegen den Uhrzeigersinn; ein Kreis sind zwei Punkte mit bulge 1), der sich nicht selbst schneidet oder berührt; eine Decke hat entweder einen Umriss oder das alte Rechteck parameters.size, nie beides.",
            "Die Aussparungen (placement.cutouts) sind Ringe im Format des Umrisses und gehen durch alle Schichten; jede liegt innerhalb des Umrisses, ohne ihn zu berühren, und überlappt oder berührt keine andere.",
            "Die Deckschraffur (coverHatchRef) nennt ein Schraffur-Muster für Deckschraffur (useWith cover); coverForegroundPen und coverBackgroundPen (Nummer oder null) sind ihre Stifte, coverHatchOrientation ist global, element oder distorted, und distorted braucht parameters.coverHatchFrame, drei Punkte [Ursprung, Punkt der x-Achse, Punkt der y-Achse], die nicht auf einer Geraden liegen.",
            "Die Decke hat entweder eine Dicke (thickness) oder einen Aufbau (assemblyRef) für Decken, nie beides.",
            "Ein Gefälle (parameters.slopes, höchstens eines ohne Teilungslinien) ist ein Pfeil mit start [x, y], direction [dx, dy] (Länge > 0, die Richtung, in die die Decke fällt), slope als Verhältnis ab 0 (0.02 = 2 %) und optional layer, der Nummer der Schicht von oben, die im Gefälle liegt (ohne: die ganze Decke); am Startpunkt liegt die Decke wie ohne Gefälle. Bei einem Flachdach (function flatRoof) unter minimumSlope der Projekt-Einstellungen gibt es eine Warnung.",
            "Teilungslinien (parameters.slopeDividers, je from [x, y] und to [x, y]) sind Strecken innerhalb des Umrisses, die auf dem Umriss oder einer anderen Teilungslinie enden; sie teilen den Umriss in Gefälleflächen. Der Startpunkt jedes Pfeils liegt in der Decke, jede Gefällefläche hat höchstens einen Pfeil (ohne Pfeil liegt sie eben, bis sie ihren bekommt), und benachbarte Gefälleflächen mit Pfeil treffen sich an ihrer Teilungslinie auf gleicher Höhe.",
            "Die Decke liegt auf einem Layer des Projekts (layerRef), und ihre Verweise auf Baustoff und Aufbau nennen bestehende Einträge der CAD-Attribute.",
        ]
    }

    fn parameter_list(&self) -> Option<Vec<ParameterDefinition>> {
        Some(fields::slab_fields().parameter_list())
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

    fn write(
        &self,
        snapshot: &ProjectSnapshot,
        entity_ids: &[String],
        settings: &[ParameterSetting],
    ) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
        parameters::write_settings(snapshot, entity_ids, settings)
    }

    /// „Dicke oder Aufbau“, the Reference Side, the outline, the cut-outs, their edge angles
    /// (#313), then the cover hatch.
    fn validate(
        &self,
        snapshot: &ProjectSnapshot,
        record: &ProjectRecord,
        json: &Value,
    ) -> Vec<ValidationDiagnostic> {
        let mut diagnostics = Vec::new();
        validate_thickness(record, json, &self.kind(), &mut diagnostics);
        reference::validate_reference_side(record, json, snapshot, &mut diagnostics);
        validate_outline(record, json, &mut diagnostics);
        validate_cutouts(record, json, &mut diagnostics);
        validate_edge_angles(
            record,
            json,
            object_thickness(snapshot, json),
            &mut diagnostics,
        );
        cover_hatch::validate_cover_hatch(record, json, snapshot, &mut diagnostics);
        slopes::validate_slopes(record, json, snapshot, &mut diagnostics);
        diagnostics
    }

    /// The outline in plan with its arcs, from the top on the Base Storey down by the
    /// thickness; with a slope (#314) from the lowest to the highest point of the slab in it,
    /// each slope over its slope area (#315); as far as its edges lean out (#313) at the bottom
    /// and, where a slope lifts it above the top, at the top.
    fn bounding_box(&self, snapshot: &ProjectSnapshot, json: &Value) -> Option<BoundingBox> {
        let thickness = object_thickness(snapshot, json)?;
        let top = slab_top(snapshot, json);
        let outline = slab_outline(json)?;
        let thicknesses: Vec<f64> = wall_layers(snapshot, json)
            .unwrap_or_default()
            .iter()
            .map(|layer| layer.thickness())
            .collect();
        let (slopes, flat_areas) =
            slopes::typed_slopes(json, &vertices(&outline), top, &thicknesses);
        // Each slope over its slope area (#315), a flat slope area or a slab without slope
        // from its top down by the thickness.
        let [low, high] = slopes
            .iter()
            .filter_map(|slope| {
                let area = slope.area.as_ref()?;
                Some(slopes::z_extent(slope, area, top, thickness))
            })
            .chain((!flat_areas.is_empty()).then_some([top - thickness, top]))
            .fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], [l, h]| {
                [low.min(l), high.max(h)]
            });
        // The plane of a leaning face goes through its edge on the top (#313).
        let extent_at = |height: f64| {
            ring_at_depth(&outline, top - height, false)
                .map_or_else(|| outline_extent(&outline), |ring| outer_points(&ring))
        };
        let points: Vec<[f64; 3]> = extent_at(high)
            .into_iter()
            .map(|[x, y]| [x, y, high])
            .chain(extent_at(low).into_iter().map(|[x, y]| [x, y, low]))
            .collect();
        Some(aabb_from_points(&points))
    }

    fn quantities(&self, snapshot: &ProjectSnapshot, json: &Value) -> BTreeMap<String, f64> {
        let mut quantities = BTreeMap::new();
        let Some(outline) = slab_outline(json) else {
            return quantities;
        };
        let cutouts = slab_cutouts(json).unwrap_or_default();
        // Without the cut-outs, which lie inside the outline apart from each other.
        let area = outline_area(&outline)
            - cutouts
                .iter()
                .map(|cutout| outline_area(cutout))
                .sum::<f64>();
        quantities.insert("area".to_string(), round_quantity(area));

        if let Some(thickness) = object_thickness(snapshot, json) {
            quantities.insert("thickness".to_string(), round_quantity(thickness));
            // The prisms with their edges leaning (#313), upright the area times the thickness.
            let volume = prism_volume(&outline, thickness, false)
                - cutouts
                    .iter()
                    .map(|cutout| prism_volume(cutout, thickness, true))
                    .sum::<f64>();
            quantities.insert("volume".to_string(), round_quantity(volume));
        }
        quantities
    }
}
