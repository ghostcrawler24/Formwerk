//! [`GeometryEngine`] of the crate `geometry` implemented with OpenCascade through
//! opencascade-rs. Only this crate depends on OpenCascade (ADR 0003); whoever uses the
//! interface alone depends on `geometry` and does not build OpenCascade.
//!
//! Per solid: check → OpenCascade shape (extrusions of faces bounded by line and true
//! circular-arc edges, fused or cut, trimmed by subtracting a box in front of a plane, a
//! placed solid built with its points and directions moved into place) →
//! triangulation → conversion into flat sequences (ADR 0006), its triangles grouped by the
//! names of the solid's faces they lie on (ADR 0007, `names`). The model edges come from the
//! topology of the shape, as the chords the triangulation splits them into.
//! [`OpenCascadeEngine::tessellate_timed`] reports how long each of these steps took.
//!
//! opencascade-rs does not catch OpenCascade's C++ exceptions. An exception such as
//! `StdFail_NotDone` for an edge between two coincident profile corners passes through
//! the `noexcept` cxx shim into Rust, where the runtime aborts the process ("Rust cannot
//! catch foreign exceptions", exit code 0xC0000409 on Windows); `catch_unwind` does not
//! help. The engine therefore checks every operation of a solid before OpenCascade sees
//! it, against [`OpenCascadeEngine::MIN_DIMENSION`] and
//! [`OpenCascadeEngine::MAX_EXTENT`]: coordinates in range, segments long enough and arcs
//! not flat, the profile closed and not touching itself, the vector pointing upwards, a
//! trim's plane in range, with a normal, and leaving something of the solid.
//!
//! The Project Kernel reports an axis without length in plan, an inclined axis and a
//! height of zero as Validation Errors; only the minimum and maximum dimensions are the
//! engine's own (ADR 0004). The checks still cover every solid, because a project with
//! Validation Errors still opens and its walls still reach the engine.

mod check;
mod names;

use std::ops::{AddAssign, Div};
use std::time::{Duration, Instant};

use glam::DVec3;
use opencascade::mesh::{Mesh, Mesher};
use opencascade::primitives::{Edge, Face, Shape, Wire};

use geometry::contract::CREASE_ANGLE;
use geometry::{
    DisplayMesh, GeometryEngine, GeometryError, Placement, Plane, Profile, Segment, Solid,
};

/// [`GeometryEngine`] on OpenCascade 7.8 (opencascade-rs, feature `builtin`).
#[derive(Debug, Clone, Copy, Default)]
pub struct OpenCascadeEngine;

impl OpenCascadeEngine {
    /// Linear deflection of the triangulation in metres: the largest distance between a
    /// triangle and the surface it approximates, within the contract's
    /// [`CHORD_TOLERANCE`](geometry::contract::CHORD_TOLERANCE). opencascade-rs fixes the
    /// angular deflection at 0.5 rad (OpenCascade's default). Planar faces give as few
    /// triangles as their outline allows regardless.
    pub const LINEAR_DEFLECTION: f64 = 0.001;

    /// Smallest length of a profile segment, distance between two parts of a profile,
    /// distance of an arc's middle point from its chord and height of an extrusion vector
    /// in metres. OpenCascade merges points closer than `Precision::Confusion()`
    /// (1e-7 m); profile corners that close abort the process.
    pub const MIN_DIMENSION: f64 = 1e-6;

    /// Largest coordinate of a profile point, component of an extrusion vector and arc
    /// radius in metres, as an absolute value. Far beyond any building, far below the
    /// values OpenCascade treats as infinite (`Precision::Infinite()`, 2e100), and the
    /// `f32` display mesh stays finite.
    pub const MAX_EXTENT: f64 = 1e6;

    /// [`GeometryEngine::geometry_version`] of this engine: raise it with every change to the
    /// triangulation or to the edges of a display mesh.
    pub const GEOMETRY_VERSION: u32 = 1;

