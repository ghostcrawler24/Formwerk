//! Verschneidungsgruppe (#173): a Layer's `intersectionGroup` (a whole number of at least 0,
//! 1 without one) decides which connected walls are cut against each other. The typed wall
//! parameters name the intersected connections apart from the stored ones, and the cache
//! key of a wall follows group and visibility of its own Layer and of its partners' Layers,
//! at Seam A (ADR 0001).

use std::collections::BTreeMap;

use project_kernel::{
    CadAttributeEdit, CadAttributeKind, ChangeStatus, ParameterBound, ParameterKind,
    ParameterSetting, ParameterValue, ProjectChange, ValidationSeverity, WallConnections, WallEnd,
    WallEndRef, WallParameters, apply_change, cad_attribute_parameter_list, cad_attribute_values,
    derive_wall_parameters, load_project, new_cad_attribute_values, validate_project,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// `cad/layers.json` with the given entries.
fn write_layers(fixture: &ProjectFixture, layers: Value) {
    let file = json!({ "recordSchemaVersion": 1, "entries": layers });
    fixture.write(
        "cad/layers.json",
        serde_json::to_string_pretty(&file).unwrap(),
    );
}

/// A wall of 0.2 m on `storey-ground` from `start` to `end` on the Layer `layer`, with the
/// stored `connections`.
fn write_wall(
    fixture: &ProjectFixture,
    id: &str,
    layer: &str,
    axis: [[f64; 2]; 2],
    connections: Value,
) {
    let [start, end] = axis;
    let record = json!({
        "id": id,
        "recordSchemaVersion": 1,
        "type": "wall",
        "role": "block",
        "layerRef": layer,
        "references": { "baseStorey": "storey-ground", "connections": connections },
        "placement": {
            "coordinateFrame": "project",
            "axis": [[start[0], start[1], 0.0], [end[0], end[1], 0.0]]
        },
        "parameters": { "height": 2.8, "thickness": 0.2 }
    });
    fixture.write(
        &format!("objects/{id}/object.json"),
        serde_json::to_string_pretty(&record).unwrap(),
    );
}

/// An empty project with the Layers `layers` and three walls: `wall-a` (`layer-001`) along x
/// to (4, 0), whose end meets the start of `wall-b` (`layer-002`) in an L corner, and
/// `wall-c` (`layer-003`), whose end butts against the body of `wall-a` at (2, 0) (T).
fn project_with_corner_and_tee(layers: Value) -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    write_layers(&fixture, layers);
    write_wall(
        &fixture,
        "wall-a",
        "layer-001",
        [[0.0, 0.0], [4.0, 0.0]],
        json!({
            "end": [{ "wallRef": "wall-b", "end": "start" }],
            "body": [{ "wallRef": "wall-c", "end": "end" }]
        }),
    );
    write_wall(
        &fixture,
        "wall-b",
        "layer-002",
        [[4.0, 0.0], [4.0, 3.0]],
        json!({ "start": [{ "wallRef": "wall-a", "end": "end" }] }),
    );
    write_wall(
        &fixture,
        "wall-c",
        "layer-003",
        [[2.0, 3.0], [2.0, 0.0]],
        json!({ "end": [{ "wallRef": "wall-a", "end": "body" }] }),
    );
    fixture
}

/// The Layers `layer-001` to `layer-003`, shown, with the given extra fields each.
fn three_layers(fields: [Value; 3]) -> Value {
    Value::Array(
        fields
            .into_iter()
            .enumerate()
            .map(|(index, fields)| {
                let mut layer = json!({
                    "id": format!("layer-{:03}", index + 1),
                    "name": format!("Layer {}", index + 1),
                    "visible": true
                });
                layer
                    .as_object_mut()
                    .unwrap()
                    .extend(fields.as_object().unwrap().clone());
                layer
            })
            .collect(),
    )
}

fn wall<'a>(walls: &'a [WallParameters], id: &str) -> &'a WallParameters {
    walls
        .iter()
        .find(|wall| wall.entity_id() == id)
        .unwrap_or_else(|| panic!("{id} should have typed parameters: {walls:?}"))
}

fn walls_of(fixture: &ProjectFixture) -> Vec<WallParameters> {
    derive_wall_parameters(&load_project(fixture.path()).unwrap())
}

/// The messages of every Validation Error of the project about `intersectionGroup`.
fn group_errors(fixture: &ProjectFixture) -> Vec<String> {
    validate_project(&load_project(fixture.path()).unwrap())
        .diagnostics_of(ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message().to_string())
        .filter(|message| message.contains("intersectionGroup"))
        .collect()
}

