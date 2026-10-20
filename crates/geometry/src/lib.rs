//! Interface of the geometry: turns the walls of a loaded project into display meshes.
//!
//! The interface is deliberately narrow and free of CAD-kernel types: a [`Solid`], a tree
//! of general operations, goes in, a [`DisplayMesh`] or a [`GeometryError`] comes out
//! (ADR 0006). [`GeometryEngine`] is the replaceable part; this crate holds no engine and
//! does not depend on one. What a building element looks like as a solid is neutral code
//! here: a straight wall in neutral types ([`StraightWall`]) becomes one extrusion per
//! layer, each its strip of the footprint. `OpenCascadeEngine` in the crate `geometry-occt` implements
//! it with OpenCascade (ADR 0003), and [`contract`] checks what every engine must
//! deliver. Coordinates are project coordinates in metres with Z up.
//!
//! The walls come from the Project Kernel's typed wall parameters ([`WallParameters`]);
//! this crate reads no Project Records (ADR 0004).

use std::error::Error;
use std::fmt;

use project_kernel::{ProjectSnapshot, WallParameters, derive_wall_parameters};

mod buffer_geometry;
pub mod contract;
mod solid;

pub use solid::{Profile, Segment, Solid, circle_through};

/// A straight wall of one or more layers beside or around its axis, as its
/// [`ReferenceSide`] gives, reaching `height` upwards from the axis, like the Project
/// Kernel's bounding box. Only a horizontal axis (both end points at the same height)
/// becomes display meshes.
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
    /// Thickness of each layer across the axis (metres), from the left face to the right
    /// one, seen from the start to the end point; a wall with direct thickness has one.
    pub layer_thicknesses: Vec<f64>,
    /// Height above the axis (metres).
    pub height: f64,
    /// To which side of the axis the thickness grows.
    pub reference_side: ReferenceSide,
}

impl StraightWall {
    /// Total thickness across the axis (metres): the sum of the layers' thicknesses.
    pub fn thickness(&self) -> f64 {
        self.layer_thicknesses.iter().sum()
    }

    /// Distances of the wall's right and left long face from the axis in plan, measured
    /// across the axis towards its left (seen from the start to the end point):
    /// `[-thickness, 0]` for [`ReferenceSide::Left`], `[0, thickness]` for
    /// [`ReferenceSide::Right`] and `[-thickness / 2, thickness / 2]` for
    /// [`ReferenceSide::Center`]. The footprint of every engine spans this range. The rule
    /// is the Project Kernel's (`project_kernel::ReferenceSide::faces_across_axis`), so that
    /// mesh and bounding box agree.
    pub fn faces_across_axis(&self) -> [f64; 2] {
        project_kernel::ReferenceSide::from(self.reference_side).faces_across_axis(self.thickness())
    }

    /// One solid per layer, in the order of the layers: the layer's strip of the footprint at
    /// axis height, extruded straight up by the wall's height. The strips lie next to each
    /// other without gap, from the left face given by [`StraightWall::faces_across_axis`]
    /// to the right one. Each footprint runs counter-clockwise seen from above: right of
    /// the start, right of the end, left of the end, left of the start. An inclined axis
    /// has no solid.
    pub fn layer_solids(&self) -> Result<Vec<Solid>, GeometryError> {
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
        let beside = |[x, y]: [f64; 2], across: f64| [x + left[0] * across, y + left[1] * across];
        let mut layer_left = left_face;
        Ok(self
            .layer_thicknesses
            .iter()
            .map(|thickness| {
                let layer_right = layer_left - thickness;
                let solid = Solid::Extrude {
                    profile: Profile::polygon(
                        z,
                        &[
                            beside([start_x, start_y], layer_right),
                            beside([end_x, end_y], layer_right),
                            beside([end_x, end_y], layer_left),
                            beside([start_x, start_y], layer_left),
                        ],
                    ),
                    vector: [0.0, 0.0, self.height],
                };
                layer_left = layer_right;
                solid
            })
            .collect())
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

/// Which line of a [`StraightWall`] its axis is, seen from the axis' start to its end
/// point; the counterpart of the Project Kernel's Reference Side without its types, mapped
/// to and from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReferenceSide {
    /// The axis is the left long edge; the wall lies to the right of it.
    Left,
    /// The axis is the right long edge; the wall lies to the left of it.
    Right,
    /// The axis runs through the middle, half the thickness to either side.
    Center,
}

impl From<project_kernel::ReferenceSide> for ReferenceSide {
    fn from(reference_side: project_kernel::ReferenceSide) -> Self {
        match reference_side {
            project_kernel::ReferenceSide::Left => Self::Left,
            project_kernel::ReferenceSide::Right => Self::Right,
            project_kernel::ReferenceSide::Center => Self::Center,
        }
    }
}

impl From<ReferenceSide> for project_kernel::ReferenceSide {
    fn from(reference_side: ReferenceSide) -> Self {
        match reference_side {
            ReferenceSide::Left => Self::Left,
            ReferenceSide::Right => Self::Right,
            ReferenceSide::Center => Self::Center,
        }
    }
}

/// The wall of the Project Kernel's typed wall parameters, with the same ID, axis,
/// layer thicknesses, height and Reference Side.
impl From<&WallParameters> for StraightWall {
    fn from(wall: &WallParameters) -> Self {
        let [axis_start, axis_end] = wall.axis();
        Self {
            entity_id: wall.entity_id().to_string(),
            axis_start,
            axis_end,
            layer_thicknesses: wall
                .layers()
                .iter()
                .map(|layer| layer.thickness())
                .collect(),
            height: wall.height(),
            reference_side: wall.reference_side().into(),
        }
    }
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
