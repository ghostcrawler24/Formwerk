//! The `DerivedModel` of a snapshot (M26, #496) at Seam A (ADR 0001): it has the typed
//! parameters of all walls, slabs and openings as the single `derive_*` functions give them,
//! in the same order, and finds a wall by its ID as a search from the first one does.

use std::path::Path;

use project_kernel::{
    DerivedModel, ProjectSnapshot, derive_opening_parameters, derive_slab_parameters,
    derive_wall_parameters, load_project,
};

#[path = "../examples/generate_project/generator.rs"]
mod generator;
#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// The model of `snapshot`, compared with what each `derive_*` function gives.
fn model_like_the_single_functions(snapshot: &ProjectSnapshot) -> DerivedModel {
    let model = DerivedModel::of(snapshot);
    assert_eq!(model.walls(), derive_wall_parameters(snapshot));
    assert_eq!(model.slabs(), derive_slab_parameters(snapshot));
    assert_eq!(model.openings(), derive_opening_parameters(snapshot));
    model
}

#[test]
fn the_model_has_the_walls_slabs_and_openings_of_the_single_functions_in_their_order() {
    let fixture = ProjectFixture::empty_folder("Gross");
    let composition = generator::generate(fixture.path(), 200).expect("the project is generated");
    let snapshot = load_project(fixture.path()).unwrap();

    let model = model_like_the_single_functions(&snapshot);

    assert_eq!(model.walls().len(), composition.walls);
    assert_eq!(model.slabs().len(), composition.slabs);
    assert_eq!(
        model.openings().len(),
        composition.windows + composition.doors
    );
    // Each opening is in the wall that hosts it, in the order of the openings.
    for wall in model.walls() {
        let hosted: Vec<&str> = model
            .openings()
            .iter()
            .filter(|opening| opening.host_id() == wall.entity_id())
            .map(|opening| opening.entity_id())
            .collect();
        let of_wall: Vec<&str> = wall
            .openings()
            .iter()
            .map(|opening| opening.entity_id())
            .collect();
        assert_eq!(of_wall, hosted, "{}", wall.entity_id());
    }
}

#[test]
fn the_model_of_every_fixture_project_is_that_of_the_single_functions() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let mut projects = 0;
    for entry in std::fs::read_dir(fixtures).unwrap() {
        let folder = entry.unwrap().path();
        if folder.join("project.json").is_file()
            && let Ok(snapshot) = load_project(&folder)
        {
            model_like_the_single_functions(&snapshot);
            projects += 1;
        }
    }
    assert!(projects > 5, "{projects} projects");
}

#[test]
fn a_wall_is_found_by_its_id_the_first_of_two_with_the_same() {
    let fixture = ProjectFixture::new();
    let wall = |id: &str, end: f64| {
        format!(
            r#"{{"id":"{id}","recordSchemaVersion":1,"type":"wall","role":"block","layerRef":"layer-001","references":{{"baseStorey":"storey-ground"}},"placement":{{"axis":[[0,0,0],[{end},0,0]]}},"parameters":{{"height":3,"thickness":0.5}}}}"#
        )
    };
    fixture.write("objects/a/wall-001.json", wall("wall-001", 8.0));
    fixture.write("objects/wall-001/object.json", wall("wall-001", 1.0));
    fixture.write("objects/wall-002/object.json", wall("wall-002", 2.0));
    fixture.write(
        "objects/wall-001/window-001.json",
        r#"{"id":"window-001","recordSchemaVersion":1,"type":"window","role":"subblock","layerRef":"layer-001","references":{"hostRef":"wall-001"},"placement":{"coordinateFrame":"host"},"parameters":{"opening":{"centerDistanceAlongHost":3,"width":2,"height":2},"sillHeight":0.5}}"#,
    );

    let model = model_like_the_single_functions(&load_project(fixture.path()).unwrap());

    let length = |id: &str| model.wall(id).map(|wall| wall.axis()[1][0]);
    assert_eq!(length("wall-001"), Some(8.0));
    assert_eq!(length("wall-002"), Some(2.0));
    assert_eq!(length("window-001"), None);
    assert_eq!(length("wall-009"), None);
    // Both walls with the ID host the window.
    let hosted: Vec<usize> = model
        .walls()
        .iter()
        .map(|wall| wall.openings().len())
        .collect();
    assert_eq!(hosted, [1, 1, 0]);
}
