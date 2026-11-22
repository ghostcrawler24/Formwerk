//! „Öffnung verschieben“ (#337) at Seam B (ADR 0001): the orchestrator passes the new centres
//! on to the Project Kernel, keeps them as one Undo Step, moves the opening in the scene and
//! reports a blocked overlap with the kernel's text.

use application_orchestrator::{
    ChangeStatus, NewWindow, OpeningAnchor, OpeningMove, Orchestrator, ParameterSetting,
    ProjectState, WallSide,
};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, orchestrator_with, wall_from,
};

fn opening_move(entity_id: &str, center_distance: f64) -> OpeningMove {
    OpeningMove {
        entity_id: entity_id.to_string(),
        center_distance,
    }
}

/// A new project with `wall-001` from (0, 0) to (6, 0) and the 1.0 m wide windows
/// `window-001` at 1.5 m and `window-002` at 4.5 m.
fn project(orchestrator: &mut Orchestrator) -> ProjectFixture {
    let folder = ProjectFixture::empty_folder("Musterhaus");
    orchestrator.create_project(folder.path()).unwrap();
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 0.0], [6.0, 0.0]))
            .unwrap(),
    );
    for distance in [1.5, 4.5] {
        let window = NewWindow {
            host_ref: "wall-001".to_string(),
            distance,
            anchor: OpeningAnchor::Center,
            exterior_side: WallSide::Left,
            parameters: vec![ParameterSetting::number("width", 1.0)],
        };
        assert_accepted(&orchestrator.create_window(&window).unwrap());
    }
    folder
}

fn centres(state: &ProjectState) -> Vec<(String, f64)> {
    state
        .scenes
        .iter()
        .flat_map(|scene| scene.openings.iter().flatten())
        .map(|opening| (opening.entity_id.clone(), opening.center_distance))
        .collect()
}

#[test]
fn openings_move_together_as_one_undo_step_and_undo_puts_them_back() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let _folder = project(&mut orchestrator);
    let before = orchestrator.project_state().unwrap();

    let moved = orchestrator
        .move_openings(&[
            opening_move("window-001", 2.0),
            opening_move("window-002", 5.0),
        ])
        .unwrap();

    assert_accepted(&moved);
    assert_eq!(moved.state.undo.as_deref(), Some("Öffnung verschieben"));
    assert_eq!(
        centres(&moved.state),
        [
            ("window-001".to_string(), 2.0),
            ("window-002".to_string(), 5.0)
        ]
    );

    let undone = orchestrator.undo().unwrap();

    assert_eq!(undone.status, ChangeStatus::Accepted);
    assert_eq!(centres(&undone.state), centres(&before));
    let redone = orchestrator.redo().unwrap();
    assert_eq!(centres(&redone.state), centres(&moved.state));
}

#[test]
fn an_overlap_and_a_window_beyond_the_wall_are_blocked_with_the_kernels_text() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let _folder = project(&mut orchestrator);

    let blocked = orchestrator
        .move_openings(&[opening_move("window-001", 4.2)])
        .unwrap();

    assert_eq!(blocked.status, ChangeStatus::Blocked);
    assert!(
        blocked
            .message
            .as_deref()
            .is_some_and(|message| message.starts_with("Die Öffnung wurde nicht verschoben")),
        "{:?}",
        blocked.message
    );
    assert_eq!(centres(&blocked.state)[0].1, 1.5);

    // A window that only reaches beyond the wall is allowed (ADR 0018), one off it is an
    // error.
    let beyond = orchestrator
        .move_openings(&[opening_move("window-002", 7.0)])
        .unwrap();

    assert_eq!(beyond.status, ChangeStatus::Blocked);
    assert_eq!(
        beyond.message.as_deref(),
        Some(
            "Die Öffnung wurde nicht verschoben: window opening window-002 does not touch its host wall wall-001."
        )
    );
    assert_eq!(centres(&beyond.state)[1].1, 4.5);
}
