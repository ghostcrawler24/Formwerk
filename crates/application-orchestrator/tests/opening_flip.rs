//! „Links/rechts spiegeln“ und „Aufschlag wechseln“ (#342) at Seam B (ADR 0001): the
//! orchestrator passes the flip on to the Project Kernel, keeps it as one Undo Step with its
//! own title, shows the new sides in the scene and undoes it.

use application_orchestrator::{
    NewDoor, OpeningAnchor, OpeningFlip, OpeningFlipKind, Orchestrator, ProjectState, WallSide,
};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, orchestrator_with, wall_from,
};

fn flip(ids: &[&str], flip: OpeningFlipKind) -> OpeningFlip {
    OpeningFlip {
        entity_ids: ids.iter().map(|id| id.to_string()).collect(),
        flip,
    }
}

/// A new project with `wall-001` and the door `door-001` in it, hinge left, swinging right.
fn project(orchestrator: &mut Orchestrator) -> ProjectFixture {
    let folder = ProjectFixture::empty_folder("Musterhaus");
    orchestrator.create_project(folder.path()).unwrap();
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 0.0], [6.0, 0.0]))
            .unwrap(),
    );
    let door = NewDoor {
        host_ref: "wall-001".to_string(),
        distance: 2.0,
        anchor: OpeningAnchor::Center,
        hinge_side: WallSide::Left,
        swing_side: WallSide::Right,
        parameters: Vec::new(),
    };
    assert_accepted(&orchestrator.create_door(&door).unwrap());
    folder
}

/// (hinge side, swing side) of the door in the scenes.
fn sides(state: &ProjectState) -> (Option<WallSide>, Option<WallSide>) {
    let door = state
        .scenes
        .iter()
        .flat_map(|scene| scene.openings.iter().flatten())
        .find(|opening| opening.entity_id == "door-001")
        .expect("the door is in the scene");
    (door.hinge_side, door.swing_side)
}

#[test]
fn flipping_and_changing_the_swing_are_undo_steps_with_their_own_titles_and_undo_brings_the_sides_back()
 {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let _folder = project(&mut orchestrator);
    let before = orchestrator.project_state().unwrap();
    assert_eq!(
        sides(&before),
        (Some(WallSide::Left), Some(WallSide::Right))
    );

    let flipped = orchestrator
        .flip_openings(&flip(&["door-001"], OpeningFlipKind::Hinge))
        .unwrap();

    assert_accepted(&flipped);
    assert_eq!(flipped.state.undo.as_deref(), Some("Links/rechts spiegeln"));
    assert_eq!(
        sides(&flipped.state),
        (Some(WallSide::Right), Some(WallSide::Right))
    );

    let swung = orchestrator
        .flip_openings(&flip(&["door-001"], OpeningFlipKind::Swing))
        .unwrap();

    assert_accepted(&swung);
    assert_eq!(swung.state.undo.as_deref(), Some("Aufschlag wechseln"));
    assert_eq!(
        sides(&swung.state),
        (Some(WallSide::Right), Some(WallSide::Left))
    );

    orchestrator.undo().unwrap();
    let undone = orchestrator.undo().unwrap();
    assert_eq!(sides(&undone.state), sides(&before));
}

#[test]
fn the_swing_of_a_window_is_an_error() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let _folder = project(&mut orchestrator);

    assert!(
        orchestrator
            .flip_openings(&flip(&["wall-001"], OpeningFlipKind::Swing))
            .is_err()
    );
}
