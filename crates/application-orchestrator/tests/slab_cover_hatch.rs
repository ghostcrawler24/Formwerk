//! Deckschraffur der Decke (#320) at Seam B (ADR 0001): the scene of a slab carries its cover
//! hatch as a polygon of its outline with the Hatch Pattern, the pens and the orientation
//! (`global`, `element`, `distorted`) it is drawn in; a slab without a cover hatch carries
//! none.

use application_orchestrator::{
    ChangeResult, ChangeStatus, NewSlab, NewSlabCutout, OutlinePoint, ParameterSetting,
    ParameterValue, ProjectState, SceneHatchOrientation,
};

mod support;
use support::{FakeEngine, UserDataFolder, orchestrator_with};

/// A slanted room: the first edge runs from (1, 0) to (5, 1).
const SLANTED: [[f64; 2]; 4] = [[1.0, 0.0], [5.0, 1.0], [4.0, 4.0], [0.0, 3.0]];

fn set(key: &str, value: ParameterValue) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(value),
    }
}

fn text(value: &str) -> ParameterValue {
    ParameterValue::Text(value.to_string())
}

fn slab() -> NewSlab {
    NewSlab {
        base_storey: "storey-ground".to_string(),
        outline: SLANTED
            .iter()
            .map(|&point| OutlinePoint {
                point,
                bulge: 0.0,
                edge_angle: None,
            })
            .collect(),
        parameters: vec![
            set("structure", text("thickness")),
            set("thickness", ParameterValue::Number(0.25)),
        ],
    }
}

/// The cover hatches of `slab-001` in the plan of the ground floor.
fn cover_hatches(state: &ProjectState) -> Vec<&application_orchestrator::SceneCutPolygon> {
    state.scenes[0]
        .cut_polygons
        .iter()
        .filter(|polygon| polygon.entity_id == "slab-001")
        .collect()
}

fn orientation(origin: [f64; 2], x_axis: [f64; 2], y_axis: [f64; 2]) -> SceneHatchOrientation {
    SceneHatchOrientation {
        origin,
        x_axis,
        y_axis,
    }
}

fn change(
    orchestrator: &mut application_orchestrator::Orchestrator,
    settings: &[ParameterSetting],
) -> ChangeResult {
    let result = orchestrator
        .change_object_parameters(&["slab-001".to_string()], settings)
        .unwrap();
    assert_eq!(
        result.status,
        ChangeStatus::Accepted,
        "{:?}",
        result.message
    );
    result
}

#[test]
fn a_slab_has_a_cover_hatch_in_its_scene_only_with_a_pattern() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-thickness-rules");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();

    let created = orchestrator.create_slab(&slab()).unwrap();

    assert!(cover_hatches(&created.state).is_empty());

    let result = change(
        &mut orchestrator,
        &[
            set("coverHatchRef", text("hatch-diagonal")),
            set("coverForegroundPen", ParameterValue::Number(5.0)),
            set("coverBackgroundPen", ParameterValue::Number(9.0)),
        ],
    );

    let hatches = cover_hatches(&result.state);
    assert_eq!(hatches.len(), 1);
    assert_eq!(hatches[0].hatch_pattern_id, "hatch-diagonal");
    assert_eq!(hatches[0].foreground_pen, 5);
    assert_eq!(hatches[0].background_pen, Some(9));
    assert_eq!(hatches[0].points, SLANTED);
    assert!(
        result.state.scenes[0]
            .hatch_patterns
            .iter()
            .any(|pattern| pattern.id == "hatch-diagonal"),
        "the table of the Hatch Patterns names it"
    );
    assert_eq!(
        hatches[0].hatch_orientation,
        orientation([0.0, 0.0], [1.0, 0.0], [0.0, 1.0]),
        "without an orientation the hatch lies at the project origin"
    );
}

