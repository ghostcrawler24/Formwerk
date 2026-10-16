//! Seam "geometry crate with fixture project" (ADR 0001): load a project through the
//! Project Kernel, build display meshes and check them against what the kernel derives
//! for the same walls. Expected values come from `derive_project_outputs`. An invalid
//! wall yields an error value for that wall only, and the test process keeps running.
//! The three.js `BufferGeometry` JSON of a display mesh keeps its vertices and triangles.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use geometry::{DisplayMesh, GeometryError, OpenCascadeEngine, WallDimension, wall_meshes};
use project_kernel::{DerivedProjectOutputs, derive_project_outputs, load_project};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// Allowed deviation of the `f32` vertices from the kernel's bounding box (metres).
const COORDINATE_TOLERANCE: f64 = 1e-5;
/// Allowed relative deviation of the mesh volume from the kernel's `volume` quantity.
const VOLUME_TOLERANCE: f64 = 1e-5;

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
    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/wall-oblique/object.json",
        r#"{"id":"wall-oblique","recordSchemaVersion":1,"type":"wall","role":"block","placement":{"coordinateFrame":"project","axis":[[1.0,1.0,0.5],[4.0,5.0,0.5]]},"parameters":{"height":3.0,"thickness":0.2}}"#,
    );
    let snapshot = load_project(fixture.path()).expect("test project should load");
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
fn wall_without_thickness_reports_an_error_and_other_walls_still_mesh() {
    let meshes = meshes_with_wall("wall-flat", [[0.0, 3.0, 0.0], [4.0, 3.0, 0.0]], 2.8, 0.0);

    assert_only_wall_fails(&meshes, "wall-flat", WallDimension::Thickness);
}

#[test]
fn wall_axis_without_length_reports_an_error_and_other_walls_still_mesh() {
    let meshes = meshes_with_wall("wall-point", [[1.0, 3.0, 0.0], [1.0, 3.0, 0.0]], 2.8, 0.24);

    assert_only_wall_fails(&meshes, "wall-point", WallDimension::Axis);
}

#[test]
fn wall_without_height_reports_an_error_and_other_walls_still_mesh() {
    let meshes = meshes_with_wall("wall-low", [[0.0, 3.0, 0.0], [4.0, 3.0, 0.0]], 0.0, 0.24);

    assert_only_wall_fails(&meshes, "wall-low", WallDimension::Height);
}

#[test]
fn wall_with_almost_vertical_axis_reports_an_error_and_other_walls_still_mesh() {
    // Like the kernel's bounding box, the footprint's width shrinks with the axis' slope:
    // here 0.24 m * 2e-6 m / 10 m.
    let meshes = meshes_with_wall(
        "wall-steep",
        [[0.0, 3.0, 0.0], [2e-6, 3.0, 10.0]],
        2.8,
        0.24,
    );

    assert_only_wall_fails(&meshes, "wall-steep", WallDimension::Axis);
}

#[test]
fn wall_beyond_any_building_reports_an_error_and_other_walls_still_mesh() {
    for (axis_end_x, height, thickness, dimension) in [
        (1e101, 2.8, 0.24, WallDimension::Axis),
        (4.0, 2.8, 1e101, WallDimension::Thickness),
        (4.0, 1e101, 0.24, WallDimension::Height),
    ] {
        let meshes = meshes_with_wall(
            "wall-huge",
            [[0.0, 3.0, 0.0], [axis_end_x, 3.0, 0.0]],
            height,
            thickness,
        );

        assert_only_wall_fails(&meshes, "wall-huge", dimension);
    }
}

/// Display meshes of a test project with wall-001 and one more wall.
fn meshes_with_wall(
    entity_id: &str,
    axis: [[f64; 3]; 2],
    height: f64,
    thickness: f64,
) -> Vec<Result<DisplayMesh, GeometryError>> {
    let fixture = ProjectFixture::new();
    let record = json!({
        "id": entity_id,
        "recordSchemaVersion": 1,
        "type": "wall",
        "role": "block",
        "placement": { "coordinateFrame": "project", "axis": axis },
        "parameters": { "height": height, "thickness": thickness },
    });
    fixture.write(
        &format!("objects/{entity_id}/object.json"),
        record.to_string(),
    );
    let snapshot = load_project(fixture.path()).expect("test project should load");

    wall_meshes(&OpenCascadeEngine, &snapshot)
}

