//! The `DerivedModel` of a snapshot (M26, #496) at Seam A (ADR 0001): it has the typed
//! parameters of all walls, slabs, stairs and openings as the single `derive_*` functions give them,
//! in the same order, and finds a component by its ID as a search from the first one does. It
//! names for each wall and slab the partners it is cut against (#497), and the quantities of
//! the Bauteil-Liste made with it are those of the Derived Outputs.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use project_kernel::{
    ComponentKind, DerivedModel, ProjectSnapshot, component_quantities, derive_opening_parameters,
    derive_project_outputs, derive_slab_parameters, derive_stair_parameters,
    derive_wall_parameters, load_project,
};
use serde_json::{Value, json};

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
    assert_eq!(model.stairs(), derive_stair_parameters(snapshot));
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
    let projects = fixture_projects();
    for (_, snapshot) in &projects {
        model_like_the_single_functions(snapshot);
    }
    assert!(projects.len() > 5, "{} projects", projects.len());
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

/// Every fixture project that loads, with its folder name.
fn fixture_projects() -> Vec<(String, ProjectSnapshot)> {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    std::fs::read_dir(fixtures)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|folder| folder.join("project.json").is_file())
        .filter_map(|folder| {
            let name = folder.file_name()?.to_string_lossy().into_owned();
            Some((name, load_project(&folder).ok()?))
        })
        .collect()
}

/// Writes the wall `id` along x from (`x`, 1) to (`x` + 3, 1) on `storey` into `file`, its foot
/// at the height `z`, 3 m high.
fn write_wall(fixture: &ProjectFixture, file: &str, id: &str, storey: &str, [x, z]: [f64; 2]) {
    let record = json!({
        "id": id,
        "recordSchemaVersion": 1,
        "type": "wall",
        "role": "block",
        "layerRef": "layer-001",
        "references": { "baseStorey": storey },
        "placement": { "axis": [[x, 1.0, z], [x + 3.0, 1.0, z]] },
        "parameters": { "height": 3.0, "thickness": 0.2 }
    });
    fixture.write(file, record.to_string());
}

/// Writes the slab `id`, 4 × 2 m from (`x`, 0), on `storey` into `file`, its top 0.1 m above
/// the Storey and 0.3 m thick.
fn write_slab(fixture: &ProjectFixture, file: &str, id: &str, storey: &str, x: f64) {
    let outline: Vec<Value> = [[x, 0.0], [x + 4.0, 0.0], [x + 4.0, 2.0], [x, 2.0]]
        .iter()
        .map(|point| json!({ "point": point, "bulge": 0.0 }))
        .collect();
    let record = json!({
        "id": id,
        "recordSchemaVersion": 1,
        "type": "slab",
        "role": "block",
        "layerRef": "layer-001",
        "references": { "baseStorey": storey },
        "placement": { "outline": outline },
        "parameters": { "thickness": 0.3, "baseOffset": 0.1 }
    });
    fixture.write(file, record.to_string());
}

/// The partners of each wall and then of each slab, in the order of the snapshot.
fn partners_of_typed(model: &DerivedModel) -> [Vec<(&str, Vec<&str>)>; 2] {
    [
        model
            .walls()
            .iter()
            .map(|wall| {
                let slabs = wall.intersected_slabs().iter().map(String::as_str);
                (wall.entity_id(), slabs.collect())
            })
            .collect(),
        model
            .slabs()
            .iter()
            .map(|slab| {
                let walls = slab.intersected_walls().iter().map(String::as_str);
                (slab.entity_id(), walls.collect())
            })
            .collect(),
    ]
}

