use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use crate::cad_attributes::{CadAttributeKind, LayerKind};
use crate::connection::{WallConnections, wall_connections};
use crate::hatch_orientation::{HatchFrame, HatchOrientation, layer_hatch_orientation};
use crate::intersection_group::{intersected_connections, layer_derivation_input};
use crate::numerical_interpretation::{
    lean_across_axis, number_field, point3, resolved_wall_height, round_coordinate, wall_arc_angle,
    wall_axis, wall_axis_arc, wall_axis_length, wall_inclination, wall_reference_side,
    wall_top_storey,
};
use crate::representation::{
    CadAttribute, EntityKind, Object3d, ProjectRecord, ProjectSnapshot,
    deduplicate_preserving_order, object_host_reference, string_field,
    view_object_reference_groups,
};
use crate::side_surfaces::{WALL_SIDES, all_sides_surface_id, side_surface_ids};

const DERIVED_OUTPUT_GENERATOR_VERSION: &str = "project-kernel-derived-outputs-v4";

pub fn derive_project_outputs(snapshot: &ProjectSnapshot) -> DerivedProjectOutputs {
    let mut bounding_geometry = Vec::new();
    let mut quantity_summaries = Vec::new();
    let mut generated_view_geometry = Vec::new();

    for object in snapshot.objects() {
        let Some(record) = snapshot.record(object.record_path()) else {
            continue;
        };
        let Some(json) = record.json() else {
            continue;
        };
        let input_text = object_derivation_input(snapshot, object);

        if let Some(bounding_box) = derive_object_bounding_box(snapshot, object, json) {
            bounding_geometry.push(ObjectBoundingGeometry {
                entity_id: object.id().to_string(),
                object_type: object.object_type().to_string(),
                bounding_box,
                metadata: DerivedOutputMetadata::new(
                    object.id(),
                    DerivedOutputKind::ObjectBoundingGeometry,
                    &input_text,
                ),
            });
        }

        let quantities = derive_object_quantities(snapshot, object, json);
        if !quantities.is_empty() {
            quantity_summaries.push(QuantitySummary {
                entity_id: object.id().to_string(),
                object_type: object.object_type().to_string(),
                quantities,
                metadata: DerivedOutputMetadata::new(
                    object.id(),
                    DerivedOutputKind::QuantitySummary,
                    &input_text,
                ),
            });
        }
    }

    for view in snapshot.views() {
        let Some(record) = snapshot.record(view.record_path()) else {
            continue;
        };
        let Some(json) = record.json() else {
            continue;
        };
        let object_references = view_object_references(snapshot, json);
        let input_text = view_derivation_input(snapshot, record, &object_references);

        generated_view_geometry.push(GeneratedViewGeometry {
            entity_id: view.id().to_string(),
            view_type: view.view_type().to_string(),
            display_style: json
                .get("display")
                .and_then(|display| string_field(display, "style"))
                .map(str::to_string),
            projected_object_count: object_references.len(),
            object_references,
            metadata: DerivedOutputMetadata::new(
                view.id(),
                DerivedOutputKind::GeneratedViewGeometry,
                &input_text,
            ),
        });
    }

    DerivedProjectOutputs {
        bounding_geometry,
        generated_view_geometry,
        quantity_summaries,
    }
}

/// Typed wall parameters of every wall whose values are readable, in the order of the
/// snapshot's 3D Objects (ADR 0004). Readable means: a `references.baseStorey`, an axis of
/// exactly two points with three numbers each, a height (a numeric `parameters.height`, or
/// with `references.topStorey` an existing Storey and a missing or numeric
/// `parameters.topOffset`), layers (see [`WallParameters::layers`]), a reference line
/// inside the wall (see [`WallParameters::reference_offset`]), and a
/// `parameters.inclination` that is missing or a number whose amount is less than 90.
/// Validity is not required; a wall with Validation Errors keeps its
/// parameters as long as they are readable, and every wall without them has a Validation
/// Error.
pub fn derive_wall_parameters(snapshot: &ProjectSnapshot) -> Vec<WallParameters> {
    snapshot
        .objects()
        .iter()
        .filter(|object| object.object_type() == "wall")
        .filter_map(|object| {
            let record = snapshot.record(object.record_path())?;
            let json = record.json()?;
            let base_storey = json
                .get("references")
                .and_then(|references| string_field(references, "baseStorey"))?;

            let layers = wall_layers(snapshot, json)?;
            let reference_side = wall_reference_side(json)?;
            let reference_offset = reference_side.offset_from_left_face(
                &layers.iter().map(WallLayer::thickness).collect::<Vec<_>>(),
            )?;
            let connections = wall_connections(json).unwrap_or_default();
            let intersected_connections = intersected_connections(snapshot, json, &connections);

            Some(WallParameters {
                entity_id: object.id().to_string(),
                base_storey: base_storey.to_string(),
                axis: wall_axis(json)?,
                arc_angle: wall_arc_angle(json)?,
                thickness: total_thickness(layers.iter().map(WallLayer::thickness)),
                layers,
                height: resolved_wall_height(snapshot, json)?,
                reference_side,
                reference_offset,
                inclination: wall_inclination(json)?,
                cut_contour_pen: json
                    .get("parameters")
                    .map_or(DEFAULT_CUT_CONTOUR_PEN, cut_contour_pen),
                cut_contour_line_type: line_type_reference(json, "cutContourLineTypeRef"),
                metadata: DerivedOutputMetadata::new(
                    object.id(),
                    DerivedOutputKind::WallParameters,
                    &format!(
                        "{}{}{}{}{}",
                        record.text(),
                        cad_derivation_input(snapshot, json),
                        storey_derivation_input(snapshot, json),
                        layer_derivation_input(snapshot, json),
                        partner_derivation_input(snapshot, &connections)
                    ),
                ),
                connections,
                intersected_connections,
                side_surfaces: wall_side_surfaces(snapshot, json),
            })
        })
        .collect()
}

/// The derivation input of the walls `connections` names (L and T), each once in the order of its
/// ID: its Project Record's text, its CAD Attribute entries and the entries of its Base and
/// Top Storey, since the shape of a corner depends on both walls, and since #173 the
/// intersection group and visibility of its Layer, which decide whether the corner is cut. A
/// partner that does not exist adds nothing.
fn partner_derivation_input(snapshot: &ProjectSnapshot, connections: &WallConnections) -> String {
    let partners: BTreeSet<&str> = connections.partner_ids().collect();
    partners
        .into_iter()
        .filter_map(|id| {
            let object = snapshot.objects().iter().find(|object| object.id() == id)?;
            let record = snapshot.record(object.record_path())?;
            let cad = record
                .json()
                .map(|json| {
                    cad_derivation_input(snapshot, json)
                        + &storey_derivation_input(snapshot, json)
                        + &layer_derivation_input(snapshot, json)
                })
                .unwrap_or_default();
            Some(format!("\n# partner {id}\n{}{cad}", record.text()))
        })
        .collect()
}

