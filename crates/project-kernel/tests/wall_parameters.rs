//! Typed wall parameters (ADR 0004): the Project Kernel offers every wall whose values are
//! readable with ID, Base Storey, axis, thickness, height and a cache key, so the geometry
//! builds walls without reading Project Records.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use project_kernel::{
    DerivedOutputKind, LayerKind, ProjectSnapshot, ReferenceSide, ValidationSeverity,
    WallParameters, derive_project_outputs, derive_wall_parameters, load_project, validate_project,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WALL_DIRECT: &str =
    include_str!("../../../fixtures/valid-thickness-rules/objects/wall-direct-001/object.json");
const WALL_ASSEMBLY: &str =
    include_str!("../../../fixtures/valid-thickness-rules/objects/wall-assembly-001/object.json");

type WallValues<'a> = (&'a str, &'a str, [[f64; 3]; 2], f64, f64);

#[test]
fn walls_with_direct_thickness_and_with_assembly_reference_have_typed_parameters() {
    let snapshot =
        load_project(fixture_path("valid-thickness-rules")).expect("fixture should load");

    let walls = derive_wall_parameters(&snapshot);

    // The slabs of the fixture have no wall parameters.
    let [assembly, direct] = walls.as_slice() else {
        panic!("the fixture should have two walls with typed parameters: {walls:?}");
    };
    assert_eq!(
        wall_values(direct),
        (
            "wall-direct-001",
            "storey-ground",
            [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]],
            0.24,
            2.8,
        )
    );
    assert_eq!(
        (
            assembly.entity_id(),
            assembly.base_storey(),
            assembly.axis(),
            assembly.height(),
        ),
        (
            "wall-assembly-001",
            "storey-ground",
            [[0.0, 1.0, 0.0], [4.0, 1.0, 0.0]],
            2.8,
        )
    );
    // The assembly's three layers, from the left face to the right one, with the
    // Building Material, its Surface and its priority; together 0.23 m.
    assert_eq!(
        layer_values(assembly),
        [
            (
                0.015,
                Some("material-white-plaster"),
                Some("surface-plaster"),
                200,
                LayerKind::Finish
            ),
            (
                0.2,
                Some("material-concrete"),
                Some("surface-concrete"),
                900,
                LayerKind::Core
            ),
            (
                0.015,
                Some("material-white-plaster"),
                Some("surface-plaster"),
                200,
                LayerKind::Finish
            ),
        ]
    );
    assert_eq!(assembly.thickness(), 0.23);
    // A wall with direct thickness is one core layer with its optional Building Material.
    assert_eq!(
        layer_values(direct),
        [(
            0.24,
            Some("material-white-plaster"),
            Some("surface-plaster"),
            200,
            LayerKind::Core
        )]
    );
    // Bounding box and quantities use the total thickness.
    assert_eq!(
        quantity(&snapshot, "wall-assembly-001", "thickness"),
        Some(0.23)
    );
    assert_eq!(
        quantity(&snapshot, "wall-assembly-001", "volume"),
        Some(round(4.0 * 2.8 * 0.23))
    );
    assert_eq!(
        bounding_box(&snapshot, "wall-assembly-001"),
        ([0.0, 0.885, 0.0], [4.0, 1.115, 2.8])
    );
    for wall in &walls {
        let metadata = wall.metadata();
        assert_eq!(metadata.project_entity_id(), wall.entity_id());
        assert_eq!(metadata.output_kind(), DerivedOutputKind::WallParameters);
        assert!(
            metadata
                .cache_key()
                .starts_with(&format!("{}:", wall.entity_id())),
            "cache key {} should start with the wall's ID",
            metadata.cache_key()
        );
    }
}

