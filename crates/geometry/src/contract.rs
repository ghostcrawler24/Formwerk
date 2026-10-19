//! Contract every [`GeometryEngine`] must fulfil (ADR 0003): the tests of each engine
//! crate call [`assert_fulfilled_by`] with their engine, so another engine provably
//! delivers what OpenCascade delivers. `geometry` runs it with an engine without
//! OpenCascade.
//!
//! The contract builds a few straight walls and checks every display mesh: it carries the
//! wall's entity ID, every index points at a vertex, every normal has unit length, it lies
//! on the side of the axis the wall's Reference Side gives, and its bounding box and
//! enclosed volume are the wall's. The expected values are worked out by hand for each
//! wall.

use crate::{DisplayMesh, GeometryEngine, ReferenceSide, StraightWall};

/// Allowed deviation of the `f32` vertices from the wall's bounding box (metres).
const COORDINATE_TOLERANCE: f64 = 1e-5;
/// Allowed relative deviation of the enclosed volume from the wall's.
const VOLUME_TOLERANCE: f64 = 1e-5;
/// Allowed deviation of a normal's length from 1.
const NORMAL_TOLERANCE: f64 = 1e-5;

/// Builds the display mesh of every contract wall with the engine and panics with the
/// first property a mesh violates.
pub fn assert_fulfilled_by(engine: &dyn GeometryEngine) {
    for expected in contract_walls() {
        let entity_id = &expected.wall.entity_id;
        let mesh = engine
            .wall_mesh(&expected.wall)
            .unwrap_or_else(|error| panic!("`{entity_id}` should become a display mesh: {error}"));
        assert_eq!(
            &mesh.entity_id, entity_id,
            "the display mesh of `{entity_id}` should carry its entity ID"
        );
        assert_indices_in_range(&mesh);
        assert_unit_normals(&mesh);
        assert_side_of_axis(&mesh, &expected);
        assert_bounding_box(&mesh, &expected);
        assert_volume(&mesh, &expected);
    }
}

/// A wall of the contract with the bounding box and volume of its display mesh, and how
/// far its mesh reaches across the axis: the smallest and largest distance of a vertex
/// from the axis in plan, measured towards the left of the axis (seen from the start to
/// the end point), so negative to the right.
struct ContractWall {
    wall: StraightWall,
    min: [f64; 3],
    max: [f64; 3],
    across: [f64; 2],
    volume: f64,
}

