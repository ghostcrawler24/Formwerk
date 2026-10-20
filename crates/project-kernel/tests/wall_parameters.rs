//! Typed wall parameters (ADR 0004): the Project Kernel offers every wall whose values are
//! readable with ID, Base Storey, axis, thickness, height and a cache key, so the geometry
//! builds walls without reading Project Records.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use project_kernel::{
    DerivedOutputKind, ProjectSnapshot, ReferenceSide, ValidationSeverity, WallParameters,
    derive_project_outputs, derive_wall_parameters, load_project, validate_project,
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
    // Until M3 a wall that only references an assembly gets the kernel's standard
    // thickness. Its value is a known deviation (#1) this test leaves open; it only asks
    // for the thickness the kernel also gives the wall's quantities.
    assert!(assembly.thickness() > 0.0);
    assert_eq!(
        Some(assembly.thickness()),
        quantity(&snapshot, "wall-assembly-001", "thickness")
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
    let fixture = ProjectFixture::empty_project();
    fixture.write("objects/wall-direct-001/object.json", WALL_DIRECT);
    fixture.write("objects/wall-assembly-001/object.json", WALL_ASSEMBLY);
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
