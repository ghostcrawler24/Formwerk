//! Interface of the geometry: turns the walls of a loaded project into display meshes.
//!
//! The interface is deliberately narrow and free of CAD-kernel types: a [`Solid`], a tree
//! of general operations, goes in, a [`DisplayMesh`] or a [`GeometryError`] comes out
//! (ADR 0006). [`GeometryEngine`] is the replaceable part; this crate holds no engine and
//! does not depend on one. What a building element looks like as a solid is neutral code
//! here: a straight wall in neutral types ([`StraightWall`]) becomes one extrusion per
//! layer, each its strip of the footprint, and has a floor plan cut at the cut plane
//! ([`StraightWall::plan_cut`]) without any engine. `OpenCascadeEngine` in the crate `geometry-occt` implements
//! it with OpenCascade (ADR 0003), and [`contract`] checks what every engine must
//! deliver. Coordinates are project coordinates in metres with Z up.
//!
//! The walls come from the Project Kernel's typed wall parameters ([`WallParameters`]);
//! this crate reads no Project Records (ADR 0004).

use std::error::Error;
use std::fmt;

use project_kernel::{AxisArc, ProjectSnapshot, WallParameters, derive_wall_parameters};

mod buffer_geometry;
pub mod contract;
mod solid;

pub use solid::{Profile, Segment, Solid, circle_through};

/// A wall of one or more layers beside or around its axis, which lies `reference_offset`
/// from its left face, reaching `height` upwards from the axis, like the Project Kernel's
/// bounding box. The axis runs straight between its two points, or on a circular arc for an
/// `arc_angle` other than 0 (an arc wall). Only a horizontal axis (both end points at the
/// same height) becomes display meshes.
///
/// A wall of a project comes from the kernel's typed wall parameters:
/// `StraightWall::from(&wall_parameters)`.
#[derive(Debug, Clone, PartialEq)]
pub struct StraightWall {
    /// ID of the wall's 3D Object (a Project Entity ID); the display mesh carries it.
    pub entity_id: String,
    /// Start point of the axis in project coordinates (metres).
    pub axis_start: [f64; 3],
    /// End point of the axis in project coordinates (metres).
    pub axis_end: [f64; 3],
    /// Central angle of the arc the axis runs on, in degrees: positive bulges to the left,
    /// seen from the start to the end point, negative to the right; 0 for a straight wall
    /// (see `project_kernel::AxisArc`).
    pub arc_angle: f64,
    /// Thickness of each layer across the axis (metres), from the left face to the right
    /// one, seen from the start to the end point; a wall with direct thickness has one.
    pub layer_thicknesses: Vec<f64>,
    /// ID of each layer's Building Material, in the order of `layer_thicknesses`; `None`
    /// for a layer without one, also for a layer beyond the end of the list.
    pub layer_materials: Vec<Option<String>>,
    /// Height above the axis (metres).
    pub height: f64,
    /// Where the axis, the reference line, lies in the wall: its distance from the left face
    /// across the axis (metres), from 0 (axis on the left face) to the total thickness (axis
    /// on the right face). The kernel resolves every Reference Side to this number.
    pub reference_offset: f64,
    /// Lean across the axis in degrees from the vertical, positive tilting the top to the
    /// right (seen from the start to the end point); 0 for an upright wall. The top edge
    /// stays horizontal and `height` is measured vertically.
    pub inclination: f64,
}

impl StraightWall {
    /// Total thickness across the axis (metres): the sum of the layers' thicknesses.
    pub fn thickness(&self) -> f64 {
        self.layer_thicknesses.iter().sum()
    }

    /// Distances of the wall's right and left long face from the axis in plan, measured
    /// across the axis towards its left (seen from the start to the end point):
    /// `[reference_offset - thickness, reference_offset]`. The footprint of every engine
    /// spans this range.
    pub fn faces_across_axis(&self) -> [f64; 2] {
        [
            self.reference_offset - self.thickness(),
            self.reference_offset,
        ]
    }

    /// How far the wall's face moves across the axis towards its left (metres) per metre
    /// of height: negative for a top tilted to the right, 0 for an upright wall. An arc wall
    /// does not lean; the Project Kernel reports an inclination on it as a Validation Error.
    fn lean_per_height(&self) -> f64 {
        if self.arc_angle != 0.0 {
            return 0.0;
        }
        -self.inclination.to_radians().tan()
    }

