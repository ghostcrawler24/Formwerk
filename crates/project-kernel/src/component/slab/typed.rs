//! Typisierte Deckenparameter (#303, like the wall's of ADR 0004): what the geometry and the
//! scene build a slab from, without reading Project Records, with the cache key under which
//! its bodies are kept.

use std::collections::BTreeMap;

use serde_json::Value;

use super::super::cache_inputs::{CacheInput, input_text};
use super::super::component_module;
use super::super::contour::CUT_CONTOUR_LINE_TYPE_REF;
use super::super::opening::inputs::holes_between;
use super::cover_hatch::{CoverHatch, read_cover_hatch};
use super::cutouts::slab_cutouts;
use super::outline::{OutlinePoint, outline_area, slab_outline, vertices};
use super::reference::slab_reference_offset;
use super::slopes::{SlabSlope, slab_dividers, typed_slopes};
use crate::ai_access::text_without_ai_access;
use crate::component_kind::ComponentKind;
use crate::derivation::{
    DEFAULT_CUT_CONTOUR_PEN, DerivedOutputKind, DerivedOutputMetadata, WallLayer, cut_contour_pen,
    line_type_reference, side_surfaces, total_thickness, wall_layers,
};
use crate::intersection_group::JoinBodies;
use crate::numerical_interpretation::{number_field, round_coordinate};
use crate::plane::Point;
use crate::polygon::{Vertex, encloses_point, holds};
use crate::representation::{ProjectRecord, ProjectSnapshot, Storey, string_field};

/// Typed slab parameters of every slab whose values are readable, in the order of the
/// snapshot's 3D Objects. Readable means: a `references.baseStorey`, an outline (see
/// [`SlabParameters::outline`]), cut-outs that are rings like it, if any, and layers like those of a wall (`parameters.thickness`
/// with an optional Building Material, or an Assembly whose entries exist). Validity is not
/// required; a slab with Validation Errors keeps its parameters as long as they are readable.
pub fn derive_slab_parameters(snapshot: &ProjectSnapshot) -> Vec<SlabParameters> {
    slab_parameters(snapshot, &JoinBodies::of(snapshot))
}

/// The slabs of [`derive_slab_parameters`] with the `join_bodies` of `snapshot`, made before
/// ([`crate::DerivedModel`]).
pub(crate) fn slab_parameters(
    snapshot: &ProjectSnapshot,
    join_bodies: &JoinBodies,
) -> Vec<SlabParameters> {
    snapshot
        .objects()
        .iter()
        .enumerate()
        .filter(|(_, object)| object.kind() == &ComponentKind::Slab)
        .filter_map(|(position, object)| {
            let (record, json) = snapshot.object_record(object)?;
            let partners = join_bodies.all_partners(position);
            let inputs = component_module(object.kind())?.cache_inputs(snapshot, json, &partners);
            let walls = join_bodies.partners(position, &ComponentKind::Wall);
            slab_with_inputs(snapshot, record, json, walls, &inputs)
        })
        .collect()
}

/// The [`derive_slab_parameters`] of the slab with the Project Record `record`, whose JSON is
/// `json`; `None` for one whose values are not readable. It is cut against
/// `intersected_walls`, and `inputs` are those of its cache key.
pub(crate) fn slab_with_inputs(
    snapshot: &ProjectSnapshot,
    record: &ProjectRecord,
    json: &Value,
    intersected_walls: Vec<String>,
    inputs: &[CacheInput],
) -> Option<SlabParameters> {
    let id = string_field(json, "id")?;
    let base_storey = json
        .get("references")
        .and_then(|references| string_field(references, "baseStorey"))?;
    let layers = wall_layers(snapshot, json)?;
    let outline = slab_outline(json)?;
    let thicknesses: Vec<f64> = layers.iter().map(WallLayer::thickness).collect();
    let (slopes, flat_areas) = typed_slopes(
        json,
        &vertices(&outline),
        slab_top(snapshot, json),
        &thicknesses,
    );
    Some(SlabParameters {
        slopes,
        flat_areas,
        slope_dividers: slab_dividers(json).unwrap_or_default(),
        entity_id: id.to_string(),
        base_storey: base_storey.to_string(),
        height: slab_height(snapshot, json),
        reference_offset: slab_reference_offset(snapshot, json).unwrap_or(0.0),
        cover_hatch: read_cover_hatch(json, &outline),
        cut_contour_pen: json
            .get("parameters")
            .map_or(DEFAULT_CUT_CONTOUR_PEN, cut_contour_pen),
        cut_contour_line_type: line_type_reference(json, CUT_CONTOUR_LINE_TYPE_REF),
        side_surfaces: side_surfaces(snapshot, json),
        outline,
        cutouts: slab_cutouts(json)?,
        thickness: total_thickness(layers.iter().map(WallLayer::thickness)),
        layers,
        metadata: DerivedOutputMetadata::new(
            id,
            DerivedOutputKind::SlabParameters,
            &input_text(&text_without_ai_access(record), inputs),
        ),
        holes: holes_in(snapshot, json, &intersected_walls)
            .into_iter()
            .map(|(id, _)| id)
            .collect(),
        intersected_walls,
    })
}

