//! „In Wand einpassen“ (#347) at Seam B (ADR 0001): the orchestrator passes the IDs on to the
//! Project Kernel, keeps the result as one Undo Step, and the scene carries the directions in
//! which the opening reaches beyond its wall only while it does (ADR 0018); the hint „schmale
//! Tür“ is no such value.

use application_orchestrator::{
    ChangeStatus, NewDoor, NewWindow, OpeningAnchor, Orchestrator, ParameterSetting, ProjectState,
    Protrusion, WallSide,
};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, orchestrator_with, wall_from,
};

/// A new project with `wall-001` from (0, 0) to (6, 0) and the 1.0 m wide window `window-001`
/// at 1.0 m.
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

/// Moves `window-001` to 5.8 m, beyond the end of the wall, by editing its file and opens the
/// project again.
fn push_beyond_the_wall(orchestrator: &mut Orchestrator, folder: &ProjectFixture) {
    let path = folder.path().join("objects/wall-001/window-001.json");
    let mut record: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    *record
        .pointer_mut("/parameters/opening/centerDistanceAlongHost")
        .unwrap() = serde_json::Value::from(5.8);
    std::fs::write(&path, serde_json::to_string_pretty(&record).unwrap()).unwrap();
    orchestrator.open_project(folder.path()).unwrap();
}

/// The centre and the directions in which it reaches beyond its wall of each opening of the
/// scene.
fn openings(state: &ProjectState) -> Vec<(String, f64, Option<Vec<Protrusion>>)> {
    state
        .scenes
        .iter()
        .flat_map(|scene| scene.openings.iter().flatten())
        .map(|opening| {
            (
                opening.entity_id.clone(),
                opening.center_distance,
                opening.protrudes.clone(),
            )
        })
        .collect()
}

fn ids(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| id.to_string()).collect()
}

#[test]
fn fitting_an_opening_into_its_wall_is_one_undo_step_and_takes_the_protrusion_from_the_scene() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let folder = project(&mut orchestrator);
    push_beyond_the_wall(&mut orchestrator, &folder);
    let before = orchestrator.project_state().unwrap();
    assert_eq!(
        openings(&before),
        [("window-001".to_string(), 5.8, Some(vec![Protrusion::End]))]
    );

    let fitted = orchestrator.fit_openings(&ids(&["window-001"])).unwrap();

    assert_accepted(&fitted);
    assert_eq!(fitted.state.undo.as_deref(), Some("In Wand einpassen"));
    assert_eq!(
        openings(&fitted.state),
        [("window-001".to_string(), 5.5, None)]
    );

    // Reaching beyond the wall is allowed, so Undo brings it back.
    let undone = orchestrator.undo().unwrap();

    assert_accepted(&undone);
    assert_eq!(openings(&undone.state), openings(&before));
}

#[test]
fn a_door_that_is_too_narrow_has_the_hint_in_the_diagnostics_but_no_protrusion_in_the_scene() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let _folder = project(&mut orchestrator);

    let door = NewDoor {
        host_ref: "wall-001".to_string(),
        distance: 2.0,
        anchor: OpeningAnchor::Center,
        hinge_side: WallSide::Left,
        swing_side: WallSide::Left,
        parameters: vec![ParameterSetting::number("width", 0.9)],
    };
    let created = orchestrator.create_door(&door).unwrap();

    assert_accepted(&created);
    let hints = created
        .state
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code.as_deref() == Some("narrowDoor"))
        .count();
    assert_eq!(hints, 1);
    let door = openings(&created.state)
        .into_iter()
        .find(|(id, ..)| id == "door-001")
        .unwrap();
    assert_eq!(door.2, None);
}

#[test]
fn a_fit_into_another_opening_is_blocked_with_the_kernels_text() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let folder = project(&mut orchestrator);
    let window = NewWindow {
        host_ref: "wall-001".to_string(),
        distance: 4.8,
        anchor: OpeningAnchor::Center,
        exterior_side: WallSide::Left,
        parameters: vec![ParameterSetting::number("width", 1.0)],
    };
    assert_accepted(&orchestrator.create_window(&window).unwrap());
    push_beyond_the_wall(&mut orchestrator, &folder);

    let blocked = orchestrator.fit_openings(&ids(&["window-001"])).unwrap();

    assert_eq!(blocked.status, ChangeStatus::Blocked);
    assert!(
        blocked.message.as_deref().is_some_and(|message| {
            message.starts_with("Die Öffnung wurde nicht in die Wand eingepasst")
        }),
        "{:?}",
        blocked.message
    );
    assert_eq!(openings(&blocked.state)[0].1, 5.8);
}
