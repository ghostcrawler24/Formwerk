//! Seam G of ADR 0001: `geometry-occt` with fixture project, for the checks before
//! OpenCascade (ADR 0002). Load a project through the Project Kernel, build display
//! meshes with `OpenCascadeEngine` from the kernel's typed wall parameters (ADR 0004) and
//! check them against what the kernel derives for the same walls. Expected values come
//! from `derive_project_outputs`. A wall the engine cannot build yields an error value for
//! that wall only, and the test process keeps running. The three.js `BufferGeometry` JSON
//! of a display mesh keeps its vertices and triangles. `OpenCascadeEngine` also runs the
//! contract of every engine from `geometry`; it lives in this test program because every
//! test program here links OpenCascade.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use geometry::{
    DisplayMesh, GeometryError, ReferenceSide, StraightWall, WallDimension, contract, wall_meshes,
};
use geometry_occt::OpenCascadeEngine;
use glam::{DVec3, Vec3};
use project_kernel::{
    DerivedProjectOutputs, ProjectSnapshot, derive_project_outputs, derive_wall_parameters,
    load_project,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// Allowed deviation of the `f32` vertices from the kernel's bounding box (metres).
const COORDINATE_TOLERANCE: f64 = 1e-5;
/// Allowed relative deviation of the mesh volume from the kernel's `volume` quantity.
const VOLUME_TOLERANCE: f64 = 1e-5;

#[test]
fn open_cascade_engine_fulfils_the_contract_of_every_engine() {
    contract::assert_fulfilled_by(&OpenCascadeEngine);
}

#[test]
fn minimal_valid_project_yields_one_display_mesh_for_wall_001() {
    let snapshot =
        load_project(fixture_path("minimal-valid-project")).expect("fixture should load");

    let meshes = wall_meshes(&OpenCascadeEngine, &snapshot);

    assert_eq!(meshes.len(), 1);
    let mesh = meshes[0]
        .as_ref()
        .expect("wall-001 should become a display mesh");
    assert_eq!(mesh.entity_id, "wall-001");
    assert_valid_buffers(mesh);
}

#[test]
fn wall_001_matches_kernel_bounds_and_volume() {
    let snapshot =
        load_project(fixture_path("minimal-valid-project")).expect("fixture should load");
    let outputs = derive_project_outputs(&snapshot);

    let meshes = wall_meshes(&OpenCascadeEngine, &snapshot);

    assert_matches_kernel(mesh_for(&meshes, "wall-001"), &outputs);
}

#[test]
fn wall_001_is_closed_and_faces_outward() {
    let snapshot =
        load_project(fixture_path("minimal-valid-project")).expect("fixture should load");

    let meshes = wall_meshes(&OpenCascadeEngine, &snapshot);

    assert_closed_and_outward(mesh_for(&meshes, "wall-001"));
}

#[test]
fn wall_001_converts_to_buffer_geometry_json_with_the_same_vertices_and_triangles() {
    let snapshot =
        load_project(fixture_path("minimal-valid-project")).expect("fixture should load");
    let meshes = wall_meshes(&OpenCascadeEngine, &snapshot);
    let mesh = mesh_for(&meshes, "wall-001");

    let json = mesh.to_buffer_geometry_json();

    assert_eq!(json["metadata"]["type"], "BufferGeometry");
    let vertex_count = mesh.positions.len() / 3;
    for name in ["position", "normal"] {
        let attribute = &json["data"]["attributes"][name];
        assert_eq!(attribute["type"], "Float32Array", "{name}");
        assert_eq!(attribute["itemSize"], 3, "{name}");
        assert_eq!(
            json_array_len(&attribute["array"]),
            3 * vertex_count,
            "{name} should hold one item per mesh vertex"
        );
    }
    let index = &json["data"]["index"];
    assert_eq!(index["type"], "Uint32Array");
    assert_eq!(
        json_array_len(&index["array"]) / 3,
        mesh.indices.len() / 3,
        "index should hold the mesh's triangles"
    );
}

#[test]
fn oblique_wall_matches_kernel_bounds_and_volume() {
    let wall = StraightWall {
        entity_id: "wall-oblique".to_string(),
        axis_start: [1.0, 1.0, 0.5],
        axis_end: [4.0, 5.0, 0.5],
        thickness: 0.2,
        height: 3.0,
        reference_side: ReferenceSide::Center,
    };
    let snapshot = snapshot_with_wall(&wall);
    let outputs = derive_project_outputs(&snapshot);

    let meshes = wall_meshes(&OpenCascadeEngine, &snapshot);

    assert_eq!(
        meshes.len(),
        2,
        "wall-001 and wall-oblique should be meshed"
    );
    let mesh = mesh_for(&meshes, "wall-oblique");
    assert_valid_buffers(mesh);
    assert_matches_kernel(mesh, &outputs);
    assert_closed_and_outward(mesh);
}

#[test]
fn walls_beside_their_axis_match_kernel_bounds_and_volume() {
    for reference_side in [ReferenceSide::Left, ReferenceSide::Right] {
        let wall = StraightWall {
            entity_id: "wall-beside-axis".to_string(),
            axis_start: [1.0, 1.0, 0.5],
            axis_end: [4.0, 5.0, 0.5],
            thickness: 0.2,
            height: 3.0,
            reference_side,
        };
        let snapshot = snapshot_with_wall(&wall);
        let outputs = derive_project_outputs(&snapshot);

        let meshes = wall_meshes(&OpenCascadeEngine, &snapshot);

        let mesh = mesh_for(&meshes, "wall-beside-axis");
        assert_valid_buffers(mesh);
        assert_matches_kernel(mesh, &outputs);
        assert_closed_and_outward(mesh);
    }
}

#[test]
fn wall_without_thickness_reports_an_error_and_other_walls_still_mesh() {
    let wall = StraightWall {
        thickness: 0.0,
        ..second_wall("wall-flat")
    };

    let meshes = meshes_with_wall(&wall);

    assert_only_wall_fails(&meshes, &wall, WallDimension::Thickness);
}

#[test]
fn wall_axis_without_length_reports_an_error_and_other_walls_still_mesh() {
    let wall = StraightWall {
        axis_end: [0.0, 3.0, 0.0],
        ..second_wall("wall-point")
    };

    let meshes = meshes_with_wall(&wall);

    assert_only_wall_fails(&meshes, &wall, WallDimension::Axis);
}

#[test]
fn wall_without_height_reports_an_error_and_other_walls_still_mesh() {
    let wall = StraightWall {
        height: 0.0,
        ..second_wall("wall-low")
    };

    let meshes = meshes_with_wall(&wall);

    assert_only_wall_fails(&meshes, &wall, WallDimension::Height);
}

#[test]
fn wall_with_inclined_axis_reports_an_error_and_other_walls_still_mesh() {
    // P1 builds horizontal axes only. For an inclined axis the kernel derives the volume
    // length × thickness × height, a footprint extruded upwards would hold cos²θ of it.
    for axis_end in [
        // Rises 3 m over 4 m: cos²θ = 64 %.
        [4.0, 3.0, 3.0],
        // Almost vertical: 2e-6 m in plan over 10 m.
        [2e-6, 3.0, 10.0],
        // The smallest difference in height that counts.
        [4.0, 3.0, OpenCascadeEngine::MIN_DIMENSION],
    ] {
        let wall = StraightWall {
            axis_end,
            ..second_wall("wall-inclined")
        };

        let meshes = meshes_with_wall(&wall);

        assert_only_wall_fails(&meshes, &wall, WallDimension::Axis);
    }
}

#[test]
fn wall_beyond_any_building_reports_an_error_and_other_walls_still_mesh() {
    for (wall, dimension) in [
        (
            StraightWall {
                axis_end: [1e101, 3.0, 0.0],
                ..second_wall("wall-huge")
            },
            WallDimension::Axis,
        ),
        (
            StraightWall {
                thickness: 1e101,
                ..second_wall("wall-huge")
            },
            WallDimension::Thickness,
        ),
        (
            StraightWall {
                height: 1e101,
                ..second_wall("wall-huge")
            },
            WallDimension::Height,
        ),
    ] {
        let meshes = meshes_with_wall(&wall);

        assert_only_wall_fails(&meshes, &wall, dimension);
    }
}

/// A valid wall 3 m beside wall-001 with the same length, thickness and height; tests
/// change single values.
fn second_wall(entity_id: &str) -> StraightWall {
    StraightWall {
        entity_id: entity_id.to_string(),
        axis_start: [0.0, 3.0, 0.0],
        axis_end: [4.0, 3.0, 0.0],
        thickness: 0.24,
        height: 2.8,
        reference_side: ReferenceSide::Center,
    }
}

/// Project Record of a straight wall with the wall's values.
fn wall_record(wall: &StraightWall) -> Value {
    json!({
        "id": wall.entity_id,
        "recordSchemaVersion": 1,
        "type": "wall",
        "role": "block",
        "references": { "baseStorey": "storey-ground" },
        "placement": {
            "coordinateFrame": "project",
            "axis": [wall.axis_start, wall.axis_end],
        },
        "parameters": {
            "height": wall.height,
            "thickness": wall.thickness,
            "referenceSide": match wall.reference_side {
                ReferenceSide::Left => "left",
                ReferenceSide::Right => "right",
                ReferenceSide::Center => "center",
            },
        },
    })
}

/// Snapshot of a test project with wall-001 and the given wall. The kernel offers the
/// wall as typed wall parameters with exactly its values, so it reaches the engine as
/// given.
fn snapshot_with_wall(wall: &StraightWall) -> ProjectSnapshot {
    let fixture = ProjectFixture::new();
    fixture.write(
        &format!("objects/{}/object.json", wall.entity_id),
        wall_record(wall).to_string(),
    );
    let snapshot = load_project(fixture.path()).expect("test project should load");
    let typed_walls: Vec<StraightWall> = derive_wall_parameters(&snapshot)
        .iter()
        .map(StraightWall::from)
        .collect();
    assert!(
        typed_walls.contains(wall),
        "the kernel should offer {} with the given values, offers {typed_walls:?}",
        wall.entity_id
    );
    snapshot
}

/// Display meshes of a test project with wall-001 and the given wall.
fn meshes_with_wall(wall: &StraightWall) -> Vec<Result<DisplayMesh, GeometryError>> {
    wall_meshes(&OpenCascadeEngine, &snapshot_with_wall(wall))
}

/// Only the given wall fails, as invalid in the given dimension.
fn assert_only_wall_fails(
    meshes: &[Result<DisplayMesh, GeometryError>],
    wall: &StraightWall,
    dimension: WallDimension,
) {
    assert_only_error(
        meshes,
        &GeometryError::InvalidWall {
            entity_id: wall.entity_id.clone(),
            dimension,
        },
    );
}

/// The expected error is the only one, and wall-001 still becomes a display mesh.
/// Reaching these checks also shows that the process survived the failing wall.
fn assert_only_error(meshes: &[Result<DisplayMesh, GeometryError>], expected: &GeometryError) {
    assert_eq!(meshes.len(), 2, "wall-001 and one more wall should be read");
    assert_valid_buffers(mesh_for(meshes, "wall-001"));
    let errors: Vec<_> = meshes
        .iter()
        .filter_map(|mesh| mesh.as_ref().err())
        .collect();
    assert_eq!(errors, [expected]);
}

fn mesh_for<'a>(
    meshes: &'a [Result<DisplayMesh, GeometryError>],
    entity_id: &str,
) -> &'a DisplayMesh {
    meshes
        .iter()
        .flatten()
        .find(|mesh| mesh.entity_id == entity_id)
        .unwrap_or_else(|| panic!("{entity_id} should become a display mesh"))
}