/// Parameters of a straight wall as the kernel interprets its Project Record and the
/// CAD Attributes it references, also for its bounding box and quantities. The geometry
/// builds the wall from them without reading Project Records. `metadata().cache_key()` is
/// the wall's ID plus the hash of its Project Record's text, of the entries of its
/// Assembly, Building Materials and their Surfaces and of the Surfaces of its sides
/// (`parameters.sideSurfaces`, `parameters.surface`), of the ID and elevation of its Base
/// and Top Storey, and of the Project Record, CAD entries and Storeys of every wall it is
/// connected to (its corners depend on them): it changes whenever one of them changes, and only then.
/// Since #173 it also holds the intersection group and the visibility of the Layer of the
/// wall and of each wall it is connected to, but nothing else of a Layer.
#[derive(Debug, Clone, PartialEq)]
pub struct WallParameters {
    entity_id: String,
    base_storey: String,
    axis: [[f64; 3]; 2],
    arc_angle: f64,
    thickness: f64,
    layers: Vec<WallLayer>,
    height: f64,
    reference_side: ReferenceSide,
    reference_offset: f64,
    inclination: f64,
    connections: WallConnections,
    cut_contour_pen: u32,
    cut_contour_line_type: Option<String>,
    metadata: DerivedOutputMetadata,
    intersected_connections: WallConnections,
    side_surfaces: BTreeMap<String, String>,
}

/// Pen of the outline of a wall's cut areas without `parameters.cutContourPen`.
pub(crate) const DEFAULT_CUT_CONTOUR_PEN: u32 = 1;

/// The Line Type the wall `json` references in `parameters.<key>`, e.g.
/// `cutContourLineTypeRef`; `None` without one or for a value that is no text (#178).
fn line_type_reference(json: &Value, key: &str) -> Option<String> {
    json.get("parameters")
        .and_then(|parameters| string_field(parameters, key))
        .map(str::to_string)
}

/// The pen of the wall's contour in its `parameters`: `cutContourPen`, pen 1 without one.
fn cut_contour_pen(parameters: &Value) -> u32 {
    pen_field(parameters, "cutContourPen").unwrap_or(DEFAULT_CUT_CONTOUR_PEN)
}

/// The pen number in the field `key` of `json`; `None` without one or for a value that is
/// no whole number.
fn pen_field(json: &Value, key: &str) -> Option<u32> {
    json.get(key)
        .and_then(Value::as_u64)
        .and_then(|pen| u32::try_from(pen).ok())
}

impl WallParameters {
    pub fn entity_id(&self) -> &str {
        &self.entity_id
    }

    /// ID of the Storey of the wall's Base Storey Reference.
    pub fn base_storey(&self) -> &str {
        &self.base_storey
    }

    /// Start and end point of the axis in project coordinates (metres).
    pub fn axis(&self) -> [[f64; 3]; 2] {
        self.axis
    }

    /// Central angle of the arc the axis runs on between its two points, in degrees
    /// (`placement.arcAngle`): positive bulges to the left, seen from the start to the end
    /// point, negative to the right; 0 for a straight wall, also without the field. Its
    /// magnitude is less than 360. See [`crate::AxisArc`].
    pub fn arc_angle(&self) -> f64 {
        self.arc_angle
    }

    /// Total thickness across the axis (metres): the sum of its layers' thicknesses.
    pub fn thickness(&self) -> f64 {
        self.thickness
    }

    /// The wall's layers from its left face to its right one, seen from the axis' start to
    /// its end point: those of its Assembly (`parameters.assemblyRef`), or for a wall with
    /// `parameters.thickness` one core layer of that thickness with the Building Material
    /// `parameters.materialRef`, if it has one. At least one layer.
    pub fn layers(&self) -> &[WallLayer] {
        &self.layers
    }

    /// Height above the axis (metres): `parameters.height`, or with a Top Storey Reference
    /// the elevation of that Storey plus `parameters.topOffset` (missing = 0) minus the z of
    /// the axis, rounded to 1e-9 m.
    pub fn height(&self) -> f64 {
        self.height
    }

    /// The Reference Side as the record names it; `center` for a wall without
    /// `parameters.referenceSide`. Where the axis lies is [`Self::reference_offset`].
    pub fn reference_side(&self) -> ReferenceSide {
        self.reference_side
    }

    /// Where the axis, the reference line, lies in the wall: its distance from the left face
    /// across the axis (metres), from 0 to [`Self::thickness`], seen from the axis' start to
    /// its end point. The Reference Side is resolved here; the geometry and the scene use
    /// only this number.
    pub fn reference_offset(&self) -> f64 {
        self.reference_offset
    }

    /// Lean across the axis in degrees from the vertical (`parameters.inclination`),
    /// positive tilting the top to the right, seen from the axis' start to its end point;
    /// 0 for a wall without one. The amount is less than 90; the top edge stays horizontal
    /// and the height is measured vertically.
    pub fn inclination(&self) -> f64 {
        self.inclination
    }

    /// The wall ends each end of the axis is connected to (Verknüpfung); none if
    /// `references.connections` is unreadable, which is a Validation Error.
    pub fn connections(&self) -> &WallConnections {
        &self.connections
    }

    /// Number of the pen of the outline of the wall's cut areas in plan
    /// (`parameters.cutContourPen`); pen 1 without one or for a value that is no whole
    /// number.
    pub fn cut_contour_pen(&self) -> u32 {
        self.cut_contour_pen
    }

    /// ID of the Line Type of the contour, also of the view lines
    /// (`parameters.cutContourLineTypeRef`, #178); `None` for a solid line. The ID is as
    /// the record names it, also of a Line Type that does not exist, which is a Validation
    /// Error.
    pub fn cut_contour_line_type(&self) -> Option<&str> {
        self.cut_contour_line_type.as_deref()
    }

    pub fn metadata(&self) -> &DerivedOutputMetadata {
        &self.metadata
    }

    /// The connections among [`Self::connections`] whose corner or joint is cut: those to a
    /// wall whose Layer and the wall's own are both shown and in the same intersection group
    /// above 0 (#173). The geometry joins the wall only at these; at any other connection
    /// its end stays square.
    pub fn intersected_connections(&self) -> &WallConnections {
        &self.intersected_connections
    }

    /// ID of the Surface `parameters.sideSurfaces` gives the side `side` of the wall (#187),
    /// else the one `parameters.surface` gives all sides (#196):
    /// `left` (the left face of the first layer), `right` (the right face of the last one),
    /// `start`, `end`, `top` or `bottom` (those of every layer), the names of the faces in
    /// the geometry (ADR 0007). `None` for a side without either or whose Surface does not
    /// exist, and for every other face: they show the Surface of their layer
    /// ([`WallLayer::surface`]).
    pub fn side_surface(&self, side: &str) -> Option<&str> {
        self.side_surfaces.get(side).map(String::as_str)
    }

