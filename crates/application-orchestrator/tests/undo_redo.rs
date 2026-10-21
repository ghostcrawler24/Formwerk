//! Rückgängig and Wiederholen on the open project, at Seam B (ADR 0001): the orchestrator
//! keeps the Undo Steps in memory and restores them through the Project Kernel.

use std::path::Path;

use application_orchestrator::{
    ChangeResult, ChangeStatus, NewWall, OrchestratorError, ProjectState,
};

mod support;
use support::{ProjectFixture, UserDataFolder, orchestrator};

#[test]
fn undo_and_redo_go_through_two_walls_in_reverse_order_and_name_the_next_step() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    let created = orchestrator.create_project(folder.path()).unwrap();
    assert_eq!(history(&created), (None, None));

    let first = orchestrator
        .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
        .unwrap();
    assert_eq!(history(&first.state), (Some("Wand anlegen"), None));
    let second = orchestrator
        .create_wall(&wall_from([0.0, 3.0], [4.0, 3.0]))
        .unwrap();
    assert_eq!(history(&second.state), (Some("Wand anlegen"), None));
    assert_eq!(walls(folder.path()), ["wall-001", "wall-002"]);

    let undone = orchestrator.undo().unwrap();
    assert_accepted(&undone);
    assert_eq!(walls(folder.path()), ["wall-001"]);
    assert_eq!(scene_walls(&undone.state), ["wall-001"]);
    assert_eq!(
        history(&undone.state),
        (Some("Wand anlegen"), Some("Wand anlegen"))
    );

    let undone = orchestrator.undo().unwrap();
    assert_accepted(&undone);
    assert!(walls(folder.path()).is_empty());
    assert_eq!(history(&undone.state), (None, Some("Wand anlegen")));

    let redone = orchestrator.redo().unwrap();
    assert_accepted(&redone);
    assert_eq!(walls(folder.path()), ["wall-001"]);
    assert_eq!(
        history(&redone.state),
        (Some("Wand anlegen"), Some("Wand anlegen"))
    );

    let redone = orchestrator.redo().unwrap();
    assert_accepted(&redone);
    assert_eq!(walls(folder.path()), ["wall-001", "wall-002"]);
    assert_eq!(scene_walls(&redone.state), ["wall-001", "wall-002"]);
    assert_eq!(history(&redone.state), (Some("Wand anlegen"), None));
    assert_eq!(orchestrator.project_state(), Ok(redone.state));
}

#[test]
fn a_new_change_empties_wiederholen_and_a_blocked_one_is_no_undo_step() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();
    orchestrator
        .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
        .unwrap();
    orchestrator.undo().unwrap();

    let created = orchestrator
        .create_wall(&wall_from([0.0, 3.0], [4.0, 3.0]))
        .unwrap();
    assert_eq!(history(&created.state), (Some("Wand anlegen"), None));
    assert_eq!(orchestrator.redo(), Err(OrchestratorError::NothingToRedo));

    let blocked = orchestrator
        .create_wall(&wall_from([1.0, 1.0], [1.0, 1.0]))
        .unwrap();
    assert_eq!(blocked.status, ChangeStatus::Blocked);
    assert_eq!(history(&blocked.state), (Some("Wand anlegen"), None));
    // Rückgängig takes back the wall before the blocked one: wall-002, not wall-001 again.
    assert_eq!(walls(folder.path()), ["wall-002"]);
    assert_accepted(&orchestrator.undo().unwrap());
    assert!(walls(folder.path()).is_empty());
    assert_eq!(orchestrator.undo(), Err(OrchestratorError::NothingToUndo));
}

#[test]
fn rueckgaengig_keeps_at_most_100_steps_and_the_oldest_falls_out() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();
    for number in 0..101 {
        let y = f64::from(number);
        orchestrator
            .create_wall(&wall_from([0.0, y], [4.0, y]))
            .unwrap();
    }
    assert_eq!(orchestrator.project_state().unwrap().undo_steps.len(), 100);

    for _ in 0..100 {
        assert_accepted(&orchestrator.undo().unwrap());
    }

    assert_eq!(orchestrator.undo(), Err(OrchestratorError::NothingToUndo));
    assert_eq!(walls(folder.path()), ["wall-001"]);
}

