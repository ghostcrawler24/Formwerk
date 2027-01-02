//! Seam G of ADR 0001: `geometry-occt` with fixture project, for the checks before
//! OpenCascade (ADR 0002), one per operation of a solid (ADR 0006), the trim among them. Load a project through the Project Kernel, build display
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
    DisplayMesh, DoorBody, FaceNames, GeometryEngine, GeometryError, LayerKind, OpeningPocket,
    Placement, Plane, Profile, Reveal, SLOPE_DIVIDER, Segment, Solid, SolidDefect, StairBody,
    WallBody, WallOpening, WindowBody, contract, slab_meshes, wall_meshes,
};
use geometry_occt::OpenCascadeEngine;
use glam::{DVec3, Vec3};
use project_kernel::{
    DerivedModel, DerivedProjectOutputs, OpeningShape, ProjectSnapshot, ShapeOutline, WallSide,
    derive_opening_parameters, derive_project_outputs, derive_stair_parameters,
    derive_wall_parameters, load_project,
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

    let meshes = wall_meshes(&OpenCascadeEngine, &DerivedModel::of(&snapshot));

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

    let meshes = wall_meshes(&OpenCascadeEngine, &DerivedModel::of(&snapshot));

    assert_matches_kernel(mesh_for(&meshes, "wall-001"), &outputs);
}

#[test]
fn a_slab_becomes_its_outline_times_its_thickness_with_named_faces() {
    // #303: an L of 10 m², 0.25 m thick, its top on the ground Storey.
    let fixture = ProjectFixture::empty_project();
    fixture.write(
        "objects/slab-001/object.json",
        r#"{"id":"slab-001","recordSchemaVersion":1,"type":"slab","role":"block","layerRef":"layer-001","references":{"baseStorey":"storey-ground"},"placement":{"coordinateFrame":"project","outline":[{"point":[0.0,0.0],"bulge":0.0},{"point":[4.0,0.0],"bulge":0.0},{"point":[4.0,2.0],"bulge":0.0},{"point":[2.0,2.0],"bulge":0.0},{"point":[2.0,3.0],"bulge":0.0},{"point":[0.0,3.0],"bulge":0.0}]},"parameters":{"thickness":0.25}}"#,
    );
    let snapshot = load_project(fixture.path()).expect("fixture should load");
    let outputs = derive_project_outputs(&snapshot);

    let meshes = slab_meshes(&OpenCascadeEngine, &DerivedModel::of(&snapshot));

    assert_eq!(meshes.len(), 1);
    let mesh = mesh_for(&meshes, "slab-001");
    assert_matches_kernel(mesh, &outputs);
    assert_closed_and_outward(mesh);
    let mut names: Vec<&str> = mesh
        .groups
        .iter()
        .map(|group| group.name.as_str())
        .collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "bottom", "edge-1", "edge-2", "edge-3", "edge-4", "edge-5", "edge-6", "top"
        ]
    );
}

#[test]
fn a_slab_with_a_cut_out_loses_its_volume_and_names_the_faces_of_the_hole() {
    // #307: 6 × 4 m with a hole of 1 × 2 m, 0.25 m thick: 22 m² × 0.25 m as the kernel says.
    let fixture = ProjectFixture::empty_project();
    fixture.write(
        "objects/slab-001/object.json",
        r#"{"id":"slab-001","recordSchemaVersion":1,"type":"slab","role":"block","layerRef":"layer-001","references":{"baseStorey":"storey-ground"},"placement":{"coordinateFrame":"project","outline":[{"point":[0.0,0.0],"bulge":0.0},{"point":[6.0,0.0],"bulge":0.0},{"point":[6.0,4.0],"bulge":0.0},{"point":[0.0,4.0],"bulge":0.0}],"cutouts":[[{"point":[2.0,1.0],"bulge":0.0},{"point":[3.0,1.0],"bulge":0.0},{"point":[3.0,3.0],"bulge":0.0},{"point":[2.0,3.0],"bulge":0.0}]]},"parameters":{"thickness":0.25}}"#,
    );
    let snapshot = load_project(fixture.path()).expect("fixture should load");
    let outputs = derive_project_outputs(&snapshot);
    assert_eq!(
        outputs
            .quantity_summaries()
            .iter()
            .find(|summary| summary.entity_id() == "slab-001")
            .and_then(|summary| summary.quantities().get("volume").copied()),
        Some(5.5)
    );

    let meshes = slab_meshes(&OpenCascadeEngine, &DerivedModel::of(&snapshot));

    let mesh = mesh_for(&meshes, "slab-001");
    assert_matches_kernel(mesh, &outputs);
    assert_closed_and_outward(mesh);
    let mut names: Vec<&str> = mesh
        .groups
        .iter()
        .map(|group| group.name.as_str())
        .collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "bottom",
            "cutout-1-edge-1",
            "cutout-1-edge-2",
            "cutout-1-edge-3",
            "cutout-1-edge-4",
            "edge-1",
            "edge-2",
            "edge-3",
            "edge-4",
            "top"
        ]
    );
}

#[test]
fn a_slab_with_leaning_edges_matches_the_kernel_and_keeps_the_names_of_its_edges() {
    // #313: an L of 6 × 6 m, 0.25 m thick. Edge 1 leans 45° out at the bottom, edge 2 10° in;
    // at the inner corner (3, 4) edge 3 leans 30° in and edge 4 20° out; edge 2 of the
    // cut-out leans 15° (its face goes into the slab, the hole grows downwards).
    let fixture = ProjectFixture::empty_project();
    fixture.write(
        "objects/slab-001/object.json",
        r#"{"id":"slab-001","recordSchemaVersion":1,"type":"slab","role":"block","layerRef":"layer-001","references":{"baseStorey":"storey-ground"},"placement":{"coordinateFrame":"project","outline":[{"point":[0.0,0.0],"bulge":0.0,"edgeAngle":-45.0},{"point":[6.0,0.0],"bulge":0.0,"edgeAngle":10.0},{"point":[6.0,4.0],"bulge":0.0,"edgeAngle":30.0},{"point":[3.0,4.0],"bulge":0.0,"edgeAngle":-20.0},{"point":[3.0,6.0],"bulge":0.0},{"point":[0.0,6.0],"bulge":0.0}],"cutouts":[[{"point":[1.0,1.0],"bulge":0.0},{"point":[2.0,1.0],"bulge":0.0,"edgeAngle":15.0},{"point":[2.0,2.0],"bulge":0.0},{"point":[1.0,2.0],"bulge":0.0}]]},"parameters":{"thickness":0.25}}"#,
    );
    let snapshot = load_project(fixture.path()).expect("fixture should load");
    let outputs = derive_project_outputs(&snapshot);

    let meshes = slab_meshes(&OpenCascadeEngine, &DerivedModel::of(&snapshot));

    let mesh = mesh_for(&meshes, "slab-001");
    assert_matches_kernel(mesh, &outputs);
    assert_closed_and_outward(mesh);
    let mut names: Vec<&str> = mesh
        .groups
        .iter()
        .map(|group| group.name.as_str())
        .collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "bottom",
            "cutout-1-edge-1",
            "cutout-1-edge-2",
            "cutout-1-edge-3",
            "cutout-1-edge-4",
            "edge-1",
            "edge-2",
            "edge-3",
            "edge-4",
            "edge-5",
            "edge-6",
            "top"
        ]
    );
}

#[test]
fn an_edge_angle_that_would_lay_the_face_flat_is_reported_before_open_cascade() {
    let mut slab = geometry::SlabBody {
        entity_id: "slab-001".to_string(),
        outline: [[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0]]
            .map(|point| project_kernel::polygon::Vertex { point, bulge: 0.0 })
            .to_vec(),
        top: 0.0,
        layer_thicknesses: vec![0.25],
        cutouts: Vec::new(),
        layer_priorities: Vec::new(),
        layer_kinds: Vec::new(),
        edge_angles: vec![0.0, 90.0],
        cutout_edge_angles: Vec::new(),
        slopes: Vec::new(),
        flat_areas: Vec::new(),
    };

    assert_eq!(
        slab.display_meshes(&OpenCascadeEngine),
        Err(GeometryError::InvalidSolid {
            entity_id: "slab-001".to_string(),
            defect: SolidDefect::OutOfRange,
        })
    );
    // 80° in on both long sides of a strip 0.5 m wide: the bottom face would cross itself.
    slab.outline[2].point = [4.0, 0.5];
    slab.outline[3].point = [0.0, 0.5];
    slab.edge_angles = vec![80.0, 0.0, 80.0];
    assert_eq!(
        slab.display_meshes(&OpenCascadeEngine),
        Err(GeometryError::InvalidSolid {
            entity_id: "slab-001".to_string(),
            defect: SolidDefect::SelfIntersecting,
        })
    );
}

#[test]
fn slabs_with_an_arc_and_as_a_circle_match_the_area_of_their_outline_times_their_thickness() {
    // #304: a rectangle 4 × 3 m with a half circle bulging out on its right side, and a circle
    // of two points with bulge 1, each 0.25 m thick; the kernel counts the arcs exactly, the
    // mesh up to its chords.
    for (about, outline, edges) in [
        (
            "bay",
            r#"[{"point":[0.0,0.0],"bulge":0.0},{"point":[4.0,0.0],"bulge":1.0},{"point":[4.0,3.0],"bulge":0.0},{"point":[0.0,3.0],"bulge":0.0}]"#,
            4,
        ),
        (
            "circle",
            r#"[{"point":[1.0,1.0],"bulge":1.0},{"point":[3.0,1.0],"bulge":1.0}]"#,
            2,
        ),
    ] {
        let fixture = ProjectFixture::empty_project();
        fixture.write(
            "objects/slab-001/object.json",
            format!(
                r#"{{"id":"slab-001","recordSchemaVersion":1,"type":"slab","role":"block","layerRef":"layer-001","references":{{"baseStorey":"storey-ground"}},"placement":{{"coordinateFrame":"project","outline":{outline}}},"parameters":{{"thickness":0.25}}}}"#
            ),
        );
        let snapshot = load_project(fixture.path()).expect("fixture should load");
        let outputs = derive_project_outputs(&snapshot);

        let meshes = slab_meshes(&OpenCascadeEngine, &DerivedModel::of(&snapshot));

        let mesh = mesh_for(&meshes, "slab-001");
        assert_matches_kernel_within(mesh, &outputs, contract::CHORD_TOLERANCE, 1e-3);
        assert_closed_and_outward(mesh);
        let mut names: Vec<String> = mesh.groups.iter().map(|group| group.name.clone()).collect();
        names.sort_unstable();
        let mut expected: Vec<String> =
            (1..=edges).map(|number| format!("edge-{number}")).collect();
        expected.extend(["bottom".to_string(), "top".to_string()]);
        expected.sort_unstable();
        assert_eq!(names, expected, "{about}");
    }
}

/// A project with the slab `slab-001`, 4 × 3 m from the origin on the ground Storey, with
/// `parameters`, and the CAD Attributes of the fixture `valid-thickness-rules`, whose
/// Assembly `assembly-exterior-wall` has three layers (0.015, 0.2, 0.015 m).
fn project_with_a_slab(parameters: &str) -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    for kind in [
        "layers",
        "pen-sets",
        "hatch-patterns",
        "surfaces",
        "building-materials",
        "assemblies",
    ] {
        let path = format!("cad/{kind}.json");
        let text = std::fs::read_to_string(fixture_path("valid-thickness-rules").join(&path))
            .expect("fixture file should be readable");
        fixture.write(&path, text);
    }
    fixture.write(
        "objects/slab-001/object.json",
        format!(
            r#"{{"id":"slab-001","recordSchemaVersion":1,"type":"slab","role":"block","layerRef":"layer-001","references":{{"baseStorey":"storey-ground"}},"placement":{{"coordinateFrame":"project","outline":[{{"point":[0.0,0.0],"bulge":0.0}},{{"point":[4.0,0.0],"bulge":0.0}},{{"point":[4.0,3.0],"bulge":0.0}},{{"point":[0.0,3.0],"bulge":0.0}}]}},"parameters":{parameters}}}"#
        ),
    );
    fixture
}

#[test]
fn a_slab_in_slope_matches_the_kernels_bounds_and_volume() {
    // #314: 2 % along x from the middle, 0.25 m thick: the top reaches from 0.04 m above the
    // Storey down to 0.04 m below it, and the volume stays 12 m² × 0.25 m.
    let fixture = project_with_a_slab(
        r#"{"thickness":0.25,"slopes":[{"start":[2.0,1.0],"direction":[1.0,0.0],"slope":0.02}]}"#,
    );
    let snapshot = load_project(fixture.path()).expect("fixture should load");
    let outputs = derive_project_outputs(&snapshot);

    let meshes = slab_meshes(&OpenCascadeEngine, &DerivedModel::of(&snapshot));

    let mesh = mesh_for(&meshes, "slab-001");
    assert_matches_kernel(mesh, &outputs);
    assert_closed_and_outward(mesh);
    let (min, max) = mesh_bounds(mesh);
    assert!(
        (min.z + 0.29).abs() < COORDINATE_TOLERANCE && (max.z - 0.04).abs() < COORDINATE_TOLERANCE
    );
    let mut names: Vec<&str> = mesh
        .groups
        .iter()
        .map(|group| group.name.as_str())
        .collect();
    names.sort_unstable();
    assert_eq!(
        names,
        ["bottom", "edge-1", "edge-2", "edge-3", "edge-4", "top"]
    );
}

#[test]
fn a_slab_in_slope_with_a_leaning_edge_matches_the_kernels_bounds_and_volume() {
    // #313 with #314: the slab of the test above, edge 1 leaning 45° in at the bottom. Its
    // face goes through the edge at the height of the top where the slope starts, so it
    // reaches 0.04 m out at the high end of the top and 0.29 m in at the low end of the
    // bottom; along the slope from the middle the volume stays 12 m² × 0.25 m less the wedge.
    let fixture = ProjectFixture::empty_project();
    fixture.write(
        "objects/slab-001/object.json",
        r#"{"id":"slab-001","recordSchemaVersion":1,"type":"slab","role":"block","layerRef":"layer-001","references":{"baseStorey":"storey-ground"},"placement":{"coordinateFrame":"project","outline":[{"point":[0.0,0.0],"bulge":0.0,"edgeAngle":45.0},{"point":[4.0,0.0],"bulge":0.0},{"point":[4.0,3.0],"bulge":0.0},{"point":[0.0,3.0],"bulge":0.0}]},"parameters":{"thickness":0.25,"slopes":[{"start":[2.0,1.0],"direction":[1.0,0.0],"slope":0.02}]}}"#,
    );
    let snapshot = load_project(fixture.path()).expect("fixture should load");
    let outputs = derive_project_outputs(&snapshot);

    let meshes = slab_meshes(&OpenCascadeEngine, &DerivedModel::of(&snapshot));

    let mesh = mesh_for(&meshes, "slab-001");
    assert_matches_kernel(mesh, &outputs);
    assert_closed_and_outward(mesh);
    let (min, max) = mesh_bounds(mesh);
    assert!(
        (min.y + 0.04).abs() < COORDINATE_TOLERANCE
            && (min.z + 0.29).abs() < COORDINATE_TOLERANCE
            && (max.z - 0.04).abs() < COORDINATE_TOLERANCE,
        "mesh bounds {min}..{max}"
    );
    let mut names: Vec<&str> = mesh
        .groups
        .iter()
        .map(|group| group.name.as_str())
        .collect();
    names.sort_unstable();
    assert_eq!(
        names,
        ["bottom", "edge-1", "edge-2", "edge-3", "edge-4", "top"]
    );
}

#[test]
fn a_layer_in_slope_takes_the_layer_above_along_within_the_kernels_bounds() {
    // #314: the middle layer (0.2 m) falls 2 % along x from x = 0, so it is 0.16 m thick on
    // average; the layer above follows it, the one below stays flat. Each layer holds the
    // volume the kernel derives for it (#318).
    let fixture = project_with_a_slab(
        r#"{"assemblyRef":"assembly-exterior-wall","slopes":[{"start":[0.0,1.0],"direction":[1.0,0.0],"slope":0.02,"layer":2}]}"#,
    );
    let snapshot = load_project(fixture.path()).expect("fixture should load");
    let outputs = derive_project_outputs(&snapshot);

    let meshes = slab_meshes(&OpenCascadeEngine, &DerivedModel::of(&snapshot));

    let meshes: Vec<&DisplayMesh> = meshes
        .iter()
        .map(|mesh| mesh.as_ref().expect("every layer should become a mesh"))
        .collect();
    let volumes: Vec<f64> = meshes.iter().map(|mesh| signed_volume(mesh)).collect();
    let expected = kernel_layer_volumes(&outputs, "slab-001");
    assert_eq!(volumes.len(), expected.len());
    for (volume, expected) in volumes.iter().zip(&expected) {
        assert!(
            (volume - expected).abs() <= VOLUME_TOLERANCE * expected,
            "{volumes:?} vs {expected:?}"
        );
    }
    for mesh in &meshes {
        assert_closed_and_outward(mesh);
    }
    let (min, max) = meshes.iter().map(|mesh| mesh_bounds(mesh)).fold(
        (DVec3::INFINITY, DVec3::NEG_INFINITY),
        |(min, max), (low, high)| (min.min(low), max.max(high)),
    );
    let kernel = outputs
        .bounding_geometry()
        .iter()
        .find(|geometry| geometry.entity_id() == "slab-001")
        .expect("the kernel should derive the slab's bounding box")
        .bounding_box();
    assert!(
        (min - DVec3::from(*kernel.min())).abs().max_element() <= COORDINATE_TOLERANCE
            && (max - DVec3::from(*kernel.max())).abs().max_element() <= COORDINATE_TOLERANCE,
        "mesh bounds {min}..{max}, kernel {:?}..{:?}",
        kernel.min(),
        kernel.max()
    );
}

