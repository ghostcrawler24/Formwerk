use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use crate::cad_attributes::{CadAttributeKind, LayerKind};
use crate::component::opening::typed::{
    OpeningParameters, derive_opening_parameters, hosted_derivation_input,
};
use crate::component_kind::ComponentKind;
use crate::connection::{WallConnections, wall_connections};
use crate::hatch_orientation::{HatchFrame, HatchOrientation, layer_hatch_orientation};
use crate::intersection_group::{
    intersected_connections, intersected_slabs, join_bodies, layer_derivation_input,
};
use crate::numerical_interpretation::{
    number_field, resolved_wall_height, round_coordinate, wall_arc_angle, wall_axis,
    wall_inclination, wall_reference_side, wall_top_storey,
};
use crate::representation::{
    CadAttribute, ProjectSnapshot, deduplicate_preserving_order, string_field,
};
use crate::side_surfaces::{all_sides_surface_id, side_surface_ids, sides_of};

const DERIVED_OUTPUT_GENERATOR_VERSION: &str = "project-kernel-derived-outputs-v4";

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
    let slabs = join_bodies(snapshot, &ComponentKind::Slab);
    let openings = derive_opening_parameters(snapshot);
    snapshot
        .objects()
        .iter()
        .filter(|object| object.kind() == &ComponentKind::Wall)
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
            let intersected_slabs = intersected_slabs(snapshot, json, &slabs);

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
                        "{}{}{}{}{}{}{}",
                        record.text(),
                        cad_derivation_input(snapshot, json),
                        storey_derivation_input(snapshot, json),
                        layer_derivation_input(snapshot, json),
                        partner_derivation_input(snapshot, &connections),
                        met_derivation_input(snapshot, &intersected_slabs),
                        hosted_derivation_input(snapshot, object.id()),
                    ),
                ),
                // Its windows and doors, then the second legs of the corner windows whose
                // partner it is (#440).
                openings: openings
                    .iter()
                    .filter(|opening| opening.host_id() == object.id())
                    .chain(
                        openings
                            .iter()
                            .filter_map(|opening| opening.corner()?.leg())
                            .filter(|leg| leg.host_id() == object.id()),
                    )
                    .cloned()
                    .collect(),
                connections,
                intersected_connections,
                intersected_slabs,
                side_surfaces: side_surfaces(snapshot, json),
            })
        })
        .collect()
}

