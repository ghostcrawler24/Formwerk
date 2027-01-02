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
mod leaning_volume;
pub(crate) mod outline;
mod parameters;
mod quantities;
pub(crate) mod reference;
pub(crate) mod slopes;
pub(crate) mod typed;

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use super::cache_inputs::{CacheInput, met_inputs, storey_output_inputs};
use super::contour::contour_key_values;
use super::placement::turn_bulges;
use super::shape::{aabb_from_points, plan_point, round_length};
use super::thickness::{
    named_cad_attribute, object_thickness, thickness_criteria, thickness_or_assembly,
    validate_thickness,
};
use super::{ComponentModule, CriteriaValues};
use crate::cad_attributes::CadAttributeKind;
use crate::component_kind::ComponentKind;
use crate::derivation::wall_layers;
use crate::derived_outputs::BoundingBox;
use crate::object_parameters::{ParameterDefinition, ParameterSetting, ParameterValue};
use crate::plan_area::PlanPart;
use crate::representation::string_field;
use crate::side_surfaces::{
    ALL_SIDES, SIDE_SURFACES, SurfaceSide, all_sides_surface_id, side_surface_ids,
};
use crate::validation::ValidationDiagnostic;
use crate::{ChangedRecord, DerivedModel, ProjectKernelError, ProjectRecord, ProjectSnapshot};

use crate::polygon::{Vertex, outer_points};
use cutouts::{slab_cutouts, validate_cutouts};
use edge_angle::{ring_at_depth, validate_edge_angles};
use outline::{OutlinePoint, outline_extent, slab_outline, validate_outline, vertices};
pub(crate) use parameters::write_new_slab;
use slopes::slab_slopes;
use typed::slab_top;

/// The outline `outline` for the Kennwerte: each point `[x, y]`, one where an arc starts
/// `{ "point": [x, y], "bulge": b }`.
fn outline_key_value(outline: &[OutlinePoint]) -> Value {
    outline
        .iter()
        .map(|point| {
            if point.bulge == 0.0 {
                plan_point(point.point)
            } else {
                json!({ "point": plan_point(point.point), "bulge": point.bulge })
            }
        })
        .collect()
}

pub(super) struct Slab;

impl ComponentModule for Slab {
    fn kind(&self) -> ComponentKind {
        ComponentKind::Slab
    }