#[test]
fn a_layer_in_slope_that_runs_out_to_no_thickness_is_reported_before_open_cascade() {
    // The middle layer (0.2 m) falls 10 % along x from x = 0: from x = 2 on it has no
    // thickness left; the kernel's validation reports it as well.
    let fixture = project_with_a_slab(
        r#"{"assemblyRef":"assembly-exterior-wall","slopes":[{"start":[0.0,1.0],"direction":[1.0,0.0],"slope":0.1,"layer":2}]}"#,
    );
    let snapshot = load_project(fixture.path()).expect("fixture should load");

    let meshes = slab_meshes(&OpenCascadeEngine, &DerivedModel::of(&snapshot));

    assert_eq!(
        meshes,
        [Err(GeometryError::InvalidSolid {
            entity_id: "slab-001".to_string(),
            defect: SolidDefect::LayerRunsOut,
        })]
    );
}

#[test]
fn a_slab_with_two_slope_areas_and_a_leaning_edge_is_one_closed_body_within_the_kernels_bounds() {
    // #313 with #315: a valley at x = 2, both halves of the whole slab (0.25 m) fall 2 %
    // towards it from their far edge, and edge 1 along y = 0 leans 45° in at the bottom on
    // both slope areas. Its face goes through the edge at the height of the top where the
    // slopes start (0), so at a depth d below it the slab lacks a strip d wide: per metre
    // along x 0.25 × d0 + 0.25² / 2 with d0 = 0.02 × the distance from the far edge, in all
    // 0.25 × 0.08 + 0.125 = 0.145 m³ of 12 m² × 0.25 m: 2.855 m³, as the kernel derives it
    // (#318).
    let fixture = ProjectFixture::empty_project();
    fixture.write(
        "objects/slab-001/object.json",
        r#"{"id":"slab-001","recordSchemaVersion":1,"type":"slab","role":"block","layerRef":"layer-001","references":{"baseStorey":"storey-ground"},"placement":{"coordinateFrame":"project","outline":[{"point":[0.0,0.0],"bulge":0.0,"edgeAngle":45.0},{"point":[4.0,0.0],"bulge":0.0},{"point":[4.0,3.0],"bulge":0.0},{"point":[0.0,3.0],"bulge":0.0}]},"parameters":{"thickness":0.25,"slopeDividers":[{"from":[2.0,0.0],"to":[2.0,3.0]}],"slopes":[{"start":[0.0,1.5],"direction":[1.0,0.0],"slope":0.02},{"start":[4.0,1.5],"direction":[-1.0,0.0],"slope":0.02}]}}"#,
    );
    let snapshot = load_project(fixture.path()).expect("fixture should load");
    let outputs = derive_project_outputs(&snapshot);

    let meshes = slab_meshes(&OpenCascadeEngine, &DerivedModel::of(&snapshot));

    let mesh = mesh_for(&meshes, "slab-001");
    assert_closed_and_outward(mesh);
    let volume = signed_volume(mesh);
    let expected = kernel_quantity(&outputs, "slab-001", "volumeNet");
    assert!((expected - 2.855).abs() < 1e-6, "{expected}");
    assert!(
        (volume - expected).abs() <= VOLUME_TOLERANCE * expected,
        "{volume} vs {expected}"
    );
    let (min, max) = mesh_bounds(mesh);
    let kernel = outputs
        .bounding_geometry()
        .iter()
        .find(|geometry| geometry.entity_id() == "slab-001")
        .expect("the kernel should derive the slab's bounding box")
        .bounding_box();
    assert!(
        (min - DVec3::from(*kernel.min())).abs().max_element() <= COORDINATE_TOLERANCE
            && (max - DVec3::from(*kernel.max())).abs().max_element() <= COORDINATE_TOLERANCE,
        "mesh bounds {min}..{max}, kernel {:?}..{:?}",
        kernel.min(),
        kernel.max()
    );
    let mut names: Vec<&str> = mesh
        .groups
        .iter()
        .map(|group| group.name.as_str())
        .collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(
        names,
        ["bottom", "edge-1", "edge-2", "edge-3", "edge-4", "top"]
    );
}

#[test]
fn a_slab_with_two_slope_areas_is_one_closed_body_per_layer_within_the_kernels_bounds() {
    // #315: a valley at x = 2, both halves of the middle layer (0.2 m) fall 2 % towards it
    // from their far edge, so it is 0.16 m thick at the valley and 0.18 m on average; the
    // layer above follows, the one below stays flat. Each layer holds the volume the kernel
    // derives for it (#318).
    let fixture = project_with_a_slab(
        r#"{"assemblyRef":"assembly-exterior-wall","slopeDividers":[{"from":[2.0,0.0],"to":[2.0,3.0]}],"slopes":[{"start":[0.0,1.5],"direction":[1.0,0.0],"slope":0.02,"layer":2},{"start":[4.0,1.5],"direction":[-1.0,0.0],"slope":0.02,"layer":2}]}"#,
    );
    let snapshot = load_project(fixture.path()).expect("fixture should load");
    let outputs = derive_project_outputs(&snapshot);

    let meshes = slab_meshes(&OpenCascadeEngine, &DerivedModel::of(&snapshot));

    let meshes: Vec<&DisplayMesh> = meshes
        .iter()
        .map(|mesh| mesh.as_ref().expect("every layer should become a mesh"))
        .collect();
    let volumes: Vec<f64> = meshes.iter().map(|mesh| signed_volume(mesh)).collect();
    let expected = kernel_layer_volumes(&outputs, "slab-001");
    assert_eq!(volumes.len(), expected.len());
    for (volume, expected) in volumes.iter().zip(&expected) {
        assert!(
            (volume - expected).abs() <= VOLUME_TOLERANCE * expected,
            "{volumes:?} vs {expected:?}"
        );
    }
    for mesh in &meshes {
        assert_closed_and_outward(mesh);
        // The faces along the valley lie inside the union and are gone.
        assert!(
            mesh.groups.iter().all(|group| group.name != SLOPE_DIVIDER),
            "{:?}",
            mesh.groups
        );
    }
    let (min, max) = meshes.iter().map(|mesh| mesh_bounds(mesh)).fold(
        (DVec3::INFINITY, DVec3::NEG_INFINITY),
        |(min, max), (low, high)| (min.min(low), max.max(high)),
    );
    let kernel = outputs
        .bounding_geometry()
        .iter()
        .find(|geometry| geometry.entity_id() == "slab-001")
        .expect("the kernel should derive the slab's bounding box")
        .bounding_box();
    assert!(
        (min - DVec3::from(*kernel.min())).abs().max_element() <= COORDINATE_TOLERANCE
            && (max - DVec3::from(*kernel.max())).abs().max_element() <= COORDINATE_TOLERANCE,
        "mesh bounds {min}..{max}, kernel {:?}..{:?}",
        kernel.min(),
        kernel.max()
    );
}

#[test]
fn where_a_wall_stands_in_a_slab_the_layer_of_lower_priority_is_cut_by_the_other() {
    // #316: a wall 3 m long, 0.2 m thick and 2.8 m high stands with its foot 0.1 m deep in a
    // slab of 4 × 3 m, 0.25 m thick, raised by 0.1 m. Plaster (200) against concrete (900):
    // the plaster loses the 3 × 0.2 × 0.1 m in the other, its cut faces named `notch`.
    let wall_alone = 3.0 * 0.2 * 2.8;
    let slab_alone = 4.0 * 3.0 * 0.25;
    let overlap = 3.0 * 0.2 * 0.1;
    for (about, wall_material, slab_material, wall_volume, slab_volume) in [
        (
            "plaster wall in a concrete slab",
            "material-white-plaster",
            "material-concrete",
            wall_alone - overlap,
            slab_alone,
        ),
        (
            "concrete wall in a plaster slab",
            "material-concrete",
            "material-white-plaster",
            wall_alone,
            slab_alone - overlap,
        ),
    ] {
        let fixture = ProjectFixture::empty_project();
        for kind in [
            "pen-sets",
            "hatch-patterns",
            "surfaces",
            "building-materials",
        ] {
            let path = format!("cad/{kind}.json");
            let text = std::fs::read_to_string(fixture_path("valid-thickness-rules").join(&path))
                .expect("fixture file should be readable");
            fixture.write(&path, text);
        }
        fixture.write(
            "objects/wall-001/object.json",
            json!({
                "id": "wall-001", "recordSchemaVersion": 1, "type": "wall", "role": "block",
                "layerRef": "layer-001",
                "references": { "baseStorey": "storey-ground" },
                "placement": {
                    "coordinateFrame": "project",
                    "axis": [[0.5, 1.0, 0.0], [3.5, 1.0, 0.0]]
                },
                "parameters": { "height": 2.8, "thickness": 0.2, "materialRef": wall_material }
            })
            .to_string(),
        );
        let outline: Vec<Value> = [[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0]]
            .iter()
            .map(|point| json!({ "point": point, "bulge": 0.0 }))
            .collect();
        fixture.write(
            "objects/slab-001/object.json",
            json!({
                "id": "slab-001", "recordSchemaVersion": 1, "type": "slab", "role": "block",
                "layerRef": "layer-001",
                "references": { "baseStorey": "storey-ground" },
                "placement": { "coordinateFrame": "project", "outline": outline },
                "parameters": { "thickness": 0.25, "materialRef": slab_material, "baseOffset": 0.1 }
            })
            .to_string(),
        );
        let snapshot = load_project(fixture.path()).expect("fixture should load");

        let walls = wall_meshes(&OpenCascadeEngine, &DerivedModel::of(&snapshot));
        let slabs = slab_meshes(&OpenCascadeEngine, &DerivedModel::of(&snapshot));

        for (mesh, volume, cut) in [
            (
                mesh_for(&walls, "wall-001"),
                wall_volume,
                wall_volume < wall_alone,
            ),
            (
                mesh_for(&slabs, "slab-001"),
                slab_volume,
                slab_volume < slab_alone,
            ),
        ] {
            assert_closed_and_outward(mesh);
            let measured = signed_volume(mesh);
            assert!(
                (measured - volume).abs() < VOLUME_TOLERANCE * volume,
                "{about}: {} should hold {volume} m³, holds {measured}",
                mesh.entity_id
            );
            assert_eq!(
                mesh.groups.iter().any(|group| group.name == "notch"),
                cut,
                "{about}: {} has a cut face named notch only where it is cut: {:?}",
                mesh.entity_id,
                mesh.groups
            );
        }
    }
}

#[test]
fn wall_001_is_closed_and_faces_outward() {
    let snapshot =
        load_project(fixture_path("minimal-valid-project")).expect("fixture should load");

    let meshes = wall_meshes(&OpenCascadeEngine, &DerivedModel::of(&snapshot));

    assert_closed_and_outward(mesh_for(&meshes, "wall-001"));
}

#[test]
fn wall_001_converts_to_buffer_geometry_json_with_the_same_vertices_and_triangles() {
    let snapshot =
        load_project(fixture_path("minimal-valid-project")).expect("fixture should load");
    let meshes = wall_meshes(&OpenCascadeEngine, &DerivedModel::of(&snapshot));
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
    let wall = WallBody {
        openings: Vec::new(),
        entity_id: "wall-oblique".to_string(),
        axis_start: [1.0, 1.0, 0.5],
        axis_end: [4.0, 5.0, 0.5],
        arc_angle: 0.0,
        layer_thicknesses: vec![0.2],
        layer_materials: vec![None],
        layer_priorities: vec![0],
        height: 3.0,
        reference_offset: 0.1,
        corners: Vec::new(),
        tees: Vec::new(),
        layer_kinds: vec![LayerKind::Core],
        inclination: 0.0,
    };
    let snapshot = snapshot_with_wall(&wall);
    let outputs = derive_project_outputs(&snapshot);

    let meshes = wall_meshes(&OpenCascadeEngine, &DerivedModel::of(&snapshot));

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
    // On the left face, on the right one, and free in between.
    for reference_offset in [0.0, 0.2, 0.05] {
        let wall = WallBody {
            openings: Vec::new(),
            entity_id: "wall-beside-axis".to_string(),
            axis_start: [1.0, 1.0, 0.5],
            axis_end: [4.0, 5.0, 0.5],
            arc_angle: 0.0,
            layer_thicknesses: vec![0.2],
            layer_materials: vec![None],
            layer_priorities: vec![0],
            height: 3.0,
            reference_offset,
            corners: Vec::new(),
            tees: Vec::new(),
            layer_kinds: vec![LayerKind::Core],
            inclination: 0.0,
        };
        let snapshot = snapshot_with_wall(&wall);
        let outputs = derive_project_outputs(&snapshot);

        let meshes = wall_meshes(&OpenCascadeEngine, &DerivedModel::of(&snapshot));

        let mesh = mesh_for(&meshes, "wall-beside-axis");
        assert_valid_buffers(mesh);
        assert_matches_kernel(mesh, &outputs);
        assert_closed_and_outward(mesh);
    }
}

#[test]
fn inclined_walls_match_kernel_bounds_and_volume() {
    for inclination in [30.0, -60.0] {
        let wall = WallBody {
            openings: Vec::new(),
            entity_id: "wall-inclined".to_string(),
            axis_start: [1.0, 1.0, 0.5],
            axis_end: [4.0, 5.0, 0.5],
            arc_angle: 0.0,
            layer_thicknesses: vec![0.25],
            layer_materials: vec![None],
            layer_priorities: vec![0],
            height: 3.0,
            reference_offset: 0.0,
            inclination,
            corners: Vec::new(),
            tees: Vec::new(),
            layer_kinds: vec![LayerKind::Core],
        };
        let snapshot = snapshot_with_wall(&wall);
        let outputs = derive_project_outputs(&snapshot);

        let meshes = wall_meshes(&OpenCascadeEngine, &DerivedModel::of(&snapshot));

        let mesh = mesh_for(&meshes, "wall-inclined");
        assert_valid_buffers(mesh);
        assert_matches_kernel(mesh, &outputs);
        assert_closed_and_outward(mesh);
    }
}

#[test]
fn arc_walls_match_kernel_bounds_and_volume_up_to_their_chords() {
    // Bulging left and right, less and more than a half circle, beside and around the axis.
    for (arc_angle, reference_offset) in [(90.0, 0.1), (-120.0, 0.0), (270.0, 0.2)] {
        let wall = WallBody {
            openings: Vec::new(),
            entity_id: "wall-arc".to_string(),
            axis_start: [1.0, 1.0, 0.5],
            axis_end: [4.0, 5.0, 0.5],
            arc_angle,
            layer_thicknesses: vec![0.2],
            layer_materials: vec![None],
            layer_priorities: vec![0],
            height: 3.0,
            reference_offset,
            corners: Vec::new(),
            tees: Vec::new(),
            layer_kinds: vec![LayerKind::Core],
            inclination: 0.0,
        };
        let snapshot = snapshot_with_wall(&wall);
        let outputs = derive_project_outputs(&snapshot);

        let meshes = wall_meshes(&OpenCascadeEngine, &DerivedModel::of(&snapshot));

        let mesh = mesh_for(&meshes, "wall-arc");
        assert_valid_buffers(mesh);
        // The triangles cut the arcs by up to the chord tolerance, inwards only.
        assert_matches_kernel_within(mesh, &outputs, contract::CHORD_TOLERANCE, 1e-3);
        assert_closed_and_outward(mesh);
    }
}

#[test]
fn wall_without_thickness_reports_an_error_and_other_walls_still_mesh() {
    let wall = WallBody {
        layer_thicknesses: vec![0.0],
        reference_offset: 0.0,
        ..second_wall("wall-flat")
    };

    let meshes = meshes_with_wall(&wall);

    assert_only_wall_fails(&meshes, &wall, SolidDefect::Degenerate);
}

