//! The ID of a 3D Object begins with the prefix of its Component Kind and a hyphen; one that
//! does not is the Validation Error `idPrefixMismatch` (#356). The prefix comes from the
//! module of the kind (ADR 0010).

use project_kernel::{
    ComponentKind, ValidationSeverity, component_module, load_project, validate_project,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WINDOW_AS_WALL: &str = r#"{"id":"wall-009","recordSchemaVersion":1,"type":"window","role":"subblock","layerRef":"layer-001","references":{"hostRef":"wall-001"},"placement":{"coordinateFrame":"host"},"parameters":{"opening":{"centerDistanceAlongHost":2,"width":1,"height":1},"sillHeight":1}}"#;

fn mismatches(fixture: &ProjectFixture) -> Vec<(ValidationSeverity, Option<String>, String)> {
    let snapshot = load_project(fixture.path()).expect("fixture should load");
    validate_project(&snapshot)
        .diagnostics()
        .iter()
        .filter(|diagnostic| diagnostic.code() == Some("idPrefixMismatch"))
        .map(|diagnostic| {
            (
                diagnostic.severity(),
                diagnostic.project_entity_id().map(str::to_string),
                diagnostic.message().to_string(),
            )
        })
        .collect()
}

#[test]
fn a_window_named_wall_009_is_an_id_prefix_mismatch_naming_the_id() {
    let fixture = ProjectFixture::new();
    fixture.write("objects/wall-001/wall-009.json", WINDOW_AS_WALL);

    let found = mismatches(&fixture);

    assert_eq!(found.len(), 1);
    assert_eq!(found[0].0, ValidationSeverity::Error);
    assert_eq!(found[0].1.as_deref(), Some("wall-009"));
    assert!(found[0].2.contains("wall-009"), "{}", found[0].2);
    assert!(found[0].2.contains("window-"), "{}", found[0].2);
}

#[test]
fn a_window_named_window_009_is_no_mismatch() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/wall-001/window-009.json",
        WINDOW_AS_WALL.replace("wall-009", "window-009"),
    );

    assert!(mismatches(&fixture).is_empty());
}

#[test]
fn every_component_kind_names_its_prefix_in_its_module() {
    let prefixes = ComponentKind::KNOWN
        .iter()
        .map(|kind| component_module(kind).unwrap().id_prefix())
        .collect::<Vec<_>>();

    assert_eq!(
        prefixes,
        [
            "wall", "slab", "window", "door", "freeform", "generic", "part", "stair"
        ]
    );
}
