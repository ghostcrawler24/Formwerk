//! Decke bearbeiten (#306) at Seam B (ADR 0001): the commands of M3.3 through the orchestrator
//! work on a slab: „Verschieben“, „Drehen“, „Spiegeln“, „Multiplizieren“, „Erhöhen“, „Auf
//! Geschoss kopieren“ and „Löschen“, each its own Undo Step; a slab on a hidden Layer is not
//! in the scene, one on a locked Layer is, marked `locked`, and no change reaches it.

use application_orchestrator::{
    CadAttributeEdit, ChangeStatus, NewSlab, ObjectTransform, Orchestrator, OutlinePoint,
    ParameterSetting, ParameterValue, ProjectState, Transformation,
};

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, orchestrator_with};

const RECTANGLE: [[f64; 2]; 4] = [[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0]];

fn ids(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| id.to_string()).collect()
}

/// The project `valid-two-storeys` with the slab `slab-001` (4 × 3 m) on the ground Storey.
fn project_with_a_slab(orchestrator: &mut Orchestrator) -> ProjectFixture {
    let project = support::fixture_project("valid-two-storeys");
    orchestrator.open_project(project.path()).unwrap();
    // The thickness and the Layer, as the slab tool sends them.
    let parameters = vec![
        ParameterSetting {
            key: "thickness".to_string(),
            value: Some(ParameterValue::Number(0.25)),
        },
        ParameterSetting {
            key: "layerRef".to_string(),
            value: Some(ParameterValue::Text("layer-001".to_string())),
        },
    ];
    let result = orchestrator
        .create_slab(&NewSlab {
            base_storey: "storey-ground".to_string(),
            outline: RECTANGLE
                .iter()
                .map(|&point| OutlinePoint {
                    point,
                    bulge: 0.0,
                    edge_angle: None,
                })
                .collect(),
            parameters,
        })
        .unwrap();
    assert_accepted(&result);
    project
}

/// The outline of the slab `id` on the Storey `storey`, if its scene has it.
fn outline_on(state: &ProjectState, storey: &str, id: &str) -> Option<Vec<[f64; 2]>> {
    state
        .scenes
        .iter()
        .find(|scene| scene.storey_id == storey)?
        .slabs
        .iter()
        .flatten()
        .find(|slab| slab.entity_id == id)
        .map(|slab| slab.outline.iter().map(|point| point.point).collect())
}

fn set_layer(orchestrator: &mut Orchestrator, key: &str, value: bool) -> ProjectState {
    orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Change {
            id: "layer-001".to_string(),
            settings: vec![ParameterSetting {
                key: key.to_string(),
                value: Some(ParameterValue::Switch(value)),
            }],
        }])
        .unwrap()
        .state
}

fn transformation(
    entity_ids: &[&str],
    transformation: Transformation,
    copies: u32,
) -> ObjectTransform {
    ObjectTransform {
        entity_ids: ids(entity_ids),
        transformation,
        copies,
    }
}

#[test]
fn moving_and_rotating_a_slab_change_its_outline_in_the_scene_each_as_one_undo_step() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let _project = project_with_a_slab(&mut orchestrator);

    let moved = orchestrator
        .move_objects(&ids(&["slab-001"]), [1.0, 2.0])
        .unwrap();

    assert_accepted(&moved);
    assert_eq!(moved.state.undo.as_deref(), Some("Verschieben"));
    assert_eq!(
        outline_on(&moved.state, "storey-ground", "slab-001").unwrap(),
        [[1.0, 2.0], [5.0, 2.0], [5.0, 5.0], [1.0, 5.0]]
    );

    let rotated = orchestrator
        .transform_objects(&transformation(
            &["slab-001"],
            Transformation::Rotate {
                centre: [1.0, 2.0],
                angle: 90.0,
            },
            0,
        ))
        .unwrap();
    assert_accepted(&rotated);
    assert_eq!(rotated.state.undo.as_deref(), Some("Drehen"));
    let corners = outline_on(&rotated.state, "storey-ground", "slab-001").unwrap();
    assert!((corners[1][0] - 1.0).abs() < 1e-9 && (corners[1][1] - 6.0).abs() < 1e-9);

    let undone = orchestrator.undo().unwrap();
    assert_eq!(
        outline_on(&undone.state, "storey-ground", "slab-001").unwrap()[0],
        [1.0, 2.0]
    );
    let undone = orchestrator.undo().unwrap();
    assert_eq!(
        outline_on(&undone.state, "storey-ground", "slab-001").unwrap(),
        RECTANGLE
    );
}