    fn id_prefix(&self) -> &'static str {
        "slab"
    }

    fn rules(&self) -> &'static [&'static str] {
        &[
            "Die Decke steht auf einem Base Storey des Projekts (references.baseStorey); ihre Bezugslinie liegt auf dessen Höhe plus baseOffset, und die Bezugsseite sagt, welche Fläche der Decke das ist.",
            "Die Decke über einem Raum liegt auf dem Geschoss darüber (baseStorey das Geschoss darüber, Bezugsseite top: ihre Oberkante auf dessen Höhe) oder auf dem Geschoss des Raums mit baseOffset gleich der Geschosshöhe (height des Storeys). Wo eine Decke liegt, nennt die Übersicht als top und bottom: die Höhen ihrer Oberkante und ihrer Unterkante über der Projektnull, mit Gefälle die am Startpunkt des Pfeils.",
            "Die Bezugsseite der Decke ist top, bottom, center, layer oder free (fehlt sie: top); layer braucht einen Aufbau, referenceLayerBoundary ist eine Grenze zwischen zwei seiner Schichten (von oben gezählt), und referenceOffset liegt zwischen 0 und der Gesamtdicke, gemessen ab der Oberkante.",
            "Der Umriss (placement.outline) ist ein geschlossener Ring aus mindestens drei Punkten mit Fläche, je mit point [x, y] und bulge des Abschnitts zum nächsten Punkt (0 gerade, sonst ein Bogen: Tangens eines Viertels des Zentriwinkels, positiv gegen den Uhrzeigersinn; ein Kreis sind zwei Punkte mit bulge 1), der sich nicht selbst schneidet oder berührt; eine Decke hat entweder einen Umriss oder das alte Rechteck parameters.size, nie beides.",
            "Die Aussparungen (placement.cutouts) sind Ringe im Format des Umrisses und gehen durch alle Schichten; jede liegt innerhalb des Umrisses, ohne ihn zu berühren, und überlappt oder berührt keine andere.",
            "Die Deckschraffur (coverHatchRef) nennt ein Schraffur-Muster für Deckschraffur (useWith cover); coverForegroundPen und coverBackgroundPen (Nummer oder null) sind ihre Stifte, coverHatchOrientation ist global, element oder distorted, und distorted braucht parameters.coverHatchFrame, drei Punkte [Ursprung, Punkt der x-Achse, Punkt der y-Achse], die nicht auf einer Geraden liegen.",
            "Die Decke hat entweder eine Dicke (thickness) oder einen Aufbau (assemblyRef) für Decken, nie beides.",
            "Ein Gefälle (parameters.slopes, höchstens eines ohne Teilungslinien) ist ein Pfeil mit start [x, y], direction [dx, dy] (Länge > 0, die Richtung, in die die Decke fällt), slope als Verhältnis ab 0 (0.02 = 2 %) und optional layer, der Nummer der Schicht von oben, die im Gefälle liegt (ohne: die ganze Decke); am Startpunkt liegt die Decke wie ohne Gefälle. Bei einem Flachdach (function flatRoof) unter minimumSlope der Projekt-Einstellungen gibt es eine Warnung.",
            "Teilungslinien (parameters.slopeDividers, je from [x, y] und to [x, y]) sind Strecken innerhalb des Umrisses, die auf dem Umriss oder einer anderen Teilungslinie enden; sie teilen den Umriss in Gefälleflächen. Der Startpunkt jedes Pfeils liegt in der Decke, jede Gefällefläche hat höchstens einen Pfeil (ohne Pfeil liegt sie eben, bis sie ihren bekommt), und benachbarte Gefälleflächen mit Pfeil treffen sich an ihrer Teilungslinie auf gleicher Höhe.",
            "Die Decke liegt auf einem Layer des Projekts (layerRef), und ihre Verweise auf Baustoff, Aufbau, Linientyp und Oberflächen nennen bestehende Einträge der CAD-Attribute.",
            "Der Konturstift (parameters.cutContourPen, 1 bis 255, ohne: Stift 1) und der Linientyp der Kontur (parameters.cutContourLineTypeRef, ohne: durchgezogen) zeichnen den Umriss und die Aussparungen im Grundriss.",
            "Eine Oberfläche (parameters.surface) gilt für alle Seiten der Decke; parameters.sideSurfaces gibt der Oberseite (top), der Unterseite (bottom) und allen Kanten zusammen (edge, Umriss und Aussparungen) je eine eigene, die vorgeht. Eine Seite ohne beides und die Flächen im Innern zeigen den Baustoff ihrer Schicht.",
        ]
    }

    fn criteria(&self) -> &'static [&'static str] {
        &["assembly", "buildingMaterial", "thickness", "function"]
    }

    /// What the overview of the AI names of the slab (#435): its outline, each point `[x, y]`,
    /// one where an arc starts `{ point, bulge }`; the number of its cut-outs; its thickness
    /// or Assembly; the heights of its top and its bottom above the project zero without slope
    /// (`top`, `bottom`, #564), which with a slope are those at the start of its arrow; its
    /// slopes with start, direction and ratio, only if it has any; the pen of its contour, its
    /// Line Type only if it is not the standard, and the Surface of all sides (`surface`) or of its
    /// sides (`sideSurfaces`), only if it has any (#480); and its net area and net volume
    /// (#318). Lengths rounded to the millimetre; nothing of it is stored.
    fn key_values(&self, snapshot: &ProjectSnapshot, json: &Value) -> Vec<(&'static str, Value)> {
        let mut values = Vec::new();
        if let Some(outline) = slab_outline(json) {
            values.push(("outline", outline_key_value(&outline)));
        }
        if let Some(cutouts) = slab_cutouts(json) {
            values.push(("cutouts", json!(cutouts.len())));
        }
        values.extend(thickness_or_assembly(snapshot, json));
        let top = slab_top(snapshot, json);
        let height = |value: f64| json!(round_length(value) + 0.0);
        values.push(("top", height(top)));
        if let Some(thickness) = object_thickness(snapshot, json) {
            values.push(("bottom", height(top - thickness)));
        }
        let slopes: Vec<Value> = slab_slopes(json)
            .unwrap_or_default()
            .iter()
            .filter_map(|slope| {
                Some(json!({
                    "start": plan_point(slope.start),
                    "direction": plan_point(slope.unit_direction()?),
                    "slope": slope.slope,
                }))
            })
            .collect();
        if !slopes.is_empty() {
            values.push(("slopes", Value::Array(slopes)));
        }
        values.extend(contour_key_values(snapshot, json));
        let surface = |id: &str| named_cad_attribute(snapshot, CadAttributeKind::Surface, id);
        if let Some(surface) = all_sides_surface_id(json).and_then(surface) {
            values.push((ALL_SIDES, surface));
        }
        let sides: Map<String, Value> = side_surface_ids(json)
            .into_iter()
            .filter_map(|(side, id)| Some((side.to_string(), surface(id)?)))
            .collect();
        if !sides.is_empty() {
            values.push((SIDE_SURFACES, Value::Object(sides)));
        }
        let quantities = quantities::slab_quantities(snapshot, json);
        values.extend(
            ["areaNet", "volumeNet"]
                .into_iter()
                .filter_map(|name| Some((name, json!(*quantities.get(name)?)))),
        );
        values
    }

    fn parameter_list(&self) -> Option<Vec<ParameterDefinition>> {
        Some(fields::slab_fields().parameter_list())
    }

    fn surface_sides(&self) -> &'static [SurfaceSide] {
        &fields::SLAB_SIDES
    }

    fn record_path(&self, key: &str) -> Option<String> {
        fields::record_path(key)
    }

    /// „Dicke oder Aufbau“ and the function, `floor` without one.
    fn criteria_values<'j>(
        &self,
        snapshot: &ProjectSnapshot,
        json: &'j Value,
    ) -> CriteriaValues<'j> {
        CriteriaValues {
            function: json
                .get("parameters")
                .and_then(|parameters| string_field(parameters, "function"))
                .or(Some("floor")),
            ..thickness_criteria(snapshot, json)
        }
    }

    /// The outline and the cut-outs keep the order of their points, so their pieces keep
    /// their numbers; their arcs bulge to the other side.
    fn mirror(&self, json: &mut Value) {
        turn_bulges(json);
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

    /// The outline and then the cut-outs, whose area the slab does not cover.
    fn join_plan(&self, _snapshot: &ProjectSnapshot, json: &Value) -> Option<Vec<Vec<Vertex>>> {
        let rings = slab_outline(json).map(|outline| {
            std::iter::once(outline)
                .chain(slab_cutouts(json).unwrap_or_default())
                .map(|ring| vertices(&ring))
                .collect()
        });
        Some(rings.unwrap_or_default())
    }

    /// Its shape, the walls it is cut against and the openings in these whose holes reach into
    /// it ([`typed::holes_in`]).
    fn cache_inputs(
        &self,
        snapshot: &ProjectSnapshot,
        json: &Value,
        partners: &[String],
    ) -> Vec<CacheInput> {
        let mut inputs = self.shape_inputs(snapshot, json);
        inputs.extend(met_inputs(snapshot, partners));
        let holes = typed::holes_in(snapshot, json, partners);
        inputs.extend(holes.into_iter().flat_map(|(_, inputs)| inputs));
        inputs
    }

    /// Its top follows its Base Storey too.
    fn output_inputs(&self, snapshot: &ProjectSnapshot, json: &Value) -> Vec<CacheInput> {
        storey_output_inputs(snapshot, json)
    }

    /// The outline without the cut-outs; how far its edges lean out (#313) does not count.
    fn plan_parts(&self, _snapshot: &ProjectSnapshot, json: &Value) -> Vec<PlanPart> {
        let cutouts = slab_cutouts(json).unwrap_or_default();
        slab_outline(json)
            .map(|outline| {
                let cutouts = cutouts.iter().map(|ring| vertices(ring)).collect();
                PlanPart::new(vertices(&outline), cutouts)
            })
            .into_iter()
            .collect()
    }

    /// The quantities of `quantities.rs` (#318): `areaGross`, `areaNet`, `perimeter`,
    /// `edgeArea`, `volumeNet`, per layer `layer<n>Area` and `layer<n>Volume`, and the older
    /// `area`, `thickness` and `volume`.
    fn quantities(
        &self,
        snapshot: &ProjectSnapshot,
        json: &Value,
        _derived: &DerivedModel,
    ) -> BTreeMap<String, f64> {
        quantities::slab_quantities(snapshot, json)
    }

    fn lists_quantities(&self) -> bool {
        true
    }
}
