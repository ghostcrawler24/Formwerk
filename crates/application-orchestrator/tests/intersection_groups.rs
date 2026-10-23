//! Verschneidungsgruppe (#173) in the scene, at Seam B (ADR 0001): changing the
//! intersection group or the visibility of a Layer builds exactly its walls and their
//! partners again, and plan and 3D show the corner the kernel names as intersected.

use application_orchestrator::{
    CadAttributeEdit, ChangeStatus, ParameterSetting, ParameterValue, ProjectState,
};
use serde_json::{Value, json};

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, assert_footprint, orchestrator_with};

/// A project with the Layers `layer-001` „Tragwerk“ and `layer-002` „Vorsatzschale“, both
/// shown and without a group (1), and three walls 0.24 thick around their axis:
/// `wall-001` (`layer-001`) along x to (4, 0), `wall-002` (`layer-002`) from there along y up
/// to (4, 3), connected to it at that L corner, and `wall-003` (`layer-001`) on its own at
/// y = 5.
fn project_with_corner() -> ProjectFixture {
    let project = ProjectFixture::empty_project();
    let layers = json!({
        "recordSchemaVersion": 1,
        "entries": [
            { "id": "layer-001", "name": "Tragwerk", "visible": true },
            { "id": "layer-002", "name": "Vorsatzschale", "visible": true }
        ]
    });
    project.write(
        "cad/layers.json",
        serde_json::to_string_pretty(&layers).unwrap(),
    );
    let wall = |id: &str, layer: &str, axis: [[f64; 3]; 2], connections: Value| {
        let record = json!({
            "id": id,
            "recordSchemaVersion": 1,
            "type": "wall",
            "role": "block",
            "layerRef": layer,
            "references": { "baseStorey": "storey-ground", "connections": connections },
            "placement": { "coordinateFrame": "project", "axis": axis },
            "parameters": { "height": 2.8, "thickness": 0.24 }
        });
        project.write(
            &format!("objects/{id}/object.json"),
            serde_json::to_string_pretty(&record).unwrap(),
        );
    };
    wall(
        "wall-001",
        "layer-001",
        [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]],
        json!({ "end": [{ "wallRef": "wall-002", "end": "start" }] }),
    );
    wall(
        "wall-002",
        "layer-002",
        [[4.0, 0.0, 0.0], [4.0, 3.0, 0.0]],
        json!({ "start": [{ "wallRef": "wall-001", "end": "end" }] }),
    );
    wall(
        "wall-003",
        "layer-001",
        [[0.0, 5.0, 0.0], [4.0, 5.0, 0.0]],
        json!({}),
    );
    project
}

fn change_layer_002(key: &str, value: ParameterValue) -> Vec<CadAttributeEdit> {
    vec![CadAttributeEdit::Change {
        id: "layer-002".to_string(),
        settings: vec![ParameterSetting {
            key: key.to_string(),
            value: Some(value),
        }],
    }]
}

/// The outline of the cut of `entity_id` in the plan of the ground Storey, rounded to 1e-6 m.
fn outline_of(state: &ProjectState, entity_id: &str) -> Vec<[f64; 2]> {
    state.scenes[0]
        .outlines
        .iter()
        .find(|outline| outline.entity_id == entity_id)
        .expect("the wall should have an outline")
        .points
        .iter()
        .map(|[x, y]| [(x * 1e6).round() / 1e6, (y * 1e6).round() / 1e6])
        .collect()
}

/// The walls the engine was asked for since it had built `since`, sorted.
fn built_since(engine: &FakeEngine, since: usize) -> Vec<String> {
    let mut built = engine.built_walls()[since..].to_vec();
    built.sort();
    built
}

#[test]
fn intersection_group_0_builds_exactly_the_wall_and_its_partner_again_with_square_ends() {
    let user_data = UserDataFolder::new();
    let project = project_with_corner();
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();
    // Both Layers are in group 1: the walls meet on the mitre.
    assert_eq!(
        outline_of(&opened, "wall-001"),
        [[0.0, -0.12], [4.12, -0.12], [3.88, 0.12], [0.0, 0.12]]
    );
    let built = engine.built_walls().len();

    let changed = orchestrator
        .change_cad_attributes(&change_layer_002(
            "intersectionGroup",
            ParameterValue::Number(0.0),
        ))
        .unwrap();

    assert_eq!(
        changed.status,
        ChangeStatus::Accepted,
        "{:?}",
        changed.message
    );
    assert_eq!(built_since(&engine, built), ["wall-001", "wall-002"]);
    // The connection stays stored; both ends are square and the bodies overlap.
    assert_eq!(
        outline_of(&changed.state, "wall-001"),
        [[0.0, -0.12], [4.0, -0.12], [4.0, 0.12], [0.0, 0.12]]
    );
    assert_eq!(
        outline_of(&changed.state, "wall-002"),
        [[4.12, 0.0], [4.12, 3.0], [3.88, 3.0], [3.88, 0.0]]
    );
    let wall_001 = &changed.state.scenes[0].walls[0];
    assert_eq!(wall_001.entity_id, "wall-001");
    assert_eq!(wall_001.connections.end.len(), 1);
}

#[test]
fn a_hidden_partner_leaves_no_corner_in_3d_and_showing_it_again_brings_the_corner_back() {
    let user_data = UserDataFolder::new();
    let project = project_with_corner();
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    let built = engine.built_walls().len();

    let hidden = orchestrator
        .change_cad_attributes(&change_layer_002("visible", ParameterValue::Switch(false)))
        .unwrap();

    assert_eq!(
        hidden.status,
        ChangeStatus::Accepted,
        "{:?}",
        hidden.message
    );
    // wall-001 goes to the engine again, square at (4, 0); wall-002 is not shown.
    assert_eq!(built_since(&engine, built), ["wall-001"]);
    assert_footprint(engine.last_built_footprint(), [0.0, -0.12], [4.0, 0.12]);
    assert_eq!(
        outline_of(&hidden.state, "wall-001"),
        [[0.0, -0.12], [4.0, -0.12], [4.0, 0.12], [0.0, 0.12]]
    );
    let built = engine.built_walls().len();

    let shown = orchestrator
        .change_cad_attributes(&change_layer_002("visible", ParameterValue::Switch(true)))
        .unwrap();

    assert_eq!(built_since(&engine, built), ["wall-001", "wall-002"]);
    assert_eq!(
        outline_of(&shown.state, "wall-001"),
        [[0.0, -0.12], [4.12, -0.12], [3.88, 0.12], [0.0, 0.12]]
    );
}