    /// Where the hatch of the cut areas of the layer `layer` (counted from 0 at the left
    /// face) lies in plan by its [`WallLayer::hatch_orientation`]: at the element from the
    /// start of the axis along it (for an arc along its chord), else at the project origin
    /// (#182, #195). Global for a layer the wall does not have.
    pub fn hatch_frame(&self, layer: usize) -> HatchFrame {
        let [start, end] = self.axis;
        HatchFrame::of(
            self.layers
                .get(layer)
                .map(WallLayer::hatch_orientation)
                .unwrap_or_default(),
            [start[0], start[1]],
            [end[0], end[1]],
        )
    }
}

/// One layer of a wall ([`WallParameters::layers`]) with its Building Material resolved.
#[derive(Debug, Clone, PartialEq)]
pub struct WallLayer {
    thickness: f64,
    material: Option<String>,
    surface: Option<String>,
    priority: u32,
    kind: LayerKind,
    lines: LayerLines,
    hatch_orientation: HatchOrientation,
}

/// Pens and Line Types of the lines of a wall layer in plan, resolved (#180).
#[derive(Debug, Clone, PartialEq)]
struct LayerLines {
    boundary_pen: u32,
    boundary_line_type: Option<String>,
    end_pen: u32,
    end_line_type: Option<String>,
}

impl LayerLines {
    /// The lines of a layer of the wall with `parameters`, of the Assembly layer `layer` if
    /// it has one: the wall's `boundaryPen` and `boundaryLineTypeRef` before the layer's own
    /// for the boundary, the layer's `endPen` and `endLineTypeRef` for the end lines. A
    /// missing pen is the wall's contour pen, a missing Line Type solid (`None`).
    fn of(parameters: &Value, layer: Option<&Value>) -> Self {
        let contour_pen = cut_contour_pen(parameters);
        let pen = |key| {
            layer
                .and_then(|layer| pen_field(layer, key))
                .unwrap_or(contour_pen)
        };
        let line_type = |key| {
            layer
                .and_then(|layer| string_field(layer, key))
                .map(str::to_string)
        };
        Self {
            boundary_pen: pen_field(parameters, "boundaryPen")
                .unwrap_or_else(|| pen("boundaryPen")),
            boundary_line_type: string_field(parameters, "boundaryLineTypeRef")
                .map(str::to_string)
                .or_else(|| line_type("boundaryLineTypeRef")),
            end_pen: pen("endPen"),
            end_line_type: line_type("endLineTypeRef"),
        }
    }
}

impl WallLayer {
    /// Thickness across the axis (metres).
    pub fn thickness(&self) -> f64 {
        self.thickness
    }

    /// ID of the layer's Building Material; `None` for a wall with direct thickness and
    /// without `parameters.materialRef`.
    pub fn material(&self) -> Option<&str> {
        self.material.as_deref()
    }

    /// ID of the Surface of the layer's Building Material (`surfaceRef`); `None` without a
    /// Building Material or if its Surface does not exist.
    pub fn surface(&self) -> Option<&str> {
        self.surface.as_deref()
    }

    /// Intersection priority of the layer's Building Material (0–999); 0 without one.
    pub fn priority(&self) -> u32 {
        self.priority
    }

    /// Schichtart of the layer (#179); the one layer of a wall with direct thickness is a
    /// core layer.
    pub fn kind(&self) -> LayerKind {
        self.kind
    }

    /// Pen number of the boundary between this layer and the next one in plan (Schichtlinie,
    /// #180): the wall's `parameters.boundaryPen`, else the layer's `boundaryPen` in the
    /// Assembly, else the wall's contour pen ([`WallParameters::cut_contour_pen`]). The last
    /// layer has no boundary; its value does nothing.
    pub fn boundary_pen(&self) -> u32 {
        self.lines.boundary_pen
    }

    /// ID of the Line Type of the boundary to the next layer (#180): the wall's
    /// `parameters.boundaryLineTypeRef`, else the layer's `boundaryLineTypeRef`; `None` for a
    /// solid line. As named, also of a Line Type that does not exist.
    pub fn boundary_line_type(&self) -> Option<&str> {
        self.lines.boundary_line_type.as_deref()
    }

    /// Pen number of the end lines of this layer at a free end of the wall (Endlinie, #180):
    /// the layer's `endPen` in the Assembly, else the wall's contour pen.
    pub fn end_pen(&self) -> u32 {
        self.lines.end_pen
    }

    /// ID of the Line Type of the end lines of this layer (#180): the layer's
    /// `endLineTypeRef`; `None` for a solid line.
    pub fn end_line_type(&self) -> Option<&str> {
        self.lines.end_line_type.as_deref()
    }

    /// How the hatch of the layer's cut areas is aligned in plan (#182, #195): the layer's
    /// `hatchOrientation` in the Assembly, at a wall with direct thickness the wall's
    /// `parameters.hatchOrientation`, else global. A value that is neither `global` nor
    /// `element` counts as missing.
    pub fn hatch_orientation(&self) -> HatchOrientation {
        self.hatch_orientation
    }
}

/// Every Surface of `cad/surfaces.json` whose values are readable, in the order of the
/// file: `color` a string, `texture` `null` or a string, `textureSize` two numbers, and
/// `roughness`, `metalness` and `transparency` numbers; `textureAlpha`, if given, a bool,
/// and `emission`, if given, a string `color` and a number `strength`. Validity is up to
/// validation.
pub fn derive_surfaces(snapshot: &ProjectSnapshot) -> Vec<Surface> {
    snapshot
        .cad_attributes()
        .iter()
        .filter(|entry| entry.kind() == CadAttributeKind::Surface)
        .filter_map(|entry| {
            let json = entry.json();
            let texture = match json.get("texture")? {
                Value::Null => None,
                texture => Some(texture.as_str()?.to_string()),
            };
            Some(Surface {
                id: entry.id().to_string(),
                name: entry.name().to_string(),
                color: string_field(json, "color")?.to_string(),
                texture,
                texture_size: number_array2_field(json, "textureSize")?,
                roughness: number_field(json, "roughness")?,
                metalness: number_field(json, "metalness")?,
                transparency: number_field(json, "transparency")?,
                texture_alpha: match json.get("textureAlpha") {
                    None => false,
                    Some(texture_alpha) => texture_alpha.as_bool()?,
                },
                emission: match json.get("emission") {
                    None => None,
                    Some(emission) => Some(Emission {
                        color: string_field(emission, "color")?.to_string(),
                        strength: number_field(emission, "strength")?,
                    }),
                },
            })
        })
        .collect()
}