/// The sequences fit together and every index points at a vertex.
fn assert_valid_buffers(mesh: &DisplayMesh) {
    assert!(!mesh.indices.is_empty(), "mesh should have triangles");
    assert_eq!(mesh.positions.len() % 3, 0);
    assert_eq!(mesh.normals.len(), mesh.positions.len());
    assert_eq!(mesh.indices.len() % 3, 0);
    let vertex_count = mesh.positions.len() / 3;
    assert!(
        mesh.indices
            .iter()
            .all(|&index| (index as usize) < vertex_count),
        "every index should point at a vertex"
    );
    assert!(
        mesh.positions
            .iter()
            .chain(&mesh.normals)
            .all(|value| value.is_finite()),
        "positions and normals should be finite"
    );
}

/// Bounding box and volume of the mesh match what the kernel derives for the same
/// 3D Object.
fn assert_matches_kernel(mesh: &DisplayMesh, outputs: &DerivedProjectOutputs) {
    let kernel_bounds = outputs
        .bounding_geometry()
        .iter()
        .find(|geometry| geometry.entity_id() == mesh.entity_id)
        .expect("kernel should derive the wall's bounding box")
        .bounding_box();
    let (min, max) = mesh_bounds(mesh);
    for (mesh_corner, kernel_corner) in [(min, kernel_bounds.min()), (max, kernel_bounds.max())] {
        assert!(
            (mesh_corner - DVec3::from(*kernel_corner))
                .abs()
                .max_element()
                <= COORDINATE_TOLERANCE,
            "mesh bounds {min}..{max} should match kernel bounds {:?}..{:?}",
            kernel_bounds.min(),
            kernel_bounds.max()
        );
    }

    let kernel_volume = outputs
        .quantity_summaries()
        .iter()
        .find(|summary| summary.entity_id() == mesh.entity_id)
        .and_then(|summary| summary.quantity("volume"))
        .expect("kernel should derive the wall's volume");
    let volume = signed_volume(mesh);
    assert!(
        (volume - kernel_volume).abs() <= VOLUME_TOLERANCE * kernel_volume,
        "mesh volume {volume} should match kernel volume {kernel_volume}"
    );
}