#[test]
fn wall_axis_without_length_reports_an_error_and_other_walls_still_mesh() {
    let wall = WallBody {
        axis_end: [0.0, 3.0, 0.0],
        arc_angle: 0.0,
        ..second_wall("wall-point")
    };

    let meshes = meshes_with_wall(&wall);

    assert_only_wall_fails(&meshes, &wall, SolidDefect::Degenerate);
}

#[test]
fn wall_without_height_reports_an_error_and_other_walls_still_mesh() {
    let wall = WallBody {
        height: 0.0,
        ..second_wall("wall-low")
    };

    let meshes = meshes_with_wall(&wall);

    assert_only_wall_fails(&meshes, &wall, SolidDefect::NotUpward);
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
        // A micrometre.
        [4.0, 3.0, 1e-6],
    ] {
        let wall = WallBody {
            axis_end,
            ..second_wall("wall-inclined")
        };

        let meshes = meshes_with_wall(&wall);

        assert_only_error(
            &meshes,
            &GeometryError::InclinedWallAxis {
                entity_id: wall.entity_id.clone(),
            },
        );
    }
}

#[test]
fn wall_beyond_any_building_reports_an_error_and_other_walls_still_mesh() {
    for (wall, dimension) in [
        (
            WallBody {
                axis_end: [1e101, 3.0, 0.0],
                arc_angle: 0.0,
                ..second_wall("wall-huge")
            },
            SolidDefect::OutOfRange,
        ),
        (
            WallBody {
                layer_thicknesses: vec![1e101],
                ..second_wall("wall-huge")
            },
            SolidDefect::OutOfRange,
        ),
        (
            WallBody {
                height: 1e101,
                ..second_wall("wall-huge")
            },
            SolidDefect::OutOfRange,
        ),
    ] {
        let meshes = meshes_with_wall(&wall);

        assert_only_wall_fails(&meshes, &wall, dimension);
    }
}

#[test]
fn wall_with_a_window_opening_is_a_closed_mesh_with_the_opening_subtracted() {
    // A 4 × 0.24 × 2.8 wall minus a 1 m × 1.2 m opening through its whole thickness.
    let wall = cuboid([0.0, -0.12, 0.0], [4.0, 0.12, 2.8]);
    let opening = cuboid([1.5, -0.5, 0.9], [2.5, 0.5, 2.1]);

    let mesh = OpenCascadeEngine
        .tessellate(
            &Solid::Difference(Box::new(wall), Box::new(opening)),
            "wall-opening",
        )
        .expect("the wall with its opening should become a display mesh");

    assert_eq!(mesh.entity_id, "wall-opening");
    assert_valid_buffers(&mesh);
    assert_closed_and_outward(&mesh);
    let expected = (4.0 * 2.8 - 1.0 * 1.2) * 0.24;
    let volume = signed_volume(&mesh);
    assert!(
        (volume - expected).abs() <= VOLUME_TOLERANCE * expected,
        "volume {volume} should be the wall's without the opening, {expected}"
    );
}

#[test]
fn a_window_cuts_its_rough_opening_out_of_every_layer_and_names_the_reveals() {
    // #331: a wall of 0.1 + 0.14 m, 4 m long and 2.8 m high, with a window of 1.2 × 1.2 m
    // from 0.9 m above its axis.
    let wall = WallBody {
        layer_thicknesses: vec![0.1, 0.14],
        layer_materials: vec![None, None],
        layer_priorities: vec![0, 0],
        layer_kinds: vec![LayerKind::Core, LayerKind::Core],
        openings: vec![WallOpening {
            entity_id: "window-001".to_string(),
            ends: [[1.4, 3.0], [2.6, 3.0]],
            bottom: 0.9,
            top: 2.1,
            exterior_side: Some(WallSide::Left),
            reveal: Reveal::default(),
            outline: None,
            pocket: None,
        }],
        ..second_wall("wall-window")
    };

    let meshes = wall
        .display_meshes(&OpenCascadeEngine)
        .expect("the wall with its window should become display meshes");

    assert_eq!(meshes.len(), 2, "one mesh per layer");
    for (mesh, thickness) in meshes.iter().zip([0.1, 0.14]) {
        assert_valid_buffers(mesh);
        assert_closed_and_outward(mesh);
        let expected = (4.0 * 2.8 - 1.2 * 1.2) * thickness;
        let volume = signed_volume(mesh);
        assert!(
            (volume - expected).abs() <= VOLUME_TOLERANCE * expected,
            "volume {volume} should be the layer's without the opening, {expected}"
        );
        let names: Vec<&str> = mesh
            .groups
            .iter()
            .map(|group| group.name.as_str())
            .collect();
        for reveal in ["reveal-left", "reveal-right", "reveal-bottom", "reveal-top"] {
            assert!(names.contains(&reveal), "{reveal} in {names:?}");
        }
    }
}

#[test]
fn a_window_that_reaches_beyond_its_wall_cuts_only_the_part_in_the_wall() {
    // ADR 0018 (#432): a window of 1.2 × 1.2 m from 3.4 to 4.6 m along the 4 m wall and from
    // 2.0 to 3.2 m above its axis reaches beyond its end and its top; the hole is the corner
    // of 0.6 × 0.8 m that lies in the wall, and the wall stays a closed body.
    let wall = WallBody {
        openings: vec![WallOpening {
            entity_id: "window-001".to_string(),
            ends: [[3.4, 3.0], [4.6, 3.0]],
            bottom: 2.0,
            top: 3.2,
            exterior_side: Some(WallSide::Left),
            reveal: Reveal::default(),
            outline: None,
            pocket: None,
        }],
        ..second_wall("wall-window")
    };

    let meshes = wall
        .display_meshes(&OpenCascadeEngine)
        .expect("the wall with a window reaching beyond it should become display meshes");

    assert_eq!(meshes.len(), 1, "one mesh for the one layer");
    let mesh = &meshes[0];
    assert_valid_buffers(mesh);
    assert_closed_and_outward(mesh);
    let expected = (4.0 * 2.8 - 0.6 * 0.8) * 0.24;
    let volume = signed_volume(mesh);
    assert!(
        (volume - expected).abs() <= VOLUME_TOLERANCE * expected,
        "volume {volume} should be the wall's without the part of the window in it, {expected}"
    );
}

#[test]
fn an_arched_and_a_round_window_cut_holes_of_their_outline_out_of_every_layer() {
    // #439: the wall of 0.1 + 0.14 m with a window 1.2 m wide from 0.9 to 2.1 m above its
    // axis, with a segmental arch rising 0.3 m (radius 0.75 m) or round.
    let pi = std::f64::consts::PI;
    for (shape, rise, area, reveals) in [
        (
            OpeningShape::SegmentalArch,
            0.3,
            // 1.2 × 0.9 m and the segment: r² acos((r − h) / r) − (r − h) · c.
            1.2 * 0.9 + 0.5625 * 0.6f64.acos() - 0.45 * 0.6,
            vec!["reveal-left", "reveal-right", "reveal-bottom", "reveal-top"],
        ),
        (
            OpeningShape::Round,
            0.6,
            pi * 0.36,
            vec!["reveal-bottom", "reveal-top"],
        ),
    ] {
        let wall = WallBody {
            layer_thicknesses: vec![0.1, 0.14],
            layer_materials: vec![None, None],
            layer_priorities: vec![0, 0],
            layer_kinds: vec![LayerKind::Core, LayerKind::Core],
            openings: vec![WallOpening {
                outline: Some(ShapeOutline::new(shape, rise, [0.0, 1.2], [0.9, 2.1])),
                ..window_with(WallSide::Left, Reveal::default())
            }],
            ..second_wall("wall-window")
        };

        let layers = layer_volumes(&wall);

        assert_eq!(layers.len(), 2, "one mesh per layer");
        for ((mesh, volume), thickness) in layers.iter().zip([0.1, 0.14]) {
            let expected = (4.0 * 2.8 - area) * thickness;
            assert!(
                (volume - expected).abs() <= 1e-3 * expected,
                "{shape:?}: volume {volume} should be the layer's without the hole, {expected}"
            );
            let names = group_names(mesh);
            for reveal in &reveals {
                assert!(names.contains(reveal), "{shape:?}: {reveal} in {names:?}");
            }
        }
    }
}

#[test]
fn an_arched_and_a_round_window_are_closed_meshes_whose_frame_and_glass_follow_the_outline() {
    // #439: windows 1.2 m wide with a gap of 1 cm, a frame 7 cm wide and deep, glass 2.4 cm
    // thick. A round arch 1.4 m high springs 0.8 m above its bottom: the frame lies between
    // the half circles of 0.59 and 0.52 m above 0.79 and 0.72 m of straight sides, its
    // glass fills it. Divided by a mullion 8 cm wide in its middle, the mullion runs up to
    // the arch and the glass of the two fields ends there. A round window 1.2 m high has a
    // frame between the circles of 0.59 and 0.52 m.
    let pi = std::f64::consts::PI;
    let quarter = |t: f64, r: f64| (t * (r * r - t * t).sqrt() + r * r * (t / r).asin()) / 2.0;
    let arch_outer = 1.18 * 0.79 + pi * 0.59 * 0.59 / 2.0;
    let arch_inner = 1.04 * 0.72 + pi * 0.52 * 0.52 / 2.0;
    // The mullion from 0.07 m up to the arch round 0.79 m in the frame size.
    let mullion = 0.08 * 0.72 + quarter(0.04, 0.52) - quarter(-0.04, 0.52);
    let round_outer = pi * 0.59 * 0.59;
    let round_inner = pi * 0.52 * 0.52;
    for (name, parameters, names, expected) in [
        (
            "round arch",
            r#""shape":"roundArch""#,
            vec!["frame", "glass"],
            (arch_outer - arch_inner) * 0.07 + arch_inner * 0.024,
        ),
        (
            "divided round arch",
            r#""shape":"roundArch","division":{"mullions":[{"position":0.59,"width":0.08}]}"#,
            vec!["frame", "mullion", "glass"],
            (arch_outer - arch_inner + mullion) * 0.07 + (arch_inner - mullion) * 0.024,
        ),
        (
            "round",
            r#""shape":"round","opening":{"centerDistanceAlongHost":2.0,"width":1.2,"height":1.2}"#,
            vec!["frame", "glass"],
            (round_outer - round_inner) * 0.07 + round_inner * 0.024,
        ),
    ] {
        let fixture = ProjectFixture::new();
        fixture.write(
            "objects/wall-001/window-001.json",
            format!(
                r#"{{"id":"window-001","recordSchemaVersion":1,"type":"window","role":"subblock","layerRef":"layer-001","references":{{"hostRef":"wall-001"}},"placement":{{"coordinateFrame":"host"}},"parameters":{{"opening":{{"centerDistanceAlongHost":2.0,"width":1.2,"height":1.4}},"sillHeight":0.8,"exteriorSide":"left",{parameters}}}}}"#
            ),
        );
        let snapshot = load_project(fixture.path()).unwrap();
        let body = WindowBody::from(&derive_opening_parameters(&snapshot)[0]);

        let mesh = body
            .display_mesh(&OpenCascadeEngine)
            .unwrap_or_else(|error| panic!("{name} should become a display mesh: {error}"))
            .expect("the window has parts");

        assert_valid_buffers(&mesh);
        assert_closed_and_outward(&mesh);
        assert_eq!(group_names(&mesh), names, "{name}");
        let volume = signed_volume(&mesh);
        assert!(
            (volume - expected).abs() <= 1e-3 * expected,
            "{name}: volume {volume} should be that of the parts, {expected}"
        );
    }
}

/// The window of 1.2 × 1.2 m from 0.9 m above the axis of [`second_wall`], round 2 m along
/// it, outside on `side`, with the reveal `reveal` (#343).
fn window_with(side: WallSide, reveal: Reveal) -> WallOpening {
    WallOpening {
        entity_id: "window-001".to_string(),
        ends: [[1.4, 3.0], [2.6, 3.0]],
        bottom: 0.9,
        top: 2.1,
        exterior_side: Some(side),
        reveal,
        outline: None,
        pocket: None,
    }
}

/// The display meshes of `wall`, each closed and outward, with their volumes.
fn layer_volumes(wall: &WallBody) -> Vec<(DisplayMesh, f64)> {
    wall.display_meshes(&OpenCascadeEngine)
        .expect("the wall with its window should become display meshes")
        .into_iter()
        .map(|mesh| {
            assert_valid_buffers(&mesh);
            assert_closed_and_outward(&mesh);
            let volume = signed_volume(&mesh);
            (mesh, volume)
        })
        .collect()
}

fn assert_volume(volume: f64, expected: f64, what: &str) {
    assert!(
        (volume - expected).abs() <= VOLUME_TOLERANCE * expected,
        "volume {volume} should be {what}, {expected}"
    );
}

fn group_names(mesh: &DisplayMesh) -> Vec<&str> {
    mesh.groups
        .iter()
        .map(|group| group.name.as_str())
        .collect()
}

#[test]
fn a_rebate_narrows_the_hole_in_the_outer_layer_at_the_sides_and_the_head() {
    // #343: a wall of 0.1 + 0.14 m with a rebate of 0.05 m. The outer layer, the one on the
    // exterior side, keeps 1.1 × 1.15 m of the rough opening of 1.2 × 1.2 m open; the sill
    // has no rebate. The other layer keeps the rough opening.
    for (side, outer) in [(WallSide::Left, 0), (WallSide::Right, 1)] {
        let wall = WallBody {
            layer_thicknesses: vec![0.1, 0.14],
            layer_materials: vec![None, None],
            layer_priorities: vec![0, 0],
            layer_kinds: vec![LayerKind::Core, LayerKind::Core],
            openings: vec![window_with(
                side,
                Reveal {
                    rebate_depth: 0.05,
                    ..Reveal::default()
                },
            )],
            ..second_wall("wall-rebate")
        };

        let layers = layer_volumes(&wall);

        for (index, ((mesh, volume), thickness)) in layers.iter().zip([0.1, 0.14]).enumerate() {
            let hole = if index == outer {
                1.1 * 1.15
            } else {
                1.2 * 1.2
            };
            assert_volume(
                *volume,
                (4.0 * 2.8 - hole) * thickness,
                &format!("layer {index} without its hole outside on {side:?}"),
            );
            for reveal in ["reveal-left", "reveal-right", "reveal-bottom", "reveal-top"] {
                assert!(group_names(mesh).contains(&reveal), "{reveal}");
            }
        }
    }
}

#[test]
fn a_splayed_reveal_widens_the_hole_from_the_middle_of_the_wall_towards_each_face() {
    // #343: a wall of 0.24 m, outside on the left, with the reveal splayed by 15° outside and
    // 30° inside. From the middle of the wall, where the hole is as wide as the rough opening
    // (1.2 m), each side gives way by 0.12 m · tan of its angle towards the face, so each half
    // of the hole is a trapezoid of 0.12 m depth in plan.
    let wall = WallBody {
        openings: vec![window_with(
            WallSide::Left,
            Reveal {
                interior_angle: 30.0,
                exterior_angle: 15.0,
                ..Reveal::default()
            },
        )],
        ..second_wall("wall-splayed")
    };

    let layers = layer_volumes(&wall);

    let half = |angle: f64| (1.2 + 0.12 * angle.to_radians().tan()) * 0.12;
    let hole = (half(15.0) + half(30.0)) * 1.2;
    assert_volume(
        layers[0].1,
        4.0 * 2.8 * 0.24 - hole,
        "the wall's without its splayed hole",
    );
    for reveal in ["reveal-left", "reveal-right", "reveal-bottom", "reveal-top"] {
        assert!(group_names(&layers[0].0).contains(&reveal), "{reveal}");
    }
}

#[test]
fn a_splayed_head_and_sill_rise_and_fall_from_the_middle_of_the_wall_towards_the_interior() {
    // #343: a wall of 0.24 m, outside on the left, with the head splayed by 20° and the sill
    // by 10°. Inside the middle of the wall the hole grows by a wedge above the head and one
    // below the sill: triangles of 0.12 m and 0.12 m · tan of the angle, 1.2 m wide.
    let wall = WallBody {
        openings: vec![window_with(
            WallSide::Left,
            Reveal {
                head_angle: 20.0,
                sill_angle: 10.0,
                ..Reveal::default()
            },
        )],
        ..second_wall("wall-head")
    };

    let layers = layer_volumes(&wall);

    let wedge = |angle: f64| 1.2 * 0.12 * 0.12 * angle.to_radians().tan() / 2.0;
    let hole = 1.2 * 1.2 * 0.24 + wedge(20.0) + wedge(10.0);
    assert_volume(
        layers[0].1,
        4.0 * 2.8 * 0.24 - hole,
        "the wall's without its hole and the wedges",
    );
    // The head is level outside the middle and slants inside it.
    let (_, head) = group_triangles(&layers[0].0, "reveal-top");
    let expected = 1.2 * 0.12 * (1.0 + 1.0 / 20f64.to_radians().cos());
    assert!(
        (head - expected).abs() <= 1e-6,
        "the head {head} should be its level and its slanting part, {expected}"
    );
    let (_, sill) = group_triangles(&layers[0].0, "reveal-bottom");
    let expected = 1.2 * 0.12 * (1.0 + 1.0 / 10f64.to_radians().cos());
    assert!(
        (sill - expected).abs() <= 1e-6,
        "the sill {sill} should be its level and its slanting part, {expected}"
    );
}

