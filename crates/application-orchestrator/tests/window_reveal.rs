//! Laibung einer Wandschicht (#343) at Seam B (ADR 0001): the floor plan of a wall with a
//! window whose reveal is splayed and has a rebate, and the reveal in the scene's opening.

use application_orchestrator::{
    NewWindow, OpeningAnchor, Orchestrator, ParameterSetting, ParameterValue, ProjectState,
    SceneOpening, SceneOutline, SceneReveal, StoreyScene, WallSide,
};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, orchestrator_with, wall_from,
};

fn ground(state: &ProjectState) -> &StoreyScene {
    state
        .scenes
        .iter()
        .find(|scene| scene.storey_id == "storey-ground")
        .expect("the ground Storey has a scene")
}

/// The corners of the outlines of the floor plan of `wall-001`, rounded to 1e-6 m.
fn wall_outlines(state: &ProjectState) -> Vec<Vec<[f64; 2]>> {
    let round = |value: f64| (value * 1e6).round() / 1e6 + 0.0;
    ground(state)
        .outlines
        .iter()
        .filter(|outline: &&SceneOutline| outline.entity_id == "wall-001")
        .map(|outline| {
            outline
                .points
                .iter()
                .map(|[x, y]| [round(*x), round(*y)])
                .collect()
        })
        .collect()
}

fn opening(state: &ProjectState) -> &SceneOpening {
    &ground(state)
        .openings
        .as_ref()
        .expect("the core sends openings")[0]
}

/// A new project with `wall-001` from (0, 0) to (4, 0), 0.24 m thick round its axis, and in
/// it `window-001`, 1.0 m wide round 2.0 m, outside on the left.
fn wall_with_a_window(orchestrator: &mut Orchestrator) -> ProjectFixture {
    let folder = ProjectFixture::empty_folder("Musterhaus");
    orchestrator.create_project(folder.path()).unwrap();
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
            .unwrap(),
    );
    assert_accepted(
        &orchestrator
            .create_window(&NewWindow {
                host_ref: "wall-001".to_string(),
                distance: 2.0,
                anchor: OpeningAnchor::Center,
                exterior_side: WallSide::Left,
                parameters: vec![ParameterSetting::number("width", 1.0)],
            })
            .unwrap(),
    );
    folder
}

#[test]
fn a_straight_reveal_leaves_the_scene_as_it_was() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let _folder = wall_with_a_window(&mut orchestrator);

    let state = orchestrator.project_state().unwrap();

    assert_eq!(opening(&state).reveal, None);
    assert_eq!(
        wall_outlines(&state),
        [
            vec![[0.0, -0.12], [1.5, -0.12], [1.5, 0.12], [0.0, 0.12]],
            vec![[2.5, -0.12], [4.0, -0.12], [4.0, 0.12], [2.5, 0.12]],
        ]
    );
}

#[test]
fn the_floor_plan_shows_the_splayed_reveal_and_the_rebate_and_the_scene_the_reveal() {
    // The wall's one layer is its outer layer: the rebate of 0.02 m narrows the hole to
    // 1.52 – 2.48 m. Outside the middle of the wall, its axis, the reveal is splayed by 45°,
    // so at the left face (y = 0.12) each side gives way by 0.12 m.
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let _folder = wall_with_a_window(&mut orchestrator);

    let result = orchestrator
        .change_object_parameters(
            &["window-001".to_string()],
            &[
                ParameterSetting::number("exteriorAngle", 45.0),
                ParameterSetting::number("rebateDepth", 0.02),
                ParameterSetting::number("wrapLayer", 1.0),
            ],
        )
        .unwrap();

    assert_accepted(&result);
    assert_eq!(
        wall_outlines(&result.state),
        [
            vec![
                [0.0, -0.12],
                [1.52, -0.12],
                [1.52, 0.0],
                [1.4, 0.12],
                [0.0, 0.12]
            ],
            vec![
                [2.48, -0.12],
                [4.0, -0.12],
                [4.0, 0.12],
                [2.6, 0.12],
                [2.48, 0.0]
            ],
        ]
    );
    assert_eq!(
        opening(&result.state).reveal,
        Some(SceneReveal {
            interior_angle: 0.0,
            exterior_angle: 45.0,
            head_angle: 0.0,
            sill_angle: 0.0,
            rebate_depth: 0.02,
            wrap_layer: Some(1),
        })
    );
}

#[test]
fn the_reveal_bends_at_the_installation_position_of_the_frame() {
    // Splayed by 45° inside. With the installation position in the middle of the wall the
    // reveal bends at the axis; from the exterior face (y = 0.12) the frame of 0.07 m depth
    // reaches to y = 0.05, so the reveal bends in the middle of the frame, y = 0.085, and from
    // there to the interior face (y = -0.12) each side gives way by 0.205 m.
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let _folder = wall_with_a_window(&mut orchestrator);
    let splayed = orchestrator
        .change_object_parameters(
            &["window-001".to_string()],
            &[ParameterSetting::number("interiorAngle", 45.0)],
        )
        .unwrap();
    assert_accepted(&splayed);
    assert_eq!(
        wall_outlines(&splayed.state)[0],
        [
            [0.0, -0.12],
            [1.38, -0.12],
            [1.5, 0.0],
            [1.5, 0.12],
            [0.0, 0.12]
        ]
    );

    let result = orchestrator
        .change_object_parameters(
            &["window-001".to_string()],
            &[ParameterSetting {
                key: "insetReference".to_string(),
                value: Some(ParameterValue::Text("exterior".to_string())),
            }],
        )
        .unwrap();

    assert_accepted(&result);
    assert_eq!(
        wall_outlines(&result.state)[0],
        [
            [0.0, -0.12],
            [1.295, -0.12],
            [1.5, 0.085],
            [1.5, 0.12],
            [0.0, 0.12]
        ]
    );
}
