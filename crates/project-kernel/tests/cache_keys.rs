//! The cache keys of the typed parameters and of the Derived Outputs (ADR 0004, #549) at Seam A
//! (ADR 0001): a project keeps its keys from one version to the next, and each Component Kind
//! names in its module what its key holds beside its own Project Record.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use project_kernel::{
    ComponentKind, DerivedModel, OpeningCorner, ProjectSnapshot, ValidationSeverity,
    component_module, derive_project_outputs, load_project, validate_project,
};
use serde_json::json;

#[path = "../../../tests/support/every_dependency.rs"]
mod every_dependency;
use every_dependency::{Records, records, records_of_every_kind, with_crossing};
#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

fn load(records: &Records) -> ProjectSnapshot {
    let fixture = ProjectFixture::empty_project();
    for (path, json) in records {
        fixture.write(path, json.to_string());
    }
    load_project(fixture.path()).expect("the project loads")
}

/// The cache keys of `snapshot`: of the typed parameters of the walls, the slabs, the openings,
/// the second legs of corner windows and the stairs, then of the bounding boxes and the quantities.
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
        .chain(model.stairs().iter().map(|stair| stair.metadata()))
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

    // Taken before the modules named their inputs (#549), but for the bounds and quantities of
    // slabs, windows and doors: their keys had left out the Storeys and the type. Those of the
    // freeform and the generic object are from when the freeform became a kind of its own (#552), those
    // of the stair from its first version (#603). Those of walls that are joined to another,
    // of slabs they cut and of windows and doors are from when what a partner is joined to
    // besides left the key (#633).
    assert_eq!(
        cache_keys(&snapshot),
        [
            "wall-001:wall-parameters:497e81a466ae321b",
            "wall-002:wall-parameters:b5694b6abf1bb46c",
            "wall-003:wall-parameters:90f0481592e818e5",
            "wall-004:wall-parameters:0b0a3472d801e0be",
            "slab-001:slab-parameters:864204b544bd341d",
            "slab-002:slab-parameters:b4693da55abe7062",
            "door-001:opening-parameters:34ac50b501adbb6d",
            "window-001:opening-parameters:0e0644e0e4a184b0",
            "window-002:opening-parameters:32fd46aba043e41c",
            "window-002:opening-parameters:351191ec2983d363",
            "stair-001:stair-parameters:9e885f5c821b18fc",
            "freeform-001:object-bounds:bf794b37792ede1f",
            "generic-001:object-bounds:bda4f4faf57b739b",
            "slab-001:object-bounds:d5198609e2b0cef7",
            "slab-002:object-bounds:04b68f405987fc17",
            "stair-001:object-bounds:59d17a8c9c823405",
            "door-001:object-bounds:25955348a93802b0",
            "wall-001:object-bounds:4074fd5c37596763",
            "window-001:object-bounds:1be046315bfee88f",
            "window-002:object-bounds:2619b493512ec2a1",
            "wall-002:object-bounds:9e15c65f6a4efd9c",
            "wall-003:object-bounds:39e5001755824f6f",
            "wall-004:object-bounds:36b196bf54d61973",
            "freeform-001:quantity-summary:bf794b37792ede1f",
            "generic-001:quantity-summary:bda4f4faf57b739b",
            "slab-001:quantity-summary:d5198609e2b0cef7",
            "slab-002:quantity-summary:04b68f405987fc17",
            "stair-001:quantity-summary:59d17a8c9c823405",
            "door-001:quantity-summary:25955348a93802b0",
            "wall-001:quantity-summary:4074fd5c37596763",
            "window-001:quantity-summary:1be046315bfee88f",
            "window-002:quantity-summary:2619b493512ec2a1",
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
        .chain(model.openings().iter().map(|opening| opening.metadata()))
        .chain(model.stairs().iter().map(|stair| stair.metadata()));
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

/// For each 3D Object of [`records_of_every_kind`] the IDs whose change gives it another key of its typed
/// parameters and another one of its quantities.
fn deciding_ids() -> &'static BTreeMap<String, [BTreeSet<String>; 2]> {
    static DECIDING: LazyLock<BTreeMap<String, [BTreeSet<String>; 2]>> = LazyLock::new(|| {
        let records = records_of_every_kind();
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
    let snapshot = load(&records_of_every_kind());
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

        // A freeform, a generic object and a promoted detail have no typed parameters, so no
        // key of them.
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
                "part-001",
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
                "part-001",
                "window-type-001",
                "material-003",
                "material-002",
                "surface-002",
                "wall-001",
            ],
            &[
                // The corner of its wall is not in its key.
                "wall-002",
                "window-002",
                "door-001",
                "door-type-001",
                "slab-001",
                "project-001",
            ],
        ),
        (
            // The wall of its second leg.
            "window-002",
            &["wall-001", "wall-002", "material-002", "assembly-001"],
            &["wall-003", "window-001", "window-type-001", "slab-001"],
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
            &[
                "window-001",
                "window-type-001",
                "slab-002",
                "wall-002",
                "wall-004",
            ],
        ),
        (
            // Its two Storeys and the Building Material of its treads with its Surface, not that
            // of the stringers it does not have.
            "stair-001",
            &[
                "storey-ground",
                "storey-upper",
                "layer-001",
                "material-002",
                "surface-002",
            ],
            &["material-003", "wall-001", "slab-001", "project-001"],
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

/// By hand too, the keys of the bounding box and the quantities: what decides where a component
/// stands and how large it is.
#[test]
fn the_key_of_the_quantities_follows_the_records_they_are_read_from() {
    for (id, read, foreign) in [
        (
            "wall-001",
            &["assembly-001", "storey-ground", "storey-upper"][..],
            &["wall-002", "slab-001", "window-001", "layer-001"][..],
        ),
        (
            "slab-001",
            &["storey-ground", "material-002"],
            &["storey-upper", "wall-001", "layer-001"],
        ),
        (
            // Its type, and the wall with its height up to the upper Storey.
            "window-001",
            &[
                "window-type-001",
                "wall-001",
                "assembly-001",
                "storey-ground",
                "storey-upper",
            ],
            &["wall-002", "window-002", "slab-001", "project-001"],
        ),
        (
            // The wall of its second leg.
            "window-002",
            &["wall-001", "wall-002", "material-002", "storey-upper"],
            &["wall-003", "window-001", "window-type-001", "slab-001"],
        ),
        (
            // The slab it is measured from.
            "door-001",
            &["door-type-001", "wall-001", "slab-001", "storey-ground"],
            &["wall-002", "window-001", "slab-002", "project-001"],
        ),
        ("generic-001", &[], &["storey-ground", "layer-001"]),
        (
            "stair-001",
            &["storey-ground", "storey-upper"],
            &["material-002", "layer-001", "wall-001"],
        ),
    ] {
        let [_, output] = &deciding_ids()[id];
        for read in read {
            assert!(output.contains(*read), "{id} follows {read}");
        }
        for foreign in foreign {
            assert!(!output.contains(*foreign), "{id} does not follow {foreign}");
        }
    }
}

/// The bounding box and the quantities of each 3D Object by its ID, as text, and their key.
fn outputs_by_id(snapshot: &ProjectSnapshot) -> BTreeMap<String, (String, String)> {
    let outputs = derive_project_outputs(snapshot);
    outputs
        .quantity_summaries()
        .iter()
        .map(|summary| {
            let bounds = outputs
                .bounding_geometry()
                .iter()
                .find(|bounds| bounds.entity_id() == summary.entity_id())
                .map(|bounds| bounds.bounding_box());
            (
                summary.entity_id().to_string(),
                (
                    format!("{bounds:?} {:?}", summary.quantities()),
                    summary.metadata().cache_key().to_string(),
                ),
            )
        })
        .collect()
}

/// ADR 0004: a bounding box or a quantity that changes has another key.
#[test]
fn a_changed_bounding_box_or_quantity_has_another_key() {
    let records = records();
    let before = outputs_by_id(&load(&records));
    for (path, pointer, value, expected) in [
        (
            "storeys.json",
            "/storeys/0/elevation",
            json!(-0.05),
            &["slab-001", "slab-002", "door-001"][..],
        ),
        (
            // The height of the wall, up to which the door has a head.
            "storeys.json",
            "/storeys/1/elevation",
            json!(2.2),
            &["wall-001", "door-001", "stair-001"],
        ),
        (
            "cad/window-types.json",
            "/entries/0/values/frame/width",
            json!(0.1),
            &["window-001"],
        ),
        (
            "cad/door-types.json",
            "/entries/0/values",
            json!({ "doorKind": "single", "leaf": { "kind": "allGlass", "thickness": 0.04 } }),
            &["door-001"],
        ),
        (
            "cad/assemblies.json",
            "/entries/0/layers/0/thickness",
            json!(0.5),
            &["wall-001", "window-001", "window-002", "door-001"],
        ),
        (
            "objects/wall-002/object.json",
            "/parameters/thickness",
            json!(0.4),
            &["wall-002", "window-002"],
        ),
        (
            "objects/slab-001/object.json",
            "/parameters/baseOffset",
            json!(0.2),
            &["slab-001", "door-001"],
        ),
    ] {
        let mut changed = records.clone();
        *changed
            .get_mut(path)
            .and_then(|record| record.pointer_mut(pointer))
            .unwrap_or_else(|| panic!("{path} has {pointer}")) = value;

        let after = outputs_by_id(&load(&changed));

        let other: Vec<&String> = before
            .keys()
            .filter(|id| before[*id].0 != after[*id].0)
            .collect();
        for expected in expected {
            assert!(
                other.iter().any(|id| id == expected),
                "{path}{pointer} changes the values of {expected}: {other:?}"
            );
        }
        for id in other {
            assert_ne!(before[id].1, after[id].1, "{path}{pointer}: key of {id}");
        }
    }
}

#[test]
fn the_key_of_a_wall_follows_the_wall_it_crosses_in_the_body_of_a_third() {
    let records = with_crossing(&records());
    let before = keys_by_id(&load(&records));

    let after = keys_by_id(&load(&with_changed(&records, "wall-012")));

    let changed: Vec<&str> = before
        .keys()
        .filter(|id| before[*id][0] != after[*id][0])
        .map(String::as_str)
        .collect();
    assert_eq!(changed, ["wall-010", "wall-011", "wall-012"]);
}

/// `records` with the walls `a` and `b` no longer connected to each other.
fn without_connection(records: &Records, a: &str, b: &str) -> Records {
    let mut records = records.clone();
    for (wall, other) in [(a, b), (b, a)] {
        let record = records
            .get_mut(&format!("objects/{wall}/object.json"))
            .unwrap_or_else(|| panic!("{wall} is in the project"));
        let connections = record["references"]["connections"]
            .as_object_mut()
            .expect("the wall has connections");
        for ends in connections.values_mut() {
            let ends = ends.as_array_mut().expect("a list");
            ends.retain(|end| end["wallRef"] != other);
        }
    }
    records
}

/// What the walls joined to a wall are joined to besides shapes neither the wall nor its
/// openings (#633): moving a partition wall, which lets go of its partners, builds only those
/// again and not the whole house.
#[test]
fn a_connection_gives_another_key_only_to_what_it_shapes() {
    let records = with_crossing(&records());
    let before = keys_by_id(&load(&records));
    for (a, b, expected) in [
        // At the far end of `wall-002` from the corner with `wall-001`.
        ("wall-002", "wall-003", &["wall-002", "wall-003"][..]),
        // The corner window loses its corner, the slab is cut by `wall-001`; the other window
        // and the door of `wall-001` stay.
        (
            "wall-001",
            "wall-002",
            &["slab-001", "wall-001", "wall-002", "window-002"],
        ),
        // Away from the crossing of the other two in `wall-010`, and one of these.
        ("wall-010", "wall-013", &["wall-010", "wall-013"]),
        (
            "wall-010",
            "wall-012",
            &["wall-010", "wall-011", "wall-012"],
        ),
    ] {
        let after = keys_by_id(&load(&without_connection(&records, a, b)));

        let changed: Vec<&str> = before
            .keys()
            .filter(|id| before[*id][0] != after[*id][0])
            .map(String::as_str)
            .collect();
        assert_eq!(changed, expected, "{a} and {b} let go of each other");
    }
}

#[test]
fn the_key_of_the_wall_of_a_second_leg_follows_the_slab_the_window_is_measured_from() {
    let mut records = records();
    let window = records.get_mut("objects/wall-001/window-002.json").unwrap();
    window["parameters"]["heightReference"] = json!("slabTop");
    // Away from the corner, so that it lies below the window but not under `wall-002`.
    let slab = records.get_mut("objects/slab-001/object.json").unwrap();
    slab["placement"]["outline"][1]["point"] = json!([5.7, -1.0]);
    slab["placement"]["outline"][2]["point"] = json!([5.7, 1.0]);
    let before = keys_by_id(&load(&records));

    let after = keys_by_id(&load(&with_changed(&records, "slab-001")));

    assert_ne!(before["wall-002"][0], after["wall-002"][0]);
}