/// Walls in different directions, thicknesses, heights and Reference Sides; two stand
/// above zero.
fn contract_walls() -> [ContractWall; 5] {
    [
        // Like wall-001 of the fixture projects.
        ContractWall {
            wall: StraightWall {
                entity_id: "wall-along-x".to_string(),
                axis_start: [0.0, 0.0, 0.0],
                axis_end: [4.0, 0.0, 0.0],
                thickness: 0.24,
                height: 2.8,
                reference_side: ReferenceSide::Center,
            },
            min: [0.0, -0.12, 0.0],
            max: [4.0, 0.12, 2.8],
            across: [-0.12, 0.12],
            volume: 4.0 * 0.24 * 2.8,
        },
        // 5 m long in direction (0.6, 0.8): the corners lie 0.1 m × (-0.8, 0.6) beside the
        // axis.
        ContractWall {
            wall: StraightWall {
                entity_id: "wall-oblique".to_string(),
                axis_start: [1.0, 1.0, 0.5],
                axis_end: [4.0, 5.0, 0.5],
                thickness: 0.2,
                height: 3.0,
                reference_side: ReferenceSide::Center,
            },
            min: [0.92, 0.94, 0.5],
            max: [4.08, 5.06, 3.5],
            across: [-0.1, 0.1],
            volume: 5.0 * 0.2 * 3.0,
        },
        ContractWall {
            wall: StraightWall {
                entity_id: "wall-against-y".to_string(),
                axis_start: [2.0, 5.0, 0.0],
                axis_end: [2.0, 1.0, 0.0],
                thickness: 0.3,
                height: 2.4,
                reference_side: ReferenceSide::Center,
            },
            min: [1.85, 1.0, 0.0],
            max: [2.15, 5.0, 2.4],
            across: [-0.15, 0.15],
            volume: 4.0 * 0.3 * 2.4,
        },
        // Axis on the left edge: the whole wall lies right of the axis, here below y = 0.
        ContractWall {
            wall: StraightWall {
                entity_id: "wall-left-reference".to_string(),
                axis_start: [0.0, 0.0, 0.0],
                axis_end: [4.0, 0.0, 0.0],
                thickness: 0.24,
                height: 2.8,
                reference_side: ReferenceSide::Left,
            },
            min: [0.0, -0.24, 0.0],
            max: [4.0, 0.0, 2.8],
            across: [-0.24, 0.0],
            volume: 4.0 * 0.24 * 2.8,
        },
        // Axis on the right edge: the whole wall lies left of the axis, its far corners
        // 0.2 m × (-0.8, 0.6) beside it.
        ContractWall {
            wall: StraightWall {
                entity_id: "wall-right-reference-oblique".to_string(),
                axis_start: [1.0, 1.0, 0.5],
                axis_end: [4.0, 5.0, 0.5],
                thickness: 0.2,
                height: 3.0,
                reference_side: ReferenceSide::Right,
            },
            min: [0.84, 1.0, 0.5],
            max: [4.0, 5.12, 3.5],
            across: [0.0, 0.2],
            volume: 5.0 * 0.2 * 3.0,
        },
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

/// Every vertex lies between the wall's long faces, and the faces lie where the Reference
/// Side puts them: right of the axis for `left`, left of it for `right`, symmetric for
/// `center`.
fn assert_side_of_axis(mesh: &DisplayMesh, expected: &ContractWall) {
    let [start_x, start_y, _] = expected.wall.axis_start;
    let [end_x, end_y, _] = expected.wall.axis_end;
    let length = (end_x - start_x).hypot(end_y - start_y);
    let left = [-(end_y - start_y) / length, (end_x - start_x) / length];
    let (nearest, farthest) = vectors(&mesh.positions)
        .map(|[x, y, _]| (x - start_x) * left[0] + (y - start_y) * left[1])
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(min, max), across| {
            (min.min(across), max.max(across))
        });
    let [right_face, left_face] = expected.across;
    assert!(
        (nearest - right_face).abs() <= COORDINATE_TOLERANCE
            && (farthest - left_face).abs() <= COORDINATE_TOLERANCE,
        "`{}` with Reference Side {:?} should reach from {right_face} to {left_face} across \
         its axis (positive to the left), reaches from {nearest} to {farthest}",
        mesh.entity_id,
        expected.wall.reference_side
    );
}

fn assert_bounding_box(mesh: &DisplayMesh, expected: &ContractWall) {
    let (min, max) = vectors(&mesh.positions).fold(
        ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]),
        |(min, max), position| {
            (
                [0, 1, 2].map(|axis| min[axis].min(position[axis])),
                [0, 1, 2].map(|axis| max[axis].max(position[axis])),
            )
        },
    );
    let matches = |actual: [f64; 3], wall: [f64; 3]| {
        (0..3).all(|axis| (actual[axis] - wall[axis]).abs() <= COORDINATE_TOLERANCE)
    };
    assert!(
        matches(min, expected.min) && matches(max, expected.max),
        "bounding box of `{}` is {min:?}..{max:?}, the wall's is {:?}..{:?}",
        mesh.entity_id,
        expected.min,
        expected.max
    );
}

/// Enclosed volume from the triangles (divergence theorem), summed in `f64`. It is only
/// the wall's if the mesh is closed and its triangles face outwards.
fn assert_volume(mesh: &DisplayMesh, expected: &ContractWall) {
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
        (volume - expected.volume).abs() <= VOLUME_TOLERANCE * expected.volume,
        "volume of `{}` is {volume}, the wall's is {}",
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
