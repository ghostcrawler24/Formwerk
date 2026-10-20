//! Contract every [`GeometryEngine`] must fulfil (ADR 0003, ADR 0006): the tests of each
//! engine crate call [`assert_fulfilled_by`] with their engine, so another engine provably
//! delivers what OpenCascade delivers. `geometry` runs it with an engine without
//! OpenCascade.
//!
//! The contract tessellates a few [`Solid`]s, one per operation and kind of profile:
//! extrusions upwards and oblique, a profile with arcs, a profile running clockwise, a
//! union and a difference. It checks every display mesh: it carries the given entity ID,
//! every index points at a vertex, every normal has unit length, and its bounding box and
//! enclosed volume are the solid's. The expected values are worked out by hand for each
//! solid.

use crate::{DisplayMesh, GeometryEngine, Profile, Segment, Solid};

/// Allowed deviation of the `f32` vertices from a bounding box with plane faces only
/// (metres).
const COORDINATE_TOLERANCE: f64 = 1e-5;
/// Allowed relative deviation of the enclosed volume of a solid with plane faces only.
const VOLUME_TOLERANCE: f64 = 1e-5;
/// Allowed deviation of a normal's length from 1.
const NORMAL_TOLERANCE: f64 = 1e-5;

/// Largest distance between a curved face and the triangles that approximate it
/// (metres). An engine triangulates an arc at least this finely, so a mesh of a profile
/// with arcs may miss its bounding box and its volume by this much.
pub const CHORD_TOLERANCE: f64 = 0.001;

/// Tessellates every contract solid with the engine and panics with the first property a
/// mesh violates.
pub fn assert_fulfilled_by(engine: &dyn GeometryEngine) {
    for expected in contract_solids() {
        let entity_id = expected.entity_id;
        let mesh = engine
            .tessellate(&expected.solid, entity_id)
            .unwrap_or_else(|error| panic!("`{entity_id}` should become a display mesh: {error}"));
        assert_eq!(
            mesh.entity_id, entity_id,
            "the display mesh of `{entity_id}` should carry its entity ID"
        );
        assert_indices_in_range(&mesh);
        assert_unit_normals(&mesh);
        assert_bounding_box(&mesh, &expected);
        assert_volume(&mesh, &expected);
    }
}

/// A solid of the contract with the bounding box and volume of its display mesh and how
/// far the mesh may miss them.
struct ContractSolid {
    entity_id: &'static str,
    solid: Solid,
    min: [f64; 3],
    max: [f64; 3],
    coordinate_tolerance: f64,
    volume: f64,
    /// Allowed absolute deviation of the enclosed volume.
    volume_tolerance: f64,
}

impl ContractSolid {
    /// A solid with plane faces only: its mesh is exact up to `f32`.
    fn plane(
        entity_id: &'static str,
        solid: Solid,
        min: [f64; 3],
        max: [f64; 3],
        volume: f64,
    ) -> Self {
        Self {
            entity_id,
            solid,
            min,
            max,
            coordinate_tolerance: COORDINATE_TOLERANCE,
            volume,
            volume_tolerance: VOLUME_TOLERANCE * volume,
        }
    }
}

/// Extrusion of the polygon with the given corners at height `z` along `vector`.
fn prism(z: f64, corners: &[[f64; 2]], vector: [f64; 3]) -> Solid {
    Solid::Extrude {
        profile: Profile::polygon(z, corners),
        vector,
    }
}

/// Axis-parallel box from `min` to `max`, extruded upwards.
fn cuboid(min: [f64; 3], max: [f64; 3]) -> Solid {
    prism(
        min[2],
        &[
            [min[0], min[1]],
            [max[0], min[1]],
            [max[0], max[1]],
            [min[0], max[1]],
        ],
        [0.0, 0.0, max[2] - min[2]],
    )
}