    /// Builds the display mesh of a solid like [`GeometryEngine::tessellate`] and reports
    /// how long each step took; for the measurement command (`examples/measure.rs`).
    pub fn tessellate_timed(
        &self,
        solid: &Solid,
        entity_id: &str,
    ) -> Result<(DisplayMesh, StepTimings), GeometryError> {
        let engine_error = |error: opencascade::Error| GeometryError::Engine {
            entity_id: entity_id.to_string(),
            message: error.to_string(),
        };

        let started = Instant::now();
        check::check_solid(solid).map_err(|defect| GeometryError::InvalidSolid {
            entity_id: entity_id.to_string(),
            defect,
        })?;
        let shape = build(solid, &UNPLACED);
        let solid_built = Instant::now();
        let mesher = Mesher::try_new(&shape, Self::LINEAR_DEFLECTION).map_err(engine_error)?;
        let triangulated = Instant::now();
        let edges = mesher
            .crease_edges(CREASE_ANGLE.to_radians())
            .map_err(engine_error)?;
        let mesh = mesher.mesh().map_err(engine_error)?;
        let display_mesh = display_mesh(entity_id, solid, &mesh, &edges)?;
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
    fn tessellate(&self, solid: &Solid, entity_id: &str) -> Result<DisplayMesh, GeometryError> {
        self.tessellate_timed(solid, entity_id)
            .map(|(mesh, _)| mesh)
    }

    fn geometry_version(&self) -> u32 {
        Self::GEOMETRY_VERSION
    }
}

/// Time [`OpenCascadeEngine::tessellate_timed`] spent on each step for one solid.
/// Dropping the OpenCascade shapes afterwards is not part of any step.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StepTimings {
    /// Checking the solid and building it as an OpenCascade shape.
    pub solid: Duration,
    /// OpenCascade's triangulation of the shape (`BRepMesh_IncrementalMesh`).
    pub triangulation: Duration,
    /// Reading the triangulation out of OpenCascade (opencascade-rs `Mesher::mesh`),
    /// converting it into the flat `f32`/`u32` sequences of the display mesh, grouping
    /// its triangles by name and reading the model edges.
    pub conversion: Duration,
}

impl StepTimings {
    /// Time of all steps together.
    pub fn total(&self) -> Duration {
        self.solid + self.triangulation + self.conversion
    }
}

/// Adds the timings of another solid step by step, e.g. to sum up many walls.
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

/// The placement of project coordinates in themselves.
pub(crate) const UNPLACED: Placement = Placement {
    origin: [0.0; 3],
    x_axis: [1.0, 0.0, 0.0],
    y_axis: [0.0, 1.0, 0.0],
};

/// The OpenCascade shape of a solid that passed [`check::check_solid`], its coordinates in
/// `placement`.
fn build(solid: &Solid, placement: &Placement) -> Shape {
    match solid {
        Solid::Extrude {
            profile, vector, ..
        } => Face::from_wire(&wire(profile, placement))
            .extrude(DVec3::from(placement.vector(*vector)))
            .into(),
        Solid::Union(first, second) => build(first, placement)
            .union(&build(second, placement))
            .into(),
        Solid::Difference(kept, subtracted) => build(kept, placement)
            .subtract(&build(subtracted, placement))
            .into(),
        Solid::Trim { solid, plane, .. } => {
            let shape = build(solid, placement);
            let plane = Plane {
                point: placement.point(plane.point),
                normal: placement.vector(plane.normal),
            };
            let reach = |direction: DVec3| {
                let local = DVec3::from(placement.local_vector(direction.to_array()));
                check::reach(solid, local) + DVec3::from(placement.origin).dot(direction)
            };
            match front(&reach, &plane) {
                Some(front) => shape.subtract(&front).into(),
                None => shape,
            }
        }
        Solid::Placed {
            solid,
            placement: inner,
        } => build(solid, &placement.then(inner)),
    }
}

