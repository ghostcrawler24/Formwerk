//! The cache keys of the typed parameters and of the Derived Outputs (ADR 0004, #549) at Seam A
//! (ADR 0001): a project keeps its keys from one version to the next, and each Component Kind
//! names in its module what its key holds beside its own Project Record.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use project_kernel::{
    ComponentKind, DerivedModel, OpeningCorner, ProjectSnapshot, ValidationSeverity,
    component_module, derive_project_outputs, load_project, validate_project,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// The Project Records of a project by their path.
type Records = BTreeMap<String, Value>;

/// A project with something of everything a key depends on: `wall-001` with an Assembly up to
/// the upper Storey, in a corner with `wall-002`, and that in one with `wall-003`; `wall-004`
/// by itself on the upper Storey; `slab-001`, in which the foot of `wall-001` lies, and
/// `slab-002` by itself; in `wall-001` the window `window-001` with a type, the corner window
/// `window-002` over the corner into `wall-002` and the pocket door `door-001` with a type,
/// measured from the top of `slab-001`; a generic object. The entries named `…-009` nothing
/// refers to.
fn records() -> Records {
    let object = |kind: &str, id: &str, storey: &str| {
        json!({
            "id": id,
            "recordSchemaVersion": 1,
            "type": kind,
            "role": "block",
            "name": id,
            "layerRef": "layer-001",
            "references": { "baseStorey": storey }
        })
    };
    let wall = |id: &str, storey: &str, axis: Value, connections: Value, parameters: Value| {
        let mut wall = object("wall", id, storey);
        wall["references"]["connections"] = connections;
        wall["placement"] = json!({ "coordinateFrame": "project", "axis": axis });
        wall["parameters"] = parameters;
        wall
    };
    let slab = |id: &str, x: f64| {
        let mut slab = object("slab", id, "storey-ground");
        let outline: Vec<Value> = [[0.0, -1.0], [5.0, -1.0], [5.0, 1.0], [0.0, 1.0]]
            .iter()
            .map(|[along, y]| json!({ "point": [x + along, y], "bulge": 0.0 }))
            .collect();
        slab["placement"] = json!({ "outline": outline });
        slab["parameters"] =
            json!({ "thickness": 0.3, "baseOffset": 0.1, "materialRef": "material-002" });
        slab
    };
    let opening = |kind: &str, id: &str, type_ref: Option<&str>, parameters: Value| {
        let mut opening = object(kind, id, "");
        opening["role"] = json!("subblock");
        opening["references"] = json!({ "hostRef": "wall-001" });
        if let Some(type_ref) = type_ref {
            opening["references"]["typeRef"] = json!(type_ref);
        }
        opening["placement"] = json!({ "coordinateFrame": "host" });
        opening["parameters"] = parameters;
        opening
    };
    let mut generic = object("genericObject", "generic-001", "storey-ground");
    generic["parameters"] =
        json!({ "kind": "primitive", "primitiveType": "box", "size": [1.0, 1.0, 1.0] });
    let entries = |entries: Value| json!({ "recordSchemaVersion": 1, "entries": entries });
    let surface = |id: &str| {
        json!({
            "id": id, "name": id, "color": "#cccccc", "texture": null, "textureSize": [1.0, 1.0],
            "roughness": 1.0, "metalness": 0.0, "transparency": 0.0
        })
    };
    let material = |id: &str, surface: &str| {
        json!({
            "id": id, "name": id, "cutHatchRef": "hatch-001", "cutForegroundPen": 1,
            "cutBackgroundPen": null, "surfaceRef": surface, "priority": 500
        })
    };
    let layer = |id: &str| json!({ "id": id, "name": id, "visible": true });

    let mut upper = wall(
        "wall-004",
        "storey-upper",
        json!([[50.0, 0.0, 3.0], [54.0, 0.0, 3.0]]),
        json!({}),
        json!({ "height": 2.5, "thickness": 0.2 }),
    );
    upper["layerRef"] = json!("layer-002");
    let mut first = wall(
        "wall-001",
        "storey-ground",
        json!([[0.0, 0.0, 0.0], [6.0, 0.0, 0.0]]),
        json!({ "end": [{ "wallRef": "wall-002", "end": "start" }] }),
        json!({
            "assemblyRef": "assembly-001",
            "sideSurfaces": { "left": "surface-003" }
        }),
    );
    first["references"]["topStorey"] = json!("storey-upper");

    let files = [
        (
            "project.json",
            json!({
                "id": "project-001",
                "recordSchemaVersion": 1,
                "type": "formwerkProject",
                "name": "Keys"
            }),
        ),
        (
            "storeys.json",
            json!({
                "recordSchemaVersion": 1,
                "type": "storeyCollection",
                "storeys": [
                    { "id": "storey-ground", "name": "EG", "elevation": 0.0 },
                    { "id": "storey-upper", "name": "OG", "elevation": 3.0 }
                ]
            }),
        ),
        (
            "cad/layers.json",
            entries(json!([
                layer("layer-001"),
                layer("layer-002"),
                layer("layer-009")
            ])),
        ),
        (
            "cad/surfaces.json",
            entries(json!([
                surface("surface-001"),
                surface("surface-002"),
                surface("surface-003"),
                surface("surface-009")
            ])),
        ),
        (
            "cad/hatch-patterns.json",
            entries(json!([{
                "id": "hatch-001", "name": "Voll", "kind": "solid", "scale": "paper",
                "foregroundPen": 1, "backgroundPen": null, "opacity": 100,
                "useWith": ["drafting", "cut", "cover"]
            }])),
        ),
        (
            "cad/building-materials.json",
            entries(json!([
                material("material-001", "surface-001"),
                material("material-002", "surface-002"),
                material("material-003", "surface-002"),
                material("material-009", "surface-009")
            ])),
        ),
        (
            "cad/assemblies.json",
            entries(json!([{
                "id": "assembly-001", "name": "Aussenwand", "useWith": ["wall"],
                "layers": [{ "materialRef": "material-001", "thickness": 0.4, "kind": "core" }]
            }])),
        ),
        (
            "cad/window-types.json",
            entries(json!([
                {
                    "id": "window-type-001", "code": "F01", "name": "Holz",
                    "values": {
                        "frame": { "width": 0.08, "materialRef": "material-003" },
                        "sillExterior": { "projection": 0.05 }
                    }
                },
                { "id": "window-type-009", "code": "F09", "name": "Alu", "values": {} }
            ])),
        ),
        (
            "cad/door-types.json",
            entries(json!([
                {
                    "id": "door-type-001", "code": "T01", "name": "Schiebe",
                    "values": {
                        "doorKind": "sliding", "slidingKind": "pocket",
                        "leaf": { "thickness": 0.04, "materialRef": "material-003" }
                    }
                },
                { "id": "door-type-009", "code": "T09", "name": "Glas", "values": {} }
            ])),
        ),
        ("objects/wall-001/object.json", first),
        (
            "objects/wall-002/object.json",
            wall(
                "wall-002",
                "storey-ground",
                json!([[6.0, 0.0, 0.0], [6.0, 4.0, 0.0]]),
                json!({
                    "start": [{ "wallRef": "wall-001", "end": "end" }],
                    "end": [{ "wallRef": "wall-003", "end": "start" }]
                }),
                json!({ "height": 2.8, "thickness": 0.24, "materialRef": "material-002" }),
            ),
        ),
        (
            "objects/wall-003/object.json",
            wall(
                "wall-003",
                "storey-ground",
                json!([[6.0, 4.0, 0.0], [12.0, 4.0, 0.0]]),
                json!({ "start": [{ "wallRef": "wall-002", "end": "end" }] }),
                json!({ "height": 2.8, "thickness": 0.24 }),
            ),
        ),
        ("objects/wall-004/object.json", upper),
        ("objects/slab-001/object.json", slab("slab-001", 0.0)),
        ("objects/slab-002/object.json", slab("slab-002", 100.0)),
        (
            "objects/wall-001/window-001.json",
            opening(
                "window",
                "window-001",
                Some("window-type-001"),
                json!({
                    "opening": { "centerDistanceAlongHost": 4.0, "width": 1.0, "height": 1.25 },
                    "sillHeight": 0.9
                }),
            ),
        ),
        (
            "objects/wall-001/window-002.json",
            opening(
                "window",
                "window-002",
                None,
                json!({
                    "opening": { "centerDistanceAlongHost": 5.5, "width": 1.0, "height": 1.25 },
                    "sillHeight": 0.9,
                    "exteriorSide": "right",
                    "corner": { "end": "end", "legWidth": 0.8, "post": { "width": 0.1 } }
                }),
            ),
        ),
        (
            "objects/wall-001/door-001.json",
            opening(
                "door",
                "door-001",
                Some("door-type-001"),
                json!({
                    "opening": { "centerDistanceAlongHost": 2.5, "width": 0.9, "height": 2.1 },
                    "thresholdHeight": 0.0,
                    "heightReference": "slabTop",
                    "slideTo": "left"
                }),
            ),
        ),
        ("objects/generic-001/object.json", generic),
    ];
    files
        .into_iter()
        .map(|(path, json)| (path.to_string(), json))
        .collect()
}