fn contract_solids() -> Vec<ContractSolid> {
    // Half a ring around the origin: outer radius 2.12 m, inner 1.88 m, 2.8 m high, like a
    // 0.24 m wall bent by 180°. The outer arc passes its apex, the inner arc a point at
    // 60°, so the engine must work out the circle from three points.
    let (outer, inner, height) = (2.12, 1.88, 2.8);
    let inner_through = [
        inner * 60f64.to_radians().cos(),
        inner * 60f64.to_radians().sin(),
    ];
    let half_ring = Solid::Extrude {
        profile: Profile {
            z: 0.0,
            start: [outer, 0.0],
            segments: vec![
                Segment::Arc {
                    through: [0.0, outer],
                    end: [-outer, 0.0],
                },
                Segment::Line { end: [-inner, 0.0] },
                Segment::Arc {
                    through: inner_through,
                    end: [inner, 0.0],
                },
                Segment::Line { end: [outer, 0.0] },
            ],
        },
        vector: [0.0, 0.0, height],
    };
    let arc_lengths = std::f64::consts::PI * (outer + inner);

    vec![
        // Like wall-001 of the fixture projects.
        ContractSolid::plane(
            "extrude-upwards",
            prism(
                0.0,
                &[[0.0, -0.12], [4.0, -0.12], [4.0, 0.12], [0.0, 0.12]],
                [0.0, 0.0, 2.8],
            ),
            [0.0, -0.12, 0.0],
            [4.0, 0.12, 2.8],
            4.0 * 0.24 * 2.8,
        ),
        // 5 m × 0.2 m in direction (0.6, 0.8) at 0.5 m, its corners clockwise seen from
        // above.
        ContractSolid::plane(
            "extrude-clockwise-profile",
            prism(
                0.5,
                &[[1.08, 0.94], [0.92, 1.06], [3.92, 5.06], [4.08, 4.94]],
                [0.0, 0.0, 3.0],
            ),
            [0.92, 0.94, 0.5],
            [4.08, 5.06, 3.5],
            5.0 * 0.2 * 3.0,
        ),
        // Leaning 0.3 m towards +y over its height: a parallelepiped with the volume of
        // the upright wall.
        ContractSolid::plane(
            "extrude-oblique",
            prism(
                0.0,
                &[[0.0, -0.12], [4.0, -0.12], [4.0, 0.12], [0.0, 0.12]],
                [0.0, 0.3, 2.8],
            ),
            [0.0, -0.12, 0.0],
            [4.0, 0.42, 2.8],
            4.0 * 0.24 * 2.8,
        ),
        ContractSolid {
            entity_id: "extrude-arcs",
            solid: half_ring,
            min: [-outer, 0.0, 0.0],
            max: [outer, outer, height],
            coordinate_tolerance: CHORD_TOLERANCE + COORDINATE_TOLERANCE,
            volume: std::f64::consts::FRAC_PI_2 * (outer * outer - inner * inner) * height,
            volume_tolerance: CHORD_TOLERANCE * arc_lengths * height,
        },
        // Two boxes 1 m apart: 4 × 0.24 × 2.8 and 0.24 × 3 × 2.8.
        ContractSolid::plane(
            "union",
            Solid::Union(
                Box::new(cuboid([0.0, 0.0, 0.0], [4.0, 0.24, 2.8])),
                Box::new(cuboid([5.0, 0.0, 0.0], [5.24, 3.0, 2.8])),
            ),
            [0.0, 0.0, 0.0],
            [5.24, 3.0, 2.8],
            (4.0 * 0.24 + 0.24 * 3.0) * 2.8,
        ),
        // A 4 × 2 × 3 box with a 2 × 1 × 1 cavity inside: the outside stays, the volume
        // shrinks.
        ContractSolid::plane(
            "difference",
            Solid::Difference(
                Box::new(cuboid([0.0, 0.0, 0.0], [4.0, 2.0, 3.0])),
                Box::new(cuboid([1.0, 0.5, 1.0], [3.0, 1.5, 2.0])),
            ),
            [0.0, 0.0, 0.0],
            [4.0, 2.0, 3.0],
            4.0 * 2.0 * 3.0 - 2.0 * 1.0 * 1.0,
        ),
    ]
}

/// The sequences fit together, hold finite numbers, and every index points at a vertex.
fn assert_indices_in_range(mesh: &DisplayMesh) {
    let entity_id = &mesh.entity_id;
    assert_eq!(
        mesh.positions.len() % 3,
        0,
        "positions of `{entity_id}` should be x, y, z per vertex"
    );
    assert_eq!(
        mesh.normals.len(),
        mesh.positions.len(),
        "`{entity_id}` should have one normal per vertex"
    );
    assert!(
        !mesh.indices.is_empty() && mesh.indices.len() % 3 == 0,
        "indices of `{entity_id}` should form triangles"
    );
    assert!(
        mesh.positions
            .iter()
            .chain(&mesh.normals)
            .all(|value| value.is_finite()),
        "positions and normals of `{entity_id}` should be finite"
    );
    let vertex_count = mesh.positions.len() / 3;
    if let Some(index) = mesh
        .indices
        .iter()
        .find(|&&index| index as usize >= vertex_count)
    {
        panic!("index {index} of `{entity_id}` points beyond its {vertex_count} vertices");
    }
}

fn assert_unit_normals(mesh: &DisplayMesh) {
    for normal in vectors(&mesh.normals) {
        let length = dot(normal, normal).sqrt();
        assert!(
            (length - 1.0).abs() <= NORMAL_TOLERANCE,
            "normal {normal:?} of `{}` should have unit length, has {length}",
            mesh.entity_id
        );
    }
}

fn assert_bounding_box(mesh: &DisplayMesh, expected: &ContractSolid) {
    let (min, max) = vectors(&mesh.positions).fold(
        ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]),
        |(min, max), position| {
            (
                [0, 1, 2].map(|axis| min[axis].min(position[axis])),
                [0, 1, 2].map(|axis| max[axis].max(position[axis])),
            )
        },
    );
    let matches = |actual: [f64; 3], solid: [f64; 3]| {
        (0..3).all(|axis| (actual[axis] - solid[axis]).abs() <= expected.coordinate_tolerance)
    };
    assert!(
        matches(min, expected.min) && matches(max, expected.max),
        "bounding box of `{}` is {min:?}..{max:?}, the solid's is {:?}..{:?}",
        mesh.entity_id,
        expected.min,
        expected.max
    );
}

/// Enclosed volume from the triangles (divergence theorem), summed in `f64`. It is only
/// the solid's if the mesh is closed and its triangles face outwards.
fn assert_volume(mesh: &DisplayMesh, expected: &ContractSolid) {
    let positions: Vec<[f64; 3]> = vectors(&mesh.positions).collect();
    let volume: f64 = mesh
        .indices
        .chunks_exact(3)
        .map(|triangle| {
            let [a, b, c] = [0, 1, 2].map(|corner| positions[triangle[corner] as usize]);
            dot(a, cross(b, c)) / 6.0
        })
        .sum();
    assert!(
        (volume - expected.volume).abs() <= expected.volume_tolerance,
        "volume of `{}` is {volume}, the solid's is {}",
        mesh.entity_id,
        expected.volume
    );
}

/// Consecutive x, y, z as vectors in `f64`.
fn vectors(values: &[f32]) -> impl Iterator<Item = [f64; 3]> + '_ {
    values
        .chunks_exact(3)
        .map(|vector| [0, 1, 2].map(|axis| f64::from(vector[axis])))
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