#[test]
fn the_cover_hatch_is_oriented_global_at_the_element_or_distorted() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-thickness-rules");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator.create_slab(&slab()).unwrap();
    change(
        &mut orchestrator,
        &[set("coverHatchRef", text("hatch-diagonal"))],
    );
    let (long, short) = (17f64.sqrt(), 10f64.sqrt());

    let element = change(
        &mut orchestrator,
        &[set("coverHatchOrientation", text("element"))],
    );
    // From the first corner along the first edge, y to its left.
    assert_orientation(
        &cover_hatches(&element.state)[0].hatch_orientation,
        orientation(
            [1.0, 0.0],
            [4.0 / long, 1.0 / long],
            [-1.0 / long, 4.0 / long],
        ),
    );

    let distorted = change(
        &mut orchestrator,
        &[set("coverHatchOrientation", text("distorted"))],
    );
    // Along the first edge and along the last one, both 1 long.
    assert_orientation(
        &cover_hatches(&distorted.state)[0].hatch_orientation,
        orientation(
            [1.0, 0.0],
            [4.0 / long, 1.0 / long],
            [-1.0 / short, 3.0 / short],
        ),
    );

    let global = change(
        &mut orchestrator,
        &[set("coverHatchOrientation", text("global"))],
    );
    assert_orientation(
        &cover_hatches(&global.state)[0].hatch_orientation,
        orientation([0.0, 0.0], [1.0, 0.0], [0.0, 1.0]),
    );
}

fn assert_orientation(actual: &SceneHatchOrientation, expected: SceneHatchOrientation) {
    let close = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9;
    assert!(
        close(actual.origin, expected.origin)
            && close(actual.x_axis, expected.x_axis)
            && close(actual.y_axis, expected.y_axis),
        "{actual:?} instead of {expected:?}"
    );
}

/// Whether `point` lies inside `polygon` by the even-odd rule the plan fills hatches with.
fn even_odd_inside(polygon: &[[f64; 2]], point: [f64; 2]) -> bool {
    let mut inside = false;
    for (index, a) in polygon.iter().enumerate() {
        let b = polygon[(index + 1) % polygon.len()];
        if (a[1] > point[1]) != (b[1] > point[1])
            && point[0] < a[0] + (point[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0])
        {
            inside = !inside;
        }
    }
    inside
}

#[test]
fn the_cover_hatch_leaves_out_the_cut_outs_of_the_slab() {
    // #307: a slab of 6 × 4 m with a hole of 1 × 2 m and one of 1 × 1 m, hatched.
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-thickness-rules");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    let ring = |points: [[f64; 2]; 4]| -> Vec<OutlinePoint> {
        points
            .iter()
            .map(|&point| OutlinePoint {
                point,
                bulge: 0.0,
                edge_angle: None,
            })
            .collect()
    };
    orchestrator
        .create_slab(&NewSlab {
            outline: ring([[0.0, 0.0], [6.0, 0.0], [6.0, 4.0], [0.0, 4.0]]),
            ..slab()
        })
        .unwrap();
    for points in [
        [[2.0, 1.0], [3.0, 1.0], [3.0, 3.0], [2.0, 3.0]],
        [[4.0, 1.0], [5.0, 1.0], [5.0, 2.0], [4.0, 2.0]],
    ] {
        let result = orchestrator
            .create_slab_cutout(&NewSlabCutout {
                slab_id: "slab-001".to_string(),
                ring: ring(points),
            })
            .unwrap();
        assert_eq!(
            result.status,
            ChangeStatus::Accepted,
            "{:?}",
            result.message
        );
    }

    let result = change(
        &mut orchestrator,
        &[set("coverHatchRef", text("hatch-diagonal"))],
    );

    let hatches = cover_hatches(&result.state);
    assert_eq!(hatches.len(), 1);
    let points = &hatches[0].points;
    let area = points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
        .sum::<f64>()
        .abs()
        / 2.0;
    assert!((area - 21.0).abs() < 1e-9, "{area}: {points:?}");
    for (point, inside) in [
        ([1.0, 2.0], true),
        ([3.5, 1.5], true),
        ([5.5, 3.5], true),
        ([2.5, 2.0], false),
        ([4.5, 1.5], false),
    ] {
        assert_eq!(
            even_odd_inside(points, point),
            inside,
            "{point:?}: {points:?}"
        );
    }
}