/// The windows and doors in the walls `wall_ids`, which the slab `json` is cut against, whose
/// holes reach into its height (#633), each by its ID with what it gives to the cache key of the
/// slab; all of these walls where the height of the slab cannot be read.
pub(super) fn holes_in(
    snapshot: &ProjectSnapshot,
    json: &Value,
    wall_ids: &[String],
) -> Vec<(String, Vec<CacheInput>)> {
    let heights = component_module(&ComponentKind::Slab)
        .and_then(|module| module.bounding_box(snapshot, json))
        .map_or([f64::NEG_INFINITY, f64::INFINITY], |bounds| {
            [bounds.min[2], bounds.max[2]]
        });
    holes_between(snapshot, wall_ids, heights)
}

/// The height of the reference line of the slab `json`: the elevation of its Base Storey
/// (0 for one the project lacks) plus `parameters.baseOffset` (0 without one).
pub(super) fn slab_height(snapshot: &ProjectSnapshot, json: &Value) -> f64 {
    let base_offset = json
        .get("parameters")
        .and_then(|parameters| number_field(parameters, "baseOffset"))
        .unwrap_or(0.0);
    let elevation = json
        .pointer("/references/baseStorey")
        .and_then(Value::as_str)
        .and_then(|id| snapshot.first_storey(id))
        .map_or(0.0, Storey::elevation);
    elevation + base_offset
}

/// The height of the top face of the slab `json`: its reference line plus the distance of
/// that line below the top (see [`slab_reference_offset`]; 0 where the slab has no valid
/// Reference Side, which validation blocks).
pub(super) fn slab_top(snapshot: &ProjectSnapshot, json: &Value) -> f64 {
    slab_height(snapshot, json) + slab_reference_offset(snapshot, json).unwrap_or(0.0)
}

/// The height of the top face of the slab `json` at `point` in plan, where its outline holds
/// the point and none of its cut-outs encloses it (#348, the slab below a door): its top,
/// lower or higher by the slope of the slope area the point lies in (#314, #315), rounded to
/// 1e-9 m. `None` where the slab is not there or cannot be read.
pub(crate) fn slab_top_at(snapshot: &ProjectSnapshot, json: &Value, point: Point) -> Option<f64> {
    let outline = vertices(&slab_outline(json)?);
    if !holds(&outline, point)
        || slab_cutouts(json)?
            .iter()
            .any(|cutout| encloses_point(&vertices(cutout), point))
    {
        return None;
    }
    let thicknesses: Vec<f64> = wall_layers(snapshot, json)?
        .iter()
        .map(WallLayer::thickness)
        .collect();
    let top = slab_top(snapshot, json);
    let (slopes, _) = typed_slopes(json, &outline, top, &thicknesses);
    // The layers above a layer in slope follow it, so the top falls as far as its face.
    let fall = slopes
        .iter()
        .find(|slope| slope.area.as_ref().is_some_and(|area| holds(area, point)))
        .map_or(0.0, |slope| slope.height - slope.height_at(point));
    Some(round_coordinate(top - fall))
}

/// Parameters of a slab as the kernel interprets its Project Record and the CAD Attributes
/// it references. `metadata().cache_key()` is the slab's ID plus the hash of its Project
/// Record's text, of the entries of its Assembly, Building Materials and their Surfaces, of
/// the ID and elevation of its Base Storey and of the intersection group and visibility of
/// its Layer, and since #316 of the same of every wall it meets
/// ([`SlabParameters::intersected_walls`]), of the values of the walls connected to it and,
/// since #633, of the windows and doors in it whose holes reach into the slab
/// ([`SlabParameters::holes`]): it changes whenever one of them changes, and only then, not with
/// another component.
#[derive(Debug, Clone, PartialEq)]
pub struct SlabParameters {
    entity_id: String,
    base_storey: String,
    height: f64,
    reference_offset: f64,
    outline: Vec<OutlinePoint>,
    cutouts: Vec<Vec<OutlinePoint>>,
    thickness: f64,
    layers: Vec<WallLayer>,
    cover_hatch: Option<CoverHatch>,
    cut_contour_pen: u32,
    cut_contour_line_type: Option<String>,
    side_surfaces: BTreeMap<String, String>,
    slopes: Vec<SlabSlope>,
    flat_areas: Vec<Vec<Vertex>>,
    slope_dividers: Vec<[Point; 2]>,
    metadata: DerivedOutputMetadata,
    intersected_walls: Vec<String>,
    holes: Vec<String>,
}

impl SlabParameters {
    pub fn entity_id(&self) -> &str {
        &self.entity_id
    }

    /// ID of the Base Storey.
    pub fn base_storey(&self) -> &str {
        &self.base_storey
    }

    /// Height of the reference line: the elevation of the Base Storey plus
    /// `parameters.baseOffset` (metres).
    pub fn height(&self) -> f64 {
        self.height
    }