#[test]
fn mirroring_and_raising_a_slab_are_their_own_undo_steps_and_raising_lifts_its_top() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let _project = project_with_a_slab(&mut orchestrator);

    let mirrored = orchestrator
        .transform_objects(&transformation(
            &["slab-001"],
            Transformation::Mirror {
                axis: [[0.0, 0.0], [0.0, 1.0]],
            },
            0,
        ))
        .unwrap();
    assert_accepted(&mirrored);
    assert_eq!(mirrored.state.undo.as_deref(), Some("Spiegeln"));
    assert_eq!(
        outline_on(&mirrored.state, "storey-ground", "slab-001").unwrap()[1],
        [-4.0, 0.0]
    );

    let raised = orchestrator
        .transform_objects(&transformation(
            &["slab-001"],
            Transformation::Raise { difference: 0.5 },
            0,
        ))
        .unwrap();
    assert_accepted(&raised);
    assert_eq!(raised.state.undo.as_deref(), Some("Erhöhen"));
    let slab = raised.state.scenes[0].slabs.as_ref().unwrap();
    assert_eq!(slab[0].top, 0.5);
}

#[test]
fn multiplying_a_slab_and_copying_it_to_a_storey_give_new_ids_and_undo_takes_them_back() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let _project = project_with_a_slab(&mut orchestrator);

    let multiplied = orchestrator
        .multiply_objects(&transformation(
            &["slab-001"],
            Transformation::Move { offset: [0.0, 4.0] },
            1,
        ))
        .unwrap();
    assert_accepted(&multiplied);
    assert_eq!(multiplied.state.undo.as_deref(), Some("Multiplizieren"));
    assert_eq!(
        outline_on(&multiplied.state, "storey-ground", "slab-002").unwrap()[0],
        [0.0, 4.0]
    );

    let copied = orchestrator
        .move_to_storeys(&ids(&["slab-001"]), &ids(&["storey-upper"]), true)
        .unwrap();
    assert_accepted(&copied);
    assert_eq!(copied.state.undo.as_deref(), Some("Auf Geschoss kopieren"));
    assert_eq!(
        outline_on(&copied.state, "storey-upper", "slab-003").unwrap(),
        RECTANGLE
    );
    assert!(outline_on(&copied.state, "storey-upper", "slab-001").is_none());

    let undone = orchestrator.undo().unwrap();
    assert!(outline_on(&undone.state, "storey-upper", "slab-003").is_none());
    assert!(outline_on(&undone.state, "storey-ground", "slab-002").is_some());
}

#[test]
fn deleting_a_slab_takes_it_out_of_the_scene_and_undo_brings_it_back() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let project = project_with_a_slab(&mut orchestrator);

    let deleted = orchestrator.delete_objects(&ids(&["slab-001"])).unwrap();

    assert_accepted(&deleted);
    assert_eq!(deleted.state.undo.as_deref(), Some("Löschen"));
    assert!(outline_on(&deleted.state, "storey-ground", "slab-001").is_none());
    assert!(!project.path().join("objects/slab-001").exists());

    let undone = orchestrator.undo().unwrap();
    assert!(outline_on(&undone.state, "storey-ground", "slab-001").is_some());
}

#[test]
fn a_slab_on_a_hidden_layer_is_not_in_the_scene_and_one_on_a_locked_layer_is_locked() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let _project = project_with_a_slab(&mut orchestrator);

    let hidden = set_layer(&mut orchestrator, "visible", false);
    assert!(outline_on(&hidden, "storey-ground", "slab-001").is_none());
    assert!(
        hidden
            .scenes
            .iter()
            .flat_map(|scene| &scene.meshes)
            .all(|mesh| mesh.entity_id != "slab-001")
    );

    set_layer(&mut orchestrator, "visible", true);
    let locked = set_layer(&mut orchestrator, "locked", true);
    let ground = &locked.scenes[0];
    assert!(
        ground
            .slabs
            .as_ref()
            .unwrap()
            .iter()
            .all(|slab| slab.locked)
    );
    assert!(
        ground
            .meshes
            .iter()
            .filter(|mesh| mesh.entity_id == "slab-001")
            .all(|mesh| mesh.locked)
    );

    let moved = orchestrator
        .move_objects(&ids(&["slab-001"]), [1.0, 0.0])
        .unwrap();
    assert_eq!(moved.status, ChangeStatus::Blocked);
    assert!(
        moved
            .message
            .as_deref()
            .is_some_and(|message| message.contains("Die Decke slab-001 liegt auf dem gesperrten")),
        "{:?}",
        moved.message
    );
}