/// Closed: by position, every edge belongs to exactly two triangles that run along it
/// in opposite directions. Outward: the volume is positive, and every vertex normal
/// points to the side the triangle's corner order faces.
fn assert_closed_and_outward(mesh: &DisplayMesh) {
    let mut directed_edges = HashMap::new();
    for [a, b, c] in triangles(mesh) {
        for (from, to) in [(a, b), (b, c), (c, a)] {
            *directed_edges
                .entry((position_key(mesh, from), position_key(mesh, to)))
                .or_insert(0) += 1;
        }
    }
    for (&(from, to), &count) in &directed_edges {
        assert_eq!(count, 1, "edge {from:?}->{to:?} should run once");
        assert_eq!(
            directed_edges.get(&(to, from)),
            Some(&1),
            "edge {from:?}->{to:?} should be shared with exactly one opposite triangle"
        );
    }

    assert!(signed_volume(mesh) > 0.0, "mesh should face outward");

    for triangle in triangles(mesh) {
        let [a, b, c] = triangle.map(|index| position(mesh, index));
        let winding_normal = (b - a).cross(c - a);
        for index in triangle {
            let normal = normal(mesh, index);
            assert!(
                (normal.length() - 1.0).abs() <= 1e-5,
                "normal {normal} should have unit length"
            );
            assert!(
                normal.dot(winding_normal) > 0.0,
                "normal {normal} should face like the triangle winding {winding_normal}"
            );
        }
    }
}