fn load(records: &Records) -> ProjectSnapshot {
    let fixture = ProjectFixture::empty_project();
    for (path, json) in records {
        fixture.write(path, json.to_string());
    }
    load_project(fixture.path()).expect("the project loads")
}

/// The cache keys of `snapshot`: of the typed parameters of the walls, the slabs, the openings
/// and the second legs of corner windows, then of the bounding boxes and the quantities.
fn cache_keys(snapshot: &ProjectSnapshot) -> Vec<String> {
    let model = DerivedModel::of(snapshot);
    let outputs = derive_project_outputs(snapshot);
    let legs = model
        .openings()
        .iter()
        .filter_map(|opening| opening.corner().and_then(OpeningCorner::leg));
    model
        .walls()
        .iter()
        .map(|wall| wall.metadata())
        .chain(model.slabs().iter().map(|slab| slab.metadata()))
        .chain(model.openings().iter().map(|opening| opening.metadata()))
        .chain(legs.map(|leg| leg.metadata()))
        .chain(
            outputs
                .bounding_geometry()
                .iter()
                .map(|output| output.metadata()),
        )
        .chain(
            outputs
                .quantity_summaries()
                .iter()
                .map(|output| output.metadata()),
        )
        .map(|metadata| {
            // The version of the generator is the same in all of them.
            metadata
                .cache_key()
                .replace(":project-kernel-derived-outputs-v4", "")
        })
        .collect()
}

