//! [`GeometryEngine`] of the crate `geometry` implemented with OpenCascade through
//! opencascade-rs. Only this crate depends on OpenCascade (ADR 0003); whoever uses the
//! interface alone depends on `geometry` and does not build OpenCascade.
//!
//! Per wall: footprint at axis height → solid (extruded upwards) → triangulation →
//! conversion into flat sequences. [`OpenCascadeEngine::wall_mesh_timed`] reports how
//! long each of these steps took.
//!
//! opencascade-rs does not catch OpenCascade's C++ exceptions. An exception such as
//! `StdFail_NotDone` for an edge between two coincident footprint corners passes through
//! the `noexcept` cxx shim into Rust, where the runtime aborts the process ("Rust cannot
//! catch foreign exceptions", exit code 0xC0000409 on Windows); `catch_unwind` does not
//! help. The engine therefore checks every wall against
//! [`OpenCascadeEngine::MIN_DIMENSION`] and [`OpenCascadeEngine::MAX_EXTENT`] before
//! OpenCascade sees it.
//!
//! The engine builds horizontal axes only. For an inclined axis the kernel derives the
//! volume length × thickness × height, while a footprint extruded upwards holds only
//! cos²θ of it (θ: the axis' inclination). What an inclined axis means is open until M3
//! (ADR 0002), so the check rejects it.
//!
//! The Project Kernel reports an axis without length in plan, an inclined axis and a
//! height of zero as Validation Errors; only the minimum and maximum dimensions are the
//! engine's own (ADR 0004). The checks still cover every wall, because a project with
//! Validation Errors still opens and its walls still reach the engine.

use std::ops::{AddAssign, Div};
use std::time::{Duration, Instant};

use glam::DVec3;
use opencascade::mesh::{Mesh, Mesher};
use opencascade::primitives::{Shape, Solid};

use geometry::{DisplayMesh, GeometryEngine, GeometryError, StraightWall, WallDimension};

/// [`GeometryEngine`] on OpenCascade 7.8 (opencascade-rs, feature `builtin`).
#[derive(Debug, Clone, Copy, Default)]
pub struct OpenCascadeEngine;

impl OpenCascadeEngine {
    /// Linear deflection of the triangulation in metres: the largest distance between a
    /// triangle and the surface it approximates. opencascade-rs fixes the angular
    /// deflection at 0.5 rad (OpenCascade's default). Planar wall faces give two
    /// triangles per face regardless.
    pub const LINEAR_DEFLECTION: f64 = 0.001;

    /// Smallest axis length in plan, thickness and height of a wall in metres, and the
    /// smallest difference in height between the axis' end points that makes the axis
    /// inclined. OpenCascade merges points closer than `Precision::Confusion()` (1e-7 m);
    /// footprint corners that close abort the process.
    pub const MIN_DIMENSION: f64 = 1e-6;

    /// Largest coordinate of an axis point, thickness and height of a wall in metres, as
    /// an absolute value. Far beyond any building, far below the values OpenCascade
    /// treats as infinite (`Precision::Infinite()`, 2e100), and the `f32` display mesh
    /// stays finite.
    pub const MAX_EXTENT: f64 = 1e6;

    /// Builds the display mesh of a straight wall like [`GeometryEngine::wall_mesh`] and
    /// reports how long each step took; for the measurement command
    /// (`examples/measure.rs`).
    pub fn wall_mesh_timed(
        &self,
        wall: &StraightWall,
    ) -> Result<(DisplayMesh, StepTimings), GeometryError> {
        let engine_error = |error: opencascade::Error| GeometryError::Engine {
            entity_id: wall.entity_id.clone(),
            message: error.to_string(),
        };

        let started = Instant::now();
        check_wall(wall).map_err(|dimension| GeometryError::InvalidWall {
            entity_id: wall.entity_id.clone(),
            dimension,
        })?;
        let solid = Shape::from(
            Solid::extrude_polygon(footprint(wall), wall.height).map_err(engine_error)?,
        );
        let solid_built = Instant::now();
        let mesher = Mesher::try_new(&solid, Self::LINEAR_DEFLECTION).map_err(engine_error)?;
        let triangulated = Instant::now();
        let mesh = mesher.mesh().map_err(engine_error)?;
        let display_mesh = display_mesh(&wall.entity_id, &mesh)?;
        let converted = Instant::now();

        let timings = StepTimings {
            solid: solid_built - started,
            triangulation: triangulated - solid_built,
            conversion: converted - triangulated,
        };
        Ok((display_mesh, timings))
    }
}

impl GeometryEngine for OpenCascadeEngine {
    fn wall_mesh(&self, wall: &StraightWall) -> Result<DisplayMesh, GeometryError> {
        self.wall_mesh_timed(wall).map(|(mesh, _)| mesh)
    }
}

