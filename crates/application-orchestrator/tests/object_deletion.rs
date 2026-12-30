//! „Löschen“ in the open project, at Seam B (ADR 0001): the orchestrator passes the IDs to
//! the Project Kernel, keeps an accepted deletion as the Undo Step „Löschen“ and reloads the
//! project with its scenes.

use application_orchestrator::{ChangeStatus, OrchestratorError, ProjectState};

mod support;
use support::{
    ProjectFixture, UserDataFolder, assert_accepted, fixture_project, orchestrator, scene_walls,
};

#[test]
fn deleting_a_wall_and_rueckgaengig_bring_it_back_into_the_scene_of_its_storey() {
    let user_data = UserDataFolder::new();
    let project = fixture_project("valid-wall-hosted-opening");
    let mut orchestrator = orchestrator(&user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();
    // The window and the door of the wall have their own bodies (#333, #335).
    let with_openings = [("storey-ground", vec!["wall-001", "door-001", "window-001"])];
    assert_eq!(scene_walls(&opened), with_openings);

    let deleted = orchestrator.delete_objects(&ids(&["wall-001"])).unwrap();

    assert_accepted(&deleted);
    assert_eq!(scene_walls(&deleted.state), [("storey-ground", vec![])]);
    assert_eq!(history(&deleted.state), (Some("Löschen"), None));
    assert!(!project.path().join("objects/wall-001").exists());

    let undone = orchestrator.undo().unwrap();

    assert_accepted(&undone);
    assert_eq!(scene_walls(&undone.state), with_openings);
    assert_eq!(history(&undone.state), (None, Some("Löschen")));
    assert!(
        project
            .path()
            .join("objects/wall-001/window-001.json")
            .is_file()
    );
    assert_eq!(orchestrator.project_state(), Ok(undone.state));
}

/// A promoted detail (`part`, #644) goes back into its window, which stays in the scene; what
/// sits in it goes.
#[test]
fn deleting_a_promoted_detail_and_rueckgaengig_are_one_step_and_the_window_stays() {
    let user_data = UserDataFolder::new();
    let project = fixture_project("valid-part");
    let mut orchestrator = orchestrator(&user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();
    let records = || {
        let mut files = project.files();
        files.retain(|(path, _)| path.starts_with("objects/"));
        files
    };
    let before = records();

    let deleted = orchestrator.delete_objects(&ids(&["part-001"])).unwrap();

    assert_accepted(&deleted);
    assert_eq!(history(&deleted.state), (Some("Löschen"), None));
    assert_eq!(scene_walls(&deleted.state), scene_walls(&opened));
    let after = records();
    // The part and the freeform in it.
    assert_eq!(after.len(), before.len() - 2);
    let (_, window) = after
        .iter()
        .find(|(path, _)| path == "objects/wall-001/window-001.json")
        .expect("the window stays");
    assert!(window.contains("\"frame\""), "{window}");

    assert_accepted(&orchestrator.undo().unwrap());
    assert_eq!(records(), before);
    assert_accepted(&orchestrator.redo().unwrap());
    assert_eq!(records(), after);
}

#[test]
fn deleting_in_a_project_with_an_error_is_allowed_since_only_a_new_error_blocks() {
    // Since #352 a project with an error can be mended by deleting.
    let user_data = UserDataFolder::new();
    let project = ProjectFixture::new();
    // A second wall without height: the project state is invalid with or without wall-001.
    project.write(
        "objects/wall-002/object.json",
        include_str!("../../../fixtures/minimal-valid-project/objects/wall-001/object.json")
            .replace("wall-001", "wall-002")
            .replace("\"height\": 2.8,", ""),
    );
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.open_project(project.path()).unwrap();

    let result = orchestrator.delete_objects(&ids(&["wall-001"])).unwrap();

    assert_eq!(result.status, ChangeStatus::Accepted);
    assert_eq!(history(&result.state), (Some("Löschen"), None));
    assert!(!project.path().join("objects/wall-001").exists());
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

/// `ProjectState.undo` and `redo`: the names of the next Undo Step either way.
fn history(state: &ProjectState) -> (Option<&str>, Option<&str>) {
    (state.undo.as_deref(), state.redo.as_deref())
}
