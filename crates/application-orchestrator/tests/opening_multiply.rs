//! „Öffnung multiplizieren“ (#339) at Seam B (ADR 0001): the orchestrator passes the row on
//! to the Project Kernel, keeps it as one Undo Step, shows the copies in the scene and reports
//! a blocked overlap with the kernel's text.

use application_orchestrator::{
    ChangeStatus, MultiplyOpening, NewWindow, OpeningAnchor, Orchestrator, ParameterSetting,
    ProjectState, WallSide,
};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, orchestrator_with, wall_from,
};

fn multiply(entity_id: &str, count: u32, distance: f64) -> MultiplyOpening {
    MultiplyOpening {
        entity_id: entity_id.to_string(),
        count,
        distance,
    }
}

/// A new project with `wall-001` from (0, 0) to (6, 0) and the 1.0 m wide `window-001` at 1.0 m.
fn project(orchestrator: &mut Orchestrator) -> ProjectFixture {
    let folder = ProjectFixture::empty_folder("Musterhaus");
    orchestrator.create_project(folder.path()).unwrap();
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 0.0], [6.0, 0.0]))
            .unwrap(),
    );
    let window = NewWindow {
        host_ref: "wall-001".to_string(),
        distance: 1.0,
        anchor: OpeningAnchor::Center,
        exterior_side: WallSide::Left,
        parameters: vec![ParameterSetting::number("width", 1.0)],
    };
    assert_accepted(&orchestrator.create_window(&window).unwrap());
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
fn a_row_of_copies_is_one_undo_step_and_undo_takes_it_back() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let _folder = project(&mut orchestrator);
    let before = orchestrator.project_state().unwrap();

    let done = orchestrator
        .multiply_opening(&multiply("window-001", 2, 2.0))
        .unwrap();

    assert_accepted(&done);
    assert_eq!(done.state.undo.as_deref(), Some("Öffnung multiplizieren"));
    assert_eq!(
        centres(&done.state),
        [
            ("window-001".to_string(), 1.0),
            ("window-002".to_string(), 3.0),
            ("window-003".to_string(), 5.0)
        ]
    );

    let undone = orchestrator.undo().unwrap();

    assert_eq!(undone.status, ChangeStatus::Accepted);
    assert_eq!(centres(&undone.state), centres(&before));
    let redone = orchestrator.redo().unwrap();
    assert_eq!(centres(&redone.state), centres(&done.state));
}

#[test]
fn an_overlap_and_a_copy_beyond_the_wall_are_blocked_with_the_kernels_text() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let _folder = project(&mut orchestrator);

    let blocked = orchestrator
        .multiply_opening(&multiply("window-001", 1, 0.5))
        .unwrap();

    assert_eq!(blocked.status, ChangeStatus::Blocked);
    assert!(
        blocked
            .message
            .as_deref()
            .is_some_and(|message| message.starts_with("Die Öffnung wurde nicht multipliziert")),
        "{:?}",
        blocked.message
    );
    assert_eq!(centres(&blocked.state).len(), 1);

    // A copy that only reaches beyond the wall is allowed (ADR 0018), one off it is an
    // error.
    let beyond = orchestrator
        .multiply_opening(&multiply("window-001", 1, 6.0))
        .unwrap();

    assert_eq!(beyond.status, ChangeStatus::Blocked);
    assert_eq!(
        beyond.message.as_deref(),
        Some(
            "Die Öffnung wurde nicht multipliziert: window opening window-002 does not touch its host wall wall-001."
        )
    );
    assert_eq!(centres(&beyond.state).len(), 1);
}
