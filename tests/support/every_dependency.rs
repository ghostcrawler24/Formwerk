//! A project with something of everything the derivation of a component depends on, for the
//! tests that go through all of it: the cache keys (#549) and the model after a change (#631).

use std::collections::BTreeMap;

use serde_json::{Value, json};

/// The Project Records of a project by their path.
pub type Records = BTreeMap<String, Value>;

/// A project with something of everything a key depends on: `wall-001` with an Assembly up to
/// the upper Storey, in a corner with `wall-002`, and that in one with `wall-003`; `wall-004`
/// by itself on the upper Storey; `slab-001`, in which the foot of `wall-001` lies, and
/// `slab-002` by itself; in `wall-001` the window `window-001` with a type, the corner window
/// `window-002` over the corner into `wall-002` and the pocket door `door-001` with a type,
/// measured from the top of `slab-001`; a freeform and a generic object of the Asset
/// `asset-001`; the stair `stair-001` from the ground to the upper Storey, solid, its treads of
/// a Building Material and its stringers, which it does not have, of another. The entries named
/// `…-009` nothing refers to.
pub fn records() -> Records {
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
    generic["parameters"] = json!({ "kind": "assetReference", "assetRef": "asset-001" });
    let mut freeform = object("freeform", "freeform-001", "storey-ground");
    freeform["parameters"] = json!({ "size": [1.0, 1.0, 1.0] });
    let mut stair = object("stair", "stair-001", "storey-ground");
    stair["references"]["topStorey"] = json!("storey-upper");
    stair["placement"] =
        json!({ "coordinateFrame": "project", "walkingLine": [[20.0, 0.0], [24.2, 0.0]] });
    stair["parameters"] = json!({
        "tread": { "materialRef": "material-002" },
        "stringer": { "materialRef": "material-003" }
    });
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
        (
            "assets/asset-001/asset.json",
            json!({
                "id": "asset-001",
                "recordSchemaVersion": 1,
                "type": "importedAsset",
                "name": "Stuhl"
            }),
        ),
        ("objects/freeform-001/object.json", freeform),
        ("objects/generic-001/object.json", generic),
        ("objects/stair-001/object.json", stair),
    ];
    files
        .into_iter()
        .map(|(path, json)| (path.to_string(), json))
        .collect()
}

/// `records` with an X of two T joints (#209): `wall-011` and `wall-012` end from either side on the body of
/// `wall-010`, `wall-013` ends on it five metres further on.
pub fn with_crossing(records: &Records) -> Records {
    let mut records = records.clone();
    let mut wall = |id: &str, axis: Value, connections: Value| {
        let mut wall = records["objects/wall-003/object.json"].clone();
        wall["id"] = json!(id);
        wall["placement"]["axis"] = axis;
        wall["references"]["connections"] = connections;
        records.insert(format!("objects/{id}/object.json"), wall);
    };
    let on_body = || json!({ "end": [{ "wallRef": "wall-010", "end": "body" }] });
    wall(
        "wall-010",
        json!([[0.0, 50.0, 0.0], [10.0, 50.0, 0.0]]),
        json!({ "body": [
            { "wallRef": "wall-011", "end": "end" },
            { "wallRef": "wall-012", "end": "end" },
            { "wallRef": "wall-013", "end": "end" }
        ] }),
    );
    for (id, x, y) in [
        ("wall-011", 3.0, 53.0),
        ("wall-012", 3.0, 47.0),
        ("wall-013", 8.0, 47.0),
    ] {
        wall(id, json!([[x, y, 0.0], [x, 50.0, 0.0]]), on_body());
    }
    records
}

/// [`records`] with the sill outside of `window-001` promoted as `part-001` (#643), with a
/// Building Material of its own: something of every Component Kind.
pub fn records_of_every_kind() -> Records {
    let mut records = records();
    records.insert(
        "objects/wall-001/part-001.json".to_string(),
        json!({
            "id": "part-001",
            "recordSchemaVersion": 1,
            "type": "part",
            "role": "subblock",
            "name": "part-001",
            "references": { "hostRef": "window-001" },
            "parameters": {
                "part": "sill-exterior",
                "sillExterior": { "materialRef": "material-002" }
            }
        }),
    );
    records
}

/// [`records_of_every_kind`] with chains of hosts (ADR 0022): the frame of the corner window
/// `window-002`, whose second leg lies in `wall-002`, promoted as `part-002`, in it
/// `freeform-002` and in that `generic-002`; the leaf of the pocket door `door-001`, as thick as
/// its pocket is made for, as `part-003`; in the stair `stair-001` `freeform-003` and in that
/// `generic-003`.
#[allow(dead_code)] // Not every test binary needs the chains.
pub fn with_chains() -> Records {
    let mut records = records_of_every_kind();
    let mut part = |id: &str, host: &str, detail: &str, field: &str, values: Value| {
        let mut part = records["objects/wall-001/part-001.json"].clone();
        part["id"] = json!(id);
        part["name"] = json!(id);
        part["references"]["hostRef"] = json!(host);
        part["parameters"] = json!({ "part": detail, field: values });
        records.insert(format!("objects/wall-001/{id}.json"), part);
    };
    part(
        "part-002",
        "window-002",
        "frame",
        "frame",
        json!({ "width": 0.09, "depth": 0.08, "materialRef": "material-003" }),
    );
    part(
        "part-003",
        "door-001",
        "leaf",
        "leaf",
        json!({ "thickness": 0.05 }),
    );
    for (from, id, host, block) in [
        ("freeform-001", "freeform-002", "part-002", "wall-001"),
        ("generic-001", "generic-002", "freeform-002", "wall-001"),
        ("freeform-001", "freeform-003", "stair-001", "stair-001"),
        ("generic-001", "generic-003", "freeform-003", "stair-001"),
    ] {
        let mut nested = records[&format!("objects/{from}/object.json")].clone();
        nested["id"] = json!(id);
        nested["name"] = json!(id);
        nested["role"] = json!("subblock");
        nested["references"] = json!({ "hostRef": host });
        records.insert(format!("objects/{block}/{id}.json"), nested);
    }
    records
}