    /// One solid per layer, in the order of the layers: the layer's strip of the footprint at
    /// axis height, extruded by the wall's height straight up, or for an inclined wall along
    /// the vector leaning across the axis by [`StraightWall::inclination`]. The strips lie
    /// next to each other without gap, from the left face given by
    /// [`StraightWall::faces_across_axis`] to the right one. Each footprint runs
    /// counter-clockwise seen from above: right of the start, right of the end, left of the
    /// end, left of the start. On an arc wall the long faces are exact arcs, concentric with
    /// the axis, and the ends radial lines. An inclined axis has no solid.
    pub fn layer_solids(&self) -> Result<Vec<Solid>, GeometryError> {
        let footprint = self.footprint()?;
        let across = self.lean_per_height() * self.height;
        let vector = [
            footprint.left[0] * across,
            footprint.left[1] * across,
            self.height,
        ];
        let mut layer_left = footprint.left_face;
        Ok(self
            .layer_thicknesses
            .iter()
            .map(|thickness| {
                let layer_right = layer_left - thickness;
                let solid = Solid::Extrude {
                    profile: footprint.strip(layer_right, layer_left),
                    vector,
                };
                layer_left = layer_right;
                solid
            })
            .collect())
    }

    /// What the floor plan shows of the wall with the cut plane at the height `cut_z`
    /// (metres, project coordinates; [`CUT_PLANE_HEIGHT`] above its Storey's elevation).
    /// A plane from the bottom of the wall (its axis) up to below its top cuts it: one
    /// [`CutArea`] per layer, from the left face to the right one, neighbouring layers of
    /// the same Building Material as one. Below a plane at or above its top the wall shows
    /// its outline ([`PlanCut::Below`]), above the plane nothing. The polygons run like the
    /// footprints of [`StraightWall::layer_solids`], arcs split into chords no farther than
    /// [`CHORD_TOLERANCE`] from them. An inclined wall is cut where it leans to at the
    /// plane: its footprint moved across the axis by its lean up to the plane, and its
    /// outline below the plane spans its bottom and its top. An inclined axis has no plan
    /// cut.
    pub fn plan_cut(&self, cut_z: f64) -> Result<PlanCut, GeometryError> {
        let mut footprint = self.footprint()?;
        let bottom = footprint.z;
        if cut_z < bottom {
            return Ok(PlanCut::Above);
        }
        if cut_z >= bottom + self.height {
            let [right_face, left_face] = self.faces_across_axis();
            let top_shift = self.lean_per_height() * self.height;
            return Ok(PlanCut::Below(
                footprint
                    .strip(
                        right_face + top_shift.min(0.0),
                        left_face + top_shift.max(0.0),
                    )
                    .polyline(CHORD_TOLERANCE),
            ));
        }
        footprint.left_face += self.lean_per_height() * (cut_z - bottom);
        let polygon =
            |right: f64, left: f64| footprint.strip(right, left).polyline(CHORD_TOLERANCE);
        // Each area with the position of its left face across the axis.
        let mut areas: Vec<(CutArea, f64)> = Vec::new();
        let mut layer_left = footprint.left_face;
        for (index, thickness) in self.layer_thicknesses.iter().enumerate() {
            let layer_right = layer_left - thickness;
            let material = self.layer_materials.get(index).cloned().flatten();
            match areas.last_mut() {
                Some((area, area_left)) if area.material.is_some() && area.material == material => {
                    area.layers.push(index);
                    area.polygon = polygon(layer_right, *area_left);
                }
                _ => areas.push((
                    CutArea {
                        layers: vec![index],
                        material,
                        polygon: polygon(layer_right, layer_left),
                    },
                    layer_left,
                )),
            }
            layer_left = layer_right;
        }
        Ok(PlanCut::Cut(
            areas.into_iter().map(|(area, _)| area).collect(),
        ))
    }

    /// The wall's footprint in plan at axis height; [`GeometryError::InclinedWallAxis`] for
    /// an inclined axis.
    fn footprint(&self) -> Result<Footprint, GeometryError> {
        let [start_x, start_y, z] = self.axis_start;
        let [end_x, end_y, end_z] = self.axis_end;
        if z != end_z {
            return Err(GeometryError::InclinedWallAxis {
                entity_id: self.entity_id.clone(),
            });
        }
        let length = (end_x - start_x).hypot(end_y - start_y);
        // Unit vector to the left of the axis, seen from above; without a length the
        // footprint collapses and the engine reports it.
        let left = if length > 0.0 {
            [-(end_y - start_y) / length, (end_x - start_x) / length]
        } else {
            [0.0, 0.0]
        };
        let [_, left_face] = self.faces_across_axis();
        Ok(Footprint {
            start: [start_x, start_y],
            end: [end_x, end_y],
            arc: AxisArc::new([start_x, start_y], [end_x, end_y], self.arc_angle),
            z,
            left,
            left_face,
        })
    }