/// Time [`OpenCascadeEngine::wall_mesh_timed`] spent on each step for one wall. Dropping
/// the OpenCascade shapes afterwards is not part of any step.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StepTimings {
    /// Checking the wall, building its footprint and extruding it into a solid.
    pub solid: Duration,
    /// OpenCascade's triangulation of the solid (`BRepMesh_IncrementalMesh`).
    pub triangulation: Duration,
    /// Reading the triangulation out of OpenCascade (opencascade-rs `Mesher::mesh`) and
    /// converting it into the flat `f32`/`u32` sequences of the display mesh.
    pub conversion: Duration,
}

impl StepTimings {
    /// Time of all steps together.
    pub fn total(&self) -> Duration {
        self.solid + self.triangulation + self.conversion
    }
}

/// Adds the timings of another wall step by step, e.g. to sum up many walls.
impl AddAssign for StepTimings {
    fn add_assign(&mut self, other: Self) {
        self.solid += other.solid;
        self.triangulation += other.triangulation;
        self.conversion += other.conversion;
    }
}

/// Divides every step, e.g. a sum over many walls by their number.
impl Div<u32> for StepTimings {
    type Output = Self;

    fn div(self, divisor: u32) -> Self {
        Self {
            solid: self.solid / divisor,
            triangulation: self.triangulation / divisor,
            conversion: self.conversion / divisor,
        }
    }
}

/// Checks the wall before OpenCascade sees it and fails with the first invalid
/// dimension:
/// - axis: both end points finite and within [`OpenCascadeEngine::MAX_EXTENT`] in every
///   coordinate, horizontal (their heights differ by less than
///   [`OpenCascadeEngine::MIN_DIMENSION`]) and at least `MIN_DIMENSION` long;
/// - thickness, then height: from `MIN_DIMENSION` to `MAX_EXTENT`, so not NaN.
fn check_wall(wall: &StraightWall) -> Result<(), WallDimension> {
    let [start, end] = [wall.axis_start, wall.axis_end].map(DVec3::from);
    let axis = end - start;
    let ends_within_max_extent = [start, end].iter().all(|point| {
        point.is_finite() && point.abs().max_element() <= OpenCascadeEngine::MAX_EXTENT
    });
    let horizontal = axis.z.abs() < OpenCascadeEngine::MIN_DIMENSION;
    let long_enough = axis.truncate().length() >= OpenCascadeEngine::MIN_DIMENSION;
    if !(ends_within_max_extent && horizontal && long_enough) {
        return Err(WallDimension::Axis);
    }
    let buildable_sizes = OpenCascadeEngine::MIN_DIMENSION..=OpenCascadeEngine::MAX_EXTENT;
    if !buildable_sizes.contains(&wall.thickness) {
        return Err(WallDimension::Thickness);
    }
    if !buildable_sizes.contains(&wall.height) {
        return Err(WallDimension::Height);
    }
    Ok(())
}

/// Corners of the footprint at axis height, counter-clockwise seen from above, for a wall
/// that passed [`check_wall`]: right of the start, right of the end, left of the end, left
/// of the start. Its width across the axis is the wall's thickness, on the side of the axis
/// its Reference Side gives ([`StraightWall::faces_across_axis`]).
fn footprint(wall: &StraightWall) -> [DVec3; 4] {
    let start = DVec3::from(wall.axis_start);
    let end = DVec3::from(wall.axis_end);
    let left = (end - start).truncate().normalize().perp().extend(0.0);
    let [right_face, left_face] = wall.faces_across_axis().map(|across| left * across);
    [
        start + right_face,
        end + right_face,
        end + left_face,
        start + left_face,
    ]
}

/// Converts the OpenCascade mesh into flat `f32`/`u32` sequences.
///
/// Normals come from the triangle winding instead of `Mesh::normals`: opencascade-rs
/// reports the surface normal without the face orientation, so it points inwards on
/// reversed faces. Wall faces are planar and every face has its own vertices, so the
/// flat normal per triangle is exact.
fn display_mesh(entity_id: &str, mesh: &Mesh) -> Result<DisplayMesh, GeometryError> {
    let mut normals = vec![DVec3::ZERO; mesh.vertices.len()];
    for triangle in mesh.indices.chunks_exact(3) {
        let [a, b, c] = [triangle[0], triangle[1], triangle[2]].map(|index| mesh.vertices[index]);
        let normal = (b - a).cross(c - a).normalize_or_zero();
        for &index in triangle {
            normals[index] = normal;
        }
    }
    let indices = mesh
        .indices
        .iter()
        .map(|&index| u32::try_from(index))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| GeometryError::Engine {
            entity_id: entity_id.to_string(),
            message: "mesh has more vertices than 32-bit indices can address".to_string(),
        })?;
    Ok(DisplayMesh {
        entity_id: entity_id.to_string(),
        positions: flatten(&mesh.vertices),
        normals: flatten(&normals),
        indices,
    })
}

fn flatten(vectors: &[DVec3]) -> Vec<f32> {
    vectors
        .iter()
        .flat_map(|vector| vector.as_vec3().to_array())
        .collect()
}