#[test]
fn cache_key_changes_with_its_wall_and_stays_when_only_another_wall_changes() {
    let fixture = fixture_copy_with_walls();
    let original = cache_keys(&fixture);

    fixture.write(
        "objects/wall-direct-001/object.json",
        changed(WALL_DIRECT, r#""thickness": 0.24"#, r#""thickness": 0.3"#),
    );
    let direct_changed = cache_keys(&fixture);

    fixture.write(
        "objects/wall-assembly-001/object.json",
        changed(WALL_ASSEMBLY, r#""height": 2.8"#, r#""height": 3.0"#),
    );
    let assembly_changed = cache_keys(&fixture);

    assert_eq!(
        cache_keys(&fixture),
        assembly_changed,
        "same project, same keys"
    );
    assert_ne!(
        direct_changed["wall-direct-001"],
        original["wall-direct-001"]
    );
    assert_eq!(
        direct_changed["wall-assembly-001"],
        original["wall-assembly-001"]
    );
    assert_ne!(
        assembly_changed["wall-assembly-001"],
        direct_changed["wall-assembly-001"]
    );
    assert_eq!(
        assembly_changed["wall-direct-001"],
        direct_changed["wall-direct-001"]
    );
}

#[test]
fn only_walls_with_readable_values_have_typed_parameters_even_when_they_are_invalid() {
    // The fixture keeps the valid wall-001 from minimal-valid-project.
    let fixture = ProjectFixture::new();
    let storey = r#"{"baseStorey":"storey-ground"}"#;
    let parameters = r#"{"height":2.8,"thickness":0.24}"#;
    // Readable, but Validation Errors: the engine decides whether it can build them.
    write_wall(
        &fixture,
        "wall-sloped",
        storey,
        "[[0,1,0],[4,1,1]]",
        parameters,
    );
    write_wall(
        &fixture,
        "wall-zero-height",
        storey,
        "[[0,2,0],[4,2,0]]",
        r#"{"height":0,"thickness":0.24}"#,
    );
    // Not readable.
    write_wall(
        &fixture,
        "wall-axis-malformed",
        storey,
        "[[0,3,0],[4,3]]",
        parameters,
    );
    write_wall(
        &fixture,
        "wall-height-as-text",
        storey,
        "[[0,4,0],[4,4,0]]",
        r#"{"height":"2.8","thickness":0.24}"#,
    );
    write_wall(
        &fixture,
        "wall-without-thickness",
        storey,
        "[[0,5,0],[4,5,0]]",
        r#"{"height":2.8}"#,
    );
    write_wall(
        &fixture,
        "wall-without-base-storey",
        "{}",
        "[[0,6,0],[4,6,0]]",
        parameters,
    );
    let snapshot = load_project(fixture.path()).expect("test project should load");

    let walls = derive_wall_parameters(&snapshot);

    assert_eq!(
        walls.iter().map(wall_values).collect::<Vec<_>>(),
        [
            (
                "wall-001",
                "storey-ground",
                [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]],
                0.24,
                2.8,
            ),
            (
                "wall-sloped",
                "storey-ground",
                [[0.0, 1.0, 0.0], [4.0, 1.0, 1.0]],
                0.24,
                2.8,
            ),
            (
                "wall-zero-height",
                "storey-ground",
                [[0.0, 2.0, 0.0], [4.0, 2.0, 0.0]],
                0.24,
                0.0,
            ),
        ]
    );
    // No wall gets lost silently: the kernel reports each wall without typed parameters.
    let report = validate_project(&snapshot);
    for entity_id in [
        "wall-axis-malformed",
        "wall-height-as-text",
        "wall-without-thickness",
        "wall-without-base-storey",
    ] {
        assert!(
            report.diagnostics().iter().any(|diagnostic| {
                diagnostic.severity() == ValidationSeverity::Error
                    && diagnostic.project_entity_id() == Some(entity_id)
            }),
            "{entity_id} should have a Validation Error"
        );
    }
}

#[test]
fn typed_parameters_carry_the_reference_side_and_an_unknown_one_is_not_readable() {
    let fixture = ProjectFixture::empty_project();
    let storey = r#"{"baseStorey":"storey-ground"}"#;
    for (id, reference_side) in [
        ("wall-left", r#","referenceSide":"left""#),
        ("wall-right", r#","referenceSide":"right""#),
        ("wall-center", r#","referenceSide":"center""#),
        ("wall-without-reference-side", ""),
        ("wall-centered", r#","referenceSide":"centered""#),
    ] {
        write_wall(
            &fixture,
            id,
            storey,
            "[[0,0,0],[4,0,0]]",
            &format!(r#"{{"height":2.8,"thickness":0.24{reference_side}}}"#),
        );
    }
    let snapshot = load_project(fixture.path()).expect("test project should load");

    let walls = derive_wall_parameters(&snapshot);

    assert_eq!(
        walls
            .iter()
            .map(|wall| (wall.entity_id(), wall.reference_side()))
            .collect::<Vec<_>>(),
        [
            ("wall-center", ReferenceSide::Center),
            ("wall-left", ReferenceSide::Left),
            ("wall-right", ReferenceSide::Right),
            ("wall-without-reference-side", ReferenceSide::Center),
        ]
    );
    assert!(
        validate_project(&snapshot)
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.project_entity_id() == Some("wall-centered")),
        "the wall without typed parameters should have a Validation Error"
    );
}

#[test]
fn typed_parameters_carry_the_reference_line_as_distance_from_the_left_face() {
    // The Assembly of wall-assembly-001: 0.015 plaster, 0.2 concrete, 0.015 plaster.
    let fixture = fixture_copy_with_walls();
    for (id, reference) in [
        ("wall-left", r#""referenceSide":"left""#),
        ("wall-center", r#""referenceSide":"center""#),
        ("wall-right", r#""referenceSide":"right""#),
        (
            "wall-layer-1",
            r#""referenceSide":"layer","referenceLayerBoundary":1"#,
        ),
        (
            "wall-layer-2",
            r#""referenceSide":"layer","referenceLayerBoundary":2"#,
        ),
        (
            "wall-free",
            r#""referenceSide":"free","referenceOffset":0.1"#,
        ),
    ] {
        write_wall(
            &fixture,
            id,
            r#"{"baseStorey":"storey-ground"}"#,
            "[[0,1,0],[4,1,0]]",
            &format!(r#"{{"height":2.8,"assemblyRef":"assembly-exterior-wall",{reference}}}"#),
        );
    }
    let snapshot = load_project(fixture.path()).expect("test project should load");
    assert_eq!(
        diagnostics_of(&snapshot, "wall-"),
        Vec::<String>::new(),
        "all reference lines are valid"
    );

    let walls = derive_wall_parameters(&snapshot);

    let offsets = walls
        .iter()
        .filter(|wall| {
            wall.entity_id() != "wall-direct-001" && wall.entity_id() != "wall-assembly-001"
        })
        .map(|wall| {
            (
                wall.entity_id(),
                wall.reference_side(),
                round(wall.reference_offset()),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        offsets,
        [
            ("wall-center", ReferenceSide::Center, 0.115),
            ("wall-free", ReferenceSide::Free(0.1), 0.1),
            ("wall-layer-1", ReferenceSide::Layer(1), 0.015),
            ("wall-layer-2", ReferenceSide::Layer(2), 0.215),
            ("wall-left", ReferenceSide::Left, 0.0),
            ("wall-right", ReferenceSide::Right, 0.23),
        ]
    );
    // The axis runs along x, so the left face lies at y = 1 + 0.015 and the right one
    // 0.23 further towards −y.
    assert_eq!(
        bounding_box(&snapshot, "wall-layer-1"),
        ([0.0, 0.785, 0.0], [4.0, 1.015, 2.8])
    );
}

#[test]
fn a_layer_boundary_or_free_offset_outside_the_wall_is_a_validation_error() {
    let assembly = r#""height":2.8,"assemblyRef":"assembly-exterior-wall""#;
    let direct = r#""height":2.8,"thickness":0.24"#;
    let boundary_message = "wall {id} parameters.referenceLayerBoundary must be a whole number from 1 to 2, a boundary between two layers of its Assembly";
    let offset_message =
        "wall {id} parameters.referenceOffset must be a number from 0 to 0.23, its total thickness";
    for (id, parameters, message) in [
        (
            "wall-boundary-missing",
            format!(r#"{assembly},"referenceSide":"layer""#),
            boundary_message,
        ),
        (
            "wall-boundary-zero",
            format!(r#"{assembly},"referenceSide":"layer","referenceLayerBoundary":0"#),
            boundary_message,
        ),
        (
            "wall-boundary-too-big",
            format!(r#"{assembly},"referenceSide":"layer","referenceLayerBoundary":3"#),
            boundary_message,
        ),
        (
            "wall-boundary-fraction",
            format!(r#"{assembly},"referenceSide":"layer","referenceLayerBoundary":1.5"#),
            boundary_message,
        ),
        (
            "wall-layer-direct",
            format!(r#"{direct},"referenceSide":"layer","referenceLayerBoundary":1"#),
            "wall {id} parameters.referenceSide layer needs an Assembly (parameters.assemblyRef)",
        ),
        (
            "wall-offset-missing",
            format!(r#"{assembly},"referenceSide":"free""#),
            offset_message,
        ),
        (
            "wall-offset-negative",
            format!(r#"{assembly},"referenceSide":"free","referenceOffset":-0.01"#),
            offset_message,
        ),
        (
            "wall-offset-too-big",
            format!(r#"{assembly},"referenceSide":"free","referenceOffset":0.24"#),
            offset_message,
        ),
        (
            "wall-stray-boundary",
            format!(r#"{assembly},"referenceSide":"left","referenceLayerBoundary":1"#),
            "wall {id} parameters.referenceLayerBoundary applies only with referenceSide layer",
        ),
        (
            "wall-stray-offset",
            format!(
                r#"{assembly},"referenceSide":"layer","referenceLayerBoundary":1,"referenceOffset":0.1"#
            ),
            "wall {id} parameters.referenceOffset applies only with referenceSide free",
        ),
    ] {
        let fixture = fixture_copy_with_walls();
        write_wall(
            &fixture,
            id,
            r#"{"baseStorey":"storey-ground"}"#,
            "[[0,1,0],[4,1,0]]",
            &format!("{{{parameters}}}"),
        );
        let snapshot = load_project(fixture.path()).expect("test project should load");

        assert_eq!(
            diagnostics_of(&snapshot, id),
            [message.replace("{id}", id)],
            "{id}"
        );
    }
}

#[test]
fn a_layer_boundary_the_assembly_no_longer_has_is_a_validation_error() {
    let fixture = fixture_copy_with_walls();
    write_wall(
        &fixture,
        "wall-layer-2",
        r#"{"baseStorey":"storey-ground"}"#,
        "[[0,1,0],[4,1,0]]",
        r#"{"height":2.8,"assemblyRef":"assembly-exterior-wall","referenceSide":"layer","referenceLayerBoundary":2}"#,
    );
    let assemblies = include_str!("../../../fixtures/valid-thickness-rules/cad/assemblies.json");
    // The Assembly loses its last plaster layer: there is no boundary 2 any more.
    fixture.write(
        "cad/assemblies.json",
        changed(
            assemblies,
            r#"{ "materialRef": "material-concrete", "thickness": 0.2, "kind": "core" },
        { "materialRef": "material-white-plaster", "thickness": 0.015, "kind": "finish" }"#,
            r#"{ "materialRef": "material-concrete", "thickness": 0.2, "kind": "core" }"#,
        ),
    );
    let snapshot = load_project(fixture.path()).expect("test project should load");

    assert_eq!(
        diagnostics_of(&snapshot, "wall-layer-2"),
        [
            "wall wall-layer-2 parameters.referenceLayerBoundary must be a whole number from 1 to 1, a boundary between two layers of its Assembly"
        ]
    );
}

/// The messages of the Validation Errors of the 3D Objects whose ID starts with `prefix`.
fn diagnostics_of(snapshot: &ProjectSnapshot, prefix: &str) -> Vec<String> {
    validate_project(snapshot)
        .diagnostics()
        .iter()
        .filter(|diagnostic| {
            diagnostic.severity() == ValidationSeverity::Error
                && diagnostic
                    .project_entity_id()
                    .is_some_and(|id| id.starts_with(prefix))
        })
        .map(|diagnostic| diagnostic.message().to_string())
        .collect()
}

#[test]
fn a_wall_with_direct_thickness_and_without_building_material_is_one_layer_without_one() {
    let fixture = ProjectFixture::empty_project();
    write_wall(
        &fixture,
        "wall-001",
        r#"{"baseStorey":"storey-ground"}"#,
        "[[0,0,0],[4,0,0]]",
        r#"{"height":2.8,"thickness":0.3}"#,
    );
    let snapshot = load_project(fixture.path()).expect("test project should load");

    let walls = derive_wall_parameters(&snapshot);

    assert_eq!(walls.len(), 1);
    assert_eq!(
        layer_values(&walls[0]),
        [(0.3, None, None, 0, LayerKind::Core)]
    );
    assert_eq!(walls[0].thickness(), 0.3);
}

#[test]
fn a_wall_whose_assembly_or_building_material_is_missing_has_no_typed_parameters() {
    let fixture = fixture_copy_with_walls();
    let storey = r#"{"baseStorey":"storey-ground"}"#;
    write_wall(
        &fixture,
        "wall-missing-assembly",
        storey,
        "[[0,2,0],[4,2,0]]",
        r#"{"height":2.8,"assemblyRef":"assembly-999"}"#,
    );
    write_wall(
        &fixture,
        "wall-missing-material",
        storey,
        "[[0,3,0],[4,3,0]]",
        r#"{"height":2.8,"thickness":0.24,"materialRef":"material-999"}"#,
    );
    let snapshot = load_project(fixture.path()).expect("test project should load");

    let walls = derive_wall_parameters(&snapshot);

    assert_eq!(
        walls
            .iter()
            .map(WallParameters::entity_id)
            .collect::<Vec<_>>(),
        ["wall-assembly-001", "wall-direct-001"]
    );
    let report = validate_project(&snapshot);
    for entity_id in ["wall-missing-assembly", "wall-missing-material"] {
        assert!(
            report.diagnostics().iter().any(|diagnostic| {
                diagnostic.severity() == ValidationSeverity::Error
                    && diagnostic.project_entity_id() == Some(entity_id)
            }),
            "{entity_id} should have a Validation Error"
        );
    }
}

#[test]
fn cache_key_changes_with_assembly_building_material_and_surface_of_the_wall_only() {
    let fixture = fixture_copy_with_walls();
    let materials =
        include_str!("../../../fixtures/valid-thickness-rules/cad/building-materials.json");
    let surfaces = include_str!("../../../fixtures/valid-thickness-rules/cad/surfaces.json");
    let assemblies = include_str!("../../../fixtures/valid-thickness-rules/cad/assemblies.json");
    let original = cache_keys(&fixture);

    // Only wall-assembly-001 has concrete.
    fixture.write(
        "cad/building-materials.json",
        changed(materials, r#""priority": 900"#, r#""priority": 950"#),
    );
    let concrete_changed = cache_keys(&fixture);
    fixture.write("cad/building-materials.json", materials);
    // Both walls have plaster and its Surface.
    fixture.write(
        "cad/surfaces.json",
        changed(
            surfaces,
            r##""color": "#f5f5f0""##,
            r##""color": "#ffffff""##,
        ),
    );
    let plaster_surface_changed = cache_keys(&fixture);
    fixture.write("cad/surfaces.json", surfaces);
    // Only wall-assembly-001 has the exterior wall assembly.
    fixture.write(
        "cad/assemblies.json",
        changed(assemblies, r#""thickness": 0.2,"#, r#""thickness": 0.24,"#),
    );
    let assembly_changed = cache_keys(&fixture);

    assert_ne!(
        concrete_changed["wall-assembly-001"],
        original["wall-assembly-001"]
    );
    assert_eq!(
        concrete_changed["wall-direct-001"],
        original["wall-direct-001"]
    );
    assert_ne!(
        plaster_surface_changed["wall-assembly-001"],
        original["wall-assembly-001"]
    );
    assert_ne!(
        plaster_surface_changed["wall-direct-001"],
        original["wall-direct-001"]
    );
    assert_ne!(
        assembly_changed["wall-assembly-001"],
        original["wall-assembly-001"]
    );
    assert_eq!(
        assembly_changed["wall-direct-001"],
        original["wall-direct-001"]
    );
}

#[test]
fn cache_key_changes_with_the_connected_walls_and_their_building_materials() {
    let fixture = fixture_copy_with_walls();
    let materials =
        include_str!("../../../fixtures/valid-thickness-rules/cad/building-materials.json");
    // The end of wall-direct-001 is connected to the start of wall-assembly-001 (L corner);
    // wall-other is connected to neither.
    let direct = changed(
        WALL_DIRECT,
        r#""baseStorey": "storey-ground""#,
        r#""baseStorey": "storey-ground", "connections": { "end": [{ "wallRef": "wall-assembly-001", "end": "start" }] }"#,
    );
    let assembly = changed(
        WALL_ASSEMBLY,
        r#""baseStorey": "storey-ground""#,
        r#""baseStorey": "storey-ground", "connections": { "start": [{ "wallRef": "wall-direct-001", "end": "end" }] }"#,
    );
    fixture.write("objects/wall-direct-001/object.json", &direct);
    fixture.write("objects/wall-assembly-001/object.json", &assembly);
    let other_parameters = r#"{"height":2.8,"thickness":0.24}"#;
    let storey = r#"{"baseStorey":"storey-ground"}"#;
    write_wall(
        &fixture,
        "wall-other",
        storey,
        "[[0,5,0],[4,5,0]]",
        other_parameters,
    );
    let original = cache_keys(&fixture);

    write_wall(
        &fixture,
        "wall-other",
        storey,
        "[[0,6,0],[4,6,0]]",
        other_parameters,
    );
    let other_changed = cache_keys(&fixture);
    fixture.write(
        "objects/wall-assembly-001/object.json",
        changed(&assembly, r#""height": 2.8"#, r#""height": 3.0"#),
    );
    let partner_changed = cache_keys(&fixture);
    fixture.write("objects/wall-assembly-001/object.json", &assembly);
    // Only wall-assembly-001 has concrete.
    fixture.write(
        "cad/building-materials.json",
        changed(materials, r#""priority": 900"#, r#""priority": 950"#),
    );
    let partner_material_changed = cache_keys(&fixture);

    assert_eq!(
        other_changed["wall-direct-001"],
        original["wall-direct-001"]
    );
    assert_ne!(other_changed["wall-other"], original["wall-other"]);
    assert_ne!(
        partner_changed["wall-direct-001"],
        original["wall-direct-001"]
    );
    assert_ne!(
        partner_material_changed["wall-direct-001"],
        original["wall-direct-001"]
    );
    assert_eq!(
        partner_material_changed["wall-other"],
        other_changed["wall-other"]
    );
}

type LayerValues<'a> = (f64, Option<&'a str>, Option<&'a str>, u32, LayerKind);

/// Thickness, Building Material, its Surface, priority and Schichtart of each layer.
fn layer_values(wall: &WallParameters) -> Vec<LayerValues<'_>> {
    wall.layers()
        .iter()
        .map(|layer| {
            (
                layer.thickness(),
                layer.material(),
                layer.surface(),
                layer.priority(),
                layer.kind(),
            )
        })
        .collect()
}

/// The bounding box of the 3D Object `entity_id` as the kernel derives it, rounded to
/// 1e-9 m.
fn bounding_box(snapshot: &ProjectSnapshot, entity_id: &str) -> ([f64; 3], [f64; 3]) {
    let outputs = derive_project_outputs(snapshot);
    let bounding_box = outputs
        .bounding_geometry()
        .iter()
        .find(|geometry| geometry.entity_id() == entity_id)
        .expect("the kernel should derive the bounding box")
        .bounding_box();
    let rounded = |point: &[f64; 3]| point.map(|value| (value * 1e9).round() / 1e9);
    (rounded(bounding_box.min()), rounded(bounding_box.max()))
}

fn round(value: f64) -> f64 {
    (value * 1_000_000.0).round() / 1_000_000.0
}

/// An empty project with the CAD Attributes and the two walls of the fixture
/// `valid-thickness-rules`.
fn fixture_copy_with_walls() -> ProjectFixture {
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
    fixture.write("objects/wall-direct-001/object.json", WALL_DIRECT);
    fixture.write("objects/wall-assembly-001/object.json", WALL_ASSEMBLY);
    fixture
}

fn wall_values(wall: &WallParameters) -> WallValues<'_> {
    (
        wall.entity_id(),
        wall.base_storey(),
        wall.axis(),
        wall.thickness(),
        wall.height(),
    )
}

/// The quantity `name` of the 3D Object `entity_id` as the kernel derives it.
fn quantity(snapshot: &ProjectSnapshot, entity_id: &str, name: &str) -> Option<f64> {
    derive_project_outputs(snapshot)
        .quantity_summaries()
        .iter()
        .find(|summary| summary.entity_id() == entity_id)
        .and_then(|summary| summary.quantity(name))
}

/// Cache key of every wall of the test project by its ID.
fn cache_keys(fixture: &ProjectFixture) -> BTreeMap<String, String> {
    let snapshot = load_project(fixture.path()).expect("test project should load");
    derive_wall_parameters(&snapshot)
        .iter()
        .map(|wall| {
            (
                wall.entity_id().to_string(),
                wall.metadata().cache_key().to_string(),
            )
        })
        .collect()
}

/// The record text with exactly one occurrence of `from` replaced.
fn changed(record: &str, from: &str, to: &str) -> String {
    assert_eq!(record.matches(from).count(), 1, "{from} should occur once");
    record.replace(from, to)
}

fn write_wall(fixture: &ProjectFixture, id: &str, references: &str, axis: &str, parameters: &str) {
    fixture.write(
        &format!("objects/{id}/object.json"),
        format!(
            r#"{{"id":"{id}","recordSchemaVersion":1,"type":"wall","role":"block","layerRef":"layer-001","references":{references},"placement":{{"coordinateFrame":"project","axis":{axis}}},"parameters":{parameters}}}"#
        ),
    );
}

fn fixture_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name)
}