#[test]
fn a_wrapped_layer_lines_the_reveal_up_to_the_middle_of_the_wall() {
    // #343: a wall of 0.06 m insulation outside on the left and 0.24 m core, its axis 0.12 m
    // from the left face, so the middle of the wall lies 0.03 m right of the axis. The
    // insulation wraps round into the reveal up to there, flush with its own reveal: a strip
    // 0.06 m thick and 0.06 + 0.09 m deep along both sides (1.2 m high) and the head (between
    // the sides), where it narrows its own hole and lines the core's.
    let wall = WallBody {
        layer_thicknesses: vec![0.06, 0.24],
        layer_materials: vec![None, None],
        layer_priorities: vec![0, 0],
        layer_kinds: vec![LayerKind::Other, LayerKind::Core],
        openings: vec![window_with(
            WallSide::Left,
            Reveal {
                wrap_layer: Some(0),
                ..Reveal::default()
            },
        )],
        ..second_wall("wall-wrapped")
    };

    let layers = layer_volumes(&wall);

    let strip = 0.15 * 0.06 * (2.0 * 1.2 + 1.2 - 2.0 * 0.06);
    let without = 4.0 * 2.8 - 1.2 * 1.2;
    assert_volume(
        layers[0].1,
        without * 0.06 + strip,
        "the insulation's with its strip",
    );
    assert_volume(layers[1].1, without * 0.24, "the core's without its hole");
    let names = group_names(&layers[0].0);
    for name in ["wrap", "reveal-left", "reveal-right", "reveal-top"] {
        assert!(names.contains(&name), "{name} in {names:?}");
    }
}

#[test]
fn the_body_of_a_window_is_one_closed_mesh_of_its_frame_glass_and_sills_with_their_names() {
    // #333: a window of 1.2 × 1.4 m with a gap of 1 cm, a frame 7 cm wide and deep in the
    // middle of a wall 0.24 m thick, glass 2.4 cm thick and both sills with their standard
    // values; the parts touch each other.
    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/wall-001/window-001.json",
        r#"{"id":"window-001","recordSchemaVersion":1,"type":"window","role":"subblock","layerRef":"layer-001","references":{"hostRef":"wall-001"},"placement":{"coordinateFrame":"host"},"parameters":{"opening":{"centerDistanceAlongHost":2.0,"width":1.2,"height":1.4},"sillHeight":0.8,"exteriorSide":"left","sillInterior":{},"sillExterior":{}}}"#,
    );
    let snapshot = load_project(fixture.path()).unwrap();
    let body = WindowBody::from(&derive_opening_parameters(&snapshot)[0]);

    let mesh = body
        .display_mesh(&OpenCascadeEngine)
        .expect("the window should become a display mesh")
        .expect("the window has parts");

    assert_eq!(mesh.entity_id, "window-001");
    assert_valid_buffers(&mesh);
    assert_closed_and_outward(&mesh);
    let names: Vec<&str> = mesh
        .groups
        .iter()
        .map(|group| group.name.as_str())
        .collect();
    assert_eq!(names, ["frame", "glass", "sill-interior", "sill-exterior"]);
    let thickness = derive_wall_parameters(&snapshot)[0].thickness();
    let half_wall = thickness / 2.0;
    let frame = (1.18 * 1.38 - 1.04 * 1.24) * 0.07;
    let glass = 1.04 * 1.24 * 0.024;
    // From the frame to 3 cm (inside) and 5 cm (outside) beyond the face of the wall, 2 cm
    // beyond the rough opening on either side, 2.5 and 3 cm thick.
    let sills =
        1.24 * (half_wall - 0.035 + 0.03) * 0.025 + 1.24 * (half_wall - 0.035 + 0.05) * 0.03;
    let expected = frame + glass + sills;
    let volume = signed_volume(&mesh);
    assert!(
        (volume - expected).abs() <= VOLUME_TOLERANCE * expected,
        "volume {volume} should be that of the parts, {expected}"
    );
}

#[test]
fn a_divided_window_is_one_closed_mesh_of_frame_mullion_transom_sashes_and_glass() {
    // #341: the window of 1.2 × 1.4 m (frame 1.18 × 1.38 m, 7 cm wide and deep, glass 2.4 cm)
    // with a mullion 8 cm wide in the middle and a transom 6 cm wide 1.0 m above the bottom of
    // the frame; below it two fields that open, each with a sash 5 cm wide, above it a
    // fanlight of two fixed fields. All parts touch, none overlaps.
    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/wall-001/window-001.json",
        r#"{"id":"window-001","recordSchemaVersion":1,"type":"window","role":"subblock","layerRef":"layer-001","references":{"hostRef":"wall-001"},"placement":{"coordinateFrame":"host"},"parameters":{"opening":{"centerDistanceAlongHost":2.0,"width":1.2,"height":1.4},"sillHeight":0.8,"exteriorSide":"left","division":{"mullions":[{"position":0.59,"width":0.08}],"transoms":[{"position":1.0,"width":0.06}],"fields":[[{"operation":"turn","hinge":"left"},{"operation":"tiltTurn","hinge":"right"}],[{"operation":"fixed"},{"operation":"fixed"}]]}}}"#,
    );
    let snapshot = load_project(fixture.path()).unwrap();
    let body = WindowBody::from(&derive_opening_parameters(&snapshot)[0]);

    let mesh = body
        .display_mesh(&OpenCascadeEngine)
        .expect("the window should become a display mesh")
        .expect("the window has parts");

    assert_valid_buffers(&mesh);
    assert_closed_and_outward(&mesh);
    let names: Vec<&str> = mesh
        .groups
        .iter()
        .map(|group| group.name.as_str())
        .collect();
    assert_eq!(names, ["frame", "mullion", "transom", "sash", "glass"]);
    // In the view: the frame ring, the mullion over the height of 1.24 m inside the frame,
    // the transom over the two columns of 0.48 m, two sashes round fields of 0.48 × 0.90 m,
    // all 7 cm deep; the glass of 0.38 × 0.80 m twice below and of 0.48 × 0.28 m twice above,
    // 2.4 cm thick.
    let frame = 1.18 * 1.38 - 1.04 * 1.24;
    let mullion = 0.08 * 1.24;
    let transom = 0.06 * 2.0 * 0.48;
    let sashes = 2.0 * (0.48 * 0.90 - 0.38 * 0.80);
    let glass = 2.0 * 0.38 * 0.80 + 2.0 * 0.48 * 0.28;
    let expected = (frame + mullion + transom + sashes) * 0.07 + glass * 0.024;
    let volume = signed_volume(&mesh);
    assert!(
        (volume - expected).abs() <= VOLUME_TOLERANCE * expected,
        "volume {volume} should be that of the parts, {expected}"
    );
}

#[test]
fn a_door_cuts_its_rough_opening_from_the_bottom_of_every_layer() {
    // #335: a wall of 0.1 + 0.14 m, 4 m long and 2.8 m high, with a door of 0.9 × 2.1 m on
    // its floor: the hole reaches the bottom of the wall.
    let wall = WallBody {
        layer_thicknesses: vec![0.1, 0.14],
        layer_materials: vec![None, None],
        layer_priorities: vec![0, 0],
        layer_kinds: vec![LayerKind::Core, LayerKind::Core],
        openings: vec![WallOpening {
            entity_id: "door-001".to_string(),
            ends: [[1.55, 3.0], [2.45, 3.0]],
            bottom: 0.0,
            top: 2.1,
            exterior_side: None,
            reveal: Reveal::default(),
            outline: None,
            pocket: None,
        }],
        ..second_wall("wall-door")
    };

    let meshes = wall
        .display_meshes(&OpenCascadeEngine)
        .expect("the wall with its door should become display meshes");

    assert_eq!(meshes.len(), 2, "one mesh per layer");
    for (mesh, thickness) in meshes.iter().zip([0.1, 0.14]) {
        assert_valid_buffers(mesh);
        assert_closed_and_outward(mesh);
        let expected = (4.0 * 2.8 - 0.9 * 2.1) * thickness;
        let volume = signed_volume(mesh);
        assert!(
            (volume - expected).abs() <= VOLUME_TOLERANCE * expected,
            "volume {volume} should be the layer's without the door, {expected}"
        );
    }
}

/// A door of 0.9 × 2.1 m on the floor of a wall of 0.1 + 0.14 m like [`second_wall`], from
/// `from` along it, with a pocket (#443) from and to `along` the chord from the end of the
/// door nearer the start and from and to `across` the axis.
fn wall_with_pocket(from: f64, along: [f64; 2], across: [f64; 2]) -> WallBody {
    WallBody {
        layer_thicknesses: vec![0.1, 0.14],
        layer_materials: vec![None, None],
        layer_priorities: vec![0, 0],
        layer_kinds: vec![LayerKind::Core, LayerKind::Core],
        openings: vec![WallOpening {
            entity_id: "door-001".to_string(),
            ends: [[from, 3.0], [from + 0.9, 3.0]],
            bottom: 0.0,
            top: 2.1,
            exterior_side: None,
            reveal: Reveal::default(),
            outline: None,
            pocket: Some(OpeningPocket {
                along,
                along_in_wall: Some(along),
                across,
            }),
        }],
        ..second_wall("wall-pocket")
    }
}

#[test]
fn a_wall_with_a_pocket_is_one_closed_body_per_layer_less_the_hole_and_the_pocket() {
    // #443: the door from 1.55 to 2.45 m, its pocket 6 cm thick round the axis from 2.45 to
    // 3.4 m and as high as the door: 1 cm of it lies in the left layer (0.02 to 0.12 m across
    // the axis), 5 cm in the right one; the pocket opens into the hole of the door.
    let wall = wall_with_pocket(1.55, [0.9, 1.85], [-0.03, 0.03]);

    let meshes = layer_volumes(&wall);

    assert_eq!(meshes.len(), 2, "one mesh per layer");
    for ((mesh, volume), [thickness, in_pocket]) in meshes.iter().zip([[0.1, 0.01], [0.14, 0.05]]) {
        assert_volume(
            *volume,
            (4.0 * 2.8 - 0.9 * 2.1) * thickness - 0.95 * 2.1 * in_pocket,
            "the layer's without the door and the pocket",
        );
        assert!(
            group_names(mesh).contains(&"pocket"),
            "{:?}",
            group_names(mesh)
        );
    }
}

#[test]
fn a_pocket_up_to_the_end_of_its_wall_or_beyond_it_cuts_the_wall_open_there() {
    // The door from 2.15 to 3.05 m, its pocket from 3.05 m to the end of the wall at 4 m, as
    // „In Wand einpassen“ leaves it, and one 0.3 m beyond it: both open the end of the wall.
    for along in [[0.9, 1.85], [0.9, 2.15]] {
        let wall = wall_with_pocket(2.15, along, [-0.03, 0.03]);

        let meshes = layer_volumes(&wall);

        for ((_, volume), [thickness, in_pocket]) in meshes.iter().zip([[0.1, 0.01], [0.14, 0.05]])
        {
            assert_volume(
                *volume,
                (4.0 * 2.8 - 0.9 * 2.1) * thickness - 0.95 * 2.1 * in_pocket,
                "the layer's without the door and the part of the pocket in the wall",
            );
        }
    }
}

#[test]
fn a_pocket_without_thickness_is_reported_before_open_cascade() {
    let wall = wall_with_pocket(1.55, [0.9, 1.85], [0.0, 0.0]);

    assert_eq!(
        wall.display_meshes(&OpenCascadeEngine),
        Err(GeometryError::InvalidSolid {
            entity_id: "wall-pocket".to_string(),
            defect: SolidDefect::Degenerate,
        })
    );
}

#[test]
fn the_body_of_a_door_is_one_closed_mesh_of_its_frame_and_leaf_with_their_names() {
    // #335: a door of 0.9 × 2.1 m with a gap of 1 cm, a block frame 5 cm wide and 10 cm deep
    // and a leaf 4 cm thick inside it; the parts touch each other.
    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/wall-001/door-001.json",
        r#"{"id":"door-001","recordSchemaVersion":1,"type":"door","role":"subblock","layerRef":"layer-001","references":{"hostRef":"wall-001"},"placement":{"coordinateFrame":"host"},"parameters":{"opening":{"centerDistanceAlongHost":2.0,"width":0.9,"height":2.1},"thresholdHeight":0.0}}"#,
    );
    let snapshot = load_project(fixture.path()).unwrap();
    let body = DoorBody::from(&derive_opening_parameters(&snapshot)[0]);

    let mesh = body
        .display_mesh(&OpenCascadeEngine)
        .expect("the door should become a display mesh")
        .expect("the door has parts");

    assert_eq!(mesh.entity_id, "door-001");
    assert_valid_buffers(&mesh);
    assert_closed_and_outward(&mesh);
    let names: Vec<&str> = mesh
        .groups
        .iter()
        .map(|group| group.name.as_str())
        .collect();
    assert_eq!(names, ["door-frame", "leaf"]);
    let frame = (0.88 * 2.09 - 0.78 * 2.04) * 0.1;
    let leaf = 0.78 * 2.04 * 0.04;
    let expected = frame + leaf;
    let volume = signed_volume(&mesh);
    assert!(
        (volume - expected).abs() <= VOLUME_TOLERANCE * expected,
        "volume {volume} should be that of the parts, {expected}"
    );
}

/// The display mesh by OpenCascade of a stair 1 m wide and 2.8 m high along `walking_line` with
/// `parameters` in its record, closed and with valid buffers, its volume that of the kernel.
fn stair_mesh(walking_line: Value, parameters: Value) -> (DisplayMesh, DerivedProjectOutputs) {
    let (mesh, outputs) = closed_stair_mesh(walking_line, parameters);
    let expected = kernel_quantity(&outputs, "stair-001", "volume");
    assert_volume(signed_volume(&mesh), expected, "the stair");
    (mesh, outputs)
}

/// [`stair_mesh`] without the check of its volume.
fn closed_stair_mesh(
    walking_line: Value,
    parameters: Value,
) -> (DisplayMesh, DerivedProjectOutputs) {
    let fixture = ProjectFixture::empty_project();
    fixture.write(
        "storeys.json",
        include_str!("../../../fixtures/valid-stair/storeys.json"),
    );
    fixture.write(
        "objects/stair-001/object.json",
        json!({
            "id": "stair-001", "recordSchemaVersion": 1, "type": "stair", "role": "block",
            "layerRef": "layer-001",
            "references": { "baseStorey": "storey-ground", "topStorey": "storey-upper" },
            "placement": { "coordinateFrame": "project", "walkingLine": walking_line },
            "parameters": parameters
        })
        .to_string(),
    );
    let snapshot = load_project(fixture.path()).unwrap();
    let report = project_kernel::validate_project(&snapshot);
    let errors: Vec<_> = report
        .diagnostics_of(project_kernel::ValidationSeverity::Error)
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    let outputs = derive_project_outputs(&snapshot);
    let mesh = StairBody::from(&derive_stair_parameters(&snapshot)[0])
        .display_mesh(&OpenCascadeEngine)
        .expect("the stair should become a display mesh")
        .expect("the stair has parts");
    assert_eq!(mesh.entity_id, "stair-001");
    assert_valid_buffers(&mesh);
    assert_closed_and_outward(&mesh);
    (mesh, outputs)
}

#[test]
fn a_straight_stair_is_one_closed_body_with_the_volume_worked_out_by_hand() {
    // #605: 16 risers of 0.175 m, 15 treads of 0.28 m. Treads 0.1972 m³, riser boards 0.044 m³
    // and the waist with its raw steps 1.203731 m³ (see `stair_module.rs` of the kernel).
    let (mesh, outputs) = stair_mesh(json!([[1.0, 2.0], [5.2, 2.0]]), json!({}));

    assert_volume(signed_volume(&mesh), 1.444931, "the stair");
    assert_matches_kernel(&mesh, &outputs);
    assert_eq!(group_names(&mesh), ["riser", "tread", "waist", "soffit"]);
    let (corners, _) = group_triangles(&mesh, "soffit");
    let highest = corners.iter().map(|corner| corner.z).fold(0.0, f64::max);
    assert!(
        (highest - 2.360235).abs() < COORDINATE_TOLERANCE,
        "{highest}"
    );
    let (_, risers) = group_triangles(&mesh, "riser");
    // 15 fronts of 0.135 m under the nosings, the last one of 0.175 m with its top of 0.02 m
    // and its back, which runs down behind the last tread.
    let back = 0.175 + 0.04;
    let expected = 15.0 * 0.135 + 0.175 + 0.02 + back;
    assert!((risers - expected).abs() < 1e-3, "{risers}, not {expected}");
}

