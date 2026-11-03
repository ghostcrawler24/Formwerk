//! Mehrere Gefälleflächen mit Teilungslinien (#315) at Seam B (ADR 0001): „Teilungslinie
//! setzen“ and a second arrow through the orchestrator, each its own Undo Step; the scene of
//! the slab carries its slope dividers and both arrows, the floor plan draws the slope divider
//! as a line, and the engine is asked for each layer as the union of its slope areas, each cut
//! with its own slope. A slope divider outside the outline is blocked with the kernel's
//! message.

use application_orchestrator::{
    ChangeStatus, NewSlab, NewSlope, Orchestrator, OutlinePoint, ParameterSetting, ParameterValue,
    ProjectState, SceneSlopeDivider, SlabSlopeEdit, SlopeOperation,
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

/// „Gefälle setzen“ of a new arrow from `start` along `direction`, 2 % for the whole slab.
fn set_slope(start: [f64; 2], direction: [f64; 2]) -> SlabSlopeEdit {
    edit(SlopeOperation::Set {
        index: None,
        slope: NewSlope {
            start,
            direction,
            slope: 0.02,
            layer: None,
        },
    })
}

/// The slope dividers of `slab-001` in the scene of the ground Storey.
fn dividers(state: &ProjectState) -> Option<Vec<SceneSlopeDivider>> {
    state
        .scenes
        .iter()
        .find(|scene| scene.storey_id == "storey-ground")?
        .slabs
        .iter()
        .flatten()
        .find(|slab| slab.entity_id == "slab-001")?
        .slope_dividers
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
fn a_valley_and_a_second_arrow_show_in_the_scene_and_build_the_union_of_two_cut_parts() {
    let user_data = UserDataFolder::new();
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    let _project = project_with_a_slab(&mut orchestrator);

    let set = orchestrator
        .edit_slab_slope(&edit(SlopeOperation::SetDivider {
            index: None,
            from: [2.0, 0.0],
            to: [2.0, 3.0],
        }))
        .unwrap();
    assert_accepted(&set);
    assert_eq!(set.state.undo.as_deref(), Some("Teilungslinie setzen"));
    assert_eq!(
        dividers(&set.state),
        Some(vec![SceneSlopeDivider {
            from: [2.0, 0.0],
            to: [2.0, 3.0],
        }])
    );
    // The contour, then the slope divider.
    assert_eq!(slab_lines(&set.state)[1], [[2.0, 0.0], [2.0, 3.0]]);

    // Both halves fall 2 % towards the valley.
    assert_accepted(
        &orchestrator
            .edit_slab_slope(&set_slope([0.0, 1.5], [1.0, 0.0]))
            .unwrap(),
    );
    let second = orchestrator
        .edit_slab_slope(&set_slope([4.0, 1.5], [-1.0, 0.0]))
        .unwrap();
    assert_accepted(&second);
    assert_eq!(second.state.undo.as_deref(), Some("Gefälle setzen"));
    let scene_slab = second.state.scenes[0..]
        .iter()
        .flat_map(|scene| scene.slabs.iter().flatten())
        .find(|slab| slab.entity_id == "slab-001")
        .expect("the slab is in a scene");
    assert_eq!(scene_slab.slopes.as_ref().map(Vec::len), Some(2));
    // The contour, two arrows of two lines each and the slope divider.
    assert_eq!(slab_lines(&second.state).len(), 6);

    // One layer: the union of the two halves, each cut with the plane of its own slope.
    let solids = engine.built_solids("slab-001");
    let Some(Solid::Union(left, right)) = solids.last() else {
        panic!("the slab with two slope areas should be a union: {solids:?}");
    };
    let normals: Vec<[f64; 3]> = [left, right]
        .iter()
        .map(|part| {
            let Solid::Trim { solid, .. } = part.as_ref() else {
                panic!("each part should be cut at its underside: {part:?}");
            };
            let Solid::Trim { plane, .. } = solid.as_ref() else {
                panic!("and at its top: {solid:?}");
            };
            plane.normal
        })
        .collect();
    assert_eq!(normals, [[0.02, 0.0, 1.0], [-0.02, 0.0, 1.0]]);
}

#[test]
fn a_slope_divider_outside_the_outline_is_blocked_and_one_inside_moves_and_goes() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let _project = project_with_a_slab(&mut orchestrator);

    let outside = orchestrator
        .edit_slab_slope(&edit(SlopeOperation::SetDivider {
            index: None,
            from: [2.0, 0.0],
            to: [2.0, 4.0],
        }))
        .unwrap();
    assert_eq!(outside.status, ChangeStatus::Blocked);
    assert!(
        outside.message.as_deref().is_some_and(|message| message
            .starts_with("Die Teilungslinie wurde nicht gesetzt")
            && message.contains("slope divider 1 must lie inside the outline")),
        "{:?}",
        outside.message
    );
    assert_eq!(dividers(&outside.state), None);

    assert_accepted(
        &orchestrator
            .edit_slab_slope(&edit(SlopeOperation::SetDivider {
                index: None,
                from: [2.0, 0.0],
                to: [2.0, 3.0],
            }))
            .unwrap(),
    );
    let moved = orchestrator
        .edit_slab_slope(&edit(SlopeOperation::MoveDivider {
            index: 0,
            offset: [0.5, 0.0],
        }))
        .unwrap();
    assert_accepted(&moved);
    assert_eq!(
        moved.state.undo.as_deref(),
        Some("Teilungslinie verschieben")
    );
    assert_eq!(
        dividers(&moved.state),
        Some(vec![SceneSlopeDivider {
            from: [2.5, 0.0],
            to: [2.5, 3.0],
        }])
    );
    let turned = orchestrator
        .edit_slab_slope(&edit(SlopeOperation::TurnDivider {
            index: 0,
            centre: [2.5, 0.0],
            to: [3.0, 3.0],
        }))
        .unwrap();
    assert_accepted(&turned);
    assert_eq!(turned.state.undo.as_deref(), Some("Teilungslinie drehen"));
    assert_eq!(
        dividers(&turned.state),
        Some(vec![SceneSlopeDivider {
            from: [2.5, 0.0],
            to: [3.0, 3.0],
        }])
    );

    let deleted = orchestrator
        .edit_slab_slope(&edit(SlopeOperation::DeleteDivider { index: 0 }))
        .unwrap();
    assert_accepted(&deleted);
    assert_eq!(deleted.state.undo.as_deref(), Some("Teilungslinie löschen"));
    assert_eq!(dividers(&deleted.state), None);
}
