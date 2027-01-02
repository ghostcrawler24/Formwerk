//! The cache keys of the kernel against the shapes built from them (ADR 0004, #633): whoever
//! keeps a body under the key of its component may take it again wherever the key is the same.
//! The kernel leaves out of a key what shapes nothing, e.g. what the partner of a wall is
//! joined to at its other end; here that is held against the solids.

use std::collections::BTreeMap;

use geometry::{SlabBody, WallBody};
use project_kernel::{DerivedModel, load_project};
use serde_json::{Value, json};

#[path = "../../../tests/support/every_dependency.rs"]
mod every_dependency;
use every_dependency::{Records, records, with_crossing};
#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// Of each wall, slab, window and door by its ID the key and its shape as text: the solids of a
/// wall as its joints and slabs cut them, those of a slab likewise, the values of an opening,
/// from which its body is built.
fn shapes(records: &Records) -> BTreeMap<String, (String, String)> {
    let fixture = ProjectFixture::empty_project();
    for (path, json) in records {
        fixture.write(path, json.to_string());
    }
    let snapshot = load_project(fixture.path()).expect("the project loads");
    let derived = DerivedModel::of(&snapshot);
    let walls = derived.walls().iter().map(|wall| {
        let body = WallBody::joined(wall, &derived);
        let solids = body.layer_solids_meeting(&SlabBody::meeting(wall, &derived));
        (
            wall.metadata(),
            format!("{solids:?} {:?}", body.plan_cut(1.1)),
        )
    });
    let slabs = derived.slabs().iter().map(|slab| {
        let walls = WallBody::meeting(slab, &derived);
        let solids = SlabBody::from(slab).layer_solids_meeting(&walls);
        (slab.metadata(), format!("{solids:?}"))
    });
    let openings = derived
        .openings()
        .iter()
        .flat_map(|opening| {
            let leg = opening.corner().and_then(|corner| corner.leg());
            std::iter::once((opening, "")).chain(leg.map(|leg| (leg, " leg")))
        })
        .map(|(opening, role)| {
            let key = opening.metadata().cache_key().to_string();
            (
                format!("{}{role}", opening.entity_id()),
                (key, format!("{opening:?}")),
            )
        });
    walls
        .chain(slabs)
        .map(|(metadata, shape)| {
            (
                metadata.project_entity_id().to_string(),
                (metadata.cache_key().to_string(), shape),
            )
        })
        .chain(openings)
        .collect()
}

/// `records` after `change` of the wall `id`.
fn changed(records: &Records, id: &str, change: impl FnOnce(&mut Value)) -> Records {
    let mut records = records.clone();
    change(
        records
            .get_mut(&format!("objects/{id}/object.json"))
            .unwrap_or_else(|| panic!("{id} is in the project")),
    );
    records
}

#[test]
fn a_component_that_keeps_its_key_keeps_its_shape() {
    let mut records = with_crossing(&records());
    let layers = records["cad/layers.json"]["entries"]
        .as_array()
        .expect("a list")
        .iter()
        .cloned()
        .chain([json!({
            "id": "layer-003", "name": "Für sich", "visible": true, "intersectionGroup": 2
        })])
        .collect::<Vec<_>>();
    records
        .get_mut("cad/layers.json")
        .expect("the Layers are in the project")["entries"] = json!(layers);
    let walls: Vec<String> = records
        .iter()
        .filter(|(_, record)| record["type"] == "wall")
        .map(|(_, record)| record["id"].as_str().expect("an ID").to_string())
        .collect();
    let mut changes: Vec<(String, Records)> = Vec::new();
    for id in &walls {
        // As a wall is moved or turned, made thicker, leaned, put on a Layer that is not
        // intersected, and deleted.
        for (what, axis_end) in [("moved", [0.3, 0.2]), ("turned", [0.0, 0.0])] {
            changes.push((
                format!("{id} {what}"),
                changed(&records, id, |wall| {
                    let axis = &mut wall["placement"]["axis"];
                    for (point, by) in [(0, [0.3, 0.2]), (1, axis_end)] {
                        for (coordinate, by) in by.into_iter().enumerate() {
                            let value = axis[point][coordinate].as_f64().expect("a number");
                            axis[point][coordinate] = json!(value + by);
                        }
                    }
                }),
            ));
        }
        changes.push((
            format!("{id} thicker"),
            changed(&records, id, |wall| {
                let parameters = wall["parameters"].as_object_mut().expect("parameters");
                parameters.remove("assemblyRef");
                parameters.insert("thickness".to_string(), json!(0.55));
            }),
        ));
        changes.push((
            format!("{id} leaning"),
            changed(&records, id, |wall| {
                wall["parameters"]["inclination"] = json!(5.0);
            }),
        ));
        changes.push((
            format!("{id} on another Layer"),
            changed(&records, id, |wall| {
                wall["layerRef"] = json!("layer-003");
            }),
        ));
        let mut without = records.clone();
        without.remove(&format!("objects/{id}/object.json"));
        changes.push((format!("{id} deleted"), without));
        // Each joint let go of, from this side only and from both.
        for other in &walls {
            let let_go = |records: &Records, id: &str, other: &str| {
                changed(records, id, |wall| {
                    let Some(ends) = wall["references"]["connections"].as_object_mut() else {
                        return;
                    };
                    for ends in ends.values_mut() {
                        let ends = ends.as_array_mut().expect("a list");
                        ends.retain(|end| end["wallRef"] != other);
                    }
                })
            };
            let one_side = let_go(&records, id, other);
            if one_side == records {
                continue;
            }
            changes.push((
                format!("{id} and {other} apart"),
                let_go(&one_side, other, id),
            ));
            changes.push((format!("{id} lets go of {other}"), one_side));
        }
    }
    // The wall that butts into another stands in it with its other end.
    changes.push((
        "wall-012 the other way round".to_string(),
        changed(
            &changed(&records, "wall-012", |wall| {
                wall["placement"]["axis"] = json!([[3.0, 50.0, 0.0], [3.0, 47.0, 0.0]]);
                wall["references"]["connections"] =
                    json!({ "start": [{ "wallRef": "wall-010", "end": "body" }] });
            }),
            "wall-010",
            |wall| wall["references"]["connections"]["body"][1]["end"] = json!("start"),
        ),
    ));

    let before = shapes(&records);
    let (mut kept, mut another) = (0, 0);
    for (change, records) in &changes {
        for (id, (key, shape)) in shapes(records) {
            let Some((key_before, shape_before)) = before.get(&id) else {
                continue;
            };
            if key == *key_before {
                kept += 1;
                assert_eq!(shape, *shape_before, "{change}: {id} has its key as before");
            } else if shape != *shape_before {
                another += 1;
            }
        }
    }
    // The test goes through both: components the change leaves alone and such that follow it.
    assert!(kept > 200 && another > 50, "{kept} kept, {another} another");
}
