//! Wand trifft Decke (#316): a wall whose foot or head lies in a slab is cut against it, if
//! their Layers intersect (same intersection group above 0, both shown). The typed wall and
//! slab parameters name each other, and the cache key of each follows the other, not a slab
//! or wall it does not meet, at Seam A (ADR 0001).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use project_kernel::{derive_slab_parameters, derive_wall_parameters, load_project};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// An empty project with the CAD Attributes of the fixture `valid-thickness-rules` and the
/// Layers `layer-001` (group 1) and `layer-none` (group 0), the wall `wall-001` of 0.24 m
/// plaster from (0.5, 1) to (3.5, 1), 2.8 m high on the ground Storey, and two slabs of the
/// Assembly „Bodenplatte“ (0.25 m of concrete) raised by 0.1 m, so that their top lies at
/// 0.1 m: `slab-001` under the wall, `slab-002` 10 m away.
fn project() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    for kind in [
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
    write_json(
        &fixture,
        "cad/layers.json",
        json!({
            "recordSchemaVersion": 1,
            "entries": [
                { "id": "layer-001", "name": "Wand", "visible": true },
                { "id": "layer-none", "name": "Möbel", "visible": true, "intersectionGroup": 0 }
            ]
        }),
    );
    write_wall(&fixture, 0.0, 2.8, 0.24);
    write_slab(&fixture, "slab-001", "layer-001", 0.0);
    write_slab(&fixture, "slab-002", "layer-001", 10.0);
    fixture
}

/// The wall `wall-001` of `thickness` plaster from (0.5, 1) to (3.5, 1) at the height `z`,
/// `height` high, on the ground Storey.
fn write_wall(fixture: &ProjectFixture, z: f64, height: f64, thickness: f64) {
    write_json(
        fixture,
        "objects/wall-001/object.json",
        json!({
            "id": "wall-001",
            "recordSchemaVersion": 1,
            "type": "wall",
            "role": "block",
            "layerRef": "layer-001",
            "references": { "baseStorey": "storey-ground" },
            "placement": {
                "coordinateFrame": "project",
                "axis": [[0.5, 1.0, z], [3.5, 1.0, z]]
            },
            "parameters": {
                "height": height,
                "thickness": thickness,
                "materialRef": "material-white-plaster"
            }
        }),
    );
}

/// The slab `id` of the Assembly „Bodenplatte“ on the Layer `layer`, 4 × 3 m from (`x`, 0),
/// raised by 0.1 m.
fn write_slab(fixture: &ProjectFixture, id: &str, layer: &str, x: f64) {
    let outline: Vec<Value> = [[x, 0.0], [x + 4.0, 0.0], [x + 4.0, 3.0], [x, 3.0]]
        .iter()
        .map(|point| json!({ "point": point, "bulge": 0.0 }))
        .collect();
    write_json(
        fixture,
        &format!("objects/{id}/object.json"),
        json!({
            "id": id,
            "recordSchemaVersion": 1,
            "type": "slab",
            "role": "block",
            "layerRef": layer,
            "references": { "baseStorey": "storey-ground" },
            "placement": { "coordinateFrame": "project", "outline": outline },
            "parameters": { "assemblyRef": "assembly-floor-slab", "baseOffset": 0.1 }
        }),
    );
}

fn write_json(fixture: &ProjectFixture, path: &str, value: Value) {
    fixture.write(path, serde_json::to_string_pretty(&value).unwrap());
}

/// The cache keys of every wall and slab of `fixture` by their IDs.
fn cache_keys(fixture: &ProjectFixture) -> BTreeMap<String, String> {
    let snapshot = load_project(fixture.path()).expect("test project should load");
    let walls = derive_wall_parameters(&snapshot).into_iter().map(|wall| {
        (
            wall.entity_id().to_string(),
            wall.metadata().cache_key().to_string(),
        )
    });
    let slabs = derive_slab_parameters(&snapshot).into_iter().map(|slab| {
        (
            slab.entity_id().to_string(),
            slab.metadata().cache_key().to_string(),
        )
    });
    walls.chain(slabs).collect()
}