fn group(value: f64) -> ParameterSetting {
    ParameterSetting {
        key: "intersectionGroup".to_string(),
        value: Some(ParameterValue::Number(value)),
    }
}

#[test]
fn an_intersection_group_must_be_a_whole_number_of_at_least_0_and_may_be_missing() {
    let fixture = ProjectFixture::new();
    // The Layer of an M3 project has no group and stays valid.
    assert_eq!(group_errors(&fixture), Vec::<String>::new());

    for valid in [json!(0), json!(1), json!(17)] {
        write_layers(
            &fixture,
            json!([{ "id": "layer-001", "name": "Wand", "visible": true, "intersectionGroup": valid }]),
        );
        assert_eq!(group_errors(&fixture), Vec::<String>::new(), "{valid}");
    }
    for invalid in [json!(-1), json!(1.5), json!("1"), Value::Null] {
        write_layers(
            &fixture,
            json!([
                { "id": "layer-001", "name": "Wand", "visible": true },
                { "id": "layer-002", "name": "Möbel", "visible": true, "intersectionGroup": invalid }
            ]),
        );
        assert_eq!(
            group_errors(&fixture),
            ["Layer layer-002 intersectionGroup must be a whole number of at least 0"],
            "{invalid}"
        );
    }
}

#[test]
fn the_layer_editor_offers_the_intersection_group_starting_at_1() {
    let list = cad_attribute_parameter_list(CadAttributeKind::Layer);
    let parameter = list
        .iter()
        .find(|parameter| parameter.key == "intersectionGroup")
        .expect("a Layer should have an intersection group");
    assert_eq!(parameter.label, "Verschneidungsgruppe");
    assert_eq!(parameter.kind, ParameterKind::Integer);
    assert!(!parameter.optional);
    assert_eq!(
        parameter.min,
        Some(ParameterBound {
            value: 0.0,
            inclusive: true
        })
    );
    assert_eq!(parameter.max, None);

    let fixture = ProjectFixture::new();
    let snapshot = load_project(fixture.path()).unwrap();
    let value = |settings: Vec<ParameterSetting>| {
        settings
            .into_iter()
            .find(|setting| setting.key == "intersectionGroup")
            .and_then(|setting| setting.value)
    };
    // A new Layer and one without the field both show group 1.
    assert_eq!(
        value(new_cad_attribute_values(&snapshot, CadAttributeKind::Layer)),
        Some(ParameterValue::Number(1.0))
    );
    assert_eq!(
        value(cad_attribute_values(&snapshot.cad_attributes()[0])),
        Some(ParameterValue::Number(1.0))
    );
}

#[test]
fn changing_the_intersection_group_writes_it_and_an_invalid_one_is_blocked() {
    let fixture = ProjectFixture::new();
    let change = |value| {
        apply_change(
            fixture.path(),
            &ProjectChange::ChangeCadAttributes(vec![CadAttributeEdit::Change {
                id: "layer-001".to_string(),
                settings: vec![group(value)],
            }]),
        )
        .unwrap()
    };

    let blocked = change(-1.0);
    assert_eq!(blocked.status(), ChangeStatus::Blocked);
    assert!(
        blocked
            .report()
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.message()
                == "Layer layer-001 intersectionGroup must be a whole number of at least 0"),
        "{:?}",
        blocked.report().diagnostics()
    );
    let accepted = change(0.0);

    assert_eq!(accepted.status(), ChangeStatus::Accepted);
    assert_eq!(
        std::fs::read_to_string(fixture.path().join("cad/layers.json")).unwrap(),
        r#"{
  "recordSchemaVersion": 1,
  "entries": [
    {
      "id": "layer-001",
      "name": "Wand",
      "visible": true,
      "intersectionGroup": 0
    }
  ]
}
"#
    );
}

fn end_ref(wall_id: &str, end: WallEnd) -> WallEndRef {
    WallEndRef {
        wall_id: wall_id.to_string(),
        end,
    }
}

#[test]
fn connections_of_walls_on_layers_of_the_same_group_above_0_are_intersected() {
    // Without a group (an M3 project) every Layer is in group 1.
    for fields in [
        [json!({}), json!({}), json!({})],
        [
            json!({ "intersectionGroup": 2 }),
            json!({ "intersectionGroup": 2 }),
            json!({ "intersectionGroup": 2 }),
        ],
    ] {
        let fixture = project_with_corner_and_tee(three_layers(fields.clone()));
        let walls = walls_of(&fixture);

        for id in ["wall-a", "wall-b", "wall-c"] {
            let wall = wall(&walls, id);
            assert!(!wall.connections().is_empty());
            assert_eq!(
                wall.intersected_connections(),
                wall.connections(),
                "{id} {fields:?}"
            );
        }
    }
}

