//! The Kennwerte of a component (#284) at Seam A (ADR 0001): the short list of values each
//! Component Kind gives the overview of the AI, so that it needs `read_component` for few
//! orders. Lengths in metres, rounded to the millimetre.

use project_kernel::{ComponentKind, ProjectSnapshot, component_module, load_project};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const MULTILAYER: &str = "../../fixtures/valid-multilayer-joints";
const HOSTED_OPENING: &str = "../../fixtures/valid-wall-hosted-opening";

fn key_values(snapshot: &ProjectSnapshot, id: &str) -> Value {
    let object = snapshot
        .objects()
        .iter()
        .find(|object| object.id() == id)
        .expect("the object is in the project");
    let json = snapshot
        .record(object.record_path())
        .and_then(|record| record.json())
        .expect("the record is JSON");
    let module = component_module(object.kind()).expect("a known kind has a module");
    Value::Object(
        module
            .key_values(snapshot, json)
            .into_iter()
            .map(|(key, value)| (key.to_string(), value))
            .collect(),
    )
}

#[test]
fn a_wall_with_an_assembly_and_a_connected_wall_gives_length_height_assembly_and_connections() {
    let snapshot = load_project(MULTILAYER).expect("fixture should load");

    assert_eq!(
        key_values(&snapshot, "wall-exterior-001"),
        json!({
            "length": 4.0,
            "height": 2.8,
            "assembly": { "id": "assembly-exterior-wall", "name": "Außenwand" },
            "referenceSide": "center",
            "connectedAtEnd": ["wall-corner-001"],
        })
    );
}

#[test]
fn a_wall_with_a_thickness_gives_it_and_the_wall_it_starts_at() {
    let snapshot = load_project(MULTILAYER).expect("fixture should load");

    assert_eq!(
        key_values(&snapshot, "wall-corner-001"),
        json!({
            "length": 3.0,
            "height": 2.8,
            "thickness": 0.24,
            "referenceSide": "center",
            "connectedAtStart": ["wall-exterior-001"],
        })
    );
}

#[test]
fn a_wall_that_ends_on_the_body_of_another_counts_that_wall_as_connected() {
    let snapshot = load_project(MULTILAYER).expect("fixture should load");

    let values = key_values(&snapshot, "wall-inner-001");

    assert_eq!(values["connectedAtEnd"], json!(["wall-exterior-001"]));
}

#[test]
fn a_window_and_a_door_give_width_height_and_the_distance_of_their_centre_from_the_wall_start() {
    let snapshot = load_project(HOSTED_OPENING).expect("fixture should load");

    assert_eq!(
        key_values(&snapshot, "window-001"),
        json!({ "width": 1.0, "height": 1.2, "centerDistanceFromWallStart": 2.0 })
    );
    let door = key_values(&snapshot, "door-001");
    assert!(door["width"].is_number() && door["centerDistanceFromWallStart"].is_number());
}

#[test]
fn lengths_are_rounded_to_the_millimetre() {
    let fixture = ProjectFixture::empty_project();
    fixture.write(
        "objects/wall-001/object.json",
        include_str!("../../../fixtures/valid-wall-hosted-opening/objects/wall-001/object.json"),
    );
    fixture.write(
        "objects/wall-001/window-001.json",
        include_str!(
            "../../../fixtures/valid-wall-hosted-opening/objects/wall-001/window-001.json"
        )
        .replace("\"width\": 1.0", "\"width\": 1.23456"),
    );
    let snapshot = load_project(fixture.path()).expect("fixture should load");

    assert_eq!(key_values(&snapshot, "window-001")["width"], json!(1.235));
}

#[test]
fn the_other_kinds_give_none() {
    let snapshot = load_project(HOSTED_OPENING).expect("fixture should load");
    for kind in [
        ComponentKind::Slab,
        ComponentKind::Column,
        ComponentKind::Beam,
        ComponentKind::GenericObject,
    ] {
        let module = component_module(&kind).expect("a known kind has a module");
        assert!(module.key_values(&snapshot, &json!({})).is_empty());
    }
}