#[test]
fn creating_opening_and_closing_a_project_empty_the_history() {
    let user_data = UserDataFolder::new();
    let first = ProjectFixture::empty_folder("Musterhaus");
    let second = ProjectFixture::empty_folder("Gartenhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(first.path()).unwrap();
    orchestrator
        .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
        .unwrap();
    orchestrator
        .create_wall(&wall_from([0.0, 3.0], [4.0, 3.0]))
        .unwrap();
    orchestrator.undo().unwrap();

    // Opening the open project again.
    let opened = orchestrator.open_project(first.path()).unwrap();
    assert_eq!(history(&opened), (None, None));
    assert_eq!(orchestrator.undo(), Err(OrchestratorError::NothingToUndo));
    assert_eq!(orchestrator.redo(), Err(OrchestratorError::NothingToRedo));

    orchestrator
        .create_wall(&wall_from([0.0, 6.0], [4.0, 6.0]))
        .unwrap();
    let created = orchestrator.create_project(second.path()).unwrap();
    assert_eq!(history(&created), (None, None));
    assert_eq!(orchestrator.undo(), Err(OrchestratorError::NothingToUndo));

    orchestrator
        .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
        .unwrap();
    orchestrator.close_project();
    let reopened = orchestrator.open_project(second.path()).unwrap();
    assert_eq!(history(&reopened), (None, None));
    assert_eq!(walls(second.path()), ["wall-001"]);
}

#[test]
fn a_file_changed_outside_formwerk_gives_the_message_with_its_path_and_empties_both_stacks() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();
    orchestrator
        .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
        .unwrap();
    orchestrator
        .create_wall(&wall_from([0.0, 3.0], [4.0, 3.0]))
        .unwrap();
    orchestrator.undo().unwrap();
    // Renamed by hand, outside Formwerk.
    let changed = std::fs::read_to_string(folder.path().join(WALL_001))
        .unwrap()
        .replace("\"Wand\"", "\"Außenwand\"");
    std::fs::write(folder.path().join(WALL_001), &changed).unwrap();

    let result = orchestrator.undo().unwrap();

    assert_eq!(result.status, ChangeStatus::Blocked);
    assert_eq!(
        result.message.as_deref(),
        Some(
            "Rückgängig ist nicht möglich: \
             objects/wall-001/object.json wurde außerhalb von Formwerk geändert."
        )
    );
    assert_eq!(history(&result.state), (None, None));
    assert_eq!(
        std::fs::read_to_string(folder.path().join(WALL_001)).unwrap(),
        changed
    );
    assert_eq!(orchestrator.undo(), Err(OrchestratorError::NothingToUndo));
    assert_eq!(orchestrator.redo(), Err(OrchestratorError::NothingToRedo));
    assert_eq!(orchestrator.project_state(), Ok(result.state));
}

#[test]
fn without_a_step_undo_and_redo_are_errors_with_their_messages() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    assert_eq!(orchestrator.undo(), Err(OrchestratorError::NoOpenProject));
    orchestrator.create_project(folder.path()).unwrap();

    let undo = orchestrator.undo().unwrap_err();
    let redo = orchestrator.redo().unwrap_err();

    assert_eq!(undo.to_string(), "Es gibt nichts rückgängig zu machen.");
    assert_eq!(redo.to_string(), "Es gibt nichts zu wiederholen.");
}

#[test]
fn a_blocked_rueckgaengig_keeps_its_step_and_gives_the_kernels_message() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();
    orchestrator
        .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
        .unwrap();
    // A window set into the new wall by hand: without the wall it would lack its host.
    let window = folder.path().join("objects/wall-001/window-001.json");
    std::fs::write(
        &window,
        include_str!(
            "../../../fixtures/valid-wall-hosted-opening/objects/wall-001/window-001.json"
        ),
    )
    .unwrap();

    let result = orchestrator.undo().unwrap();

    assert_eq!(result.status, ChangeStatus::Blocked);
    assert_eq!(
        result.message.as_deref(),
        Some(
            "Rückgängig ist nicht möglich: \
             subblock window-001 references missing host Block wall-001."
        )
    );
    assert_eq!(history(&result.state), (Some("Wand anlegen"), None));
    assert!(folder.path().join(WALL_001).is_file());

    std::fs::remove_file(&window).unwrap();
    assert_accepted(&orchestrator.undo().unwrap());
    assert!(walls(folder.path()).is_empty());
}

#[test]
fn undo_steps_name_every_step_newest_first() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    let created = orchestrator.create_project(folder.path()).unwrap();
    assert!(created.undo_steps.is_empty());
    orchestrator
        .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
        .unwrap();

    let switched = orchestrator
        .switch_reference_sides(&["wall-001".to_string()])
        .unwrap();

    assert_eq!(
        switched.state.undo_steps,
        ["Bezugsseite ändern", "Wand anlegen"]
    );
    assert_eq!(switched.state.undo.as_deref(), Some("Bezugsseite ändern"));
    let undone = orchestrator.undo().unwrap();
    assert_eq!(undone.state.undo_steps, ["Wand anlegen"]);
    assert_eq!(undone.state.redo.as_deref(), Some("Bezugsseite ändern"));
    let undone = orchestrator.undo().unwrap();
    assert!(undone.state.undo_steps.is_empty());
}

/// The object record of the first wall of a new project.
const WALL_001: &str = "objects/wall-001/object.json";

/// `ProjectState.undo` and `redo`: the names of the next Undo Step either way.
fn history(state: &ProjectState) -> (Option<&str>, Option<&str>) {
    (state.undo.as_deref(), state.redo.as_deref())
}

fn assert_accepted(result: &ChangeResult) {
    assert_eq!(
        result.status,
        ChangeStatus::Accepted,
        "{:?}",
        result.message
    );
    assert_eq!(result.message, None);
}

/// The IDs of the walls in the project folder, by their folders `objects/<id>/`.
fn walls(project: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(project.join("objects")) else {
        return Vec::new();
    };
    let mut walls = entries
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    walls.sort();
    walls
}

/// The IDs of the walls in the scenes of `state`, in order.
fn scene_walls(state: &ProjectState) -> Vec<String> {
    state
        .scenes
        .iter()
        .flat_map(|scene| &scene.meshes)
        .map(|mesh| mesh.entity_id.clone())
        .collect()
}

/// A wall on the ground Storey of a new project with the wall tool's start values.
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