/// The part of space in front of `plane` that a trimmed solid reaches into, as a box to
/// subtract: one face on the plane, large enough to cover the solid, extruded along the
/// normal beyond it. `reach` gives how far the solid reaches in a direction
/// ([`check::reach`]). `None` if the solid reaches less than
/// [`OpenCascadeEngine::MIN_DIMENSION`] in front of the plane: then the trim keeps all of
/// it. Expects a solid and plane that passed [`check::check_solid`].
fn front(reach: &dyn Fn(DVec3) -> f64, plane: &Plane) -> Option<Shape> {
    let normal = DVec3::from(plane.normal).normalize();
    let point = DVec3::from(plane.point);
    if reach(normal) - point.dot(normal) < OpenCascadeEngine::MIN_DIMENSION {
        return None;
    }
    // Bounding box of the solid; where the plane cuts the solid, the foot of the box's
    // centre on the plane lies within the box, so a square of the box's diagonal plus a
    // margin around it covers everything of the solid on the plane and in front of it.
    let max = DVec3::from_array([DVec3::X, DVec3::Y, DVec3::Z].map(reach));
    let min = DVec3::from_array([DVec3::X, DVec3::Y, DVec3::Z].map(|axis| -reach(-axis)));
    let centre = (min + max) / 2.0;
    let foot = centre - normal * (centre - point).dot(normal);
    let size = min.distance(max) + 1.0;
    // Counter-clockwise seen from the front, so the face's normal is the plane's and the
    // extrusion faces outwards.
    let u = normal.any_orthonormal_vector() * size;
    let v = normal.cross(u);
    let corners = [foot - u - v, foot + u - v, foot + u + v, foot - u + v];
    let edges: Vec<Edge> = (0..4)
        .map(|index| Edge::segment(corners[index], corners[(index + 1) % 4]))
        .collect();
    Some(
        Face::from_wire(&Wire::from_edges(&edges))
            .extrude(normal * size)
            .into(),
    )
}

/// The profile as a wire of line and true circular-arc edges, its coordinates in
/// `placement`, always counter-clockwise seen from above in them, so the face's normal points
/// along their z axis and the extrusion faces outwards.
fn wire(profile: &Profile, placement: &Placement) -> Wire {
    let counter_clockwise;
    let profile = if profile.area() < 0.0 {
        counter_clockwise = profile.reversed();
        &counter_clockwise
    } else {
        profile
    };
    let at_height = |[x, y]: [f64; 2]| DVec3::from(placement.point([x, y, profile.z]));
    let edges: Vec<Edge> = profile
        .edges()
        .map(|(from, segment)| match segment {
            Segment::Line { end } => Edge::segment(at_height(from), at_height(end)),
            Segment::Arc { through, end } => {
                Edge::arc(at_height(from), at_height(through), at_height(end))
            }
        })
        .collect();
    Wire::from_edges(&edges)
}

/// Converts the OpenCascade mesh of `solid` into flat `f32`/`u32` sequences, the triangles
/// grouped by the names of the solid's faces, with the model edges `edges` (two ends per
/// segment).
///
/// Normals come from the triangle winding instead of `Mesh::normals`: opencascade-rs
/// reports the surface normal without the face orientation, so it points inwards on
/// reversed faces. Each vertex gets the area-weighted mean of its triangles' normals:
/// exact on planar faces, whose vertices are their own, and smooth on curved ones.
fn display_mesh(
    entity_id: &str,
    solid: &Solid,
    mesh: &Mesh,
    edges: &[[DVec3; 2]],
) -> Result<DisplayMesh, GeometryError> {
    let engine_error = |message: &str| GeometryError::Engine {
        entity_id: entity_id.to_string(),
        message: message.to_string(),
    };
    if mesh.indices.is_empty() {
        return Err(engine_error("the solid is empty"));
    }
    let mut normals = vec![DVec3::ZERO; mesh.vertices.len()];
    for triangle in mesh.indices.chunks_exact(3) {
        let [a, b, c] = [triangle[0], triangle[1], triangle[2]].map(|index| mesh.vertices[index]);
        let weighted_normal = (b - a).cross(c - a);
        for &index in triangle {
            normals[index] += weighted_normal;
        }
    }
    let normals: Vec<DVec3> = normals
        .into_iter()
        .map(|normal| normal.normalize_or_zero())
        .collect();
    let indices = mesh
        .indices
        .iter()
        .map(|&index| u32::try_from(index))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| engine_error("mesh has more vertices than 32-bit indices can address"))?;
    let (indices, groups) = names::grouped(solid, &mesh.vertices, &indices);
    Ok(DisplayMesh {
        entity_id: entity_id.to_string(),
        positions: flatten(&mesh.vertices),
        normals: flatten(&normals),
        indices,
        groups,
        edges: flatten(edges.as_flattened()),
    })
}

fn flatten(vectors: &[DVec3]) -> Vec<f32> {
    vectors
        .iter()
        .flat_map(|vector| vector.as_vec3().to_array())
        .collect()
}
