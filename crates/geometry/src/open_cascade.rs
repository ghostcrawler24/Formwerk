//! [`GeometryEngine`] implemented with OpenCascade through opencascade-rs.
//!
//! Per wall: footprint at axis height → solid (extruded upwards) → triangulation →
//! conversion into flat sequences.

use glam::{DVec3, dvec3};
use opencascade::mesh::{Mesh, Mesher};
use opencascade::primitives::{Shape, Solid};

use crate::{DisplayMesh, GeometryEngine, GeometryError, StraightWall};

/// [`GeometryEngine`] on OpenCascade 7.8 (opencascade-rs, feature `builtin`).
#[derive(Debug, Clone, Copy, Default)]
pub struct OpenCascadeEngine;

impl OpenCascadeEngine {
    /// Linear deflection of the triangulation in metres: the largest distance between a
    /// triangle and the surface it approximates. opencascade-rs fixes the angular
    /// deflection at 0.5 rad (OpenCascade's default). Planar wall faces give two
    /// triangles per face regardless.
    pub const LINEAR_DEFLECTION: f64 = 0.001;
}

impl GeometryEngine for OpenCascadeEngine {
    fn wall_mesh(&self, wall: &StraightWall) -> Result<DisplayMesh, GeometryError> {
        let engine_error = |error: opencascade::Error| GeometryError::Engine {
            entity_id: wall.entity_id.clone(),
            message: error.to_string(),
        };
        let solid = Solid::extrude_polygon(footprint(wall), wall.height).map_err(engine_error)?;
        let mesh = Mesher::try_new(&Shape::from(solid), Self::LINEAR_DEFLECTION)
            .and_then(Mesher::mesh)
            .map_err(engine_error)?;
        display_mesh(&wall.entity_id, &mesh)
    }
}

/// Corners of the footprint at axis height, centred on the axis and counter-clockwise
/// seen from above. The lateral direction is the one the kernel uses for the wall's
/// bounding box.
fn footprint(wall: &StraightWall) -> [DVec3; 4] {
    let start = DVec3::from(wall.axis_start);
    let end = DVec3::from(wall.axis_end);
    let direction = (end - start).normalize();
    let half_thickness = dvec3(-direction.y, direction.x, 0.0) * (wall.thickness / 2.0);
    [
        start - half_thickness,
        end - half_thickness,
        end + half_thickness,
        start + half_thickness,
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