    /// Where the reference line lies, as the distance below the top face (metres): 0 for the
    /// Reference Side `top`, the thickness for `bottom`; 0 where the Reference Side is invalid.
    pub fn reference_offset(&self) -> f64 {
        self.reference_offset
    }

    /// Height of the top face: the reference line plus [`SlabParameters::reference_offset`].
    pub fn top(&self) -> f64 {
        self.height + self.reference_offset()
    }

    /// The outline in plan, a closed ring: `placement.outline`, else the rectangle of
    /// `parameters.size` from the origin, else 1 × 1 m.
    pub fn outline(&self) -> &[OutlinePoint] {
        &self.outline
    }

    /// The cut-outs, `placement.cutouts` (#307): rings like the outline inside it, each a
    /// hole through all layers; cut-out `k` (counted from 1) has the faces
    /// `cutout-<k>-edge-<n>`.
    pub fn cutouts(&self) -> &[Vec<OutlinePoint>] {
        &self.cutouts
    }

    /// The area the outline encloses without the cut-outs (square metres).
    pub fn area(&self) -> f64 {
        outline_area(&self.outline)
            - self
                .cutouts
                .iter()
                .map(|cutout| outline_area(cutout))
                .sum::<f64>()
    }

    /// Total thickness: the sum of the layers' thicknesses (metres).
    pub fn thickness(&self) -> f64 {
        self.thickness
    }

    /// The layers from the top to the bottom, with their Building Materials resolved: of a
    /// slab with direct thickness one core layer, else those of its Assembly in its order.
    /// Typed like those of a wall; their lines in plan and their hatch orientation are those
    /// of a wall layer and mean nothing for a slab yet.
    pub fn layers(&self) -> &[WallLayer] {
        &self.layers
    }

    /// The cover hatch of the slab in plan (#320); `None` without a `coverHatchRef`.
    pub fn cover_hatch(&self) -> Option<&CoverHatch> {
        self.cover_hatch.as_ref()
    }

    /// Number of the pen of the contour in plan, of the outline and the cut-outs
    /// (`parameters.cutContourPen`, #471); pen 1 without one or for a value that is no whole
    /// number, like [`crate::WallParameters::cut_contour_pen`].
    pub fn cut_contour_pen(&self) -> u32 {
        self.cut_contour_pen
    }

    /// ID of the Line Type of the contour (`parameters.cutContourLineTypeRef`, #471), as the
    /// record names it; `None` for a solid line, like
    /// [`crate::WallParameters::cut_contour_line_type`].
    pub fn cut_contour_line_type(&self) -> Option<&str> {
        self.cut_contour_line_type.as_deref()
    }

    /// ID of the Surface the faces named `face` in the geometry (ADR 0007, ADR 0013) show
    /// (#478): the one `parameters.sideSurfaces` gives their side, else the one
    /// `parameters.surface` gives all sides. The sides are `top`, `bottom` and `edge`, the
    /// faces `edge-<n>` of the outline and `cutout-<k>-edge-<n>` of the cut-outs. `None` for a
    /// side without either or whose Surface does not exist, and for every face inside the
    /// slab: they show the Surface of their layer ([`WallLayer::surface`]).
    pub fn side_surface(&self, face: &str) -> Option<&str> {
        let along_edge =
            face.starts_with("edge-") || (face.starts_with("cutout-") && face.contains("-edge-"));
        let side = if along_edge { "edge" } else { face };
        self.side_surfaces.get(side).map(String::as_str)
    }

    /// The slopes (#314) with a direction of length, a slope of 0 or more and a layer the
    /// slab has, in the order of `parameters.slopes`, each with the slope area it slopes
    /// ([`SlabSlope::area`], #315); without slope dividers only the first has one.
    pub fn slopes(&self) -> &[SlabSlope] {
        &self.slopes
    }

    /// The slope areas no slope slopes (#315), which lie flat at [`SlabParameters::top`]:
    /// rings counter-clockwise; without slope dividers the outline of a slab without slope.
    /// The slope areas of [`SlabParameters::slopes`] and these make up the outline.
    pub fn flat_areas(&self) -> &[Vec<Vertex>] {
        &self.flat_areas
    }

    /// The slope dividers (#315), `parameters.slopeDividers`, each `[from, to]` in plan, in
    /// their order; none where the list cannot be read.
    pub fn slope_dividers(&self) -> &[[Point; 2]] {
        &self.slope_dividers
    }

    pub fn metadata(&self) -> &DerivedOutputMetadata {
        &self.metadata
    }

    /// IDs of the walls the slab is cut against, in the order of the snapshot's 3D Objects
    /// (#316): the walls that are cut against it
    /// (`WallParameters::intersected_slabs`). Nothing of it is stored.
    pub fn intersected_walls(&self) -> &[String] {
        &self.intersected_walls
    }

    /// IDs of the windows and doors in these walls whose holes reach into the height of the slab
    /// (#633), e.g. a door down to the foot of a wall that stands in it: there the wall takes
    /// nothing from the slab. The holes of all others lie above or below and do not matter to it.
    pub fn holes(&self) -> &[String] {
        &self.holes
    }
}