fn mesh_bounds(mesh: &DisplayMesh) -> (DVec3, DVec3) {
    mesh.positions.chunks_exact(3).fold(
        (DVec3::INFINITY, DVec3::NEG_INFINITY),
        |(min, max), position| {
            let position = Vec3::from_slice(position).as_dvec3();
            (min.min(position), max.max(position))
        },
    )
}

/// Enclosed volume from the triangles (divergence theorem), summed in `f64`.
fn signed_volume(mesh: &DisplayMesh) -> f64 {
    triangles(mesh)
        .map(|triangle| {
            let [a, b, c] = triangle.map(|index| position(mesh, index));
            a.dot(b.cross(c)) / 6.0
        })
        .sum()
}

/// Corner indices of every triangle.
fn triangles(mesh: &DisplayMesh) -> impl Iterator<Item = [u32; 3]> {
    mesh.indices
        .chunks_exact(3)
        .map(|triangle| [triangle[0], triangle[1], triangle[2]])
}

fn position(mesh: &DisplayMesh, index: u32) -> DVec3 {
    vector_at(&mesh.positions, index)
}

fn normal(mesh: &DisplayMesh, index: u32) -> DVec3 {
    vector_at(&mesh.normals, index)
}

fn vector_at(values: &[f32], index: u32) -> DVec3 {
    let start = index as usize * 3;
    Vec3::from_slice(&values[start..start + 3]).as_dvec3()
}

/// Key that matches equal positions across the per-face vertices; `+ 0.0` turns -0.0
/// into 0.0.
fn position_key(mesh: &DisplayMesh, index: u32) -> [u32; 3] {
    let start = index as usize * 3;
    [0, 1, 2].map(|axis| (mesh.positions[start + axis] + 0.0).to_bits())
}

fn json_array_len(json: &Value) -> usize {
    json.as_array().map_or(0, Vec::len)
}

fn fixture_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name)
}
