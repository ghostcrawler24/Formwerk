//! „Stutzen“ in the open project, at Seam B (ADR 0001): the orchestrator passes the wall and
//! the clicked point on to the Project Kernel, keeps the change as the Undo Step „Stutzen“ and
//! reloads the scenes.

use application_orchestrator::{
    ChangeOperation, ChangeStatus, NewWall, ProjectState, SceneWall, WallEnd, WallEndRef, WallTrim,
};

mod support;
use support::{FakeEngine, UserDataFolder, orchestrator_with};

fn wall_of<'a>(state: &'a ProjectState, entity_id: &str) -> &'a SceneWall {
    state
        .scenes
        .iter()
        .flat_map(|scene| &scene.walls)
        .find(|wall| wall.entity_id == entity_id)
        .unwrap_or_else(|| panic!("no wall {entity_id}"))
}

/// A straight wall on the ground Storey from `start` to `end`, connected to nothing.
fn new_wall(start: [f64; 2], end: [f64; 2]) -> NewWall {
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

#[test]
fn a_trimmed_overhang_is_the_undo_step_stutzen_and_rueckgaengig_brings_it_back() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    // wall-001 runs on the ground Storey from (0, 0) to (4, 0); wall-004 crosses it at (3, 0).
    let crossed = orchestrator
        .create_wall(&new_wall([3.0, -1.0], [3.0, 1.0]))
        .unwrap();
    assert_eq!(
        crossed.status,
        ChangeStatus::Accepted,
        "{:?}",
        crossed.message
    );

    let trimmed = orchestrator
        .trim_wall(&WallTrim {
            wall_id: "wall-001".to_string(),
            point: [3.5, 0.0],
        })
        .unwrap();

    assert_eq!(
        trimmed.status,
        ChangeStatus::Accepted,
        "{:?}",
        trimmed.message
    );
    assert_eq!(trimmed.state.undo.as_deref(), Some("Stutzen"));
    let mut entries = trimmed
        .entries
        .iter()
        .map(|entry| (entry.entity_id.as_str(), entry.operation))
        .collect::<Vec<_>>();
    entries.sort_by_key(|(id, _)| id.to_string());
    assert_eq!(
        entries,
        [
            ("wall-001", ChangeOperation::Updated),
            ("wall-004", ChangeOperation::Updated),
        ]
    );
    let wall = wall_of(&trimmed.state, "wall-001");
    assert_eq!(wall.axis, [[0.0, 0.0], [3.0, 0.0]]);
    assert_eq!(wall.connections.end_on_body, ["wall-004"]);
    assert_eq!(
        wall_of(&trimmed.state, "wall-004").connections.body,
        [WallEndRef {
            wall_id: "wall-001".to_string(),
            end: WallEnd::End,
        }]
    );

    let undone = orchestrator.undo().unwrap();

    assert_eq!(undone.status, ChangeStatus::Accepted);
    assert_eq!(
        (undone.state.undo.as_deref(), undone.state.redo.as_deref()),
        (Some("Wand anlegen"), Some("Stutzen"))
    );
    assert_eq!(undone.state.scenes, crossed.state.scenes);
}

#[test]
fn a_wall_that_no_other_wall_crosses_is_an_error_with_the_kernels_text_and_no_undo_step() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();

    // wall-003 meets wall-001 only at its start, (4, 0); wall-002 lies on the upper Storey.
    let error = orchestrator
        .trim_wall(&WallTrim {
            wall_id: "wall-001".to_string(),
            point: [2.0, 0.0],
        })
        .unwrap_err();

    assert!(
        error
            .to_string()
            .contains("no other wall of its storey crosses the reference line of wall-001"),
        "{error}"
    );
    assert_eq!(orchestrator.project_state().unwrap(), opened);
}