/// The slabs the wall `wall-001` is cut against and the walls each slab is cut against.
fn intersections(fixture: &ProjectFixture) -> (Vec<String>, BTreeMap<String, Vec<String>>) {
    let snapshot = load_project(fixture.path()).expect("test project should load");
    let walls = derive_wall_parameters(&snapshot);
    let slabs = derive_slab_parameters(&snapshot)
        .into_iter()
        .map(|slab| {
            (
                slab.entity_id().to_string(),
                slab.intersected_walls().to_vec(),
            )
        })
        .collect();
    (walls[0].intersected_slabs().to_vec(), slabs)
}

/// The Assembly „Bodenplatte“ 0.3 m thick instead of 0.25.
fn thicker_floor_slab(fixture: &ProjectFixture) {
    let assemblies =
        std::fs::read_to_string(fixture_path("valid-thickness-rules").join("cad/assemblies.json"))
            .unwrap();
    let from = r#""thickness": 0.25, "kind""#;
    assert_eq!(assemblies.matches(from).count(), 1);
    fixture.write(
        "cad/assemblies.json",
        assemblies.replace(from, r#""thickness": 0.3, "kind""#),
    );
}

#[test]
fn a_wall_whose_foot_lies_in_a_slab_and_the_slab_name_each_other() {
    let fixture = project();

    let (slabs_of_wall, walls_of_slabs) = intersections(&fixture);

    assert_eq!(slabs_of_wall, ["slab-001"]);
    assert_eq!(
        walls_of_slabs,
        BTreeMap::from([
            ("slab-001".to_string(), vec!["wall-001".to_string()]),
            ("slab-002".to_string(), Vec::new()),
        ])
    );
}

#[test]
fn the_cache_key_of_a_wall_follows_the_slab_it_meets_and_not_another_slab() {
    let fixture = project();
    let original = cache_keys(&fixture);

    // The far slab moves 1 m further away: only its own key changes.
    write_slab(&fixture, "slab-002", "layer-001", 11.0);
    let far_moved = cache_keys(&fixture);
    // The Assembly of both slabs gets thicker.
    thicker_floor_slab(&fixture);
    let assembly_changed = cache_keys(&fixture);

    assert_eq!(far_moved["wall-001"], original["wall-001"]);
    assert_eq!(far_moved["slab-001"], original["slab-001"]);
    assert_ne!(far_moved["slab-002"], original["slab-002"]);
    assert_ne!(assembly_changed["wall-001"], far_moved["wall-001"]);
}

#[test]
fn the_cache_key_of_a_slab_follows_the_wall_that_meets_it() {
    let fixture = project();
    let original = cache_keys(&fixture);

    // The wall gets thicker.
    write_wall(&fixture, 0.0, 2.8, 0.3);
    let changed = cache_keys(&fixture);

    assert_ne!(changed["slab-001"], original["slab-001"]);
    assert_eq!(changed["slab-002"], original["slab-002"]);
}

#[test]
fn a_wall_standing_on_a_slab_or_passing_through_it_does_not_meet_it() {
    // The wall stands on the top of the slab (0.1 m), or runs from below its bottom to above
    // its top: neither its foot nor its head lies in the slab.
    for (about, z) in [("on top", 0.1), ("through", -0.5)] {
        let fixture = project();
        write_wall(&fixture, z, 2.8, 0.24);

        let (slabs_of_wall, _) = intersections(&fixture);

        assert_eq!(slabs_of_wall, Vec::<String>::new(), "{about}");
    }
}

#[test]
fn a_slab_in_intersection_group_0_does_not_meet_the_wall_and_leaves_its_cache_key() {
    let fixture = project();
    write_slab(&fixture, "slab-001", "layer-none", 0.0);
    let original = cache_keys(&fixture);

    thicker_floor_slab(&fixture);
    let assembly_changed = cache_keys(&fixture);

    assert_eq!(intersections(&fixture).0, Vec::<String>::new());
    assert_eq!(assembly_changed["wall-001"], original["wall-001"]);
}

/// The slab `slab-003` of `thickness`, raised by 0.1 m like the others, an L round the wall:
/// a leg left of it from (-1, -1) up to y = 3 and one above it from x = -1 to 5 at y 2 to 3.
/// Its bounding box holds the wall, its outline does not.
fn write_l_slab(fixture: &ProjectFixture, thickness: f64) {
    let outline: Vec<Value> = [
        [-1.0, -1.0],
        [0.0, -1.0],
        [0.0, 2.0],
        [5.0, 2.0],
        [5.0, 3.0],
        [-1.0, 3.0],
    ]
    .iter()
    .map(|point| json!({ "point": point, "bulge": 0.0 }))
    .collect();
    write_json(
        fixture,
        "objects/slab-003/object.json",
        json!({
            "id": "slab-003",
            "recordSchemaVersion": 1,
            "type": "slab",
            "role": "block",
            "layerRef": "layer-001",
            "references": { "baseStorey": "storey-ground" },
            "placement": { "coordinateFrame": "project", "outline": outline },
            "parameters": { "thickness": thickness, "baseOffset": 0.1 }
        }),
    );
}

#[test]
fn a_wall_beside_the_inner_corner_of_an_l_shaped_slab_does_not_meet_it_whatever_its_build_up() {
    let fixture = project();
    write_l_slab(&fixture, 0.25);
    let original = cache_keys(&fixture);

    let (slabs_of_wall, walls_of_slabs) = intersections(&fixture);
    write_l_slab(&fixture, 0.3);
    let thicker = cache_keys(&fixture);

    assert_eq!(slabs_of_wall, ["slab-001"]);
    assert_eq!(walls_of_slabs["slab-003"], Vec::<String>::new());
    assert_eq!(thicker["wall-001"], original["wall-001"]);
}

#[test]
fn a_wall_standing_in_a_cutout_of_a_slab_does_not_meet_it() {
    let fixture = project();
    let slab = format!("{}/objects/slab-001/object.json", fixture.path().display());
    let mut json: Value = serde_json::from_str(&std::fs::read_to_string(&slab).unwrap()).unwrap();
    json["placement"]["cutouts"] = json!([[
        { "point": [0.3, 0.7], "bulge": 0.0 },
        { "point": [3.7, 0.7], "bulge": 0.0 },
        { "point": [3.7, 1.3], "bulge": 0.0 },
        { "point": [0.3, 1.3], "bulge": 0.0 }
    ]]);
    write_json(&fixture, "objects/slab-001/object.json", json);

    assert_eq!(intersections(&fixture).0, Vec::<String>::new());
}

fn fixture_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name)
}

