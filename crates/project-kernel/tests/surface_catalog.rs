//! Der Oberflächen-Katalog (#189) at Seam A (ADR 0001): Formwerk supplies about 30 Surfaces
//! as data of the kernel, from colours and the supplied textures (those with alpha among
//! them); each becomes a valid Surface of the project when taken over, and none is in a
//! project before.

use std::path::Path;

use project_kernel::{
    CadAttributeEdit, CadAttributeKind, ChangeStatus, ParameterValue, ProjectChange, apply_change,
    create_project, supplied_cad_attribute_values,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// A new project with the standard set of CAD Attributes.
fn new_project() -> ProjectFixture {
    let fixture = ProjectFixture::empty_folder("Musterhaus");
    create_project(fixture.path()).unwrap();
    fixture
}

fn surfaces(root: &Path) -> Vec<Value> {
    let json: Value =
        serde_json::from_str(&std::fs::read_to_string(root.join("cad/surfaces.json")).unwrap())
            .unwrap();
    json["entries"].as_array().unwrap().clone()
}

/// The name of each Surface of the catalogue, in its order.
fn catalogue_names() -> Vec<String> {
    supplied_cad_attribute_values(CadAttributeKind::Surface)
        .iter()
        .map(|settings| match &settings[0].value {
            Some(ParameterValue::Text(name)) if settings[0].key == "name" => name.clone(),
            other => panic!("a Surface of the catalogue starts with its name: {other:?}"),
        })
        .collect()
}

#[test]
fn the_catalogue_has_thirty_surfaces_with_names_of_their_own() {
    let names = catalogue_names();

    assert_eq!(names.len(), 30, "{names:?}");
    let mut distinct = names.clone();
    distinct.sort();
    distinct.dedup();
    assert_eq!(distinct.len(), names.len(), "{names:?}");
}

#[test]
fn every_surface_of_the_catalogue_becomes_a_valid_surface_of_the_project() {
    let fixture = new_project();
    let before = surfaces(fixture.path());
    let catalogue = supplied_cad_attribute_values(CadAttributeKind::Surface);

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::ChangeCadAttributes(
            catalogue
                .into_iter()
                .map(|settings| CadAttributeEdit::Create {
                    kind: CadAttributeKind::Surface,
                    settings,
                })
                .collect(),
        ),
    )
    .unwrap();

    let messages: Vec<String> = outcome
        .report()
        .diagnostics()
        .iter()
        .map(|diagnostic| diagnostic.message().to_string())
        .collect();
    assert_eq!(outcome.status(), ChangeStatus::Accepted, "{messages:?}");
    assert_eq!(messages, Vec::<String>::new());
    let after = surfaces(fixture.path());
    assert_eq!(after.len(), before.len() + 30);
    // The entry `name` without its ID, which the kernel gave it.
    let named = |name: &str| {
        let mut entry = after
            .iter()
            .find(|entry| entry["name"] == name)
            .cloned()
            .unwrap_or(Value::Null);
        assert!(
            entry["id"]
                .as_str()
                .is_some_and(|id| id.starts_with("surface-"))
        );
        entry.as_object_mut().map(|fields| fields.remove("id"));
        entry
    };
    // A texture with alpha, whose holes the Surface cuts out (#188).
    assert_eq!(
        named("Lochblech verzinkt"),
        json!({
            "name": "Lochblech verzinkt",
            "color": "#b8bcc0",
            "texture": "builtin:lochblech",
            "textureSize": [0.5, 0.5],
            "textureAlpha": true,
            "roughness": 0.4,
            "metalness": 1.0,
            "transparency": 0.0
        })
    );
    // A colour without texture, glowing.
    assert_eq!(
        named("Leuchtfläche warmweiß")["emission"],
        json!({ "color": "#fff1d6", "strength": 5.0 })
    );
}

#[test]
fn a_new_project_holds_no_surface_of_the_catalogue() {
    let fixture = new_project();
    let names = catalogue_names();

    let project: Vec<Value> = surfaces(fixture.path())
        .into_iter()
        .filter(|entry| names.iter().any(|name| entry["name"] == name.as_str()))
        .collect();

    assert_eq!(project, Vec::<Value>::new());
}