    /// The display meshes of the wall's [`layer_solids`](Self::layer_solids), one per
    /// layer, built by `engine`; the first error if one fails.
    pub fn display_meshes(
        &self,
        engine: &dyn GeometryEngine,
    ) -> Result<Vec<DisplayMesh>, GeometryError> {
        self.layer_solids()?
            .iter()
            .map(|solid| engine.tessellate(solid, &self.entity_id))
            .collect()
    }
}

/// The wall of the Project Kernel's typed wall parameters, with the same ID, axis, arc
/// angle, layer thicknesses, height and reference line.
impl From<&WallParameters> for StraightWall {
    fn from(wall: &WallParameters) -> Self {
        let [axis_start, axis_end] = wall.axis();
        Self {
            entity_id: wall.entity_id().to_string(),
            axis_start,
            axis_end,
            arc_angle: wall.arc_angle(),
            layer_thicknesses: wall
                .layers()
                .iter()
                .map(|layer| layer.thickness())
                .collect(),
            layer_materials: wall
                .layers()
                .iter()
                .map(|layer| layer.material().map(str::to_string))
                .collect(),
            height: wall.height(),
            reference_offset: wall.reference_offset(),
            inclination: wall.inclination(),
        }
    }
}

/// The footprint of a wall in plan: its axis at height `z`, its arc for an arc wall, the unit
/// vector `left` across the straight axis and where its left face lies across it.
struct Footprint {
    start: [f64; 2],
    end: [f64; 2],
    arc: Option<AxisArc>,
    z: f64,
    left: [f64; 2],
    left_face: f64,
}

impl Footprint {
    /// The strip between `right` and `left` across the axis, counter-clockwise seen from
    /// above: right of the start, right of the end, left of the end, left of the start; on
    /// an arc along the arcs `right` and `left` beside it, each through its middle.
    fn strip(&self, right: f64, left: f64) -> Profile {
        if let Some(arc) = &self.arc {
            let (length, middle) = (arc.length(), arc.length() / 2.0);
            let start = arc.point(0.0, right);
            return Profile {
                z: self.z,
                start,
                segments: vec![
                    Segment::Arc {
                        through: arc.point(middle, right),
                        end: arc.point(length, right),
                    },
                    Segment::Line {
                        end: arc.point(length, left),
                    },
                    Segment::Arc {
                        through: arc.point(middle, left),
                        end: arc.point(0.0, left),
                    },
                    Segment::Line { end: start },
                ],
            };
        }
        let beside =
            |[x, y]: [f64; 2], across: f64| [x + self.left[0] * across, y + self.left[1] * across];
        Profile::polygon(
            self.z,
            &[
                beside(self.start, right),
                beside(self.end, right),
                beside(self.end, left),
                beside(self.start, left),
            ],
        )
    }
}

/// Height of the floor plan's cut plane above the elevation of its Storey (metres); fixed
/// in M3, set per View from M14 on.
pub const CUT_PLANE_HEIGHT: f64 = 1.1;

/// Largest distance of a chord from its arc when a plan polygon is split into a polyline
/// for display (metres).
pub const CHORD_TOLERANCE: f64 = 0.001;

/// What the floor plan shows of a wall ([`StraightWall::plan_cut`]).
#[derive(Debug, Clone, PartialEq)]
pub enum PlanCut {
    /// The cut plane cuts the wall: its cut areas from the left face to the right one.
    Cut(Vec<CutArea>),
    /// The wall lies below the cut plane: the outline of its footprint seen from above, as
    /// a closed polyline (view lines), its corners without repeating the first.
    Below(Vec<[f64; 2]>),
    /// The wall lies above the cut plane and does not appear.
    Above,
}

/// One area of a wall's cut: a layer, or neighbouring layers of the same Building
/// Material, which show as one area without a line between them.
#[derive(Debug, Clone, PartialEq)]
pub struct CutArea {
    /// Indices of the layers, counted from 0 at the left face.
    pub layers: Vec<usize>,
    /// ID of the layers' Building Material; `None` without one.
    pub material: Option<String>,
    /// The closed polygon of the area, its corners without repeating the first.
    pub polygon: Vec<[f64; 2]>,
}

