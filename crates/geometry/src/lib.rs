//! Interface of the geometry: turns the walls of a loaded project into display meshes.
//!
//! The interface is deliberately narrow and free of CAD-kernel types: a [`Solid`], a tree
//! of general operations, goes in, a [`DisplayMesh`] or a [`GeometryError`] comes out
//! (ADR 0006). [`GeometryEngine`] is the replaceable part; this crate holds no engine and
//! does not depend on one. What a building element looks like as a solid is neutral code
//! here: a wall in neutral types ([`WallBody`]), straight or on an arc, upright or
//! inclined, becomes one extrusion per layer, each its strip of the footprint, and has a floor plan cut at the cut plane
//! ([`WallBody::plan_cut`]) without any engine. `OpenCascadeEngine` in the crate `geometry-occt` implements
//! it with OpenCascade (ADR 0003), and [`contract`] checks what every engine must
//! deliver. Coordinates are project coordinates in metres with Z up.
//!
//! At an L corner ([`WallCorner`]) and a T joint ([`WallTee`]) the layers of both walls are
//! cut against each other by the intersection priority of their Building Materials, also on
//! arc walls, before solids and plan cut are made from them; a core layer wins against a
//! finish whatever their priorities ([`LayerKind`]). Where the foot or head of a wall lies in
//! a slab, their layers are cut against each other by the same rules, the slab's layer
//! running through at the same rank (#316, [`WallBody::layer_solids_meeting`],
//! [`SlabBody::layer_solids_meeting`]).
//!
//! Every face of a solid carries a name through the engine, and the display mesh groups
//! its triangles by them (ADR 0007): the faces of a wall's layers are named after the
//! wall's Element Sides (`left`, `right`, `start`, `end`, `top`, `bottom`).
//!
//! The polygons of the floor plan become triangles here too ([`triangulated`], #662), without an
//! engine.
//!
//! The walls come from the Project Kernel's typed wall parameters ([`WallParameters`]), the
//! slabs from its typed slab parameters ([`SlabBody`], one extrusion per layer of the
//! outline); this crate reads no Project Records (ADR 0004).

use std::error::Error;
use std::fmt;

use project_kernel::DerivedModel;

mod buffer_geometry;
pub mod contract;
mod corner;
mod door_body;
mod plan_lines;
mod shaped;
mod slab_body;
mod slab_joint;
mod solid;
mod stair_body;
mod stair_handrail;
mod triangulation;
mod wall_body;
mod wall_opening;
mod wall_pocket;
mod window_body;

pub use door_body::{DoorBody, SlidingLeaf};
pub use plan_lines::{PlanLine, PlanLineKind};
pub use slab_body::{SLOPE_DIVIDER, SlabBody, SlabSlope};
pub use solid::{FaceNames, Placement, Plane, Profile, Segment, Solid, circle_through};
pub use stair_body::StairBody;
pub use triangulation::triangulated;
pub use wall_body::{LayerKind, WallBody, WallCorner, WallEnd, WallTee};
pub use wall_opening::{OpeningInWall, Reveal, WallOpening};
pub use wall_pocket::OpeningPocket;
pub use window_body::{CornerBody, DivisionBody, FieldBody, SillBody, WindowBody};

/// Height of the floor plan's cut plane above the elevation of its Storey (metres); fixed
/// in M3, set per View from M14 on.
pub const CUT_PLANE_HEIGHT: f64 = 1.1;

/// Largest distance of a chord from its arc when a plan polygon is split into a polyline
/// for display (metres).
pub const CHORD_TOLERANCE: f64 = 0.001;

/// What the floor plan shows of a wall ([`WallBody::plan_cut`]).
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
    /// The triangles by the name of the face of the solid they lie on (ADR 0007), like
    /// the groups of a three.js `BufferGeometry`: one group per name, in the order of
    /// [`Solid::face_names`], each a range of `indices` right after the one before; together
    /// they hold every triangle once. A name whose faces the solid lost (cut away by a
    /// difference) has no group.
    pub groups: Vec<FaceGroup>,
    /// The model edges of the solid as line segments in project coordinates (metres): x, y, z
    /// of both ends, six numbers per segment. An edge between two faces that meet at less than
    /// [`contract::CREASE_ANGLE`] is left out (the seam a union leaves in a plane, an arc
    /// running on into its tangent); a curved edge is split into chords as fine as the
    /// triangles, so every end of a segment lies on the mesh.
    pub edges: Vec<f32>,
}