#[test]
fn a_project_keeps_its_cache_keys() {
    let snapshot = load(&records());
    let errors: Vec<_> = validate_project(&snapshot)
        .diagnostics()
        .iter()
        .filter(|diagnostic| diagnostic.severity() == ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect();
    assert_eq!(errors, Vec::<String>::new());

    // Taken before the modules named their inputs (#549).
    assert_eq!(
        cache_keys(&snapshot),
        [
            "wall-001:wall-parameters:de89e51241e8c38a",
            "wall-002:wall-parameters:0235f66f0a26b72c",
            "wall-003:wall-parameters:69a70d2dba65809c",
            "wall-004:wall-parameters:0b0a3472d801e0be",
            "slab-001:slab-parameters:2b6eb273a9e86a74",
            "slab-002:slab-parameters:b4693da55abe7062",
            "door-001:opening-parameters:a8425940d77db0bc",
            "window-001:opening-parameters:c20c0455f6b277c9",
            "window-002:opening-parameters:11e46ddbd4268e95",
            "window-002:opening-parameters:6b029fed0f4ac777",
            "generic-001:object-bounds:d5a8ecd769e90458",
            "slab-001:object-bounds:fa6e5851c16168e8",
            "slab-002:object-bounds:0bcea902a1d692c8",
            "door-001:object-bounds:3dbad100ae26d7ab",
            "wall-001:object-bounds:4074fd5c37596763",
            "window-001:object-bounds:372a86ea2a7165cd",
            "window-002:object-bounds:954dfbe626ed859e",
            "wall-002:object-bounds:9e15c65f6a4efd9c",
            "wall-003:object-bounds:39e5001755824f6f",
            "wall-004:object-bounds:36b196bf54d61973",
            "generic-001:quantity-summary:d5a8ecd769e90458",
            "slab-001:quantity-summary:fa6e5851c16168e8",
            "slab-002:quantity-summary:0bcea902a1d692c8",
            "door-001:quantity-summary:3dbad100ae26d7ab",
            "wall-001:quantity-summary:4074fd5c37596763",
            "window-001:quantity-summary:372a86ea2a7165cd",
            "window-002:quantity-summary:954dfbe626ed859e",
            "wall-002:quantity-summary:9e15c65f6a4efd9c",
            "wall-003:quantity-summary:39e5001755824f6f",
            "wall-004:quantity-summary:36b196bf54d61973",
        ]
    );
}

/// `records` with something else in the entity `id`: another elevation of a Storey, another
/// group of a Layer (hiding it would leave out more than a change does), another clearance in
/// the Project Settings and another name of anything else.
fn with_changed(records: &Records, id: &str) -> Records {
    let mut records = records.clone();
    let entity = records
        .values_mut()
        .flat_map(|record| {
            if record["id"] == id {
                return vec![record];
            }
            let object = record.as_object_mut().expect("a record is an object");
            object
                .iter_mut()
                .filter(|(key, _)| ["entries", "storeys"].contains(&key.as_str()))
                .flat_map(|(_, entries)| entries.as_array_mut().expect("a list"))
                .filter(|entry| entry["id"] == id)
                .collect()
        })
        .next()
        .unwrap_or_else(|| panic!("{id} is in the project"));
    if id.starts_with("storey") {
        entity["elevation"] = json!(entity["elevation"].as_f64().unwrap() + 0.01);
    } else if id.starts_with("layer") {
        entity["intersectionGroup"] = json!(2);
    } else if id.starts_with("project") {
        entity["settings"] = json!({ "pocketClearance": 0.02 });
    } else {
        entity["name"] = json!("Umbenannt");
    }
    records
}

/// The IDs of everything in `records` a cache key could depend on.
fn entity_ids(records: &Records) -> BTreeSet<String> {
    records
        .values()
        .flat_map(|record| {
            ["entries", "storeys"]
                .into_iter()
                .filter_map(|key| record[key].as_array())
                .flatten()
                .chain([record])
        })
        .filter_map(|entity| Some(entity["id"].as_str()?.to_string()))
        .collect()
}

/// The cache keys of each 3D Object by its ID: of its typed parameters, for a kind that has
/// them, and of its quantities, which is that of its bounding box too.
fn keys_by_id(snapshot: &ProjectSnapshot) -> BTreeMap<String, [Option<String>; 2]> {
    let model = DerivedModel::of(snapshot);
    let typed = (model.walls().iter().map(|wall| wall.metadata()))
        .chain(model.slabs().iter().map(|slab| slab.metadata()))
        .chain(model.openings().iter().map(|opening| opening.metadata()));
    let outputs = derive_project_outputs(snapshot);
    let quantities = outputs.quantity_summaries().iter();
    let mut keys: BTreeMap<String, [Option<String>; 2]> = BTreeMap::new();
    for (index, metadata) in typed
        .map(|metadata| (0, metadata))
        .chain(quantities.map(|output| (1, output.metadata())))
    {
        let id = metadata.project_entity_id().to_string();
        keys.entry(id).or_default()[index] = Some(metadata.cache_key().to_string());
    }
    keys
}

/// For each 3D Object of [`records`] the IDs whose change gives it another key of its typed
/// parameters and another one of its quantities.
fn deciding_ids() -> &'static BTreeMap<String, [BTreeSet<String>; 2]> {
    static DECIDING: LazyLock<BTreeMap<String, [BTreeSet<String>; 2]>> = LazyLock::new(|| {
        let records = records();
        let before = keys_by_id(&load(&records));
        let mut deciding: BTreeMap<String, [BTreeSet<String>; 2]> = BTreeMap::new();
        for changed in entity_ids(&records) {
            let after = keys_by_id(&load(&with_changed(&records, &changed)));
            for (id, before) in &before {
                let ids = deciding.entry(id.clone()).or_default();
                for index in 0..2 {
                    if before[index] != after[id][index] {
                        ids[index].insert(changed.clone());
                    }
                }
            }
        }
        deciding
    });
    &DECIDING
}