#[test]
fn walls_and_slabs_name_the_partners_they_are_cut_against_over_storeys_and_doubled_ids() {
    let fixture = ProjectFixture::empty_project();
    fixture.write(
        "storeys.json",
        r#"{"recordSchemaVersion":1,"storeys":[{"id":"storey-ground","name":"EG","elevation":0},{"id":"storey-upper","name":"OG","elevation":3}]}"#,
    );
    // Over the ground slab and up to the upper one, whose bottom is at 2.8 m and top at 3.1 m.
    write_wall(
        &fixture,
        "objects/wall-001/object.json",
        "wall-001",
        "storey-ground",
        [0.5, 0.0],
    );
    // On the upper Storey, its foot in the upper slab.
    write_wall(
        &fixture,
        "objects/wall-002/object.json",
        "wall-002",
        "storey-upper",
        [0.5, 3.0],
    );
    // Two walls with one ID: the first beside every slab, the second in the ground slab only.
    write_wall(
        &fixture,
        "objects/a/wall-003.json",
        "wall-003",
        "storey-ground",
        [50.0, 0.0],
    );
    write_wall(
        &fixture,
        "objects/wall-003/object.json",
        "wall-003",
        "storey-ground",
        [20.5, 0.0],
    );
    write_slab(
        &fixture,
        "objects/slab-001/object.json",
        "slab-001",
        "storey-ground",
        0.0,
    );
    write_slab(
        &fixture,
        "objects/slab-002/object.json",
        "slab-002",
        "storey-upper",
        0.0,
    );
    // Two slabs with one ID, both under the second wall-003.
    write_slab(
        &fixture,
        "objects/a/slab-003.json",
        "slab-003",
        "storey-ground",
        20.0,
    );
    write_slab(
        &fixture,
        "objects/slab-003/object.json",
        "slab-003",
        "storey-ground",
        20.2,
    );
    let snapshot = load_project(fixture.path()).unwrap();

    let model = model_like_the_single_functions(&snapshot);

    let [walls, slabs] = partners_of_typed(&model);
    assert_eq!(
        walls,
        [
            ("wall-003", vec![]),
            ("wall-001", vec!["slab-001", "slab-002"]),
            ("wall-002", vec!["slab-002"]),
            ("wall-003", vec!["slab-003", "slab-003"]),
        ]
    );
    assert_eq!(
        slabs,
        [
            ("slab-003", vec!["wall-003"]),
            ("slab-001", vec!["wall-001"]),
            ("slab-002", vec!["wall-001", "wall-002"]),
            ("slab-003", vec!["wall-003"]),
        ]
    );
    // The bodies of the model say the same, one per component.
    let of_bodies = |kind: ComponentKind, partner: ComponentKind| -> Vec<(&str, Vec<&str>)> {
        model
            .join_bodies()
            .filter(|body| *body.kind() == kind)
            .map(|body| (body.entity_id(), body.partners(&partner).collect()))
            .collect()
    };
    assert_eq!(of_bodies(ComponentKind::Wall, ComponentKind::Slab), walls);
    assert_eq!(of_bodies(ComponentKind::Slab, ComponentKind::Wall), slabs);
    assert_eq!(model.join_bodies().count(), 8);
}

/// The kinds whose quantities the Bauteil-Liste shows.
const LISTED: [ComponentKind; 3] = [
    ComponentKind::Slab,
    ComponentKind::Window,
    ComponentKind::Door,
];

/// The quantities of the 3D Objects of [`LISTED`] as the Derived Outputs give them, of the
/// first one with each ID.
fn quantities_of_the_outputs(snapshot: &ProjectSnapshot) -> HashMap<String, BTreeMap<String, f64>> {
    let outputs = derive_project_outputs(snapshot);
    snapshot
        .objects()
        .iter()
        .filter(|object| LISTED.contains(object.kind()))
        .filter_map(|object| {
            let summary = outputs
                .quantity_summaries()
                .iter()
                .find(|summary| summary.entity_id() == object.id())?;
            Some((object.id().to_string(), summary.quantities().clone()))
        })
        .collect()
}

#[test]
fn the_quantities_made_with_the_model_are_those_of_the_derived_outputs() {
    let mut projects = fixture_projects();
    let generated = ProjectFixture::empty_folder("Gross");
    generator::generate(generated.path(), 200).expect("the project is generated");
    projects.push((
        "generated".to_string(),
        load_project(generated.path()).unwrap(),
    ));

    let mut listed = 0;
    for (name, snapshot) in projects {
        let quantities = component_quantities(&snapshot, &DerivedModel::of(&snapshot), &LISTED);
        assert_eq!(quantities, quantities_of_the_outputs(&snapshot), "{name}");
        listed += quantities.len();
    }
    assert!(listed > 50, "{listed} components");
}

#[test]
fn the_quantities_of_a_doubled_id_are_those_of_its_first_3d_object() {
    let window = |parameters: Value| {
        json!({
            "id": "window-001",
            "recordSchemaVersion": 1,
            "type": "window",
            "role": "subblock",
            "layerRef": "layer-001",
            "references": { "hostRef": "wall-001" },
            "placement": { "coordinateFrame": "host" },
            "parameters": parameters
        })
        .to_string()
    };
    let readable = |width: f64| {
        json!({
            "opening": { "centerDistanceAlongHost": 1.5, "width": width, "height": 1.0 },
            "sillHeight": 0.5
        })
    };
    let quantities = |first: Value| {
        let fixture = ProjectFixture::empty_project();
        write_wall(
            &fixture,
            "objects/wall-001/object.json",
            "wall-001",
            "storey-ground",
            [0.0, 0.0],
        );
        fixture.write("objects/a/window-001.json", window(first));
        fixture.write("objects/wall-001/window-001.json", window(readable(2.0)));
        let snapshot = load_project(fixture.path()).unwrap();
        let of_model = component_quantities(&snapshot, &DerivedModel::of(&snapshot), &LISTED);
        assert_eq!(of_model, quantities_of_the_outputs(&snapshot));
        of_model["window-001"].clone()
    };

    assert_eq!(quantities(readable(1.0)).get("roughWidth"), Some(&1.0));
    // The first one has no size, so nothing but its count and host; the second one's size is
    // not taken for it.
    let unreadable = quantities(json!({ "sillHeight": 0.5 }));
    assert_eq!(unreadable.get("roughWidth"), None);
    assert_eq!(unreadable.get("count"), Some(&1.0));
}