/// The triangles of a [`DisplayMesh`] on the faces of one name: a range of its `indices`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaceGroup {
    /// The name of the faces ([`FaceNames`]).
    pub name: String,
    /// Position of the group's first index in `indices`.
    pub start: u32,
    /// Number of the group's indices, three per triangle.
    pub count: u32,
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
    /// A coordinate of a profile, an extrusion vector or a trim's plane is not a number or
    /// beyond the largest extent the engine builds.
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
    /// An extrusion does not have one name per segment of its profile ([`FaceNames`]).
    Unnamed,
    /// The normal of a trim's plane has no length ([`Plane`]).
    ZeroNormal,
    /// A trim's plane cuts away all of the solid, or all but less than the smallest
    /// dimension the engine builds.
    TrimmedAway,
    /// The plane of a slope of a slab runs along the extrusion of its layers, so that it
    /// cuts no top face off them (#314).
    PlaneAlongExtrusion,
    /// The top of a layer in slope of a slab reaches its underside somewhere in its slope
    /// area, so that the layer runs out to no thickness and the layers above it would press
    /// into those below.
    LayerRunsOut,
    /// The axes of a placed solid ([`crate::Placement`]) are no unit vectors at right angles.
    Skewed,
}

impl fmt::Display for SolidDefect {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::OutOfRange => "a coordinate is not a number or too far away",
            Self::Degenerate => "a profile segment is too short or an arc too flat",
            Self::NotClosed => "a profile is not closed",
            Self::SelfIntersecting => "a profile crosses or touches itself",
            Self::NotUpward => "an extrusion does not point upwards",
            Self::Unnamed => "an extrusion does not have one name per profile segment",
            Self::ZeroNormal => "the plane of a trim has a normal without length",
            Self::TrimmedAway => "the plane of a trim cuts the whole solid away",
            Self::PlaneAlongExtrusion => "the plane of a slope runs along the extrusion",
            Self::LayerRunsOut => "a layer in slope runs out to no thickness",
            Self::Skewed => "the axes of a placed solid are not at right angles",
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
/// a display mesh, its triangles grouped by the names of the solid's faces (ADR 0007).
/// What a solid is made from (walls and other building elements) is neutral code in this
/// crate, so a new engine only has to build the operations.
pub trait GeometryEngine {
    /// Builds the display mesh of `solid` and gives it the ID `entity_id` of the
    /// 3D Object it belongs to.
    fn tessellate(&self, solid: &Solid, entity_id: &str) -> Result<DisplayMesh, GeometryError>;

    /// Version of what the engine makes of a solid, a constant of the engine. It rises whenever
    /// the engine triangulates the same solid differently or gives it other edges, so a display
    /// mesh kept under a key with this number is never taken for one of the engine as it is now.
    fn geometry_version(&self) -> u32;
}

/// Builds every wall of `derived`, the derived model of a snapshot, and returns the
/// display mesh of each of its layers, cut at its L corners and by the slabs it meets (#316),
/// or one error for a wall that fails, in the order of the snapshot's 3D Objects. A wall
/// without readable parameters is left out; the kernel
/// reports it as a Validation Error.
pub fn wall_meshes(
    engine: &dyn GeometryEngine,
    derived: &DerivedModel,
) -> Vec<Result<DisplayMesh, GeometryError>> {
    derived
        .walls()
        .iter()
        .flat_map(|wall| {
            match WallBody::joined(wall, derived)
                .display_meshes_meeting(&SlabBody::meeting(wall, derived), engine)
            {
                Ok(meshes) => meshes.into_iter().map(Ok).collect(),
                Err(error) => vec![Err(error)],
            }
        })
        .collect()
}

/// Builds every slab of `derived`, the derived model of a snapshot, and returns the
/// display mesh of each of its layers, cut by the walls that meet it (#316), or one error for
/// a slab that fails, in the order of the snapshot's 3D Objects (#303). A slab without
/// readable parameters is left out; the kernel reports it as a Validation Error.
pub fn slab_meshes(
    engine: &dyn GeometryEngine,
    derived: &DerivedModel,
) -> Vec<Result<DisplayMesh, GeometryError>> {
    derived
        .slabs()
        .iter()
        .flat_map(|slab| {
            match SlabBody::from(slab)
                .display_meshes_meeting(&WallBody::meeting(slab, derived), engine)
            {
                Ok(meshes) => meshes.into_iter().map(Ok).collect(),
                Err(error) => vec![Err(error)],
            }
        })
        .collect()
}