#[test]
fn a_key_follows_what_the_module_of_its_kind_names_and_nothing_else() {
    let snapshot = load(&records());
    let keys = keys_by_id(&snapshot);
    let model = DerivedModel::of(&snapshot);

    let mut kinds = BTreeSet::new();
    for object in snapshot.objects() {
        let id = object.id();
        let module = component_module(object.kind()).expect("a known kind");
        let json = snapshot
            .record(object.record_path())
            .and_then(|record| record.json())
            .expect("the record is JSON");
        let partners: Vec<String> = model
            .join_bodies()
            .filter(|body| body.entity_id() == id)
            .flat_map(|body| {
                [ComponentKind::Wall, ComponentKind::Slab]
                    .iter()
                    .flat_map(|kind| body.partners(kind))
                    .map(str::to_string)
                    .collect::<Vec<_>>()
            })
            .collect();
        let named = |inputs: Vec<project_kernel::CacheInput>| -> BTreeSet<String> {
            inputs
                .iter()
                .filter_map(|input| input.entity_id())
                .chain([id])
                .map(str::to_string)
                .collect()
        };

        let [typed, output] = &deciding_ids()[id];

        // A generic object has no typed parameters, so no key of them.
        if keys[id][0].is_some() {
            assert_eq!(
                *typed,
                named(module.cache_inputs(&snapshot, json, &partners)),
                "typed parameters of {id}"
            );
        }
        assert_eq!(
            *output,
            named(module.output_inputs(&snapshot, json)),
            "quantities of {id}"
        );
        assert!(!typed.iter().chain(output).any(|id| id.ends_with("-009")));
        kinds.insert(format!("{:?}", object.kind()));
    }
    // One of each kind the registry knows.
    assert_eq!(kinds.len(), ComponentKind::KNOWN.len(), "{kinds:?}");
}