/// Display mesh of one 3D Object as flat sequences that three.js takes over directly as
/// a `BufferGeometry`.
///
/// Every face has its own vertices (sharp edges). Triangles run counter-clockwise seen
/// from outside, and normals point outwards.
#[derive(Debug, Clone, PartialEq)]
pub struct DisplayMesh {
    /// ID of the 3D Object the mesh was made from.
    pub entity_id: String,
    /// Vertex positions as consecutive x, y, z in project coordinates (metres).
    pub positions: Vec<f32>,
    /// Unit normal per vertex as consecutive x, y, z.
    pub normals: Vec<f32>,
    /// Every three indices into the vertices form one triangle.
    pub indices: Vec<u32>,
}

/// Error of the geometry interface, for every engine alike; it carries no CAD-kernel
/// types.
#[derive(Debug, Clone, PartialEq)]
pub enum GeometryError {
    /// The wall's axis is inclined (its end points lie at different heights); walls are
    /// built from horizontal axes only.
    InclinedWallAxis { entity_id: String },
    /// An operation of the solid lies outside what the geometry engine can build. The
    /// engine checks this before the CAD kernel sees the solid.
    InvalidSolid {
        entity_id: String,
        defect: SolidDefect,
    },
    /// The CAD kernel could not turn the solid into a display mesh.
    Engine { entity_id: String, message: String },
}

/// What makes a [`Solid`] invalid for an engine ([`GeometryError::InvalidSolid`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SolidDefect {
    /// A coordinate of a profile or an extrusion vector is not a number or beyond the
    /// largest extent the engine builds.
    OutOfRange,
    /// A profile has no segment, a segment is shorter than the smallest dimension the
    /// engine builds, or an arc's three points (nearly) lie on one line.
    Degenerate,
    /// A profile's last segment does not end where its first one starts.
    NotClosed,
    /// A profile crosses or touches itself.
    SelfIntersecting,
    /// An extrusion vector does not point upwards by at least the smallest dimension the
    /// engine builds.
    NotUpward,
}

impl fmt::Display for SolidDefect {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::OutOfRange => "a coordinate is not a number or too far away",
            Self::Degenerate => "a profile segment is too short or an arc too flat",
            Self::NotClosed => "a profile is not closed",
            Self::SelfIntersecting => "a profile crosses or touches itself",
            Self::NotUpward => "an extrusion does not point upwards",
        })
    }
}

impl fmt::Display for GeometryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InclinedWallAxis { entity_id } => write!(
                formatter,
                "wall `{entity_id}` has an inclined axis: walls are built from horizontal axes only"
            ),
            Self::InvalidSolid { entity_id, defect } => {
                write!(formatter, "solid of `{entity_id}` is invalid: {defect}")
            }
            Self::Engine { entity_id, message } => write!(
                formatter,
                "geometry engine failed for `{entity_id}`: {message}"
            ),
        }
    }
}

impl Error for GeometryError {}

/// Replaceable geometry kernel with general operations (ADR 0006): turns a [`Solid`] into
/// a display mesh. What a solid is made from (walls and other building elements) is
/// neutral code in this crate, so a new engine only has to build the operations.
pub trait GeometryEngine {
    /// Builds the display mesh of `solid` and gives it the ID `entity_id` of the
    /// 3D Object it belongs to.
    fn tessellate(&self, solid: &Solid, entity_id: &str) -> Result<DisplayMesh, GeometryError>;
}

/// Builds every wall the Project Kernel offers typed wall parameters for and returns the
/// display mesh of each of its layers, or one error for a wall that fails, in the order of
/// the snapshot's 3D Objects. A wall without readable parameters is left out; the kernel
/// reports it as a Validation Error.
pub fn wall_meshes(
    engine: &dyn GeometryEngine,
    snapshot: &ProjectSnapshot,
) -> Vec<Result<DisplayMesh, GeometryError>> {
    derive_wall_parameters(snapshot)
        .iter()
        .flat_map(
            |wall| match StraightWall::from(wall).display_meshes(engine) {
                Ok(meshes) => meshes.into_iter().map(Ok).collect(),
                Err(error) => vec![Err(error)],
            },
        )
        .collect()
}
