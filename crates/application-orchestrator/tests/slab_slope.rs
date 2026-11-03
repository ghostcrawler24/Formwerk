//! Gefälle der Decke (#314) at Seam B (ADR 0001): „Gefälle setzen“, „Gefälle verschieben“,
//! „Gefälle drehen“ and „Gefälle löschen“ through the orchestrator, each its own Undo Step;
//! the scene of the slab carries its slope arrows, the floor plan draws each as a shaft and
//! a head, and the engine is asked for its layers cut with the plane of the slope.

use application_orchestrator::{
    ChangeStatus, NewSlab, NewSlope, Orchestrator, OutlinePoint, ParameterSetting, ParameterValue,
    ProjectState, SceneSlope, SlabSlopeEdit, SlopeOperation,
};
use geometry::Solid;

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, orchestrator_with};

const RECTANGLE: [[f64; 2]; 4] = [[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0]];

/// The project `valid-two-storeys` with the slab `slab-001` (4 × 3 m, 0.25 m thick) on the
/// ground Storey.
fn project_with_a_slab(orchestrator: &mut Orchestrator) -> ProjectFixture {
    let project = support::fixture_project("valid-two-storeys");
    orchestrator.open_project(project.path()).unwrap();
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
            parameters: vec![ParameterSetting {
                key: "thickness".to_string(),
                value: Some(ParameterValue::Number(0.25)),
            }],
        })
        .unwrap();
    assert_accepted(&result);
    project
}

fn edit(operation: SlopeOperation) -> SlabSlopeEdit {
    SlabSlopeEdit {
        slab_id: "slab-001".to_string(),
        operation,
    }
}

fn set_slope() -> SlabSlopeEdit {
    edit(SlopeOperation::Set {
        index: None,
        slope: NewSlope {
            start: [1.0, 1.0],
            direction: [1.0, 0.0],
            slope: 0.02,
            layer: None,
        },
    })
}

/// The slope arrows of `slab-001` in the scene of the ground Storey.
fn slopes(state: &ProjectState) -> Option<Vec<SceneSlope>> {
    state
        .scenes
        .iter()
        .find(|scene| scene.storey_id == "storey-ground")?
        .slabs
        .iter()
        .flatten()
        .find(|slab| slab.entity_id == "slab-001")?
        .slopes
        .clone()
}

/// The lines of `slab-001` in the floor plan of the ground Storey, as their points.
fn slab_lines(state: &ProjectState) -> Vec<Vec<[f64; 2]>> {
    state
        .scenes
        .iter()
        .find(|scene| scene.storey_id == "storey-ground")
        .unwrap()
        .lines
        .iter()
        .filter(|line| line.entity_id == "slab-001")
        .map(|line| line.points.clone())
        .collect()
}

#[test]
fn a_slope_set_and_deleted_shows_in_the_scene_as_its_arrow_each_as_one_undo_step() {
    let user_data = UserDataFolder::new();
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    let _project = project_with_a_slab(&mut orchestrator);
    assert_eq!(slab_lines(&orchestrator.project_state().unwrap()).len(), 1);

    let set = orchestrator.edit_slab_slope(&set_slope()).unwrap();

    assert_accepted(&set);
    assert_eq!(set.state.undo.as_deref(), Some("Gefälle setzen"));
    assert_eq!(
        slopes(&set.state),
        Some(vec![SceneSlope {
            start: [1.0, 1.0],
            direction: [1.0, 0.0],
            slope: 0.02,
            layer: None,
        }])
    );
    // The contour, then the shaft of the arrow 1 m along x and its head.
    let lines = slab_lines(&set.state);
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[1], [[1.0, 1.0], [2.0, 1.0]]);
    assert_eq!(lines[2].len(), 3);
    assert_eq!(lines[2][1], [2.0, 1.0]);
    // The strokes of the head reach back from the tip, one to each side of the shaft.
    assert!(lines[2][0][0] < 2.0 && lines[2][2][0] < 2.0);
    assert!((lines[2][0][1] - 1.0) * (lines[2][2][1] - 1.0) < 0.0);
    // The layer is cut with the plane of the slope, at its top and at its underside.
    let solids = engine.built_solids("slab-001");
    let Some(Solid::Trim { solid, plane, name }) = solids.last() else {
        panic!("the slab in slope should be trimmed: {solids:?}");
    };
    assert_eq!(name, "bottom");
    assert_eq!(plane.normal, [-0.02, 0.0, -1.0]);
    assert!(matches!(**solid, Solid::Trim { ref name, .. } if name == "top"));

    let deleted = orchestrator
        .edit_slab_slope(&edit(SlopeOperation::Delete { index: 0 }))
        .unwrap();
    assert_accepted(&deleted);
    assert_eq!(deleted.state.undo.as_deref(), Some("Gefälle löschen"));
    assert_eq!(slopes(&deleted.state), None);

    let undone = orchestrator.undo().unwrap();
    assert_eq!(slopes(&undone.state).map(|slopes| slopes.len()), Some(1));
}

#[test]
fn moving_and_turning_a_slope_move_and_turn_its_arrow() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let _project = project_with_a_slab(&mut orchestrator);
    assert_accepted(&orchestrator.edit_slab_slope(&set_slope()).unwrap());

    let moved = orchestrator
        .edit_slab_slope(&edit(SlopeOperation::Move {
            index: 0,
            offset: [1.0, 0.5],
        }))
        .unwrap();
    assert_eq!(moved.state.undo.as_deref(), Some("Gefälle verschieben"));
    let turned = orchestrator
        .edit_slab_slope(&edit(SlopeOperation::Turn {
            index: 0,
            direction: [0.0, -2.0],
        }))
        .unwrap();

    assert_eq!(turned.state.undo.as_deref(), Some("Gefälle drehen"));
    let slope = slopes(&turned.state).unwrap()[0];
    assert_eq!((slope.start, slope.direction), ([2.0, 1.5], [0.0, -1.0]));
}

#[test]
fn a_slope_of_a_layer_the_slab_lacks_is_blocked_with_the_kernels_reason() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let _project = project_with_a_slab(&mut orchestrator);

    let result = orchestrator
        .edit_slab_slope(&edit(SlopeOperation::Set {
            index: None,
            slope: NewSlope {
                start: [1.0, 1.0],
                direction: [1.0, 0.0],
                slope: 0.02,
                layer: Some(2),
            },
        }))
        .unwrap();

    assert_eq!(result.status, ChangeStatus::Blocked);
    assert_eq!(
        result.message.as_deref(),
        Some(
            "Das Gefälle wurde nicht gesetzt: slab slab-001 slope 1 names layer 2, but the slab has 1 layer."
        )
    );
    assert_eq!(slopes(&result.state), None);
}