/// A Surface (CAD Attribute in `cad/surfaces.json`): how a Building Material looks in 3D.
#[derive(Debug, Clone, PartialEq)]
pub struct Surface {
    id: String,
    name: String,
    color: String,
    texture: Option<String>,
    texture_size: [f64; 2],
    roughness: f64,
    metalness: f64,
    transparency: f64,
    texture_alpha: bool,
    emission: Option<Emission>,
}

impl Surface {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// Colour as `#rrggbb`.
    pub fn color(&self) -> &str {
        &self.color
    }

    /// Supplied texture as `builtin:<name>`; `None` without one.
    pub fn texture(&self) -> Option<&str> {
        self.texture.as_deref()
    }

    /// Width and height one repetition of the texture covers (metres).
    pub fn texture_size(&self) -> [f64; 2] {
        self.texture_size
    }

    /// Roughness from 0 to 1.
    pub fn roughness(&self) -> f64 {
        self.roughness
    }

    /// Metalness from 0 to 1.
    pub fn metalness(&self) -> f64 {
        self.metalness
    }

    /// Transparency from 0 (opaque) to 1.
    pub fn transparency(&self) -> f64 {
        self.transparency
    }

    /// Whether the alpha of the texture makes its pixels transparent (`textureAlpha`, off
    /// without the field).
    pub fn texture_alpha(&self) -> bool {
        self.texture_alpha
    }

    /// How the Surface glows (`emission`); `None` without one.
    pub fn emission(&self) -> Option<&Emission> {
        self.emission.as_ref()
    }
}

/// The glow of a Surface (`emission` of `cad/surfaces.json`, #188): a colour and its
/// strength. With a strength of 0 it does not glow.
#[derive(Debug, Clone, PartialEq)]
pub struct Emission {
    color: String,
    strength: f64,
}

impl Emission {
    /// Colour as `#rrggbb`.
    pub fn color(&self) -> &str {
        &self.color
    }

    /// Strength, at least 0.
    pub fn strength(&self) -> f64 {
        self.strength
    }
}

/// Reference Side of a wall (`parameters.referenceSide`): which line of the wall its axis
/// is, seen from the axis' start to its end point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ReferenceSide {
    /// `left`: the axis is the left long edge; the wall lies to the right of it.
    Left,
    /// `right`: the axis is the right long edge; the wall lies to the left of it.
    Right,
    /// `center`, also when the wall has no `referenceSide`: the axis runs through the
    /// middle, half the thickness to either side.
    Center,
    /// `layer` with `referenceLayerBoundary` `n`: the axis is the boundary between layer `n`
    /// and `n + 1`, counted from the left face; only for a wall with Assembly, `n` from 1
    /// to the number of layers − 1.
    Layer(u32),
    /// `free` with `referenceOffset`: the axis lies that far from the left face (metres),
    /// from 0 to the total thickness.
    Free(f64),
}

impl ReferenceSide {
    /// Its value in `parameters.referenceSide`: `left`, `right`, `center`, `layer` or `free`.
    pub(crate) fn key(self) -> &'static str {
        match self {
            ReferenceSide::Left => "left",
            ReferenceSide::Right => "right",
            ReferenceSide::Center => "center",
            ReferenceSide::Layer(_) => "layer",
            ReferenceSide::Free(_) => "free",
        }
    }

    /// The distance of the axis from the left face for a wall of the layers with
    /// `layer_thicknesses` (from the left face to the right one): 0 for `left`, the total
    /// thickness for `right`, half of it for `center`, the thickness of the first `n` layers
    /// for `layer` `n` and the offset for `free`, rounded to 1e-9 m. `None` for a boundary
    /// or an offset outside the wall. The only place of this rule in Rust: typed wall
    /// parameters, bounding boxes and the changes of the Reference Side use it.
    pub fn offset_from_left_face(self, layer_thicknesses: &[f64]) -> Option<f64> {
        let thickness = total_thickness(layer_thicknesses.iter().copied());
        match self {
            ReferenceSide::Left => Some(0.0),
            ReferenceSide::Right => Some(thickness),
            ReferenceSide::Center => Some(round_coordinate(thickness / 2.0)),
            ReferenceSide::Layer(boundary) => {
                let boundary = usize::try_from(boundary).ok()?;
                (boundary >= 1 && boundary < layer_thicknesses.len())
                    .then(|| total_thickness(layer_thicknesses[..boundary].iter().copied()))
            }
            ReferenceSide::Free(offset) => (0.0..=thickness).contains(&offset).then_some(offset),
        }
    }
}

/// Distances of the right and the left long face of a wall from its axis, measured across
/// the axis towards its left: `[offset - thickness, offset]` for a wall of `thickness` whose
/// axis lies `offset` from its left face.
pub fn faces_across_axis(thickness: f64, offset: f64) -> [f64; 2] {
    [offset - thickness, offset]
}

#[derive(Debug, Clone, PartialEq)]
pub struct DerivedProjectOutputs {
    bounding_geometry: Vec<ObjectBoundingGeometry>,
    generated_view_geometry: Vec<GeneratedViewGeometry>,
    quantity_summaries: Vec<QuantitySummary>,
}

impl DerivedProjectOutputs {
    pub fn bounding_geometry(&self) -> &[ObjectBoundingGeometry] {
        &self.bounding_geometry
    }

    pub fn generated_view_geometry(&self) -> &[GeneratedViewGeometry] {
        &self.generated_view_geometry
    }

