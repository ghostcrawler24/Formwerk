//! Interface of the geometry: turns the walls of a loaded project into display meshes.
//!
//! The interface is deliberately narrow and free of CAD-kernel types: a straight wall in
//! neutral types goes in ([`StraightWall`]), a [`DisplayMesh`] or a [`GeometryError`]
//! comes out. [`GeometryEngine`] is the replaceable part; this crate holds no engine and
//! does not depend on one. `OpenCascadeEngine` in the crate `geometry-occt` implements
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

/// A straight wall beside or around its axis, as its [`ReferenceSide`] gives, reaching
/// `height` upwards from the axis, like the Project Kernel's bounding box. Only a
/// horizontal axis (both end points at the same height) becomes a display mesh.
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
    /// Total thickness across the axis (metres).
    pub thickness: f64,
    /// Height above the axis (metres).
    pub height: f64,
    /// To which side of the axis the thickness grows.
    pub reference_side: ReferenceSide,
}

impl StraightWall {
    /// Distances of the wall's right and left long face from the axis in plan, measured
    /// across the axis towards its left (seen from the start to the end point):
    /// `[-thickness, 0]` for [`ReferenceSide::Left`], `[0, thickness]` for
    /// [`ReferenceSide::Right`] and `[-thickness / 2, thickness / 2]` for
    /// [`ReferenceSide::Center`]. The footprint of every engine spans this range. The rule
    /// is the Project Kernel's (`project_kernel::ReferenceSide::faces_across_axis`), so that
    /// mesh and bounding box agree.
    pub fn faces_across_axis(&self) -> [f64; 2] {
        project_kernel::ReferenceSide::from(self.reference_side).faces_across_axis(self.thickness)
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
/// thickness, height and Reference Side.
impl From<&WallParameters> for StraightWall {
    fn from(wall: &WallParameters) -> Self {
        let [axis_start, axis_end] = wall.axis();
        Self {
            entity_id: wall.entity_id().to_string(),
            axis_start,
            axis_end,
            thickness: wall.thickness(),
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
    /// A dimension of the wall lies outside the range the geometry engine can build a
    /// solid from: too small, too large or not a number, or the axis is inclined. The
    /// engine checks this before the CAD kernel sees the wall.
    InvalidWall {
        entity_id: String,
        dimension: WallDimension,
    },
    /// The CAD kernel could not turn the wall into a display mesh.
    Engine { entity_id: String, message: String },
}

/// Dimension of a straight wall that [`GeometryError::InvalidWall`] reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WallDimension {
    /// The axis: its length in plan, its inclination or the position of its end points.
    Axis,
    /// Thickness across the axis.
    Thickness,
    /// Height above the axis.
    Height,
}

impl fmt::Display for WallDimension {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Axis => "axis",
            Self::Thickness => "thickness",
            Self::Height => "height",
        })
    }
}

impl fmt::Display for GeometryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidWall {
                entity_id,
                dimension,
            } => {
                let reason = match dimension {
                    WallDimension::Axis => "too short, too far away, not a number or inclined",
                    WallDimension::Thickness | WallDimension::Height => {
                        "too small, too large or not a number"
                    }
                };
                write!(
                    formatter,
                    "wall `{entity_id}` has an invalid {dimension}: {reason}"
                )
            }
            Self::Engine { entity_id, message } => write!(
                formatter,
                "geometry engine failed for `{entity_id}`: {message}"
            ),
        }
    }
}

impl Error for GeometryError {}

/// Replaceable geometry kernel: turns a straight wall into a display mesh.
pub trait GeometryEngine {
    /// Builds the display mesh of a straight wall.
    fn wall_mesh(&self, wall: &StraightWall) -> Result<DisplayMesh, GeometryError>;
}

/// Builds every wall the Project Kernel offers typed wall parameters for and returns one
/// display mesh or error per wall, in the order of the snapshot's 3D Objects. A wall
/// without readable parameters is left out; the kernel reports it as a Validation Error.
pub fn wall_meshes(
    engine: &dyn GeometryEngine,
    snapshot: &ProjectSnapshot,
) -> Vec<Result<DisplayMesh, GeometryError>> {
    derive_wall_parameters(snapshot)
        .iter()
        .map(|wall| engine.wall_mesh(&StraightWall::from(wall)))
        .collect()
}
