//! „Ecke verschieben“ in the open project, at Seam B (ADR 0001): the orchestrator passes the
//! corner and its target on to the Project Kernel, keeps the change as the Undo Step „Ecke
//! verschieben“ and reloads the scenes.

use application_orchestrator::{
    ChangeStatus, CornerMove, NewWall, ProjectState, SceneWall, WallConnections, WallEnd,
    WallEndRef,
};

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, orchestrator_with};

/// „Ecke verschieben“ of the end `end` of `wall_id` to `target`.
fn corner_move(wall_id: &str, end: WallEnd, target: [f64; 2]) -> CornerMove {
    CornerMove {
        corner: WallEndRef {
            wall_id: wall_id.to_string(),
            end,
        },
        target,
        connections: Vec::new(),
        bodies: Vec::new(),
        staying: Vec::new(),
    }
}

#[test]
fn a_moved_corner_moves_the_end_of_the_wall_in_its_scene_and_rueckgaengig_brings_it_back() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();
    let built_on_opening = engine.built_walls();
    // wall-003 runs on the ground Storey from (4, 0) to (4, 3).
    assert_eq!(wall_of(&opened, "wall-003").axis, [[4.0, 0.0], [4.0, 3.0]]);

    let moved = orchestrator
        .move_corner(&corner_move("wall-003", WallEnd::End, [5.0, 4.5]))
        .unwrap();

    assert_eq!(moved.status, ChangeStatus::Accepted, "{:?}", moved.message);
    assert_eq!(moved.state.undo.as_deref(), Some("Ecke verschieben"));
    assert_eq!(
        wall_of(&moved.state, "wall-003").axis,
        [[4.0, 0.0], [5.0, 4.5]]
    );
    assert_eq!(
        wall_of(&moved.state, "wall-001"),
        wall_of(&opened, "wall-001")
    );
    assert_eq!(
        engine.built_walls()[built_on_opening.len()..],
        ["wall-003"],
        "only the changed wall goes to the engine again"
    );

    let undone = orchestrator.undo().unwrap();

    assert_eq!(undone.status, ChangeStatus::Accepted);
    assert_eq!(
        (undone.state.undo.as_deref(), undone.state.redo.as_deref()),
        (None, Some("Ecke verschieben"))
    );
    assert_eq!(
        undone.state.scenes, opened.scenes,
        "wall-003 is back as it was"
    );
}

#[test]
fn a_connected_corner_takes_the_connected_wall_along_and_only_both_walls_go_to_the_engine_again() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    // The end of wall-001 and the start of wall-003 meet at (4, 0); joined, they are
    // connected there without moving. wall-002 stands on the upper Storey.
    let joined = orchestrator
        .join_corners(&["wall-001".to_string(), "wall-003".to_string()])
        .unwrap();
    assert_eq!(
        joined.status,
        ChangeStatus::Accepted,
        "{:?}",
        joined.message
    );
    let built_before = engine.built_walls().len();

    let moved = orchestrator
        .move_corner(&corner_move("wall-003", WallEnd::Start, [5.0, -1.0]))
        .unwrap();

    assert_eq!(moved.status, ChangeStatus::Accepted, "{:?}", moved.message);
    assert_eq!(moved.state.undo.as_deref(), Some("Ecke verschieben"));
    assert_eq!(
        wall_of(&moved.state, "wall-001").axis,
        [[0.0, 0.0], [5.0, -1.0]]
    );
    assert_eq!(
        wall_of(&moved.state, "wall-003").axis,
        [[5.0, -1.0], [4.0, 3.0]]
    );
    assert_eq!(
        wall_of(&moved.state, "wall-003").connections.start,
        [WallEndRef {
            wall_id: "wall-001".to_string(),
            end: WallEnd::End,
        }]
    );
    let mut rebuilt = engine.built_walls()[built_before..].to_vec();
    rebuilt.sort();
    assert_eq!(
        rebuilt,
        ["wall-001", "wall-003"],
        "wall-002 is not built again"
    );
}

