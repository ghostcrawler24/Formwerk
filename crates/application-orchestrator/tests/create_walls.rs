//! „Wände anlegen“ on the open project, at Seam B (ADR 0001): the walls of one Polywand or
//! Rechteck are one change and one Undo Step.

use application_orchestrator::{ChangeStatus, NewWall, WallChain};

mod support;
use support::{ProjectFixture, UserDataFolder, orchestrator};

fn wall_from(start: [f64; 2], end: [f64; 2]) -> NewWall {
    NewWall {
        base_storey: "storey-ground".to_string(),
        start,
        end,
        parameters: vec![
            application_orchestrator::ParameterSetting::number("height", 2.8),
            application_orchestrator::ParameterSetting::number("thickness", 0.24),
        ],
        connections: Default::default(),
    }
}

/// The four walls of a rectangle from (0, 0) to (5, 4), counter-clockwise.
fn rectangle() -> Vec<NewWall> {
    vec![
        wall_from([0.0, 0.0], [5.0, 0.0]),
        wall_from([5.0, 0.0], [5.0, 4.0]),
        wall_from([5.0, 4.0], [0.0, 4.0]),
        wall_from([0.0, 4.0], [0.0, 0.0]),
    ]
}

#[test]
fn a_closed_chain_of_walls_is_one_undo_step_that_removes_every_wall_at_once() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();
    let wall_record = |id: &str| folder.path().join(format!("objects/{id}/object.json"));

    let result = orchestrator
        .create_walls(&rectangle(), WallChain::Closed)
        .unwrap();

    assert_eq!(result.status, ChangeStatus::Accepted, "{:?}", result.report);
    assert_eq!(result.report, []);
    for id in ["wall-001", "wall-002", "wall-003", "wall-004"] {
        assert!(wall_record(id).is_file(), "{id}");
    }
    assert_eq!(result.state.undo.as_deref(), Some("Wände anlegen"));
    assert_eq!(result.state.undo_steps, ["Wände anlegen"]);

    let undone = orchestrator.undo().unwrap();

    assert_eq!(undone.status, ChangeStatus::Accepted);
    assert_eq!(undone.state.undo, None);
    assert_eq!(undone.state.redo.as_deref(), Some("Wände anlegen"));
    for id in ["wall-001", "wall-002", "wall-003", "wall-004"] {
        assert!(!wall_record(id).exists(), "{id}");
    }
}

#[test]
fn a_chain_the_kernel_blocks_says_the_walls_were_not_created_and_is_no_undo_step() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();
    let contents_before = support::folder_contents(folder.path());

    let result = orchestrator
        .create_walls(
            &[
                wall_from([0.0, 0.0], [4.0, 0.0]),
                wall_from([4.0, 0.0], [4.0, 0.0]),
            ],
            WallChain::Open,
        )
        .unwrap();

    assert_eq!(result.status, ChangeStatus::Blocked);
    assert!(
        result
            .message
            .as_deref()
            .is_some_and(|message| message.starts_with("Die Wände wurden nicht angelegt: ")),
        "{:?}",
        result.message
    );
    assert_eq!(result.state.undo, None);
    assert_eq!(support::folder_contents(folder.path()), contents_before);
}