/// Only the given wall fails, with an error value that names it and the invalid
/// dimension; wall-001 still becomes a display mesh. Reaching these checks also shows
/// that the process survived the invalid wall.
fn assert_only_wall_fails(
    meshes: &[Result<DisplayMesh, GeometryError>],
    entity_id: &str,
    dimension: WallDimension,
) {
    assert_eq!(meshes.len(), 2, "wall-001 and {entity_id} should be read");
    assert_valid_buffers(mesh_for(meshes, "wall-001"));
    let errors: Vec<_> = meshes
        .iter()
        .filter_map(|mesh| mesh.as_ref().err())
        .collect();
    assert_eq!(
        errors,
        [&GeometryError::InvalidWall {
            entity_id: entity_id.to_string(),
            dimension,
        }]
    );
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
/// component.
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
            mesh_corner
                .iter()
                .zip(kernel_corner)
                .all(|(mesh, kernel)| (mesh - kernel).abs() <= COORDINATE_TOLERANCE),
            "mesh bounds {min:?}..{max:?} should match kernel bounds {:?}..{:?}",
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
    for triangle in mesh.indices.chunks_exact(3) {
        for (from, to) in [
            (triangle[0], triangle[1]),
            (triangle[1], triangle[2]),
            (triangle[2], triangle[0]),
        ] {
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

    for triangle in mesh.indices.chunks_exact(3) {
        let [a, b, c] = [triangle[0], triangle[1], triangle[2]].map(|index| position(mesh, index));
        let winding_normal = cross(sub(b, a), sub(c, a));
        for &index in triangle {
            let normal = normal(mesh, index);
            assert!(
                (dot(normal, normal).sqrt() - 1.0).abs() <= 1e-5,
                "normal {normal:?} should have unit length"
            );
            assert!(
                dot(normal, winding_normal) > 0.0,
                "normal {normal:?} should face like the triangle winding {winding_normal:?}"
            );
        }
    }
}

fn mesh_bounds(mesh: &DisplayMesh) -> ([f64; 3], [f64; 3]) {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for vertex in mesh.positions.chunks_exact(3) {
        for ((low, high), &value) in min.iter_mut().zip(&mut max).zip(vertex) {
            *low = low.min(f64::from(value));
            *high = high.max(f64::from(value));
        }
    }
    (min, max)
}

/// Enclosed volume from the triangles (divergence theorem), summed in `f64`.
fn signed_volume(mesh: &DisplayMesh) -> f64 {
    mesh.indices
        .chunks_exact(3)
        .map(|triangle| {
            let [a, b, c] =
                [triangle[0], triangle[1], triangle[2]].map(|index| position(mesh, index));
            dot(a, cross(b, c)) / 6.0
        })
        .sum()
}

fn position(mesh: &DisplayMesh, index: u32) -> [f64; 3] {
    vector_at(&mesh.positions, index)
}

fn normal(mesh: &DisplayMesh, index: u32) -> [f64; 3] {
    vector_at(&mesh.normals, index)
}

fn vector_at(values: &[f32], index: u32) -> [f64; 3] {
    let start = index as usize * 3;
    [0, 1, 2].map(|axis| f64::from(values[start + axis]))
}

/// Key that matches equal positions across the per-face vertices; `+ 0.0` turns -0.0
/// into 0.0.
fn position_key(mesh: &DisplayMesh, index: u32) -> [u32; 3] {
    let start = index as usize * 3;
    [0, 1, 2].map(|axis| (mesh.positions[start + axis] + 0.0).to_bits())
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn json_array_len(json: &Value) -> usize {
    json.as_array().map_or(0, Vec::len)
}

fn fixture_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name)
}