#[test]
fn a_blocked_corner_move_names_the_kernels_errors_and_is_no_undo_step() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();

    // Onto its start: length zero.
    let blocked = orchestrator
        .move_corner(&corner_move("wall-003", WallEnd::End, [4.0, 0.0]))
        .unwrap();

    assert_eq!(blocked.status, ChangeStatus::Blocked);
    let message = blocked.message.unwrap();
    assert_eq!(
        message,
        "Die Ecke wurde nicht verschoben: wall wall-003 placement.axis must have a length \
         greater than zero in plan."
    );
    assert_eq!(blocked.state, opened);
}

#[test]
fn a_corner_of_an_unknown_wall_is_an_error_with_the_kernels_text() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();

    let error = orchestrator
        .move_corner(&corner_move("wall-009", WallEnd::Start, [1.0, 1.0]))
        .unwrap_err();

    assert_eq!(
        error.to_string(),
        "invalid change: wall-009 is no wall of the project"
    );
}

#[test]
fn a_corner_lengthened_past_a_partner_that_stays_turns_the_l_corner_into_a_t_joint_in_one_undo_step()
 {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    orchestrator
        .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0], Vec::new()))
        .unwrap();
    let created = orchestrator
        .create_wall(&wall_from(
            [4.0, 0.0],
            [4.0, 3.0],
            vec![WallEndRef {
                wall_id: "wall-001".to_string(),
                end: WallEnd::End,
            }],
        ))
        .unwrap();
    let built_before = engine.built_walls().len();

    let moved = orchestrator
        .move_corner(&CornerMove {
            staying: vec!["wall-002".to_string()],
            ..corner_move("wall-001", WallEnd::End, [6.0, 0.0])
        })
        .unwrap();

    assert_eq!(moved.status, ChangeStatus::Accepted, "{:?}", moved.message);
    assert_eq!(moved.state.undo.as_deref(), Some("Ecke verschieben"));
    assert_eq!(
        wall_of(&moved.state, "wall-001").axis,
        [[0.0, 0.0], [6.0, 0.0]]
    );
    assert_eq!(
        wall_of(&moved.state, "wall-002").axis,
        [[4.0, 0.0], [4.0, 3.0]]
    );
    assert_eq!(
        wall_of(&moved.state, "wall-001").connections.body,
        [WallEndRef {
            wall_id: "wall-002".to_string(),
            end: WallEnd::Start,
        }]
    );
    assert_eq!(
        wall_of(&moved.state, "wall-002").connections.start_on_body,
        ["wall-001"]
    );
    // 0.24 thick around the axes: wall-002 now ends at the near face y = 0.12 of wall-001.
    let outline = moved.state.scenes[0]
        .outlines
        .iter()
        .find(|outline| outline.entity_id == "wall-002")
        .expect("wall-002 should have an outline");
    let lowest = outline
        .points
        .iter()
        .map(|point| point[1])
        .fold(f64::INFINITY, f64::min);
    assert!((lowest - 0.12).abs() < 1e-9, "{:?}", outline.points);
    let mut rebuilt = engine.built_walls()[built_before..].to_vec();
    rebuilt.sort();
    assert_eq!(rebuilt, ["wall-001", "wall-002"]);

    let undone = orchestrator.undo().unwrap();

    assert_eq!(undone.status, ChangeStatus::Accepted);
    assert_eq!(undone.state.scenes, created.state.scenes);
}

/// A wall on the ground Storey of a new project, connected at its start to `connections`.
fn wall_from(start: [f64; 2], end: [f64; 2], connections: Vec<WallEndRef>) -> NewWall {
    NewWall {
        base_storey: "storey-ground".to_string(),
        start,
        end,
        parameters: vec![
            application_orchestrator::ParameterSetting::number("height", 2.8),
            application_orchestrator::ParameterSetting::number("thickness", 0.24),
        ],
        connections: WallConnections {
            start: connections,
            ..WallConnections::default()
        },
    }
}

/// The wall data of `entity_id` in the scenes of `state`.
fn wall_of<'a>(state: &'a ProjectState, entity_id: &str) -> &'a SceneWall {
    state
        .scenes
        .iter()
        .flat_map(|scene| &scene.walls)
        .find(|wall| wall.entity_id == entity_id)
        .unwrap_or_else(|| panic!("no wall {entity_id}"))
}