#[test]
fn a_stair_has_an_edge_across_every_tread() {
    // #617: 15 treads, 1 m wide from y = 1.5 to 2.5 m, one every 0.175 m; each has at least the
    // edge at its nosing.
    let (mesh, _) = stair_mesh(json!([[1.0, 2.0], [5.2, 2.0]]), json!({}));

    let segments = segments(&mesh);
    for tread in 1..=15 {
        let height = 0.175 * f64::from(tread);
        let across: f64 = segments
            .iter()
            .filter(|[a, b]| {
                [a, b]
                    .iter()
                    .all(|end| (end.z - height).abs() <= COORDINATE_TOLERANCE)
                    && (a.x - b.x).abs() <= COORDINATE_TOLERANCE
            })
            .map(|[a, b]| a.distance(*b))
            .sum();
        assert!(
            across >= 1.0 - 1e-4,
            "the edges across tread {tread} are {across} m long"
        );
    }
}

#[test]
fn stairs_with_landings_are_closed_bodies_to_either_side() {
    let l = |side: f64| json!([[0.0, 0.0], [2.46, 0.0], [2.46, side * 2.46]]);
    // Two runs with `gap` between them, their Walking Lines as far apart as `lines` more.
    let u = |side: f64, gap: f64, lines: f64| {
        let across = side * (gap + lines);
        json!([[0.0, 0.0], [2.46, 0.0], [2.46, across], [0.0, across]])
    };
    for side in [1.0, -1.0] {
        for (lies, lines) in [("center", 1.0), ("left", 1.0 - side), ("right", 1.0 + side)] {
            // A half landing, for runs that touch as well, and two landings with a run between.
            let mut lines_of_stairs = vec![l(side), u(side, 0.2, lines), u(side, 1.6, lines)];
            if lines > 0.0 {
                lines_of_stairs.push(u(side, 0.0, lines));
            }
            for line in lines_of_stairs {
                let (mesh, outputs) = stair_mesh(line.clone(), json!({ "walkingLineSide": lies }));
                assert_matches_kernel(&mesh, &outputs);
                for name in [
                    "tread",
                    "riser",
                    "landing-top",
                    "landing-bottom",
                    "landing-edge",
                    "soffit",
                    "waist",
                ] {
                    assert!(group_names(&mesh).contains(&name), "{name}: {line}, {lies}");
                }
            }
        }
    }
}

#[test]
fn stairs_with_turns_of_any_angle_are_closed_bodies() {
    for degrees in [
        -150.0_f64, -120.0, -60.0, -30.0, 15.0, 45.0, 75.0, 110.0, 140.0,
    ] {
        let (sin, cos) = degrees.to_radians().sin_cos();
        // Off the axes, too.
        let line = json!([
            [0.3, 0.1],
            [0.3 + 5.0 * 0.8, 0.1 + 5.0 * 0.6],
            [
                0.3 + 5.0 * 0.8 + 5.0 * (0.8 * cos - 0.6 * sin),
                0.1 + 5.0 * 0.6 + 5.0 * (0.6 * cos + 0.8 * sin)
            ]
        ]);
        stair_mesh(line, json!({ "landing": { "length": 3.8 } }));
    }
}

#[test]
fn stairs_with_thin_and_thick_parts_and_open_risers_are_closed_bodies() {
    let l = json!([[0.0, 0.0], [2.46, 0.0], [2.46, 2.46]]);
    // It begins with the landing, one riser up; and it ends one riser after it.
    let first = json!([[0.0, 0.0], [0.5, 0.0], [0.5, 4.7]]);
    let last = json!([[0.0, 0.0], [4.7, 0.0], [4.7, 0.5]]);
    for line in [&l, &first, &last] {
        for landing in [0.05, 0.12, 0.2, 0.6] {
            for closed in [true, false] {
                for (waist, nosing) in [(0.18, 0.03), (0.05, 0.0), (0.4, 0.05)] {
                    stair_mesh(
                        line.clone(),
                        json!({
                            "landing": { "thickness": landing },
                            "riser": { "closed": closed },
                            "waist": { "thickness": waist },
                            "tread": { "nosing": nosing }
                        }),
                    );
                }
            }
        }
    }
}

#[test]
fn a_straight_stair_with_stringers_has_the_volume_worked_out_by_hand() {
    // #607: treads and riser boards 0.9 m wide between two stringers of 0.05 m, 0.21708 m³ and
    // 2 × 0.0739878 m³ (see `stair_module.rs` of the kernel).
    let line = json!([[1.0, 2.0], [5.2, 2.0]]);
    let (mesh, outputs) = stair_mesh(line, json!({ "construction": "stringer" }));

    assert_volume(signed_volume(&mesh), 0.365056, "the stair");
    assert_matches_kernel(&mesh, &outputs);
    assert_eq!(
        group_names(&mesh),
        ["riser", "tread", "stringer-left", "stringer-right"]
    );
}

#[test]
fn stairs_with_stringers_round_landings_are_closed_bodies_to_either_side() {
    let l = |side: f64| json!([[0.0, 0.0], [2.46, 0.0], [2.46, side * 2.46]]);
    let u = |side: f64, across: f64| {
        json!([
            [0.0, 0.0],
            [2.46, 0.0],
            [2.46, side * across],
            [0.0, side * across]
        ])
    };
    for side in [1.0, -1.0] {
        // Runs that touch, a half landing and two landings with a run between.
        for line in [l(side), u(side, 1.0), u(side, 1.2), u(side, 2.6)] {
            for stringers in ["both", "left", "right"] {
                for closed in [true, false] {
                    let (mesh, outputs) = stair_mesh(
                        line.clone(),
                        json!({
                            "construction": "stringer",
                            "stringer": { "side": stringers },
                            "riser": { "closed": closed }
                        }),
                    );
                    assert_matches_kernel(&mesh, &outputs);
                    for name in ["left", "right"] {
                        assert_eq!(
                            group_names(&mesh).contains(&format!("stringer-{name}").as_str()),
                            stringers == "both" || stringers == name,
                            "{name}: {line}, {stringers}"
                        );
                    }
                }
            }
        }
        for lies in ["left", "right"] {
            stair_mesh(
                l(side),
                json!({ "construction": "stringer", "walkingLineSide": lies }),
            );
        }
    }
}

#[test]
fn stairs_with_stringers_of_any_angle_and_size_are_closed_bodies() {
    for degrees in [-150.0_f64, -60.0, 15.0, 75.0, 140.0] {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let line = json!([
            [0.3, 0.1],
            [0.3 + 5.0 * 0.8, 0.1 + 5.0 * 0.6],
            [
                0.3 + 5.0 * 0.8 + 5.0 * (0.8 * cos - 0.6 * sin),
                0.1 + 5.0 * 0.6 + 5.0 * (0.6 * cos + 0.8 * sin)
            ]
        ]);
        stair_mesh(
            line,
            json!({ "construction": "stringer", "landing": { "length": 3.8 } }),
        );
    }
    let l = json!([[0.0, 0.0], [2.46, 0.0], [2.46, 2.46]]);
    // It begins with the landing, one riser up; and it ends one riser after it.
    let first = json!([[0.0, 0.0], [0.5, 0.0], [0.5, 4.7]]);
    let last = json!([[0.0, 0.0], [4.7, 0.0], [4.7, 0.5]]);
    for line in [&l, &first, &last] {
        for (height, thickness) in [(0.1, 0.02), (0.3, 0.05), (0.6, 0.1), (1.2, 0.3)] {
            for landing in [0.05, 0.2, 0.6] {
                for (closed, nosing) in [(true, 0.03), (true, 0.0), (false, 0.05)] {
                    stair_mesh(
                        line.clone(),
                        json!({
                            "construction": "stringer",
                            "stringer": { "height": height, "thickness": thickness },
                            "landing": { "thickness": landing },
                            "riser": { "closed": closed },
                            "tread": { "nosing": nosing }
                        }),
                    );
                }
            }
        }
    }
}

/// The display mesh of a stair as [`stair_mesh`] with a handrail of the fields `handrail`, whose
/// round section the mesh draws with chords: its volume is that of the kernel up to a tenth of
/// the handrail, its bounds up to 1 mm.
fn handrail_mesh(
    walking_line: &Value,
    mut parameters: Value,
    handrail: Value,
) -> (DisplayMesh, DerivedProjectOutputs) {
    let volume_of = |outputs| kernel_quantity(&outputs, "stair-001", "volume");
    let without = volume_of(closed_stair_mesh(walking_line.clone(), parameters.clone()).1);
    parameters["handrail"] = json!({ "enabled": true });
    for (key, value) in handrail.as_object().unwrap() {
        parameters["handrail"][key] = value.clone();
    }
    let what = format!("{walking_line} with {parameters}");
    let (mesh, outputs) = closed_stair_mesh(walking_line.clone(), parameters);
    assert_eq!(group_names(&mesh).last(), Some(&"handrail"), "{what}");
    let expected = kernel_quantity(&outputs, "stair-001", "volume");
    let rails = expected - without;
    assert!(rails > 0.0, "{what}");
    let missing = expected - signed_volume(&mesh);
    assert!(
        (-1e-5..0.1 * rails).contains(&missing),
        "{missing} m³ missing, the handrail has {rails}: {what}"
    );
    assert_matches_kernel_within(&mesh, &outputs, 1e-3, 0.1 * rails / expected);
    (mesh, outputs)
}

#[test]
fn a_straight_stair_with_a_handrail_has_the_volume_worked_out_by_hand() {
    // #608: two tubes of 0.042 m, 4.23 × √(1 + 0.625²) m long, have 0.013822 m³ besides the
    // 1.444931 m³ of the stair (see `stair_module.rs` of the kernel).
    let line = json!([[1.0, 2.0], [5.2, 2.0]]);
    let (mesh, outputs) = handrail_mesh(&line, json!({}), json!({}));

    let volume = kernel_quantity(&outputs, "stair-001", "volume");
    assert!((volume - 1.458753).abs() < 1e-6, "{volume}");
    let (corners, area) = group_triangles(&mesh, "handrail");
    let highest = corners.iter().map(|corner| corner.z).fold(0.0, f64::max);
    assert!(
        (highest - 3.71875).abs() < COORDINATE_TOLERANCE,
        "{highest}"
    );
    // The jackets, and at the upright ends four ellipses.
    let slant = 0.625_f64.hypot(1.0);
    let expected = 2.0 * std::f64::consts::PI * 0.021 * (2.0 * 4.23 * slant + 2.0 * 0.021 * slant);
    assert!(
        (area - expected).abs() < 0.03 * expected,
        "{area}, not {expected}"
    );
}

#[test]
fn handrails_round_landings_are_closed_bodies_on_either_side() {
    let l = |side: f64| json!([[0.0, 0.0], [2.46, 0.0], [2.46, side * 2.46]]);
    let u = |side: f64, across: f64| {
        json!([
            [0.0, 0.0],
            [2.46, 0.0],
            [2.46, side * across],
            [0.0, side * across]
        ])
    };
    for side in [1.0, -1.0] {
        // Runs that touch, a half landing and two landings with a run between.
        for line in [l(side), u(side, 1.0), u(side, 1.2), u(side, 2.6)] {
            for (rails, offset) in [
                ("both", 0.05),
                ("both", 0.0),
                ("left", 0.05),
                ("right", 0.05),
            ] {
                let handrail = json!({ "side": rails, "wallOffset": offset });
                handrail_mesh(&line, json!({}), handrail);
            }
            handrail_mesh(&line, json!({ "construction": "stringer" }), json!({}));
        }
        for lies in ["left", "right"] {
            handrail_mesh(&l(side), json!({ "walkingLineSide": lies }), json!({}));
        }
    }
}

#[test]
fn handrails_of_any_angle_and_at_single_risers_are_closed_bodies() {
    for degrees in [
        -150.0_f64, -120.0, -60.0, -30.0, 5.0, 15.0, 45.0, 75.0, 140.0,
    ] {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let line = json!([
            [0.3, 0.1],
            [0.3 + 5.0 * 0.8, 0.1 + 5.0 * 0.6],
            [
                0.3 + 5.0 * 0.8 + 5.0 * (0.8 * cos - 0.6 * sin),
                0.1 + 5.0 * 0.6 + 5.0 * (0.6 * cos + 0.8 * sin)
            ]
        ]);
        handrail_mesh(&line, json!({ "landing": { "length": 3.8 } }), json!({}));
    }
    // It begins with the landing, one riser up; it ends one riser after it; and a jog too short
    // for two mitres.
    let first = json!([[0.0, 0.0], [0.5, 0.0], [0.5, 4.7]]);
    let last = json!([[0.0, 0.0], [4.7, 0.0], [4.7, 0.5]]);
    let jog = json!([[0.0, 0.0], [2.46, 0.0], [2.46, 0.01], [5.0, 0.01]]);
    for line in [&first, &last, &jog] {
        for (nosing, offset) in [(0.03, 0.05), (0.0, 0.05), (0.0, 0.0), (0.05, 0.3)] {
            handrail_mesh(
                line,
                json!({ "tread": { "nosing": nosing } }),
                json!({ "wallOffset": offset }),
            );
        }
    }
}

/// The display mesh of `door-001` in `wall-001` of the minimal project (4 m long, 0.24 m
/// thick), centred 2 m along it, 0.9 × 2.1 m, with `parameters` besides its rough opening
/// and threshold height, by OpenCascade, closed and with valid buffers.
fn door_mesh(parameters: &str) -> DisplayMesh {
    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/wall-001/door-001.json",
        format!(
            r#"{{"id":"door-001","recordSchemaVersion":1,"type":"door","role":"subblock","layerRef":"layer-001","references":{{"hostRef":"wall-001"}},"placement":{{"coordinateFrame":"host"}},"parameters":{{"opening":{{"centerDistanceAlongHost":2.0,"width":0.9,"height":2.1}},"thresholdHeight":0.0,{parameters}}}}}"#
        ),
    );
    let snapshot = load_project(fixture.path()).unwrap();
    let mesh = DoorBody::from(&derive_opening_parameters(&snapshot)[0])
        .display_mesh(&OpenCascadeEngine)
        .expect("the door should become a display mesh")
        .expect("the door has parts");
    assert_valid_buffers(&mesh);
    assert_closed_and_outward(&mesh);
    mesh
}

