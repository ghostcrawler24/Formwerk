//! The Layers as a view with a Layer Combination shows them (#599), at Seam A (ADR 0001): a
//! state in memory with the visibility, the wireframe and the intersection group the
//! combination has per Layer. The locks stay as the project has them, and nothing is written.

use project_kernel::{
    CadAttributeKind, LayerStates, ProjectSnapshot, derive_wall_parameters, load_project,
    objects_on_hidden_layers, objects_on_locked_layers, objects_on_wireframe_layers,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// An empty project with the Layers `layer-001`, locked, and `layer-002`, a wall on each, which
/// meet in an L corner, and the Layer Combinations `combinations`: each its rows.
fn project(combinations: &[Value]) -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    let write = |path: &str, json: Value| {
        fixture.write(path, serde_json::to_string_pretty(&json).unwrap());
    };
    write(
        "cad/layers.json",
        json!({ "recordSchemaVersion": 1, "entries": [
            { "id": "layer-001", "name": "Tragwerk", "visible": true, "locked": true },
            { "id": "layer-002", "name": "Vorsatzschale", "visible": true }
        ]}),
    );
    let entries: Vec<Value> = combinations
        .iter()
        .zip(1..)
        .map(|(rows, number)| {
            json!({
                "id": format!("layer-combination-{number:03}"),
                "name": format!("Kombination {number}"),
                "layers": rows
            })
        })
        .collect();
    write(
        "cad/layer-combinations.json",
        json!({ "recordSchemaVersion": 1, "entries": entries }),
    );
    for (id, layer, axis, connections) in [
        (
            "wall-001",
            "layer-001",
            [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]],
            json!({ "end": [{ "wallRef": "wall-002", "end": "start" }] }),
        ),
        (
            "wall-002",
            "layer-002",
            [[4.0, 0.0, 0.0], [4.0, 3.0, 0.0]],
            json!({ "start": [{ "wallRef": "wall-001", "end": "end" }] }),
        ),
    ] {
        write(
            &format!("objects/{id}/object.json"),
            json!({
                "id": id,
                "recordSchemaVersion": 1,
                "type": "wall",
                "role": "block",
                "layerRef": layer,
                "references": { "baseStorey": "storey-ground", "connections": connections },
                "placement": { "coordinateFrame": "project", "axis": axis },
                "parameters": { "height": 2.8, "thickness": 0.2 }
            }),
        );
    }
    fixture
}

/// A row of a combination.
fn row(layer: &str, visible: bool, locked: bool, wireframe: bool, group: u32) -> Value {
    json!({
        "layerRef": layer,
        "visible": visible,
        "locked": locked,
        "wireframe": wireframe,
        "intersectionGroup": group
    })
}

/// The state of `snapshot` a view with the combination `id` shows.
fn shown(snapshot: &ProjectSnapshot, id: &str) -> Option<ProjectSnapshot> {
    let combination = snapshot
        .cad_attribute_of(CadAttributeKind::LayerCombination, id)
        .expect("the project has it");
    snapshot.with_layer_states(&LayerStates::of(combination.json()))
}

/// How many walls the end of `wall-001` is cut against.
fn cut_at_the_corner(snapshot: &ProjectSnapshot) -> usize {
    let walls = derive_wall_parameters(snapshot);
    walls[0].intersected_connections().end.len()
}

#[test]
fn a_combination_decides_visibility_wireframe_and_intersection_group_but_not_the_lock() {
    let fixture = project(&[
        json!([
            row("layer-001", true, false, true, 1),
            row("layer-002", false, true, false, 1)
        ]),
        json!([row("layer-002", true, true, false, 0)]),
    ]);
    let files = fixture.files();
    let snapshot = load_project(fixture.path()).unwrap();
    assert_eq!(cut_at_the_corner(&snapshot), 1);

    let hidden = shown(&snapshot, "layer-combination-001").unwrap();
    let apart = shown(&snapshot, "layer-combination-002").unwrap();

    assert!(objects_on_hidden_layers(&hidden).contains("wall-002"));
    assert!(objects_on_wireframe_layers(&hidden).contains("wall-001"));
    assert_eq!(cut_at_the_corner(&hidden), 0);
    // A Layer it does not name stays as it is.
    assert!(objects_on_hidden_layers(&apart).is_empty());
    assert!(objects_on_wireframe_layers(&apart).is_empty());
    assert_eq!(cut_at_the_corner(&apart), 0);
    for state in [&hidden, &apart] {
        assert_eq!(
            objects_on_locked_layers(state),
            objects_on_locked_layers(&snapshot)
        );
    }
    assert_eq!(fixture.files(), files);
}

#[test]
fn a_combination_that_says_nothing_else_makes_no_other_state() {
    let fixture = project(&[
        // As the Layers are, but for the lock.
        json!([
            row("layer-001", true, false, false, 1),
            row("layer-002", true, true, false, 1)
        ]),
        json!([]),
        // A Layer that is gone.
        json!([row("layer-009", false, false, true, 0)]),
    ]);
    let snapshot = load_project(fixture.path()).unwrap();

    for id in [
        "layer-combination-001",
        "layer-combination-002",
        "layer-combination-003",
    ] {
        assert!(shown(&snapshot, id).is_none(), "{id}");
    }
}
