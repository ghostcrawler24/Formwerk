//! Gesperrter Layer (#171) at Seam B (ADR 0001): „nach Kriterien auswählen“, the operation
//! the AI selection of M10 uses, hits no component on a hidden or locked Layer; a change to
//! a locked wall through the orchestrator is blocked and leaves no Undo Step; the scene
//! carries `locked`, and locking sends no wall to the engine.

use application_orchestrator::{
    CadAttributeEdit, CadAttributeKind, ChangeStatus, Orchestrator, ParameterSetting,
    ParameterValue,
};

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, orchestrator_with};

fn set(key: &str, value: ParameterValue) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(value),
    }
}

fn text(text: &str) -> ParameterValue {
    ParameterValue::Text(text.to_string())
}

fn ids(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| id.to_string()).collect()
}

/// „Attribute ändern“ of the Layer `id` with `settings`, accepted.
fn change_layer(orchestrator: &mut Orchestrator, id: &str, settings: Vec<ParameterSetting>) {
    let result = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Change {
            id: id.to_string(),
            settings,
        }])
        .unwrap();
    assert_eq!(
        result.status,
        ChangeStatus::Accepted,
        "{:?}",
        result.message
    );
}

/// The project `valid-two-storeys` (wall-001 and wall-003 on the ground Storey, wall-002
/// on the upper one, all on „Wand“) with wall-001 on the Layer „Tragwerk“ (`layer-002`) and
/// wall-003 on „Möbel“ (`layer-003`), both still open and shown.
fn project_on_three_layers(orchestrator: &mut Orchestrator) -> ProjectFixture {
    let project = support::fixture_project("valid-two-storeys");
    orchestrator.open_project(project.path()).unwrap();
    let created = orchestrator
        .change_cad_attributes(&["Tragwerk", "Möbel"].map(|name| CadAttributeEdit::Create {
            kind: CadAttributeKind::Layer,
            settings: vec![
                set("name", text(name)),
                set("visible", ParameterValue::Switch(true)),
            ],
        }))
        .unwrap();
    assert_eq!(
        created.status,
        ChangeStatus::Accepted,
        "{:?}",
        created.message
    );
    for (wall, layer) in [("wall-001", "layer-002"), ("wall-003", "layer-003")] {
        let moved = orchestrator
            .change_object_parameters(&ids(&[wall]), &[set("layerRef", text(layer))])
            .unwrap();
        assert_eq!(moved.status, ChangeStatus::Accepted, "{:?}", moved.message);
    }
    project
}

#[test]
fn select_by_criteria_hits_no_wall_on_a_hidden_or_locked_layer() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let _project = project_on_three_layers(&mut orchestrator);
    assert_eq!(
        orchestrator.select_by_criteria(&[], None, None).unwrap(),
        ["wall-001", "wall-002", "wall-003"]
    );

    change_layer(
        &mut orchestrator,
        "layer-002",
        vec![set("locked", ParameterValue::Switch(true))],
    );
    change_layer(
        &mut orchestrator,
        "layer-003",
        vec![set("visible", ParameterValue::Switch(false))],
    );

    assert_eq!(
        orchestrator.select_by_criteria(&[], None, None).unwrap(),
        ["wall-002"]
    );
}

#[test]
fn a_change_to_a_locked_wall_is_blocked_with_the_kernels_message_and_leaves_no_undo_step() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let _project = project_on_three_layers(&mut orchestrator);
    change_layer(
        &mut orchestrator,
        "layer-002",
        vec![set("locked", ParameterValue::Switch(true))],
    );
    let before = orchestrator.project_state().unwrap();

    let moved = orchestrator
        .move_objects(&ids(&["wall-001"]), [1.0, 0.0])
        .unwrap();

    assert_eq!(moved.status, ChangeStatus::Blocked);
    assert_eq!(
        moved.message.as_deref(),
        Some(
            "Die Bauteile wurden nicht verschoben: Die Wand wall-001 liegt auf dem gesperrten \
             Layer „Tragwerk“."
        )
    );
    assert_eq!(moved.state.undo_steps, before.undo_steps);
    assert_eq!(moved.state.undo.as_deref(), Some("Attribute ändern"));
}

#[test]
fn the_scene_carries_locked_per_wall_and_mesh_and_locking_sends_no_wall_to_the_engine() {
    let user_data = UserDataFolder::new();
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    let _project = project_on_three_layers(&mut orchestrator);
    let built = engine.built_walls();

    let locked = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Change {
            id: "layer-002".to_string(),
            settings: vec![set("locked", ParameterValue::Switch(true))],
        }])
        .unwrap()
        .state;

    let ground = &locked.scenes[0];
    assert_eq!(
        ground
            .walls
            .iter()
            .map(|wall| (wall.entity_id.as_str(), wall.locked))
            .collect::<Vec<_>>(),
        [("wall-001", true), ("wall-003", false)]
    );
    assert!(
        ground
            .meshes
            .iter()
            .all(|mesh| mesh.locked == (mesh.entity_id == "wall-001"))
    );
    let all = &locked.all_storeys_scene.meshes;
    assert!(
        all.iter()
            .any(|mesh| mesh.entity_id == "wall-001" && mesh.locked)
    );
    assert!(
        all.iter()
            .any(|mesh| mesh.entity_id == "wall-002" && !mesh.locked)
    );
    assert_eq!(engine.built_walls(), built, "locking builds no wall again");
}
