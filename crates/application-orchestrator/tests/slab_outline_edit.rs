//! „Umriss bearbeiten“ (#309) at Seam B (ADR 0001): a point of a slab moved through the
//! orchestrator, the slab of the scene with its new outline, the Undo Step named after the
//! operation, Rückgängig, and deleting one of the last three points as an error.

use application_orchestrator::{
    NewSlab, OutlineOperation, OutlinePoint, OutlineRing, ProjectState, SceneSlab, SlabOutlineEdit,
};

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, orchestrator_with};

/// A ring of straight pieces through `points`.
fn ring(points: &[[f64; 2]]) -> Vec<OutlinePoint> {
    points
        .iter()
        .map(|&point| OutlinePoint {
            point,
            bulge: 0.0,
            edge_angle: None,
        })
        .collect()
}

fn slab_001(state: &ProjectState) -> &SceneSlab {
    state
        .scenes
        .iter()
        .find(|scene| scene.storey_id == "storey-ground")
        .and_then(|scene| {
            scene
                .slabs
                .iter()
                .flatten()
                .find(|slab| slab.entity_id == "slab-001")
        })
        .expect("the ground Storey has slab-001")
}

fn orchestrator_with_a_slab(
    user_data: &UserDataFolder,
    folder: &ProjectFixture,
    outline: &[[f64; 2]],
) -> application_orchestrator::Orchestrator {
    let mut orchestrator = orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.create_project(folder.path()).unwrap();
    let presets = orchestrator.tool_presets("slab").unwrap();
    orchestrator
        .create_slab(&NewSlab {
            base_storey: "storey-ground".to_string(),
            outline: ring(outline),
            parameters: presets,
        })
        .unwrap();
    orchestrator
}

#[test]
fn a_moved_point_shows_in_the_scene_and_goes_with_undo() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with_a_slab(
        &user_data,
        &folder,
        &[[0.0, 0.0], [6.0, 0.0], [6.0, 4.0], [0.0, 4.0]],
    );

    let result = orchestrator
        .edit_slab_outline(&SlabOutlineEdit {
            slab_id: "slab-001".to_string(),
            ring: OutlineRing::Outline,
            operation: OutlineOperation::MovePoint {
                index: 2,
                to: [7.0, 5.0],
            },
        })
        .unwrap();

    assert_accepted(&result);
    assert_eq!(result.state.undo.as_deref(), Some("Punkt verschieben"));
    assert_eq!(
        slab_001(&result.state).outline,
        ring(&[[0.0, 0.0], [6.0, 0.0], [7.0, 5.0], [0.0, 4.0]])
    );

    let undone = orchestrator.undo().unwrap();
    assert_eq!(
        slab_001(&undone.state).outline,
        ring(&[[0.0, 0.0], [6.0, 0.0], [6.0, 4.0], [0.0, 4.0]])
    );
}

#[test]
fn deleting_one_of_the_last_three_points_is_refused_with_the_reason() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator =
        orchestrator_with_a_slab(&user_data, &folder, &[[0.0, 0.0], [6.0, 0.0], [0.0, 4.0]]);

    let error = orchestrator
        .edit_slab_outline(&SlabOutlineEdit {
            slab_id: "slab-001".to_string(),
            ring: OutlineRing::Outline,
            operation: OutlineOperation::DeletePoint { index: 0 },
        })
        .unwrap_err();

    assert!(
        error
            .to_string()
            .contains("at least 3 points must stay in the outline of slab-001"),
        "{error}"
    );
}