#[test]
fn group_0_different_groups_and_a_hidden_partner_are_not_intersected_but_stay_stored() {
    let tee_only = WallConnections {
        body: vec![end_ref("wall-c", WallEnd::End)],
        ..WallConnections::default()
    };
    let cases = [
        // 0 never intersects, not even with another wall in group 0.
        (
            [
                json!({ "intersectionGroup": 0 }),
                json!({ "intersectionGroup": 0 }),
                json!({ "intersectionGroup": 0 }),
            ],
            WallConnections::default(),
        ),
        // wall-b is in another group than wall-a, wall-c in the same.
        (
            [
                json!({ "intersectionGroup": 1 }),
                json!({ "intersectionGroup": 2 }),
                json!({ "intersectionGroup": 1 }),
            ],
            tee_only.clone(),
        ),
        // wall-b is on a hidden Layer.
        (
            [json!({}), json!({ "visible": false }), json!({})],
            tee_only,
        ),
    ];
    for (fields, intersected) in cases {
        let fixture = project_with_corner_and_tee(three_layers(fields.clone()));
        let walls = walls_of(&fixture);

        let wall_a = wall(&walls, "wall-a");
        assert_eq!(wall_a.intersected_connections(), &intersected, "{fields:?}");
        assert_eq!(
            wall_a.connections(),
            &WallConnections {
                end: vec![end_ref("wall-b", WallEnd::Start)],
                body: vec![end_ref("wall-c", WallEnd::End)],
                ..WallConnections::default()
            },
            "the connections stay stored: {fields:?}"
        );
        // wall-b sees the same corner from its side.
        assert!(
            wall(&walls, "wall-b").intersected_connections().is_empty(),
            "{fields:?}"
        );
    }
}

/// The cache key of every wall of the project by its ID.
fn cache_keys(fixture: &ProjectFixture) -> BTreeMap<String, String> {
    walls_of(fixture)
        .iter()
        .map(|wall| {
            (
                wall.entity_id().to_string(),
                wall.metadata().cache_key().to_string(),
            )
        })
        .collect()
}

/// The IDs of the walls whose cache key differs between `before` and `after`.
fn changed_keys(
    before: &BTreeMap<String, String>,
    after: &BTreeMap<String, String>,
) -> Vec<String> {
    before
        .iter()
        .filter(|(id, key)| after.get(*id) != Some(key))
        .map(|(id, _)| id.clone())
        .collect()
}

#[test]
fn the_cache_key_follows_group_and_visibility_of_the_own_and_the_partner_layers_only() {
    // wall-other is on a fourth Layer and connected to no wall.
    let layers = |layer_001: &Value, layer_002: &Value| {
        let mut layers = three_layers([layer_001.clone(), layer_002.clone(), json!({})]);
        layers
            .as_array_mut()
            .unwrap()
            .push(json!({ "id": "layer-004", "name": "Layer 4", "visible": true }));
        layers
    };
    let fixture = project_with_corner_and_tee(layers(&json!({}), &json!({})));
    write_wall(
        &fixture,
        "wall-other",
        "layer-004",
        [[0.0, 6.0], [4.0, 6.0]],
        json!({}),
    );
    let original = cache_keys(&fixture);
    let keys_with = |layer_001: &Value, layer_002: &Value| {
        write_layers(&fixture, layers(layer_001, layer_002));
        cache_keys(&fixture)
    };

    let cases: [(Value, Value, &[&str]); 4] = [
        // The Layer of wall-b: wall-b and its partner wall-a.
        (
            json!({}),
            json!({ "intersectionGroup": 0 }),
            &["wall-a", "wall-b"],
        ),
        (
            json!({}),
            json!({ "visible": false }),
            &["wall-a", "wall-b"],
        ),
        // Lock and wireframe do not change the shape of a wall.
        (json!({}), json!({ "locked": true, "wireframe": true }), &[]),
        // The Layer of wall-a: wall-a and both its partners.
        (
            json!({ "intersectionGroup": 3 }),
            json!({}),
            &["wall-a", "wall-b", "wall-c"],
        ),
    ];
    for (layer_001, layer_002, changed) in cases {
        let keys = keys_with(&layer_001, &layer_002);

        assert_eq!(
            changed_keys(&original, &keys),
            changed,
            "layer-001 {layer_001}, layer-002 {layer_002}"
        );
    }
    // Back to the original Layers, back to the original keys.
    assert_eq!(keys_with(&json!({}), &json!({})), original);
}