/// By hand from the records above, whatever the module names.
#[test]
fn the_key_of_each_kind_follows_the_records_that_shape_it() {
    for (id, shaping, foreign) in [
        (
            // Its corner, the slab at its foot, its openings, their types and the clearance of
            // the pocket.
            "wall-001",
            &[
                "assembly-001",
                "material-001",
                "surface-001",
                "surface-003",
                "storey-ground",
                "storey-upper",
                "layer-001",
                "wall-002",
                "slab-001",
                "window-001",
                "window-002",
                "door-001",
                "window-type-001",
                "door-type-001",
                "project-001",
            ][..],
            &[
                "wall-003",
                "wall-004",
                "slab-002",
                "layer-002",
                "material-003",
            ][..],
        ),
        (
            "wall-004",
            &["storey-upper", "layer-002"],
            &["wall-001", "storey-ground", "layer-001", "project-001"],
        ),
        (
            // The wall it cuts and the corner of that wall.
            "slab-001",
            &[
                "material-002",
                "surface-002",
                "wall-001",
                "wall-002",
                "assembly-001",
            ],
            &[
                "wall-003",
                "slab-002",
                "window-001",
                "window-type-001",
                "project-001",
            ],
        ),
        (
            "window-001",
            &[
                "window-type-001",
                "material-003",
                "surface-002",
                "wall-001",
                "wall-002",
            ],
            &[
                "window-002",
                "door-001",
                "door-type-001",
                "slab-001",
                "project-001",
            ],
        ),
        (
            // The slab it is measured from and the clearance of its pocket.
            "door-001",
            &[
                "door-type-001",
                "material-003",
                "wall-001",
                "slab-001",
                "project-001",
            ],
            &["window-001", "window-type-001", "slab-002", "wall-004"],
        ),
    ] {
        let [typed, _] = &deciding_ids()[id];
        for shaping in shaping {
            assert!(typed.contains(*shaping), "{id} follows {shaping}");
        }
        for foreign in foreign {
            assert!(!typed.contains(*foreign), "{id} does not follow {foreign}");
        }
    }
}
