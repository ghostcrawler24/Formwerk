//! [`GeometryEngine`] implemented with OpenCascade through opencascade-rs.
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

use std::time::{Duration, Instant};

use glam::{DVec3, dvec3};
use opencascade::mesh::{Mesh, Mesher};
use opencascade::primitives::{Shape, Solid};

use crate::{DisplayMesh, GeometryEngine, GeometryError, StraightWall, WallDimension};

/// [`GeometryEngine`] on OpenCascade 7.8 (opencascade-rs, feature `builtin`).
#[derive(Debug, Clone, Copy, Default)]
pub struct OpenCascadeEngine;

impl OpenCascadeEngine {
    /// Linear deflection of the triangulation in metres: the largest distance between a
    /// triangle and the surface it approximates. opencascade-rs fixes the angular
    /// deflection at 0.5 rad (OpenCascade's default). Planar wall faces give two
    /// triangles per face regardless.
    pub const LINEAR_DEFLECTION: f64 = 0.001;

    /// Smallest axis length in plan, thickness and height of a wall in metres.
    /// OpenCascade merges points closer than `Precision::Confusion()` (1e-7 m); footprint
    /// corners that close abort the process.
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
        let invalid_wall = |dimension| GeometryError::InvalidWall {
            entity_id: wall.entity_id.clone(),
            dimension,
        };
        let engine_error = |error: opencascade::Error| GeometryError::Engine {
            entity_id: wall.entity_id.clone(),
            message: error.to_string(),
        };

        let started = Instant::now();
        let footprint = footprint(wall).map_err(invalid_wall)?;
        if !within_range(wall.height) {
            return Err(invalid_wall(WallDimension::Height));
        }
        let solid =
            Shape::from(Solid::extrude_polygon(footprint, wall.height).map_err(engine_error)?);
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

/// Corners of the footprint at axis height, centred on the axis and counter-clockwise
/// seen from above. The lateral direction is the one the kernel uses for the wall's
/// bounding box. Fails with the dimension that would collapse the footprint or leave the
/// range OpenCascade can build.
fn footprint(wall: &StraightWall) -> Result<[DVec3; 4], WallDimension> {
    let start = DVec3::from(wall.axis_start);
    let end = DVec3::from(wall.axis_end);
    let axis = end - start;
    let valid_axis = within_extent(start)
        && within_extent(end)
        && axis.truncate().length() >= OpenCascadeEngine::MIN_DIMENSION;
    if !valid_axis {
        return Err(WallDimension::Axis);
    }
    if !within_range(wall.thickness) {
        return Err(WallDimension::Thickness);
    }
    let direction = axis.normalize();
    let half_thickness = dvec3(-direction.y, direction.x, 0.0) * (wall.thickness / 2.0);
    // Like the kernel's lateral direction, `half_thickness` shrinks with the axis' slope;
    // an almost vertical axis would collapse the footprint.
    if 2.0 * half_thickness.length() < OpenCascadeEngine::MIN_DIMENSION {
        return Err(WallDimension::Axis);
    }
    Ok([
        start - half_thickness,
        end - half_thickness,
        end + half_thickness,
        start + half_thickness,
    ])
}

/// The value lies between the smallest and the largest dimension; false for NaN.
fn within_range(value: f64) -> bool {
    (OpenCascadeEngine::MIN_DIMENSION..=OpenCascadeEngine::MAX_EXTENT).contains(&value)
}

/// Every coordinate of the point is finite and within the largest extent.
fn within_extent(point: DVec3) -> bool {
    point.is_finite() && point.abs().max_element() <= OpenCascadeEngine::MAX_EXTENT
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