/// The derivation input of the walls or slabs `ids` a slab or wall is cut against where they
/// meet (#316), each in their order: its Project Record's text, its CAD Attribute entries,
/// its Storeys and its Layer's intersection group and visibility, and for a wall those of the
/// walls it is connected to, since its corners shape the cut. One that does not exist adds
/// nothing.
pub(crate) fn met_derivation_input(snapshot: &ProjectSnapshot, ids: &[String]) -> String {
    ids.iter()
        .filter_map(|id| {
            let object = snapshot.objects().iter().find(|object| object.id() == id)?;
            let record = snapshot.record(object.record_path())?;
            let json = record.json()?;
            let partners = if object.kind() == &ComponentKind::Wall {
                partner_derivation_input(snapshot, &wall_connections(json).unwrap_or_default())
            } else {
                String::new()
            };
            Some(format!(
                "\n# meets {id}\n{}{}{}{}{partners}",
                record.text(),
                cad_derivation_input(snapshot, json),
                storey_derivation_input(snapshot, json),
                layer_derivation_input(snapshot, json),
            ))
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
/// wall and of each wall it is connected to, but nothing else of a Layer. Since #316 it holds
/// the same of every slab the wall meets ([`WallParameters::intersected_slabs`]), and not of
/// any other slab. Since #331 it holds the Project Record of every window and door the wall
/// hosts ([`WallParameters::openings`]), and nothing of them for a wall without one.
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
    intersected_slabs: Vec<String>,
    side_surfaces: BTreeMap<String, String>,
    openings: Vec<OpeningParameters>,
}

/// Pen of the contour of a wall or slab without `parameters.cutContourPen`.
pub(crate) const DEFAULT_CUT_CONTOUR_PEN: u32 = 1;

/// The Line Type the wall or slab `json` references in `parameters.<key>`, e.g.
/// `cutContourLineTypeRef`; `None` without one or for a value that is no text (#178).
pub(crate) fn line_type_reference(json: &Value, key: &str) -> Option<String> {
    json.get("parameters")
        .and_then(|parameters| string_field(parameters, key))
        .map(str::to_string)
}

/// The pen of the contour of a wall or slab in its `parameters`: `cutContourPen`, pen 1
/// without one.
pub(crate) fn cut_contour_pen(parameters: &Value) -> u32 {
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

    /// IDs of the slabs the wall is cut against, in the order of the snapshot's 3D Objects
    /// (#316): those whose bounding box overlaps the wall's with volume, with the wall's foot
    /// or head from the slab's bottom to its top, and whose Layer intersects with the wall's
    /// like that of a connected wall (#173). Nothing of it is stored.
    pub fn intersected_slabs(&self) -> &[String] {
        &self.intersected_slabs
    }

    /// The windows and doors the wall hosts whose values are readable, in the order of the
    /// snapshot's 3D Objects (#331, see [`crate::derive_opening_parameters`]), also those
    /// that reach beyond the wall: the geometry cuts their holes out of its layers.
    pub fn openings(&self) -> &[OpeningParameters] {
        &self.openings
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DerivedOutputMetadata {
    project_entity_id: String,
    output_kind: DerivedOutputKind,
    input_hash: String,
    generator_version: String,
    cache_key: String,
}

impl DerivedOutputMetadata {
    pub(crate) fn new(
        project_entity_id: &str,
        output_kind: DerivedOutputKind,
        input_text: &str,
    ) -> Self {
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
    SlabParameters,
    OpeningParameters,
}

impl DerivedOutputKind {
    fn cache_label(self) -> &'static str {
        match self {
            DerivedOutputKind::ObjectBoundingGeometry => "object-bounds",
            DerivedOutputKind::GeneratedViewGeometry => "generated-view-geometry",
            DerivedOutputKind::QuantitySummary => "quantity-summary",
            DerivedOutputKind::WallParameters => "wall-parameters",
            DerivedOutputKind::SlabParameters => "slab-parameters",
            DerivedOutputKind::OpeningParameters => "opening-parameters",
        }
    }
}

/// Sum of layer thicknesses, rounded to 1e-9 m so that 0.015 + 0.2 + 0.015 is 0.23.
pub(crate) fn total_thickness(thicknesses: impl IntoIterator<Item = f64>) -> f64 {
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
pub(crate) fn assembly_layers(assembly: &CadAttribute) -> Option<&Vec<Value>> {
    assembly.json().get("layers")?.as_array()
}

/// The CAD Attribute entry of `kind` with the ID `id`.
pub(crate) fn cad_attribute<'a>(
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
pub(crate) fn storey_derivation_input(snapshot: &ProjectSnapshot, json: &Value) -> String {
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
pub(crate) fn cad_derivation_input(snapshot: &ProjectSnapshot, json: &Value) -> String {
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

/// The Surface of each side of the wall or slab `json` that the project has, by side (see
/// [`WallParameters::side_surface`], [`crate::SlabParameters::side_surface`]): the one `parameters.sideSurfaces` names for the side,
/// else that of all sides, `parameters.surface` (#196).
pub(crate) fn side_surfaces(snapshot: &ProjectSnapshot, json: &Value) -> BTreeMap<String, String> {
    let exists =
        |surface: &&str| cad_attribute(snapshot, CadAttributeKind::Surface, surface).is_some();
    let sides = side_surface_ids(json);
    let all_sides = all_sides_surface_id(json).filter(exists);
    sides_of(json)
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

pub(crate) fn number_array2_field(json: &Value, field_name: &str) -> Option<[f64; 2]> {
    let values = json.get(field_name)?.as_array()?;
    if values.len() < 2 {
        return None;
    }

    Some([values.first()?.as_f64()?, values.get(1)?.as_f64()?])
}

fn stable_hash_hex(input: &str) -> String {
    let mut hash = 0xcbf29ce484222325_u64;

    for byte in input.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }

    format!("{hash:016x}")
}
