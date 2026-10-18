//! Interface of the geometry: turns the 3D Objects of a loaded project into display
//! meshes.
//!
//! The interface is deliberately narrow and free of CAD-kernel types: a straight wall in
//! neutral types goes in ([`StraightWall`]), a [`DisplayMesh`] or a [`GeometryError`]
//! comes out. [`GeometryEngine`] is the replaceable part; this crate holds no engine and
//! does not depend on one. `OpenCascadeEngine` in the crate `geometry-occt` implements
//! it with OpenCascade (ADR 0003), and [`contract`] checks what every engine must
//! deliver. Coordinates are project coordinates in metres with Z up.

use std::error::Error;
use std::fmt;

use project_kernel::ProjectSnapshot;

mod buffer_geometry;
pub mod contract;
mod wall_record;

/// A straight wall, centred on its axis (Reference Side *center*) and reaching `height`
/// upwards from the axis, like the Project Kernel's bounding box. Only a horizontal axis
/// (both end points at the same height) becomes a display mesh.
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
    /// The wall's Project Record has no readable axis, height or thickness.
    IncompleteWall { entity_id: String },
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
            Self::IncompleteWall { entity_id } => write!(
                formatter,
                "wall `{entity_id}` has no readable axis, height or thickness"
            ),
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

/// Reads every wall of the project and returns one display mesh or error per wall, in
/// the order of the snapshot's 3D Objects.
pub fn wall_meshes(
    engine: &dyn GeometryEngine,
    snapshot: &ProjectSnapshot,
) -> Vec<Result<DisplayMesh, GeometryError>> {
    snapshot
        .objects()
        .iter()
        .filter(|object| object.object_type() == "wall")
        .map(|object| {
            let wall = snapshot
                .record(object.record_path())
                .and_then(|record| record.json())
                .and_then(|json| wall_record::straight_wall(object.id(), json))
                .ok_or_else(|| GeometryError::IncompleteWall {
                    entity_id: object.id().to_string(),
                })?;
            engine.wall_mesh(&wall)
        })
        .collect()
}
