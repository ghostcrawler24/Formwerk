//! Orientation of the cut hatch in the floor plan at Seam B (ADR 0001, #182): each cut
//! polygon of the scene carries the orientation its hatch is drawn in, an origin and two
//! axes. Globally that is the project origin with x and y; at the element the start of the
//! wall's axis, x along the axis (for an arc along its chord) and y to the left of it.

use application_orchestrator::{
    ChangeStatus, ObjectTransform, ParameterSetting, ParameterValue, ProjectState,
    SceneHatchOrientation, Transformation,
};

mod support;
use support::{FakeEngine, UserDataFolder, orchestrator_with};

const WALL: &str = "objects/wall-direct-001/object.json";

/// `wall-direct-001` of concrete, 0.24 m thick, from `start` to `end`, with `more` placement.
fn wall(start: [f64; 2], end: [f64; 2], more: &str) -> String {
    format!(
        r#"{{"id":"wall-direct-001","recordSchemaVersion":1,"type":"wall","role":"block","layerRef":"layer-001","references":{{"baseStorey":"storey-ground"}},"placement":{{"coordinateFrame":"project","axis":[[{},{},0],[{},{},0]]{more}}},"parameters":{{"height":2.8,"thickness":0.24,"materialRef":"material-concrete"}}}}"#,
        start[0], start[1], end[0], end[1]
    )
}

/// The orientations of the cut polygons of wall-direct-001 in the ground floor's plan.
fn orientations(state: &ProjectState) -> Vec<SceneHatchOrientation> {
    state.scenes[0]
        .cut_polygons
        .iter()
        .filter(|polygon| polygon.entity_id == "wall-direct-001")
        .map(|polygon| polygon.hatch_orientation.clone())
        .collect()
}

fn orientation(origin: [f64; 2], x_axis: [f64; 2], y_axis: [f64; 2]) -> SceneHatchOrientation {
    SceneHatchOrientation {
        origin,
        x_axis,
        y_axis,
    }
}

fn set_orientation(value: &str) -> ParameterSetting {
    ParameterSetting {
        key: "hatchOrientation".to_string(),
        value: Some(ParameterValue::Text(value.to_string())),
    }
}

#[test]
fn a_cut_polygon_carries_the_global_orientation_and_at_the_element_the_axis_of_its_wall() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-thickness-rules");
    // Slanted: from (1, 2) along (0.6, 0.8), 5 m long.
    project.write(WALL, wall([1.0, 2.0], [4.0, 6.0], ""));
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);

    let opened = orchestrator.open_project(project.path()).unwrap();

    assert_eq!(opened.diagnostics, []);
    assert_eq!(
        orientations(&opened),
        [orientation([0.0, 0.0], [1.0, 0.0], [0.0, 1.0])],
        "without the field the hatch lies at the project origin"
    );

    let changed = orchestrator
        .change_object_parameters(
            &["wall-direct-001".to_string()],
            &[set_orientation("element")],
        )
        .unwrap();

    assert_eq!(
        changed.status,
        ChangeStatus::Accepted,
        "{:?}",
        changed.message
    );
    assert_eq!(
        orientations(&changed.state),
        [orientation([1.0, 2.0], [0.6, 0.8], [-0.8, 0.6])],
        "at the start of the axis, x along it and y to its left"
    );
}

#[test]
fn at_the_element_the_hatch_moves_turns_and_mirrors_with_its_wall() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-thickness-rules");
    project.write(WALL, wall([1.0, 2.0], [4.0, 6.0], ""));
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator
        .change_object_parameters(
            &["wall-direct-001".to_string()],
            &[set_orientation("element")],
        )
        .unwrap();
    let mut transform = |transformation| {
        let result = orchestrator
            .transform_objects(&ObjectTransform {
                entity_ids: vec!["wall-direct-001".to_string()],
                transformation,
                copies: 0,
            })
            .unwrap();
        assert_eq!(
            result.status,
            ChangeStatus::Accepted,
            "{:?}",
            result.message
        );
        orientations(&result.state)
    };

    assert_eq!(
        transform(Transformation::Move {
            offset: [2.0, -1.0]
        }),
        [orientation([3.0, 1.0], [0.6, 0.8], [-0.8, 0.6])],
        "moved: from (3, 1) to (6, 5)"
    );
    assert_eq!(
        transform(Transformation::Rotate {
            centre: [3.0, 1.0],
            angle: 90.0
        }),
        [orientation([3.0, 1.0], [-0.8, 0.6], [-0.6, -0.8])],
        "turned: from (3, 1) to (−1, 4)"
    );
    assert_eq!(
        transform(Transformation::Mirror {
            axis: [[0.0, 0.0], [0.0, 1.0]]
        }),
        [orientation([1.0, 4.0], [-0.8, -0.6], [0.6, -0.8])],
        "mirrored at x = 0, start and end swapped: from (1, 4) to (−3, 1)"
    );
}

#[test]
fn at_the_element_the_hatch_of_an_arc_wall_runs_along_its_chord() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-thickness-rules");
    // From (4, 3) to (0, 0): the chord runs along (−0.8, −0.6).
    project.write(WALL, wall([4.0, 3.0], [0.0, 0.0], r#","arcAngle":60"#));
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();

    let changed = orchestrator
        .change_object_parameters(
            &["wall-direct-001".to_string()],
            &[set_orientation("element")],
        )
        .unwrap();

    assert_eq!(
        changed.status,
        ChangeStatus::Accepted,
        "{:?}",
        changed.message
    );
    assert_eq!(
        orientations(&changed.state),
        [orientation([4.0, 3.0], [-0.8, -0.6], [0.6, -0.8])]
    );
}