/// Where a hole of the wall reaches into the slab, the wall takes nothing from it there (#633),
/// so the slab follows that door, and no window above it.
#[test]
fn the_cache_key_of_a_slab_follows_the_openings_whose_holes_reach_into_it() {
    let keys_with_door = |threshold: f64, along: f64| {
        let fixture = project();
        write_json(
            &fixture,
            "objects/wall-001/door-001.json",
            json!({
                "id": "door-001",
                "recordSchemaVersion": 1,
                "type": "door",
                "role": "subblock",
                "layerRef": "layer-001",
                "references": { "hostRef": "wall-001" },
                "placement": { "coordinateFrame": "host" },
                "parameters": {
                    "opening": { "centerDistanceAlongHost": along, "width": 0.9, "height": 2.1 },
                    "thresholdHeight": threshold
                }
            }),
        );
        let snapshot = load_project(fixture.path()).expect("test project should load");
        let holes: Vec<Vec<String>> = derive_slab_parameters(&snapshot)
            .iter()
            .map(|slab| slab.holes().to_vec())
            .collect();
        (cache_keys(&fixture), holes)
    };
    let without = cache_keys(&project());

    // The top of the slab lies 0.1 m above the foot of the wall.
    let (low, holes) = keys_with_door(0.0, 1.5);
    assert_eq!(holes, [vec!["door-001".to_string()], vec![]]);
    assert_ne!(low["slab-001"], without["slab-001"]);
    assert_eq!(low["slab-002"], without["slab-002"]);
    let (moved, _) = keys_with_door(0.0, 2.0);
    assert_ne!(moved["slab-001"], low["slab-001"]);

    // A door that stands on the slab has its hole above it.
    let (above, holes) = keys_with_door(0.1, 1.5);
    assert_eq!(holes, [Vec::<String>::new(), vec![]]);
    assert_eq!(above["slab-001"], without["slab-001"]);
    assert_ne!(above["wall-001"], without["wall-001"]);
}
