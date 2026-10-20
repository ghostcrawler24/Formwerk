//! „Löschen“ in the open project, at Seam B (ADR 0001): the orchestrator passes the IDs to
//! the Project Kernel, keeps an accepted deletion as the Undo Step „Löschen“ and reloads the
//! project with its scenes.

use application_orchestrator::{ChangeResult, ChangeStatus, OrchestratorError, ProjectState};

mod support;
use support::{ProjectFixture, UserDataFolder, fixture_project, orchestrator};

#[test]
fn deleting_a_wall_and_rueckgaengig_bring_it_back_into_the_scene_of_its_storey() {
    let user_data = UserDataFolder::new();
    let project = fixture_project("valid-wall-hosted-opening");
    let mut orchestrator = orchestrator(&user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();
    assert_eq!(scene_walls(&opened), [("storey-ground", vec!["wall-001"])]);

    let deleted = orchestrator.delete_objects(&ids(&["wall-001"])).unwrap();

    assert_accepted(&deleted);
    assert_eq!(scene_walls(&deleted.state), [("storey-ground", vec![])]);
    assert_eq!(history(&deleted.state), (Some("Löschen"), None));
    assert!(!project.path().join("objects/wall-001").exists());

    let undone = orchestrator.undo().unwrap();

    assert_accepted(&undone);
    assert_eq!(
        scene_walls(&undone.state),
        [("storey-ground", vec!["wall-001"])]
    );
    assert_eq!(history(&undone.state), (None, Some("Löschen")));
    assert!(
        project
            .path()
            .join("objects/wall-001/window-001.json")
            .is_file()
    );
    assert_eq!(orchestrator.project_state(), Ok(undone.state));
}

#[test]
fn a_blocked_deletion_gives_its_message_and_is_no_undo_step() {
    let user_data = UserDataFolder::new();
    let project = ProjectFixture::new();
    // A second wall without height: the project state after any deletion but its own is
    // invalid.
    project.write(
        "objects/wall-002/object.json",
        include_str!("../../../fixtures/minimal-valid-project/objects/wall-001/object.json")
            .replace("wall-001", "wall-002")
            .replace("\"height\": 2.8,", ""),
    );
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.open_project(project.path()).unwrap();

    let result = orchestrator.delete_objects(&ids(&["wall-001"])).unwrap();

    assert_eq!(result.status, ChangeStatus::Blocked);
    assert_eq!(
        result.message.as_deref(),
        Some("Die Bauteile wurden nicht gelöscht: wall wall-002 must declare parameters.height.")
    );
    assert_eq!(history(&result.state), (None, None));
    assert!(
        project
            .path()
            .join("objects/wall-001/object.json")
            .is_file()
    );
}

#[test]
fn an_unknown_id_is_an_error_with_the_kernels_text_and_no_undo_step() {
    let user_data = UserDataFolder::new();
    let project = ProjectFixture::new();
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.open_project(project.path()).unwrap();

    let error = orchestrator
        .delete_objects(&ids(&["wall-001", "wall-009"]))
        .unwrap_err();

    assert_eq!(
        error,
        OrchestratorError::ProjectKernel {
            message: "invalid change: cannot delete wall-009: no Project Entity has this ID"
                .to_string()
        }
    );
    assert!(
        project
            .path()
            .join("objects/wall-001/object.json")
            .is_file()
    );
    assert_eq!(orchestrator.undo(), Err(OrchestratorError::NothingToUndo));
}

fn ids(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| id.to_string()).collect()
}

/// The names of the next Undo Step either way: the first of `ProjectState.undoSteps`, and `redo`.
fn history(state: &ProjectState) -> (Option<&str>, Option<&str>) {
    (
        state.undo_steps.first().map(String::as_str),
        state.redo.as_deref(),
    )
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

/// Each scene of `state` as its Storey's ID and the IDs of its walls, in order.
fn scene_walls(state: &ProjectState) -> Vec<(&str, Vec<&str>)> {
    state
        .scenes
        .iter()
        .map(|scene| {
            (
                scene.storey_id.as_str(),
                scene
                    .meshes
                    .iter()
                    .map(|mesh| mesh.entity_id.as_str())
                    .collect(),
            )
        })
        .collect()
}