    pub fn quantity_summaries(&self) -> &[QuantitySummary] {
        &self.quantity_summaries
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ObjectBoundingGeometry {
    entity_id: String,
    object_type: String,
    bounding_box: BoundingBox,
    metadata: DerivedOutputMetadata,
}

impl ObjectBoundingGeometry {
    pub fn entity_id(&self) -> &str {
        &self.entity_id
    }

    pub fn object_type(&self) -> &str {
        &self.object_type
    }

    pub fn bounding_box(&self) -> &BoundingBox {
        &self.bounding_box
    }

    pub fn metadata(&self) -> &DerivedOutputMetadata {
        &self.metadata
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GeneratedViewGeometry {
    entity_id: String,
    view_type: String,
    display_style: Option<String>,
    object_references: Vec<String>,
    projected_object_count: usize,
    metadata: DerivedOutputMetadata,
}

impl GeneratedViewGeometry {
    pub fn entity_id(&self) -> &str {
        &self.entity_id
    }

    pub fn view_type(&self) -> &str {
        &self.view_type
    }

    pub fn display_style(&self) -> Option<&str> {
        self.display_style.as_deref()
    }

    pub fn object_references(&self) -> &[String] {
        &self.object_references
    }

    pub fn projected_object_count(&self) -> usize {
        self.projected_object_count
    }

    pub fn metadata(&self) -> &DerivedOutputMetadata {
        &self.metadata
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct QuantitySummary {
    entity_id: String,
    object_type: String,
    quantities: BTreeMap<String, f64>,
    metadata: DerivedOutputMetadata,
}

impl QuantitySummary {
    pub fn entity_id(&self) -> &str {
        &self.entity_id
    }

    pub fn object_type(&self) -> &str {
        &self.object_type
    }

    pub fn quantities(&self) -> &BTreeMap<String, f64> {
        &self.quantities
    }

    pub fn quantity(&self, name: &str) -> Option<f64> {
        self.quantities.get(name).copied()
    }

    pub fn metadata(&self) -> &DerivedOutputMetadata {
        &self.metadata
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BoundingBox {
    min: [f64; 3],
    max: [f64; 3],
}

impl BoundingBox {
    pub fn min(&self) -> &[f64; 3] {
        &self.min
    }

    pub fn max(&self) -> &[f64; 3] {
        &self.max
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DerivedOutputMetadata {
    project_entity_id: String,
    output_kind: DerivedOutputKind,
    input_hash: String,
    generator_version: String,
    cache_key: String,
}

impl DerivedOutputMetadata {
    fn new(project_entity_id: &str, output_kind: DerivedOutputKind, input_text: &str) -> Self {
        let input_hash = stable_hash_hex(input_text);
        let generator_version = DERIVED_OUTPUT_GENERATOR_VERSION.to_string();
        let cache_key = format!(
            "{}:{}:{}:{}",
            project_entity_id,
            output_kind.cache_label(),
            generator_version,
            input_hash
        );

        Self {
            project_entity_id: project_entity_id.to_string(),
            output_kind,
            input_hash,
            generator_version,
            cache_key,
        }
    }

    pub fn project_entity_id(&self) -> &str {
        &self.project_entity_id
    }

    pub fn output_kind(&self) -> DerivedOutputKind {
        self.output_kind
    }

    pub fn input_hash(&self) -> &str {
        &self.input_hash
    }

    pub fn generator_version(&self) -> &str {
        &self.generator_version
    }

    pub fn cache_key(&self) -> &str {
        &self.cache_key
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DerivedOutputKind {
    ObjectBoundingGeometry,
    GeneratedViewGeometry,
    QuantitySummary,
    WallParameters,
}

impl DerivedOutputKind {
    fn cache_label(self) -> &'static str {
        match self {
            DerivedOutputKind::ObjectBoundingGeometry => "object-bounds",
            DerivedOutputKind::GeneratedViewGeometry => "generated-view-geometry",
            DerivedOutputKind::QuantitySummary => "quantity-summary",
            DerivedOutputKind::WallParameters => "wall-parameters",
        }
    }
}

fn derive_object_bounding_box(
    snapshot: &ProjectSnapshot,
    object: &Object3d,
    json: &Value,
) -> Option<BoundingBox> {
    match object.object_type() {
        "wall" => wall_bounding_box(snapshot, json),
        "slab" => slab_bounding_box(snapshot, json),
        "genericObject" => generic_object_bounding_box(json),
        "window" | "door" => hosted_opening_bounding_box(snapshot, json),
        "column" => column_bounding_box(json),
        "beam" => beam_bounding_box(json),
        _ => None,
    }
}

fn derive_object_quantities(
    snapshot: &ProjectSnapshot,
    object: &Object3d,
    json: &Value,
) -> BTreeMap<String, f64> {
    let mut quantities = BTreeMap::new();
    quantities.insert("count".to_string(), 1.0);

    match object.object_type() {
        "wall" => add_wall_quantities(snapshot, json, &mut quantities),
        "slab" => add_slab_quantities(snapshot, json, &mut quantities),
        "genericObject" => add_generic_object_quantities(json, &mut quantities),
        "window" | "door" => add_opening_quantities(json, &mut quantities),
        "column" => add_column_quantities(json, &mut quantities),
        "beam" => add_beam_quantities(json, &mut quantities),
        _ => {}
    }

    if object.object_type() == "window" || object.object_type() == "door" {
        if let Some(host_ref) = object_host_reference(json) {
            if let Some(host) = snapshot.index().entity(host_ref) {
                quantities.insert(
                    "hostCount".to_string(),
                    if host.kind() == EntityKind::Object3d {
                        1.0
                    } else {
                        0.0
                    },
                );
            }
        }
    }

    quantities
}

fn wall_bounding_box(snapshot: &ProjectSnapshot, json: &Value) -> Option<BoundingBox> {
    let [start, end] = wall_axis(json)?;
    let height = resolved_wall_height(snapshot, json)?;
    let [right_face, left_face] = wall_faces(snapshot, json)?;
    if let Some(arc) = wall_axis_arc(json)? {
        // Both long faces are arcs; the ends are radial lines between them.
        let (right_min, right_max) = arc.bounds(right_face);
        let (left_min, left_max) = arc.bounds(left_face);
        let z = start[2];
        return Some(BoundingBox {
            min: [
                right_min[0].min(left_min[0]),
                right_min[1].min(left_min[1]),
                z,
            ],
            max: [
                right_max[0].max(left_max[0]),
                right_max[1].max(left_max[1]),
                z + height,
            ],
        });
    }
    // The top of an inclined wall lies across the axis from its bottom.
    let lean = lean_across_axis(wall_inclination(json)?, height);
    let direction = normalized_vector(start, end)?;
    let normal = [-direction[1], direction[0], 0.0];
    let points = [
        offset_point(start, direction, normal, 0.0, right_face, 0.0),
        offset_point(start, direction, normal, 0.0, left_face, 0.0),
        offset_point(end, direction, normal, 0.0, right_face, 0.0),
        offset_point(end, direction, normal, 0.0, left_face, 0.0),
        offset_point(start, direction, normal, 0.0, right_face + lean, height),
        offset_point(start, direction, normal, 0.0, left_face + lean, height),
        offset_point(end, direction, normal, 0.0, right_face + lean, height),
        offset_point(end, direction, normal, 0.0, left_face + lean, height),
    ];

    Some(aabb_from_points(&points))
}

fn slab_bounding_box(snapshot: &ProjectSnapshot, json: &Value) -> Option<BoundingBox> {
    let thickness = object_thickness(snapshot, json)?;
    let [width, depth] = profile_size(json).unwrap_or([1.0, 1.0]);

    Some(BoundingBox {
        min: [0.0, 0.0, -thickness],
        max: [width, depth, 0.0],
    })
}

fn generic_object_bounding_box(json: &Value) -> Option<BoundingBox> {
    let parameters = json.get("parameters")?;

    match string_field(parameters, "kind") {
        Some("primitive") if string_field(parameters, "primitiveType") == Some("box") => {
            let [width, depth, height] = number_array3_field(parameters, "size")?;
            Some(BoundingBox {
                min: [0.0, 0.0, 0.0],
                max: [width, depth, height],
            })
        }
        Some("assetReference") => {
            let [width, depth, height] =
                number_array3_field(parameters, "scale").unwrap_or([1.0, 1.0, 1.0]);
            Some(BoundingBox {
                min: [0.0, 0.0, 0.0],
                max: [width, depth, height],
            })
        }
        _ => None,
    }
}

fn hosted_opening_bounding_box(snapshot: &ProjectSnapshot, json: &Value) -> Option<BoundingBox> {
    let host_ref = object_host_reference(json)?;
    let host = snapshot.first_object(host_ref)?;
    let host_json = snapshot.record(host.record_path())?.json()?;
    let [start, end] = wall_axis(host_json)?;
    let [right_face, left_face] = wall_faces(snapshot, host_json)?;
    let opening = json.get("parameters")?.get("opening")?;
    let center_distance = number_field(opening, "centerDistanceAlongHost")?;
    let width = number_field(opening, "width")?;
    let height = number_field(opening, "height")?;
    let vertical_offset = number_field(json.get("parameters")?, "sillHeight")
        .or_else(|| number_field(json.get("parameters")?, "thresholdHeight"))?;
    if let Some(arc) = wall_axis_arc(host_json)? {
        // The opening follows the arc between its two ends along it.
        let [from, to] = [center_distance - width / 2.0, center_distance + width / 2.0];
        let (right_min, right_max) = arc.bounds_between(from, to, right_face);
        let (left_min, left_max) = arc.bounds_between(from, to, left_face);
        let z = start[2] + vertical_offset;
        return Some(BoundingBox {
            min: [
                right_min[0].min(left_min[0]),
                right_min[1].min(left_min[1]),
                z,
            ],
            max: [
                right_max[0].max(left_max[0]),
                right_max[1].max(left_max[1]),
                z + height,
            ],
        });
    }
    let direction = normalized_vector(start, end)?;
    let normal = [-direction[1], direction[0], 0.0];
    let center = [
        start[0] + direction[0] * center_distance,
        start[1] + direction[1] * center_distance,
        start[2] + direction[2] * center_distance,
    ];
    let half_width = width / 2.0;
    let points = [
        offset_point(
            center,
            direction,
            normal,
            -half_width,
            right_face,
            vertical_offset,
        ),
        offset_point(
            center,
            direction,
            normal,
            -half_width,
            left_face,
            vertical_offset,
        ),
        offset_point(
            center,
            direction,
            normal,
            half_width,
            right_face,
            vertical_offset,
        ),
        offset_point(
            center,
            direction,
            normal,
            half_width,
            left_face,
            vertical_offset,
        ),
        offset_point(
            center,
            direction,
            normal,
            -half_width,
            right_face,
            vertical_offset + height,
        ),
        offset_point(
            center,
            direction,
            normal,
            -half_width,
            left_face,
            vertical_offset + height,
        ),
        offset_point(
            center,
            direction,
            normal,
            half_width,
            right_face,
            vertical_offset + height,
        ),
        offset_point(
            center,
            direction,
            normal,
            half_width,
            left_face,
            vertical_offset + height,
        ),
    ];

    Some(aabb_from_points(&points))
}

fn column_bounding_box(json: &Value) -> Option<BoundingBox> {
    let parameters = json.get("parameters")?;
    let height = number_field(parameters, "height").unwrap_or(3.0);
    let [width, depth] = profile_size(json).unwrap_or([0.3, 0.3]);

    Some(BoundingBox {
        min: [-width / 2.0, -depth / 2.0, 0.0],
        max: [width / 2.0, depth / 2.0, height],
    })
}

fn beam_bounding_box(json: &Value) -> Option<BoundingBox> {
    let axis = json
        .get("placement")
        .and_then(|placement| placement.get("axis"))
        .and_then(Value::as_array);
    let (start, end) = axis
        .and_then(|axis| {
            let [start, end] = axis.as_slice() else {
                return None;
            };
            Some((point3(start)?, point3(end)?))
        })
        .unwrap_or(([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
    let [width, depth] = profile_size(json).unwrap_or([0.3, 0.3]);

    Some(BoundingBox {
        min: [
            start[0].min(end[0]) - width / 2.0,
            start[1].min(end[1]) - width / 2.0,
            start[2].min(end[2]) - depth / 2.0,
        ],
        max: [
            start[0].max(end[0]) + width / 2.0,
            start[1].max(end[1]) + width / 2.0,
            start[2].max(end[2]) + depth / 2.0,
        ],
    })
}

fn add_wall_quantities(
    snapshot: &ProjectSnapshot,
    json: &Value,
    quantities: &mut BTreeMap<String, f64>,
) {
    let Some(length) = wall_axis_length(json) else {
        return;
    };
    quantities.insert("length".to_string(), round_quantity(length));

    if let Some(height) = resolved_wall_height(snapshot, json) {
        quantities.insert("height".to_string(), round_quantity(height));
        quantities.insert("grossSideArea".to_string(), round_quantity(length * height));

        if let Some(thickness) = object_thickness(snapshot, json) {
            quantities.insert("thickness".to_string(), round_quantity(thickness));
            // An arc wall's footprint is a ring sector, larger outside the bend.
            let footprint = match (wall_axis_arc(json).flatten(), wall_faces(snapshot, json)) {
                (Some(arc), Some([right_face, left_face])) => {
                    arc.area_between(right_face, left_face)
                }
                _ => length * thickness,
            };
            quantities.insert("volume".to_string(), round_quantity(footprint * height));
        }
    }
}

fn add_slab_quantities(
    snapshot: &ProjectSnapshot,
    json: &Value,
    quantities: &mut BTreeMap<String, f64>,
) {
    let [width, depth] = profile_size(json).unwrap_or([1.0, 1.0]);
    let area = width * depth;
    quantities.insert("area".to_string(), round_quantity(area));

    if let Some(thickness) = object_thickness(snapshot, json) {
        quantities.insert("thickness".to_string(), round_quantity(thickness));
        quantities.insert("volume".to_string(), round_quantity(area * thickness));
    }
}

fn add_generic_object_quantities(json: &Value, quantities: &mut BTreeMap<String, f64>) {
    let Some(bounding_box) = generic_object_bounding_box(json) else {
        return;
    };
    let size = [
        bounding_box.max[0] - bounding_box.min[0],
        bounding_box.max[1] - bounding_box.min[1],
        bounding_box.max[2] - bounding_box.min[2],
    ];
    quantities.insert(
        "volume".to_string(),
        round_quantity(size[0] * size[1] * size[2]),
    );
}

fn add_opening_quantities(json: &Value, quantities: &mut BTreeMap<String, f64>) {
    let Some(opening) = json
        .get("parameters")
        .and_then(|parameters| parameters.get("opening"))
    else {
        return;
    };
    let Some(width) = number_field(opening, "width") else {
        return;
    };
    let Some(height) = number_field(opening, "height") else {
        return;
    };

    quantities.insert("width".to_string(), round_quantity(width));
    quantities.insert("height".to_string(), round_quantity(height));
    quantities.insert("openingArea".to_string(), round_quantity(width * height));
}

fn add_column_quantities(json: &Value, quantities: &mut BTreeMap<String, f64>) {
    let Some(bounding_box) = column_bounding_box(json) else {
        return;
    };
    add_box_quantities(&bounding_box, quantities);
}

fn add_beam_quantities(json: &Value, quantities: &mut BTreeMap<String, f64>) {
    let Some(bounding_box) = beam_bounding_box(json) else {
        return;
    };
    add_box_quantities(&bounding_box, quantities);
}

fn add_box_quantities(bounding_box: &BoundingBox, quantities: &mut BTreeMap<String, f64>) {
    let width = bounding_box.max[0] - bounding_box.min[0];
    let depth = bounding_box.max[1] - bounding_box.min[1];
    let height = bounding_box.max[2] - bounding_box.min[2];
    quantities.insert("volume".to_string(), round_quantity(width * depth * height));
}

fn object_derivation_input(snapshot: &ProjectSnapshot, object: &Object3d) -> String {
    let mut input = String::new();
    if let Some(record) = snapshot.record(object.record_path()) {
        input.push_str(record.text());
        if let Some(json) = record.json() {
            input.push_str(&cad_derivation_input(snapshot, json));
            if object.object_type() == "wall" {
                input.push_str(&storey_derivation_input(snapshot, json));
            }
        }
    }

    if let Some(host_reference) = object.host_reference() {
        if let Some(host) = snapshot.first_object(host_reference) {
            if let Some(host_record) = snapshot.record(host.record_path()) {
                input.push_str("\n# host\n");
                input.push_str(host_record.text());
                if let Some(host_json) = host_record.json() {
                    input.push_str(&cad_derivation_input(snapshot, host_json));
                }
            }
        }
    }

    input
}

fn view_derivation_input(
    snapshot: &ProjectSnapshot,
    view_record: &ProjectRecord,
    object_references: &[String],
) -> String {
    let mut input = view_record.text().to_string();

    for object_reference in object_references {
        if let Some(object) = snapshot.first_object(object_reference) {
            if let Some(record) = snapshot.record(object.record_path()) {
                input.push_str("\n# object ");
                input.push_str(object_reference);
                input.push('\n');
                input.push_str(record.text());
            }
        }
    }

    input
}

fn view_object_references(snapshot: &ProjectSnapshot, view_json: &Value) -> Vec<String> {
    let reference_groups = view_object_reference_groups(view_json);
    let mut references = reference_groups.dependency_objects().to_vec();

    if !reference_groups.dependency_storeys().is_empty() {
        for object in snapshot.objects() {
            if object.storey_references().iter().any(|storey_reference| {
                reference_groups
                    .dependency_storeys()
                    .contains(storey_reference)
            }) {
                references.push(object.id().to_string());
            }
        }
    }

    references.extend_from_slice(reference_groups.included_objects());
    let excluded = reference_groups
        .excluded_objects()
        .iter()
        .collect::<BTreeSet<_>>();
    references.retain(|reference| !excluded.contains(reference));

    deduplicate_preserving_order(references)
}

/// [`faces_across_axis`] of the wall `json` by its layers and its Reference Side; `None`
/// if they are unreadable or the reference line lies outside the wall.
fn wall_faces(snapshot: &ProjectSnapshot, json: &Value) -> Option<[f64; 2]> {
    let thicknesses = wall_layers(snapshot, json)?
        .iter()
        .map(WallLayer::thickness)
        .collect::<Vec<_>>();
    let offset = wall_reference_side(json)?.offset_from_left_face(&thicknesses)?;
    Some(faces_across_axis(
        total_thickness(thicknesses.iter().copied()),
        offset,
    ))
}

/// Total thickness of a wall or slab: `parameters.thickness`, or the sum of the layers'
/// thicknesses of its Assembly (`parameters.assemblyRef`).
fn object_thickness(snapshot: &ProjectSnapshot, json: &Value) -> Option<f64> {
    let parameters = json.get("parameters")?;
    if let Some(thickness) = number_field(parameters, "thickness") {
        return Some(thickness);
    }
    let assembly = cad_attribute(
        snapshot,
        CadAttributeKind::Assembly,
        string_field(parameters, "assemblyRef")?,
    )?;
    let thicknesses = assembly_layers(assembly)?
        .iter()
        .map(|layer| number_field(layer, "thickness"))
        .collect::<Option<Vec<_>>>()?;
    Some(total_thickness(thicknesses))
}

/// Sum of layer thicknesses, rounded to 1e-9 m so that 0.015 + 0.2 + 0.015 is 0.23.
fn total_thickness(thicknesses: impl IntoIterator<Item = f64>) -> f64 {
    round_coordinate(thicknesses.into_iter().sum())
}

/// The layers of a wall ([`WallParameters::layers`]); `None` if `parameters.thickness` is
/// not a number and there is no `parameters.assemblyRef`, or if a referenced Assembly or
/// Building Material is missing or unreadable.
pub(crate) fn wall_layers(snapshot: &ProjectSnapshot, json: &Value) -> Option<Vec<WallLayer>> {
    let parameters = json.get("parameters")?;
    if let Some(thickness) = number_field(parameters, "thickness") {
        let (material, surface, priority) = match string_field(parameters, "materialRef") {
            Some(material) => {
                let (surface, priority) = building_material(snapshot, material)?;
                (Some(material.to_string()), surface, priority)
            }
            None => (None, None, 0),
        };
        return Some(vec![WallLayer {
            thickness,
            material,
            surface,
            priority,
            kind: LayerKind::Core,
            lines: LayerLines::of(parameters, None),
            hatch_orientation: layer_hatch_orientation(parameters, None),
        }]);
    }
    let assembly = cad_attribute(
        snapshot,
        CadAttributeKind::Assembly,
        string_field(parameters, "assemblyRef")?,
    )?;
    let layers = assembly_layers(assembly)?
        .iter()
        .map(|layer| {
            let material = string_field(layer, "materialRef")?;
            let (surface, priority) = building_material(snapshot, material)?;
            Some(WallLayer {
                thickness: number_field(layer, "thickness")?,
                material: Some(material.to_string()),
                surface,
                priority,
                kind: string_field(layer, "kind").and_then(LayerKind::from_value)?,
                lines: LayerLines::of(parameters, Some(layer)),
                hatch_orientation: layer_hatch_orientation(parameters, Some(layer)),
            })
        })
        .collect::<Option<Vec<_>>>()?;
    (!layers.is_empty()).then_some(layers)
}

/// Surface (if it exists) and priority of the Building Material `id`; `None` if there is
/// no such Building Material or its priority is not an integer from 0 to 999.
fn building_material(snapshot: &ProjectSnapshot, id: &str) -> Option<(Option<String>, u32)> {
    let material = cad_attribute(snapshot, CadAttributeKind::BuildingMaterial, id)?.json();
    let priority = material
        .get("priority")
        .and_then(Value::as_u64)
        .filter(|priority| *priority <= 999)?;
    let surface = string_field(material, "surfaceRef")
        .filter(|surface| cad_attribute(snapshot, CadAttributeKind::Surface, surface).is_some())
        .map(str::to_string);
    Some((surface, u32::try_from(priority).ok()?))
}

/// The `layers` of an Assembly entry.
fn assembly_layers(assembly: &CadAttribute) -> Option<&Vec<Value>> {
    assembly.json().get("layers")?.as_array()
}

/// The CAD Attribute entry of `kind` with the ID `id`.
fn cad_attribute<'a>(
    snapshot: &'a ProjectSnapshot,
    kind: CadAttributeKind,
    id: &str,
) -> Option<&'a CadAttribute> {
    snapshot
        .cad_attributes()
        .iter()
        .find(|entry| entry.kind() == kind && entry.id() == id)
}

/// The Base and Top Storey of the wall `json` with their elevations, as text for its
/// derivation input: its z and height follow them. Missing Storeys are left out.
fn storey_derivation_input(snapshot: &ProjectSnapshot, json: &Value) -> String {
    let base_storey = json
        .get("references")
        .and_then(|references| string_field(references, "baseStorey"));
    [("base", base_storey), ("top", wall_top_storey(json))]
        .into_iter()
        .filter_map(|(role, id)| {
            let storey = snapshot
                .storeys()
                .iter()
                .find(|storey| Some(storey.id()) == id)?;
            Some(format!(
                "
# {role} storey {} elevation {}",
                storey.id(),
                storey.elevation()
            ))
        })
        .collect()
}

/// The entries of the Assembly, the Building Materials and their Surfaces the 3D Object
/// `json` references, and the Surfaces of its sides, as text for its derivation input: what
/// its layers, thickness and sides depend on besides its record. Missing entries are left
/// out.
fn cad_derivation_input(snapshot: &ProjectSnapshot, json: &Value) -> String {
    let Some(parameters) = json.get("parameters") else {
        return String::new();
    };
    let mut entries: Vec<&CadAttribute> = Vec::new();
    let mut materials: Vec<String> = string_field(parameters, "materialRef")
        .map(str::to_string)
        .into_iter()
        .collect();
    if let Some(assembly) = string_field(parameters, "assemblyRef")
        .and_then(|id| cad_attribute(snapshot, CadAttributeKind::Assembly, id))
    {
        entries.push(assembly);
        materials.extend(
            assembly_layers(assembly)
                .into_iter()
                .flatten()
                .filter_map(|layer| string_field(layer, "materialRef"))
                .map(str::to_string),
        );
    }
    for material in deduplicate_preserving_order(materials) {
        let Some(material) = cad_attribute(snapshot, CadAttributeKind::BuildingMaterial, &material)
        else {
            continue;
        };
        entries.push(material);
        entries.extend(
            string_field(material.json(), "surfaceRef")
                .and_then(|surface| cad_attribute(snapshot, CadAttributeKind::Surface, surface)),
        );
    }
    // The Surfaces of the sides (#187) and of all sides (#196): whether they exist decides
    // what a side shows.
    entries.extend(
        side_surface_ids(json)
            .into_iter()
            .map(|(_, surface)| surface)
            .chain(all_sides_surface_id(json))
            .filter_map(|surface| cad_attribute(snapshot, CadAttributeKind::Surface, surface)),
    );
    entries
        .iter()
        .map(|entry| format!("\n# cad {}\n{}", entry.id(), entry.json()))
        .collect()
}

/// The Surface of each side of the wall `json` that the project has, by side (see
/// [`WallParameters::side_surface`]): the one `parameters.sideSurfaces` names for the side,
/// else that of all sides, `parameters.surface` (#196).
fn wall_side_surfaces(snapshot: &ProjectSnapshot, json: &Value) -> BTreeMap<String, String> {
    let exists =
        |surface: &&str| cad_attribute(snapshot, CadAttributeKind::Surface, surface).is_some();
    let sides = side_surface_ids(json);
    let all_sides = all_sides_surface_id(json).filter(exists);
    WALL_SIDES
        .iter()
        .filter_map(|(side, _)| {
            let own = sides
                .iter()
                .find(|(name, _)| name == side)
                .map(|(_, surface)| *surface)
                .filter(exists);
            own.or(all_sides)
                .map(|surface| (side.to_string(), surface.to_string()))
        })
        .collect()
}

fn profile_size(json: &Value) -> Option<[f64; 2]> {
    let parameters = json.get("parameters")?;
    number_array2_field(parameters, "size")
        .or_else(|| number_array2_field(parameters, "profileSize"))
}

fn number_array2_field(json: &Value, field_name: &str) -> Option<[f64; 2]> {
    let values = json.get(field_name)?.as_array()?;
    if values.len() < 2 {
        return None;
    }

    Some([values.first()?.as_f64()?, values.get(1)?.as_f64()?])
}

fn number_array3_field(json: &Value, field_name: &str) -> Option<[f64; 3]> {
    let values = json.get(field_name)?.as_array()?;
    if values.len() != 3 {
        return None;
    }

    Some([
        values.first()?.as_f64()?,
        values.get(1)?.as_f64()?,
        values.get(2)?.as_f64()?,
    ])
}

fn normalized_vector(start: [f64; 3], end: [f64; 3]) -> Option<[f64; 3]> {
    let vector = [end[0] - start[0], end[1] - start[1], end[2] - start[2]];
    let length = (vector[0].powi(2) + vector[1].powi(2) + vector[2].powi(2)).sqrt();

    if length <= f64::EPSILON {
        return None;
    }

    Some([vector[0] / length, vector[1] / length, vector[2] / length])
}

fn offset_point(
    center: [f64; 3],
    direction: [f64; 3],
    normal: [f64; 3],
    along: f64,
    lateral: f64,
    z_offset: f64,
) -> [f64; 3] {
    [
        center[0] + direction[0] * along + normal[0] * lateral,
        center[1] + direction[1] * along + normal[1] * lateral,
        center[2] + z_offset,
    ]
}

fn aabb_from_points(points: &[[f64; 3]]) -> BoundingBox {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];

    for point in points {
        for index in 0..3 {
            min[index] = min[index].min(point[index]);
            max[index] = max[index].max(point[index]);
        }
    }

    BoundingBox { min, max }
}

fn round_quantity(value: f64) -> f64 {
    (value * 1_000_000.0).round() / 1_000_000.0
}

fn stable_hash_hex(input: &str) -> String {
    let mut hash = 0xcbf29ce484222325_u64;

    for byte in input.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }

    format!("{hash:016x}")
}