#[test]
fn a_leaf_with_a_glazed_cutout_holds_its_glass_and_the_handle_stands_on_either_face() {
    // #336: the leaf 0.78 m wide, from 2 cm of undercut up to the frame at 2.04 m, 4 cm
    // thick, less the cutout of 0.4 × 0.8 m; the glass 1 cm thick in it; the handle two
    // boxes of 12 × 5 × 2 cm.
    let mesh = door_mesh(r#""undercut":0.02,"handle":true,"leaf":{"kind":"glazedCutout"}"#);

    let names: Vec<&str> = mesh
        .groups
        .iter()
        .map(|group| group.name.as_str())
        .collect();
    assert_eq!(names, ["door-frame", "leaf", "leaf-glass", "handle"]);
    let frame = (0.88 * 2.09 - 0.78 * 2.04) * 0.1;
    let leaf = (0.78 * 2.02 - 0.4 * 0.8) * 0.04;
    let glass = 0.4 * 0.8 * 0.01;
    let handle = 2.0 * 0.12 * 0.05 * 0.02;
    let expected = frame + leaf + glass + handle;
    let volume = signed_volume(&mesh);
    assert!(
        (volume - expected).abs() <= VOLUME_TOLERANCE * expected,
        "volume {volume} should be that of the parts, {expected}"
    );
}

#[test]
fn a_sliding_door_in_front_of_the_wall_is_one_closed_mesh_of_its_leaf_with_cutout_and_handle() {
    // #442: the leaf 1.0 m wide (the opening 0.9 m and 5 cm of overlap on either side), from
    // 2 cm of undercut up to 2.1 m, 4 cm thick, 6 cm from the wall; less the cutout of
    // 0.4 × 0.8 m, with its glass 1 cm thick and the handle of two boxes of 12 × 5 × 2 cm.
    let mesh = door_mesh(
        r#""doorKind":"sliding","slideTo":"left","swingSide":"left","undercut":0.02,"handle":true,"leaf":{"kind":"glazedCutout"}"#,
    );

    let names: Vec<&str> = mesh
        .groups
        .iter()
        .map(|group| group.name.as_str())
        .collect();
    assert_eq!(names, ["leaf", "leaf-glass", "handle"]);
    let leaf = (1.0 * 2.08 - 0.4 * 0.8) * 0.04;
    let glass = 0.4 * 0.8 * 0.01;
    let handle = 2.0 * 0.12 * 0.05 * 0.02;
    let expected = leaf + glass + handle;
    let volume = signed_volume(&mesh);
    assert!(
        (volume - expected).abs() <= VOLUME_TOLERANCE * expected,
        "volume {volume} should be that of the parts, {expected}"
    );
}

#[test]
fn a_pocket_door_is_one_closed_mesh_of_its_leaf_in_the_middle_of_the_wall() {
    // #443: the leaf 0.95 m long (the opening 0.9 m and 5 cm into the pocket), up to 2.1 m and
    // 4 cm thick, with the handle near the edge away from the pocket.
    let mesh =
        door_mesh(r#""doorKind":"sliding","slidingKind":"pocket","slideTo":"right","handle":true"#);

    assert_eq!(group_names(&mesh), ["leaf", "handle"]);
    let expected = 0.95 * 2.1 * 0.04 + 2.0 * 0.12 * 0.05 * 0.02;
    assert_volume(
        signed_volume(&mesh),
        expected,
        "that of the leaf and the handle",
    );
}

#[test]
fn a_double_door_of_glass_in_a_wraparound_frame_as_deep_as_the_wall() {
    // #336: the frame 0.24 m deep like the wall, two leaves of glass side by side filling it.
    let mesh = door_mesh(
        r#""doorKind":"double","activeLeafShare":0.6,"leaf":{"kind":"allGlass"},"doorFrame":{"kind":"wraparound"}"#,
    );

    let names: Vec<&str> = mesh
        .groups
        .iter()
        .map(|group| group.name.as_str())
        .collect();
    assert_eq!(names, ["door-frame", "leaf-glass"]);
    let frame = (0.88 * 2.09 - 0.78 * 2.04) * 0.24;
    let leaves = 0.78 * 2.04 * 0.04;
    let expected = frame + leaves;
    let volume = signed_volume(&mesh);
    assert!(
        (volume - expected).abs() <= VOLUME_TOLERANCE * expected,
        "volume {volume} should be that of the parts, {expected}"
    );
}

/// A project of two walls 2.8 m high at an L corner (#440): `wall-001` from (0, 0) to (4, 0),
/// 0.24 m thick, its end connected to the start of `wall-002` from (4, 0) to (4, 3),
/// `thickness_002` thick; with `corner`, the JSON of `parameters.corner`, `window-001` a
/// corner window at the end of `wall-001`: its own leg from 3.0 to 4.0, 1.25 m high from a
/// sill of 0.9 m, outside to the right.
fn corner_project(thickness_002: f64, corner: Option<&str>) -> ProjectFixture {
    let fixture = ProjectFixture::new();
    let wall = |id: &str, start: [f64; 2], end: [f64; 2], thickness: f64, connections: &str| {
        format!(
            r#"{{"id":"{id}","recordSchemaVersion":1,"type":"wall","role":"block","layerRef":"layer-001","references":{{"baseStorey":"storey-ground","connections":{connections}}},"placement":{{"coordinateFrame":"project","axis":[[{},{},0.0],[{},{},0.0]]}},"parameters":{{"height":2.8,"thickness":{thickness}}}}}"#,
            start[0], start[1], end[0], end[1]
        )
    };
    fixture.write(
        "objects/wall-001/object.json",
        wall(
            "wall-001",
            [0.0, 0.0],
            [4.0, 0.0],
            0.24,
            r#"{"end":[{"wallRef":"wall-002","end":"start"}]}"#,
        ),
    );
    fixture.write(
        "objects/wall-002/object.json",
        wall(
            "wall-002",
            [4.0, 0.0],
            [4.0, 3.0],
            thickness_002,
            r#"{"start":[{"wallRef":"wall-001","end":"end"}]}"#,
        ),
    );
    if let Some(corner) = corner {
        fixture.write(
            "objects/wall-001/window-001.json",
            format!(
                r#"{{"id":"window-001","recordSchemaVersion":1,"type":"window","role":"subblock","layerRef":"layer-001","references":{{"hostRef":"wall-001"}},"placement":{{"coordinateFrame":"host"}},"parameters":{{"opening":{{"centerDistanceAlongHost":3.5,"width":1.0,"height":1.25}},"sillHeight":0.9,"exteriorSide":"right","sillInterior":{{}},"sillExterior":{{}},"corner":{corner}}}}}"#
            ),
        );
    }
    fixture
}

/// The volume of all the layers of all the walls of the project of `fixture`.
fn walls_volume(fixture: &ProjectFixture) -> f64 {
    let snapshot = load_project(fixture.path()).unwrap();
    wall_meshes(&OpenCascadeEngine, &DerivedModel::of(&snapshot))
        .iter()
        .map(|mesh| {
            let mesh = mesh
                .as_ref()
                .expect("every wall should become display meshes");
            assert_valid_buffers(mesh);
            assert_closed_and_outward(mesh);
            signed_volume(mesh)
        })
        .sum()
}

#[test]
fn a_corner_window_cuts_its_legs_out_of_both_walls_also_after_one_gets_thicker() {
    // #440: the holes of both legs, 1.25 m high, take from the footprint the own leg up to
    // the partner wall, the corner and the second leg from the own wall on: t1 · 1.0 m +
    // t2 · 0.8 m, whatever the cut at the corner.
    let corner = r#"{"end":"end","legWidth":0.8,"post":{"width":0.1}}"#;
    for thickness in [0.24, 0.36] {
        let removed = walls_volume(&corner_project(thickness, None))
            - walls_volume(&corner_project(thickness, Some(corner)));

        let expected = 1.25 * (0.24 * 1.0 + thickness * 0.8);
        assert!(
            (removed - expected).abs() <= VOLUME_TOLERANCE * expected * 10.0,
            "the holes in walls {thickness} thick should take {expected}, took {removed}"
        );
    }
}

/// The display mesh of the corner window of [`corner_project`] with `corner`, valid, closed
/// and facing outwards.
fn corner_window_mesh(thickness_002: f64, corner: &str) -> DisplayMesh {
    let fixture = corner_project(thickness_002, Some(corner));
    let snapshot = load_project(fixture.path()).unwrap();
    let opening = derive_opening_parameters(&snapshot)
        .into_iter()
        .find(|opening| opening.entity_id() == "window-001")
        .unwrap();
    assert!(opening.corner().is_some(), "the window is a corner window");
    let mesh = WindowBody::from(&opening)
        .display_mesh(&OpenCascadeEngine)
        .expect("the corner window should become a display mesh")
        .expect("the corner window has parts");
    assert_eq!(mesh.entity_id, "window-001");
    assert_valid_buffers(&mesh);
    assert_closed_and_outward(&mesh);
    mesh
}

#[test]
fn a_corner_window_with_a_corner_post_is_one_closed_body_of_both_legs() {
    let corner = r#"{"end":"end","legWidth":0.8,"post":{"width":0.1}}"#;

    let mesh = corner_window_mesh(0.24, corner);

    assert_eq!(
        group_names(&mesh),
        ["frame", "glass", "sill-interior", "sill-exterior"]
    );
    // Frame, glass and sills of both legs: the glass alone, 2.4 cm thick, of 0.87 × 1.09 m and
    // 0.67 × 1.09 m (#440, the kernel's quantities), so more than that.
    assert!(signed_volume(&mesh) > (0.87 + 0.67) * 1.09 * 0.024);
    // Both legs: the body reaches along wall-001 and up wall-002.
    let ys = mesh.positions.chunks(3).map(|point| f64::from(point[1]));
    assert!(ys.fold(f64::MIN, f64::max) > 0.7);
}

#[test]
fn an_all_glass_corner_is_one_closed_body_also_at_a_thicker_partner_wall() {
    let corner = r#"{"end":"end","legWidth":0.8,"post":null}"#;

    for thickness in [0.24, 0.36] {
        let mesh = corner_window_mesh(thickness, corner);

        assert!(group_names(&mesh).contains(&"glass"));
    }
}

#[test]
fn a_panelled_leaf_is_one_closed_body_with_its_panels_sunk_into_either_face() {
    // #444: the leaf 0.78 × 2.04 m, 4 cm thick, with 2 × 2 panels between stiles of 10 cm:
    // each panel (0.78 − 3 × 0.1) / 2 = 0.24 m wide and (2.04 − 3 × 0.1) / 2 = 0.87 m high,
    // 1 cm deep on either face.
    let mesh = door_mesh(
        r#""leaf":{"kind":"panelled","panels":{"rows":2,"columns":2,"stileWidth":0.1,"depth":0.01}}"#,
    );

    let names: Vec<&str> = mesh
        .groups
        .iter()
        .map(|group| group.name.as_str())
        .collect();
    assert_eq!(names, ["door-frame", "leaf"]);
    let frame = (0.88 * 2.09 - 0.78 * 2.04) * 0.1;
    let panels = 2.0 * 4.0 * 0.24 * 0.87 * 0.01;
    let leaf = 0.78 * 2.04 * 0.04 - panels;
    let expected = frame + leaf;
    let volume = signed_volume(&mesh);
    assert!(
        (volume - expected).abs() <= VOLUME_TOLERANCE * expected,
        "volume {volume} should be that of the parts less the panels, {expected}"
    );
}

#[test]
fn a_window_in_an_arc_wall_stays_flat_on_its_chord() {
    // #331: a window of 1.2 × 1.2 m in the middle of a half circle of radius 2 round (2, 0),
    // 0.24 m thick around the axis. Its reveals stand square to the chord between its ends,
    // so it cuts away the ring between two parallel lines 1.2 m apart.
    let fixture = ProjectFixture::empty_project();
    fixture.write(
        "objects/wall-arc/object.json",
        r#"{"id":"wall-arc","recordSchemaVersion":1,"type":"wall","role":"block","layerRef":"layer-001","references":{"baseStorey":"storey-ground"},"placement":{"coordinateFrame":"project","axis":[[4.0,0.0,0.0],[0.0,0.0,0.0]],"arcAngle":-180},"parameters":{"height":2.8,"thickness":0.24}}"#,
    );
    let without = wall_meshes(
        &OpenCascadeEngine,
        &DerivedModel::of(&load_project(fixture.path()).unwrap()),
    );
    let length = std::f64::consts::PI * 2.0;
    fixture.write(
        "objects/wall-arc/window-001.json",
        format!(
            r#"{{"id":"window-001","recordSchemaVersion":1,"type":"window","role":"subblock","layerRef":"layer-001","references":{{"hostRef":"wall-arc"}},"placement":{{"coordinateFrame":"host"}},"parameters":{{"opening":{{"centerDistanceAlongHost":{},"width":1.2,"height":1.2}},"sillHeight":0.9}}}}"#,
            length / 2.0
        ),
    );

    let meshes = wall_meshes(
        &OpenCascadeEngine,
        &DerivedModel::of(&load_project(fixture.path()).unwrap()),
    );

    let mesh = mesh_for(&meshes, "wall-arc");
    assert_valid_buffers(mesh);
    assert_closed_and_outward(mesh);
    // The area of the ring from radius 1.88 to 2.12 between the two lines, by Simpson's rule
    // over the chord 2·r·asin(0.6 / r) of each circle between them.
    let chord = |radius: f64| 2.0 * radius * (0.6 / radius).asin();
    let steps = 100;
    let step = 0.24 / f64::from(steps);
    let area = (0..=steps)
        .map(|index| {
            let weight = match index {
                0 => 1.0,
                index if index == steps => 1.0,
                index if index % 2 == 1 => 4.0,
                _ => 2.0,
            };
            weight * chord(1.88 + step * f64::from(index))
        })
        .sum::<f64>()
        * step
        / 3.0;
    let expected = signed_volume(mesh_for(&without, "wall-arc")) - area * 1.2;
    let volume = signed_volume(mesh);
    assert!(
        (volume - expected).abs() <= 1e-3 * expected,
        "volume {volume} should be the arc wall's without the flat opening, {expected}"
    );
}

#[test]
fn overlapping_walls_unite_into_one_closed_mesh() {
    // An L of two 0.24 m walls whose ends overlap in a 0.24 × 0.24 square.
    let along_x = cuboid([0.0, 0.0, 0.0], [4.0, 0.24, 2.8]);
    let along_y = cuboid([3.76, 0.0, 0.0], [4.0, 3.0, 2.8]);

    let mesh = OpenCascadeEngine
        .tessellate(
            &Solid::Union(Box::new(along_x), Box::new(along_y)),
            "wall-l",
        )
        .expect("the united walls should become a display mesh");

    assert_closed_and_outward(&mesh);
    let expected = (4.0 * 0.24 + 3.0 * 0.24 - 0.24 * 0.24) * 2.8;
    let volume = signed_volume(&mesh);
    assert!(
        (volume - expected).abs() <= VOLUME_TOLERANCE * expected,
        "volume {volume} should count the overlap once, {expected}"
    );
}

#[test]
fn layers_of_an_l_corner_with_an_arc_wall_are_closed_meshes_without_overlap() {
    // A straight wall along x to (4, 0) and an arc wall on the quarter circle around (8, 0)
    // from there to (8, 4), connected end to start, with layers of different priorities.
    let straight = WallBody {
        entity_id: "wall-straight".to_string(),
        axis_start: [0.0, 0.0, 0.0],
        axis_end: [4.0, 0.0, 0.0],
        layer_thicknesses: vec![0.1, 0.1],
        layer_materials: vec![None, None],
        layer_priorities: vec![100, 900],
        height: 3.0,
        ..second_wall("wall-straight")
    };
    let arc = WallBody {
        entity_id: "wall-arc".to_string(),
        axis_start: [4.0, 0.0, 0.0],
        axis_end: [8.0, 4.0, 0.0],
        arc_angle: 90.0,
        layer_thicknesses: vec![0.08, 0.12],
        layer_materials: vec![None, None],
        layer_priorities: vec![300, 700],
        ..straight.clone()
    };
    let corner = |end, partner: &WallBody, partner_end| geometry::WallCorner {
        end,
        partner: partner.clone(),
        partner_end,
    };
    let joined_straight = WallBody {
        corners: vec![corner(
            geometry::WallEnd::End,
            &arc,
            geometry::WallEnd::Start,
        )],
        ..straight.clone()
    };
    let joined_arc = WallBody {
        corners: vec![corner(
            geometry::WallEnd::Start,
            &straight,
            geometry::WallEnd::End,
        )],
        ..arc.clone()
    };
    // The same walls of one layer each meet on one mitre.
    let one_layer = |wall: &WallBody| WallBody {
        layer_thicknesses: vec![0.2],
        layer_materials: vec![None],
        layer_priorities: vec![500],
        corners: wall
            .corners
            .iter()
            .map(|corner| geometry::WallCorner {
                partner: WallBody {
                    layer_thicknesses: vec![0.2],
                    layer_materials: vec![None],
                    layer_priorities: vec![500],
                    ..corner.partner.clone()
                },
                ..corner.clone()
            })
            .collect(),
        ..wall.clone()
    };
    let volume = |walls: &[WallBody]| -> f64 {
        walls
            .iter()
            .flat_map(|wall| {
                wall.display_meshes(&OpenCascadeEngine)
                    .expect("every layer should become a display mesh")
            })
            .map(|mesh| {
                assert_closed_and_outward(&mesh);
                signed_volume(&mesh)
            })
            .sum()
    };

    let layered = volume(&[joined_straight.clone(), joined_arc.clone()]);
    let single = volume(&[one_layer(&joined_straight), one_layer(&joined_arc)]);

    assert!(
        (layered - single).abs() <= 1e-3 * single,
        "the layers {layered} should fill the same corner as one layer each {single}"
    );
}

#[test]
fn bent_wall_is_a_closed_mesh_that_follows_its_arcs() {
    // A quarter ring with outer radius 5 m: the mesh's corners on the curved faces lie on
    // the arcs, and its volume misses the exact one by the chords only.
    let (outer, inner, height) = (5.0, 4.76, 2.8);
    let diagonal = std::f64::consts::FRAC_1_SQRT_2;
    let solid = named_extrusion(
        Profile {
            z: 0.0,
            start: [outer, 0.0],
            segments: vec![
                Segment::Arc {
                    through: [outer * diagonal, outer * diagonal],
                    end: [0.0, outer],
                },
                Segment::Line { end: [0.0, inner] },
                Segment::Arc {
                    through: [inner * diagonal, inner * diagonal],
                    end: [inner, 0.0],
                },
                Segment::Line { end: [outer, 0.0] },
            ],
        },
        [0.0, 0.0, height],
    );

    let mesh = OpenCascadeEngine
        .tessellate(&solid, "wall-bent")
        .expect("the bent wall should become a display mesh");

    assert_closed_and_outward(&mesh);
    for vertex in mesh.positions.chunks_exact(3) {
        let radius = f64::from(vertex[0]).hypot(f64::from(vertex[1]));
        let on_an_arc = [outer, inner]
            .iter()
            .any(|arc| (radius - arc).abs() <= COORDINATE_TOLERANCE);
        assert!(
            on_an_arc,
            "vertex {vertex:?} should lie on one of the arcs, lies {radius} m from the centre"
        );
    }
    let exact = std::f64::consts::FRAC_PI_4 * (outer * outer - inner * inner) * height;
    let volume = signed_volume(&mesh);
    assert!(
        (volume - exact).abs() <= 1e-3 * exact,
        "volume {volume} should miss the exact {exact} by the chords only"
    );
}

#[test]
fn a_wall_with_two_layers_has_the_twelve_edges_of_each_layer() {
    // #617: along x from 0 to 4 m at y = 3 m, its left layer 0.1 m, its right one 0.14 m thick.
    let wall = WallBody {
        layer_thicknesses: vec![0.1, 0.14],
        layer_materials: vec![None, None],
        layer_priorities: vec![0, 0],
        layer_kinds: vec![LayerKind::Core, LayerKind::Core],
        ..second_wall("wall-layers")
    };

    let meshes = wall
        .display_meshes(&OpenCascadeEngine)
        .expect("the wall should become display meshes");

    assert_eq!(meshes.len(), 2, "one mesh per layer");
    for (mesh, [right, left]) in meshes.iter().zip([[3.02, 3.12], [2.88, 3.02]]) {
        assert_eq!(
            edge_keys(&segments(mesh)),
            edge_keys(&box_edges([0.0, right, 0.0], [4.0, left, 2.8])),
            "the layer between y = {right} and {left} should have the edges of its box"
        );
    }
}

#[test]
fn a_window_gives_every_layer_the_edges_of_its_rough_opening() {
    // #617: the hole of 1.2 × 1.2 m adds an outline on either face of the layer and the four
    // edges between its reveals.
    let wall = WallBody {
        openings: vec![window_with(WallSide::Left, Reveal::default())],
        ..second_wall("wall-window")
    };
    let [[from, _], [to, _]] = wall.openings[0].ends;

    let meshes = wall
        .display_meshes(&OpenCascadeEngine)
        .expect("the wall with its window should become a display mesh");

    let mut expected = box_edges([0.0, 2.88, 0.0], [4.0, 3.12, 2.8]);
    expected.extend(box_edges(
        [from, 2.88, wall.openings[0].bottom],
        [to, 3.12, wall.openings[0].top],
    ));
    assert_eq!(edge_keys(&segments(&meshes[0])), edge_keys(&expected));
}

#[test]
fn the_edges_of_an_arc_wall_follow_its_arcs() {
    // #617: a quarter circle around (8, 0) with a radius of 4 m, 0.24 m thick.
    let (outer, inner, height) = (4.12, 3.88, 2.8);
    let wall = WallBody {
        axis_start: [4.0, 0.0, 0.0],
        axis_end: [8.0, 4.0, 0.0],
        arc_angle: 90.0,
        ..second_wall("wall-arc")
    };

    let meshes = wall
        .display_meshes(&OpenCascadeEngine)
        .expect("the arc wall should become a display mesh");

    let radius = |point: DVec3| (point.x - 8.0).hypot(point.y);
    let (mut upright, mut across, mut along) = (0.0, 0.0, 0.0);
    for [a, b] in segments(&meshes[0]) {
        let length = a.distance(b);
        if (a.z - b.z).abs() > COORDINATE_TOLERANCE {
            upright += length;
        } else if (radius(a) - radius(b)).abs() > COORDINATE_TOLERANCE {
            across += length;
        } else {
            let arc = if radius(a) > 4.0 { outer } else { inner };
            assert!(
                (radius(a) - arc).abs() <= COORDINATE_TOLERANCE,
                "{a} should lie on the arc of {arc} m"
            );
            let sagitta = arc - radius((a + b) / 2.0);
            assert!(
                sagitta <= contract::CHORD_TOLERANCE + COORDINATE_TOLERANCE,
                "the chord from {a} to {b} should follow the arc of {arc} m, misses it by {sagitta}"
            );
            along += length;
        }
    }
    let close = |actual: f64, expected: f64, tolerance: f64| (actual - expected).abs() <= tolerance;
    assert!(
        close(upright, 4.0 * height, 1e-4),
        "only the four corners of the wall should have an upright edge, together {upright} m"
    );
    assert!(
        close(across, 4.0 * (outer - inner), 1e-4),
        "both ends should have an edge at the bottom and the top, together {across} m"
    );
    let arcs = std::f64::consts::PI * (outer + inner);
    assert!(
        close(along, arcs, 1e-3 * arcs),
        "the arcs at the bottom and the top should be {arcs} m long, are {along} m"
    );
}

#[test]
fn the_seam_of_a_union_in_a_plane_is_no_edge() {
    // #617: two boxes end to end share the face at x = 2 m; united they look like one box.
    let first = cuboid([0.0, 0.0, 0.0], [2.0, 0.24, 2.8]);
    let second = cuboid([2.0, 0.0, 0.0], [4.0, 0.24, 2.8]);

    let mesh = OpenCascadeEngine
        .tessellate(
            &Solid::Union(Box::new(first), Box::new(second)),
            "wall-seam",
        )
        .expect("the united boxes should become a display mesh");

    let segments = segments(&mesh);
    let on_seam = |point: DVec3| (point.x - 2.0).abs() <= COORDINATE_TOLERANCE;
    assert!(
        !segments.iter().any(|[a, b]| on_seam(*a) && on_seam(*b)),
        "no edge should run along the seam at x = 2: {segments:?}"
    );
    let length: f64 = segments.iter().map(|[a, b]| a.distance(*b)).sum();
    let expected = 4.0 * (4.0 + 0.24 + 2.8);
    assert!(
        (length - expected).abs() <= 1e-4,
        "the edges should be those of one box, {expected} m, are {length} m"
    );
}

#[test]
fn faces_that_meet_at_less_than_one_degree_have_no_edge_between_them() {
    // #617: one long side bends at x = 2 m, so the upright edge there lies between two faces
    // at that angle.
    for (bend, has_edge) in [(0.5_f64, false), (2.0, true)] {
        let rise = 2.0 * bend.to_radians().tan();
        let solid = extrusion(Profile::polygon(
            0.0,
            &[[0.0, 0.0], [2.0, 0.0], [4.0, rise], [4.0, 1.0], [0.0, 1.0]],
        ));

        let mesh = OpenCascadeEngine
            .tessellate(&solid, "wall-bend")
            .expect("the bent solid should become a display mesh");

        let at_bend = segments(&mesh).iter().any(|[a, b]| {
            [a, b]
                .iter()
                .all(|point| (point.x - 2.0).abs() <= COORDINATE_TOLERANCE && point.y < 0.5)
        });
        assert_eq!(at_bend, has_edge, "an edge at a bend of {bend}°");
    }
}

#[test]
fn a_round_solid_of_two_arcs_has_edges_at_its_rims_only() {
    // #617: the arcs run on into each other, so their upright seams are no edges.
    let solid = extrusion(Profile {
        z: 0.0,
        start: [1.0, 0.0],
        segments: vec![
            Segment::Arc {
                through: [0.0, 1.0],
                end: [-1.0, 0.0],
            },
            Segment::Arc {
                through: [0.0, -1.0],
                end: [1.0, 0.0],
            },
        ],
    });

    let mesh = OpenCascadeEngine
        .tessellate(&solid, "column")
        .expect("the round solid should become a display mesh");

    let segments = segments(&mesh);
    assert!(!segments.is_empty(), "the rims should be edges");
    for [a, b] in segments {
        assert!(
            (a.z - b.z).abs() <= COORDINATE_TOLERANCE,
            "the edge from {a} to {b} should run along a rim"
        );
    }
}

#[test]
fn profile_that_is_not_closed_is_reported_before_open_cascade() {
    let mut profile = rectangle();
    profile.segments.pop();

    assert_invalid(extrusion(profile), SolidDefect::NotClosed);
}

#[test]
fn profile_that_crosses_itself_is_reported_before_open_cascade() {
    for (name, corners) in [
        // A bow tie: the second and fourth side cross.
        (
            "bow tie",
            vec![[0.0, 0.0], [4.0, 0.24], [4.0, 0.0], [0.0, 0.24]],
        ),
        // A corner touching the opposite side.
        (
            "touching corner",
            vec![[0.0, 0.0], [4.0, 0.0], [4.0, 2.0], [2.0, 0.0], [0.0, 2.0]],
        ),
        // Two sides on top of each other, running back.
        ("fold", vec![[0.0, 0.0], [4.0, 0.0], [2.0, 0.0]]),
    ] {
        let solid = extrusion(Profile::polygon(0.0, &corners));

        assert_eq!(
            OpenCascadeEngine.tessellate(&solid, "wall-invalid"),
            Err(invalid(SolidDefect::SelfIntersecting)),
            "{name}"
        );
    }
}

#[test]
fn arc_that_crosses_a_line_of_its_profile_is_reported_before_open_cascade() {
    // A semicircle of radius 2 bulging upwards, closed by a line that cuts through it.
    let solid = extrusion(Profile {
        z: 0.0,
        start: [2.0, 0.0],
        segments: vec![
            Segment::Arc {
                through: [0.0, 2.0],
                end: [-2.0, 0.0],
            },
            Segment::Line { end: [0.0, 3.0] },
            Segment::Line { end: [2.0, 0.0] },
        ],
    });

    assert_eq!(
        OpenCascadeEngine.tessellate(&solid, "wall-invalid"),
        Err(invalid(SolidDefect::SelfIntersecting))
    );
}

#[test]
fn degenerate_segments_are_reported_before_open_cascade() {
    for (name, profile) in [
        (
            "no segment",
            Profile {
                z: 0.0,
                start: [0.0, 0.0],
                segments: Vec::new(),
            },
        ),
        (
            "segment shorter than the smallest dimension",
            Profile::polygon(
                0.0,
                &[
                    [0.0, 0.0],
                    [4.0, 0.0],
                    [4.0, 1e-7],
                    [4.0, 0.24],
                    [0.0, 0.24],
                ],
            ),
        ),
        (
            "arc through three points on one line",
            Profile {
                z: 0.0,
                start: [0.0, 0.0],
                segments: vec![
                    Segment::Arc {
                        through: [2.0, 0.0],
                        end: [4.0, 0.0],
                    },
                    Segment::Line { end: [4.0, 0.24] },
                    Segment::Line { end: [0.0, 0.24] },
                    Segment::Line { end: [0.0, 0.0] },
                ],
            },
        ),
    ] {
        assert_eq!(
            OpenCascadeEngine.tessellate(&extrusion(profile), "wall-invalid"),
            Err(invalid(SolidDefect::Degenerate)),
            "{name}"
        );
    }
}

#[test]
fn extrusion_that_does_not_point_upwards_is_reported_before_open_cascade() {
    for vector in [[0.0, 0.0, -2.8], [1.0, 0.0, 0.0], [0.0, 0.0, 1e-7]] {
        let solid = named_extrusion(rectangle(), vector);

        assert_eq!(
            OpenCascadeEngine.tessellate(&solid, "wall-invalid"),
            Err(invalid(SolidDefect::NotUpward)),
            "{vector:?}"
        );
    }
}

#[test]
fn coordinates_beyond_any_building_are_reported_before_open_cascade() {
    for (name, solid) in [
        (
            "profile",
            extrusion(Profile::polygon(
                0.0,
                &[[0.0, 0.0], [1e7, 0.0], [1e7, 0.24]],
            )),
        ),
        (
            "height of the profile",
            extrusion(Profile {
                z: f64::NAN,
                ..rectangle()
            }),
        ),
        ("vector", named_extrusion(rectangle(), [0.0, 0.0, 1e7])),
    ] {
        assert_eq!(
            OpenCascadeEngine.tessellate(&solid, "wall-invalid"),
            Err(invalid(SolidDefect::OutOfRange)),
            "{name}"
        );
    }
}

#[test]
fn invalid_operand_of_a_boolean_is_reported_before_open_cascade() {
    let open = || {
        let mut profile = rectangle();
        profile.segments.pop();
        Box::new(extrusion(profile))
    };
    let valid = || Box::new(extrusion(rectangle()));

    for solid in [
        Solid::Union(valid(), open()),
        Solid::Difference(open(), valid()),
    ] {
        assert_eq!(
            OpenCascadeEngine.tessellate(&solid, "wall-invalid"),
            Err(invalid(SolidDefect::NotClosed))
        );
    }
}

#[test]
fn placed_solid_with_skewed_axes_or_an_arch_too_flat_is_reported_before_open_cascade() {
    // An arched profile upright in a wall along x (#439): 1 m wide, springing at 1 m.
    let arch = |rise: f64| Profile {
        z: 0.0,
        start: [0.0, 0.0],
        segments: vec![
            Segment::Line { end: [1.0, 0.0] },
            Segment::Line { end: [1.0, 1.0] },
            Segment::Arc {
                through: [0.5, 1.0 + rise],
                end: [0.0, 1.0],
            },
            Segment::Line { end: [0.0, 0.0] },
        ],
    };
    let placed = |profile: Profile, y_axis: [f64; 3]| Solid::Placed {
        solid: Box::new(extrusion(profile)),
        placement: Placement {
            origin: [0.0, 0.12, 0.0],
            x_axis: [1.0, 0.0, 0.0],
            y_axis,
        },
    };

    assert!(
        OpenCascadeEngine
            .tessellate(&placed(arch(0.5), [0.0, 0.0, 1.0]), "window-arch")
            .is_ok()
    );
    for (name, solid, defect) in [
        (
            "skewed",
            placed(arch(0.5), [0.6, 0.0, 0.8]),
            SolidDefect::Skewed,
        ),
        (
            "not unit",
            placed(arch(0.5), [0.0, 0.0, 2.0]),
            SolidDefect::Skewed,
        ),
        (
            "flat arch",
            placed(arch(1e-7), [0.0, 0.0, 1.0]),
            SolidDefect::Degenerate,
        ),
    ] {
        assert_eq!(
            OpenCascadeEngine.tessellate(&solid, "wall-invalid"),
            Err(invalid(defect)),
            "{name}"
        );
    }
}

#[test]
fn extrusion_without_one_name_per_segment_is_reported_before_open_cascade() {
    let Solid::Extrude {
        profile,
        vector,
        mut names,
    } = extrusion(rectangle())
    else {
        unreachable!("an extrusion");
    };
    names.edges.pop();

    assert_invalid(
        Solid::Extrude {
            profile,
            vector,
            names,
        },
        SolidDefect::Unnamed,
    );
}

#[test]
fn plane_of_a_trim_without_normal_is_reported_before_open_cascade() {
    assert_invalid(
        trimmed(extrusion(rectangle()), [0.0, 0.0, 1.0], [0.0, 0.0, 0.0]),
        SolidDefect::ZeroNormal,
    );
}

#[test]
fn plane_of_a_trim_beyond_any_building_is_reported_before_open_cascade() {
    for (name, point, normal) in [
        ("point", [0.0, f64::NAN, 1.0], [0.0, 0.0, 1.0]),
        ("point", [0.0, 0.0, 1e7], [0.0, 0.0, 1.0]),
        ("normal", [0.0, 0.0, 1.0], [0.0, f64::INFINITY, 1.0]),
    ] {
        assert_eq!(
            OpenCascadeEngine.tessellate(
                &trimmed(extrusion(rectangle()), point, normal),
                "wall-invalid"
            ),
            Err(invalid(SolidDefect::OutOfRange)),
            "{name}"
        );
    }
}

#[test]
fn trim_that_cuts_the_whole_solid_away_is_reported_before_open_cascade() {
    for (name, point, normal) in [
        (
            "plane below the solid, facing up",
            [0.0, 0.0, -1.0],
            [0.0, 0.0, 1.0],
        ),
        (
            "plane on the bottom, facing up",
            [2.0, 0.1, 0.0],
            [0.0, 0.0, 1.0],
        ),
        (
            "plane less than the smallest dimension above the bottom",
            [0.0, 0.0, 1e-7],
            [0.0, 0.0, 1.0],
        ),
        (
            "plane beyond the end, facing back",
            [4.5, 0.0, 0.0],
            [-1.0, 0.0, 0.0],
        ),
    ] {
        assert_eq!(
            OpenCascadeEngine.tessellate(
                &trimmed(extrusion(rectangle()), point, normal),
                "wall-invalid"
            ),
            Err(invalid(SolidDefect::TrimmedAway)),
            "{name}"
        );
    }
}

#[test]
fn trim_that_keeps_only_the_bulge_of_an_arc_is_built() {
    // A semicircle of radius 2 bulging towards +y, trimmed at y = 1.9: only the cap of the
    // arc beyond the plane stays, though both ends of the arc lie on its front. Beyond
    // y = 2.1 nothing stays.
    let half_disc = || {
        extrusion(Profile {
            z: 0.0,
            start: [2.0, 0.0],
            segments: vec![
                Segment::Arc {
                    through: [0.0, 2.0],
                    end: [-2.0, 0.0],
                },
                Segment::Line { end: [2.0, 0.0] },
            ],
        })
    };

    let mesh = OpenCascadeEngine
        .tessellate(
            &trimmed(half_disc(), [0.0, 1.9, 0.0], [0.0, -1.0, 0.0]),
            "wall-arc",
        )
        .expect("the cap of the arc should stay");
    let (min, max) = mesh_bounds(&mesh);
    assert!(
        (min.y - 1.9).abs() < 1e-5 && (max.y - 2.0).abs() < contract::CHORD_TOLERANCE,
        "the mesh should reach from the plane to the arc, reaches from {min} to {max}"
    );
    assert_eq!(
        OpenCascadeEngine.tessellate(
            &trimmed(half_disc(), [0.0, 2.1, 0.0], [0.0, -1.0, 0.0]),
            "wall-invalid"
        ),
        Err(invalid(SolidDefect::TrimmedAway))
    );
}

#[test]
fn trim_whose_plane_misses_the_solid_keeps_it_whole() {
    let mesh = OpenCascadeEngine
        .tessellate(
            &trimmed(extrusion(rectangle()), [0.0, 0.0, 5.0], [0.0, 0.0, 1.0]),
            "wall-whole",
        )
        .expect("the whole solid should stay");

    assert!((signed_volume(&mesh) - 4.0 * 0.24 * 2.8).abs() < 1e-5);
    let names: Vec<&str> = mesh
        .groups
        .iter()
        .map(|group| group.name.as_str())
        .collect();
    assert_eq!(
        names,
        ["side-0", "side-1", "side-2", "side-3", "bottom", "top"],
        "the cut face should have no group"
    );
}

#[test]
fn invalid_solid_of_a_trim_is_reported_before_open_cascade() {
    let mut profile = rectangle();
    profile.segments.pop();

    assert_invalid(
        trimmed(extrusion(profile), [0.0, 0.0, 1.0], [0.0, 0.0, 0.0]),
        SolidDefect::NotClosed,
    );
}

#[test]
fn through_wall_of_a_t_joint_keeps_its_sides_over_both_pieces_of_its_layer() {
    // The through wall along x from 0 to 6, 0.2 thick around its axis; the butting wall of
    // higher priority comes up from (2, -3) and reaches through it, so the through wall's
    // layer lies in two pieces, from 0 to 1.9 and from 2.1 to 6.
    let through = WallBody {
        entity_id: "wall-a".to_string(),
        axis_start: [0.0, 0.0, 0.0],
        axis_end: [6.0, 0.0, 0.0],
        layer_thicknesses: vec![0.2],
        layer_priorities: vec![100],
        height: 3.0,
        reference_offset: 0.1,
        ..second_wall("wall-a")
    };
    let butting = WallBody {
        entity_id: "wall-b".to_string(),
        axis_start: [2.0, -3.0, 0.0],
        axis_end: [2.0, 0.0, 0.0],
        layer_priorities: vec![900],
        ..through.clone()
    };
    let through = WallBody {
        tees: vec![geometry::WallTee::Receives {
            partner: butting,
            partner_end: geometry::WallEnd::End,
        }],
        ..through
    };

    let meshes = through
        .display_meshes(&OpenCascadeEngine)
        .expect("the through wall should become a display mesh");

    assert_eq!(
        meshes.len(),
        1,
        "one display mesh for the layer and its pieces"
    );
    let mesh = &meshes[0];
    let mut names: Vec<&str> = mesh
        .groups
        .iter()
        .map(|group| group.name.as_str())
        .collect();
    names.sort_unstable();
    assert_eq!(
        names,
        ["bottom", "end", "left", "notch", "right", "start", "top"]
    );
    for (name, y) in [("left", 0.1), ("right", -0.1)] {
        let (corners, area) = group_triangles(mesh, name);
        assert!(
            corners
                .iter()
                .all(|corner| (corner.y - y).abs() <= COORDINATE_TOLERANCE),
            "`{name}` should lie on the face y = {y}"
        );
        assert!(
            corners.iter().any(|corner| corner.x < 1.0)
                && corners.iter().any(|corner| corner.x > 3.0),
            "`{name}` should reach over both pieces"
        );
        let expected = (1.9 + 3.9) * 3.0;
        assert!(
            (area - expected).abs() <= 1e-5 * expected,
            "`{name}` should cover both pieces, {expected} m², covers {area} m²"
        );
    }
}

/// The corners of the triangles of the group `name` and their total area.
fn group_triangles(mesh: &DisplayMesh, name: &str) -> (Vec<DVec3>, f64) {
    let group = mesh
        .groups
        .iter()
        .find(|group| group.name == name)
        .unwrap_or_else(|| panic!("the mesh should have the group `{name}`"));
    let vertex = |index: u32| {
        let at = index as usize * 3;
        Vec3::from_slice(&mesh.positions[at..at + 3]).as_dvec3()
    };
    let indices = &mesh.indices[group.start as usize..(group.start + group.count) as usize];
    let mut corners = Vec::new();
    let mut area = 0.0;
    for triangle in indices.chunks_exact(3) {
        let [a, b, c] = [0, 1, 2].map(|corner| vertex(triangle[corner]));
        area += (b - a).cross(c - a).length() / 2.0;
        corners.extend([a, b, c]);
    }
    (corners, area)
}

/// The model edges of the mesh as segments.
fn segments(mesh: &DisplayMesh) -> Vec<[DVec3; 2]> {
    mesh.edges
        .chunks_exact(6)
        .map(|ends| [0, 3].map(|at| Vec3::from_slice(&ends[at..at + 3]).as_dvec3()))
        .collect()
}

/// The twelve edges of the axis-parallel box from `min` to `max`.
fn box_edges(min: [f64; 3], max: [f64; 3]) -> Vec<[DVec3; 2]> {
    let corner = |upper: [bool; 3]| {
        DVec3::from_array([0, 1, 2].map(|axis| if upper[axis] { max[axis] } else { min[axis] }))
    };
    let mut edges = Vec::new();
    for axis in 0..3 {
        for (first, second) in [(false, false), (false, true), (true, false), (true, true)] {
            let mut from = [false; 3];
            from[(axis + 1) % 3] = first;
            from[(axis + 2) % 3] = second;
            let mut to = from;
            to[axis] = true;
            edges.push([corner(from), corner(to)]);
        }
    }
    edges
}

/// The segments in tenths of a millimetre, the ends of each and all of them sorted, so two
/// sets of edges compare whatever their order and direction.
fn edge_keys(segments: &[[DVec3; 2]]) -> Vec<[[i64; 3]; 2]> {
    let mut keys: Vec<[[i64; 3]; 2]> = segments
        .iter()
        .map(|ends| {
            let mut ends = ends.map(|end| end.to_array().map(|value| (value * 1e4).round() as i64));
            ends.sort_unstable();
            ends
        })
        .collect();
    keys.sort_unstable();
    keys
}

/// Footprint of a 4 m × 0.24 m wall.
fn rectangle() -> Profile {
    Profile::polygon(0.0, &[[0.0, 0.0], [4.0, 0.0], [4.0, 0.24], [0.0, 0.24]])
}

/// The profile extruded 2.8 m straight up.
fn extrusion(profile: Profile) -> Solid {
    named_extrusion(profile, [0.0, 0.0, 2.8])
}

/// The profile extruded along `vector`, its faces named `side-0`, `side-1` … after the
/// segments, `bottom` and `top`.
fn named_extrusion(profile: Profile, vector: [f64; 3]) -> Solid {
    Solid::Extrude {
        names: FaceNames {
            edges: (0..profile.segments.len())
                .map(|index| format!("side-{index}"))
                .collect(),
            bottom: "bottom".to_string(),
            top: "top".to_string(),
        },
        profile,
        vector,
    }
}

/// Axis-parallel box from `min` to `max`.
fn cuboid(min: [f64; 3], max: [f64; 3]) -> Solid {
    named_extrusion(
        Profile::polygon(
            min[2],
            &[
                [min[0], min[1]],
                [max[0], min[1]],
                [max[0], max[1]],
                [min[0], max[1]],
            ],
        ),
        [0.0, 0.0, max[2] - min[2]],
    )
}

/// The solid trimmed by the plane through `point` with the normal `normal`, its cut face
/// named `cut`.
fn trimmed(solid: Solid, point: [f64; 3], normal: [f64; 3]) -> Solid {
    Solid::Trim {
        solid: Box::new(solid),
        plane: Plane { point, normal },
        name: "cut".to_string(),
    }
}

fn invalid(defect: SolidDefect) -> GeometryError {
    GeometryError::InvalidSolid {
        entity_id: "wall-invalid".to_string(),
        defect,
    }
}

fn assert_invalid(solid: Solid, defect: SolidDefect) {
    assert_eq!(
        OpenCascadeEngine.tessellate(&solid, "wall-invalid"),
        Err(invalid(defect))
    );
}

/// A valid wall 3 m beside wall-001 with the same length, thickness and height; tests
/// change single values.
fn second_wall(entity_id: &str) -> WallBody {
    WallBody {
        openings: Vec::new(),
        entity_id: entity_id.to_string(),
        axis_start: [0.0, 3.0, 0.0],
        axis_end: [4.0, 3.0, 0.0],
        arc_angle: 0.0,
        layer_thicknesses: vec![0.24],
        layer_materials: vec![None],
        layer_priorities: vec![0],
        height: 2.8,
        reference_offset: 0.12,
        corners: Vec::new(),
        tees: Vec::new(),
        layer_kinds: vec![LayerKind::Core],
        inclination: 0.0,
    }
}

/// Project Record of a straight wall with the wall's values.
fn wall_record(wall: &WallBody) -> Value {
    json!({
        "id": wall.entity_id,
        "recordSchemaVersion": 1,
        "type": "wall",
        "role": "block",
        "layerRef": "layer-001",
        "references": { "baseStorey": "storey-ground" },
        "placement": {
            "coordinateFrame": "project",
            "axis": [wall.axis_start, wall.axis_end],
            "arcAngle": wall.arc_angle,
        },
        "parameters": {
            "height": wall.height,
            "thickness": wall.thickness(),
            "referenceSide": "free",
            "referenceOffset": wall.reference_offset,
            "inclination": wall.inclination,
        },
    })
}

/// Snapshot of a test project with wall-001 and the given wall. The kernel offers the
/// wall as typed wall parameters with exactly its values, so it reaches the engine as
/// given.
fn snapshot_with_wall(wall: &WallBody) -> ProjectSnapshot {
    let fixture = ProjectFixture::new();
    fixture.write(
        &format!("objects/{}/object.json", wall.entity_id),
        wall_record(wall).to_string(),
    );
    let snapshot = load_project(fixture.path()).expect("test project should load");
    let typed_walls: Vec<WallBody> = derive_wall_parameters(&snapshot)
        .iter()
        .map(WallBody::from)
        .collect();
    assert!(
        typed_walls.contains(wall),
        "the kernel should offer {} with the given values, offers {typed_walls:?}",
        wall.entity_id
    );
    snapshot
}

/// Display meshes of a test project with wall-001 and the given wall.
fn meshes_with_wall(wall: &WallBody) -> Vec<Result<DisplayMesh, GeometryError>> {
    wall_meshes(
        &OpenCascadeEngine,
        &DerivedModel::of(&snapshot_with_wall(wall)),
    )
}

/// Only the given wall fails, its solid invalid for the given defect.
fn assert_only_wall_fails(
    meshes: &[Result<DisplayMesh, GeometryError>],
    wall: &WallBody,
    defect: SolidDefect,
) {
    assert_only_error(
        meshes,
        &GeometryError::InvalidSolid {
            entity_id: wall.entity_id.clone(),
            defect,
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

/// The quantity `key` the kernel derives for the 3D Object `entity_id` (#318).
fn kernel_quantity(outputs: &DerivedProjectOutputs, entity_id: &str, key: &str) -> f64 {
    outputs
        .quantity_summaries()
        .iter()
        .find(|summary| summary.entity_id() == entity_id)
        .and_then(|summary| summary.quantity(key))
        .unwrap_or_else(|| panic!("the kernel should derive {key} of {entity_id}"))
}

/// The volumes the kernel derives for the layers of the slab `entity_id`, from the top down
/// (`layer<n>Volume`, #318).
fn kernel_layer_volumes(outputs: &DerivedProjectOutputs, entity_id: &str) -> Vec<f64> {
    let summary = outputs
        .quantity_summaries()
        .iter()
        .find(|summary| summary.entity_id() == entity_id)
        .expect("the kernel should derive the quantities of the slab");
    (1..)
        .map_while(|n| summary.quantity(&format!("layer{n}Volume")))
        .collect()
}

/// Bounding box and volume of the mesh match what the kernel derives for the same
/// 3D Object.
fn assert_matches_kernel(mesh: &DisplayMesh, outputs: &DerivedProjectOutputs) {
    assert_matches_kernel_within(mesh, outputs, COORDINATE_TOLERANCE, VOLUME_TOLERANCE);
}

/// Like [`assert_matches_kernel`], with the deviations allowed: `coordinate_tolerance` in
/// metres for the bounding box, `volume_tolerance` relative for the volume.
fn assert_matches_kernel_within(
    mesh: &DisplayMesh,
    outputs: &DerivedProjectOutputs,
    coordinate_tolerance: f64,
    volume_tolerance: f64,
) {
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
                <= coordinate_tolerance,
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
        (volume - kernel_volume).abs() <= volume_tolerance * kernel_volume,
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

#[test]
fn stairs_with_winders_are_closed_bodies_with_the_volume_of_the_kernel() {
    let l = |side: f64| json!([[0.0, 0.0], [2.5, 0.0], [2.5, side * 2.5]]);
    let u = |side: f64, across: f64| {
        json!([
            [0.0, 0.0],
            [2.5, 0.0],
            [2.5, side * across],
            [0.0, side * across]
        ])
    };
    let blunt = json!([[0.0, 0.0], [2.5, 0.0], [4.5, 1.2]]);
    for line in [
        l(1.0),
        l(-1.0),
        u(1.0, 1.0),
        u(1.0, 1.2),
        u(-1.0, 3.0),
        blunt,
    ] {
        for (construction, closed) in [
            ("solid", true),
            ("solid", false),
            ("stringer", true),
            ("stringer", false),
        ] {
            let parameters = json!({
                "form": "winder", "construction": construction, "riser": { "closed": closed }
            });
            let (mesh, outputs) = stair_mesh(line.clone(), parameters.clone());
            assert_matches_kernel(&mesh, &outputs);
            assert!(!group_names(&mesh).contains(&"landing-top"));
            handrail_mesh(&line, parameters, json!({}));
        }
    }
    // With the Walking Line on either side.
    for lies in ["left", "right"] {
        for side in [1.0, -1.0] {
            stair_mesh(
                l(side),
                json!({ "form": "winder", "walkingLineSide": lies }),
            );
        }
    }
}

#[test]
fn a_spiral_stair_has_the_volume_worked_out_by_hand() {
    // Waist 1.162615 m³, treads 0.173926 m³, column 0.347853 m³ (see `stair_module.rs` of the
    // kernel).
    for turn in ["left", "right"] {
        let (mesh, outputs) = stair_mesh(
            json!([[0.0, 0.0], [0.0, 0.7]]),
            json!({
                "form": "spiral", "spiral": { "turn": turn }, "riserCountOverride": 25,
                "tread": { "nosing": 0.0 }, "riser": { "closed": false }
            }),
        );
        assert_volume(signed_volume(&mesh), 1.684394, "the stair");
        assert_matches_kernel(&mesh, &outputs);
        assert!(group_names(&mesh).contains(&"column"));
    }
}

#[test]
fn spiral_stairs_are_closed_bodies_for_either_turn_and_any_angle() {
    let line = json!([[0.3, 0.1], [0.3, 0.8]]);
    for turn in ["left", "right"] {
        for angle in [100.0, 270.0, 360.0, 450.0] {
            for construction in ["solid", "stringer"] {
                let parameters = json!({
                    "form": "spiral", "spiral": { "turn": turn, "angle": angle },
                    "construction": construction
                });
                let (mesh, outputs) = stair_mesh(line.clone(), parameters.clone());
                assert_matches_kernel(&mesh, &outputs);
                handrail_mesh(&line, parameters, json!({}));
            }
        }
    }
}
