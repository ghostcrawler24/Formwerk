//! „In andere Wand verschieben“ (#338) at Seam B (ADR 0001): the orchestrator passes the new
//! host on to the Project Kernel, keeps it as one Undo Step that also brings back the old
//! path, shows the opening on its new wall and reports a blocked overlap with the kernel's
//! text. Git sees the move of the file as a rename.

use application_orchestrator::{
    ChangeStatus, NewWindow, OpeningAnchor, OpeningRehost, Orchestrator, ParameterSetting,
    ProjectState, WallSide,
};
use git2::{Delta, Repository, StatusOptions};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, orchestrator_with,
    set_test_author, wall_from,
};

fn rehost(entity_id: &str, host_ref: &str, center_distance: f64) -> OpeningRehost {
    OpeningRehost {
        entity_id: entity_id.to_string(),
        host_ref: host_ref.to_string(),
        center_distance,
    }
}

/// A new project with `wall-001` and `wall-002` from (0, 0) and (0, 3) to (6, 0) and (6, 3)
/// and the 1.0 m wide windows `window-001` at 1.5 m and `window-002` at 4.5 m in `wall-001`.
fn project(orchestrator: &mut Orchestrator) -> ProjectFixture {
    let folder = ProjectFixture::empty_folder("Musterhaus");
    orchestrator.create_project(folder.path()).unwrap();
    for wall in [
        wall_from([0.0, 0.0], [6.0, 0.0]),
        wall_from([0.0, 3.0], [6.0, 3.0]),
    ] {
        assert_accepted(&orchestrator.create_wall(&wall).unwrap());
    }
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

/// (ID, host, centre) of every opening of the scenes.
fn openings(state: &ProjectState) -> Vec<(String, String, f64)> {
    state
        .scenes
        .iter()
        .flat_map(|scene| scene.openings.iter().flatten())
        .map(|opening| {
            (
                opening.entity_id.clone(),
                opening.host_id.clone(),
                opening.center_distance,
            )
        })
        .collect()
}

#[test]
fn the_window_is_on_its_new_wall_in_one_undo_step_and_undo_brings_the_old_path_back() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let folder = project(&mut orchestrator);
    let before = orchestrator.project_state().unwrap();

    let moved = orchestrator
        .rehost_opening(&rehost("window-001", "wall-002", 3.0))
        .unwrap();

    assert_accepted(&moved);
    assert_eq!(
        moved.state.undo.as_deref(),
        Some("Öffnung in andere Wand verschieben")
    );
    assert!(openings(&moved.state).contains(&(
        "window-001".to_string(),
        "wall-002".to_string(),
        3.0
    )));
    assert!(
        folder
            .path()
            .join("objects/wall-002/window-001.json")
            .exists()
    );
    assert!(
        !folder
            .path()
            .join("objects/wall-001/window-001.json")
            .exists()
    );

    let undone = orchestrator.undo().unwrap();

    assert_eq!(undone.status, ChangeStatus::Accepted);
    assert_eq!(openings(&undone.state), openings(&before));
    assert!(
        folder
            .path()
            .join("objects/wall-001/window-001.json")
            .exists()
    );
    assert!(
        !folder
            .path()
            .join("objects/wall-002/window-001.json")
            .exists()
    );
    let redone = orchestrator.redo().unwrap();
    assert_eq!(openings(&redone.state), openings(&moved.state));
    assert!(
        folder
            .path()
            .join("objects/wall-002/window-001.json")
            .exists()
    );
}

#[test]
fn an_overlap_in_the_new_wall_is_blocked_with_the_kernels_text() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let _folder = project(&mut orchestrator);
    assert_accepted(
        &orchestrator
            .rehost_opening(&rehost("window-002", "wall-002", 3.0))
            .unwrap(),
    );

    let blocked = orchestrator
        .rehost_opening(&rehost("window-001", "wall-002", 3.4))
        .unwrap();

    assert_eq!(blocked.status, ChangeStatus::Blocked);
    assert!(
        blocked.message.as_deref().is_some_and(|message| {
            message.starts_with("Die Öffnung wurde nicht in die andere Wand verschoben")
        }),
        "{:?}",
        blocked.message
    );
    assert!(openings(&blocked.state).contains(&(
        "window-001".to_string(),
        "wall-001".to_string(),
        1.5
    )));
}

#[test]
fn git_sees_the_move_of_the_file_as_a_rename() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let folder = project(&mut orchestrator);
    set_test_author(folder.path());
    orchestrator.model_commit("Erster Stand", "").unwrap();

    assert_accepted(
        &orchestrator
            .rehost_opening(&rehost("window-001", "wall-002", 3.0))
            .unwrap(),
    );

    let repository = Repository::open(folder.path()).unwrap();
    let mut index = repository.index().unwrap();
    index
        .add_all(["*"], git2::IndexAddOption::DEFAULT, None)
        .unwrap();
    index.update_all(["*"], None).unwrap();
    index.write().unwrap();
    let mut options = StatusOptions::new();
    options.renames_head_to_index(true);
    let statuses = repository.statuses(Some(&mut options)).unwrap();
    let renames: Vec<(String, String)> = statuses
        .iter()
        .filter_map(|status| status.head_to_index())
        .filter(|delta| delta.status() == Delta::Renamed)
        .map(|delta| {
            (
                delta.old_file().path().unwrap().display().to_string(),
                delta.new_file().path().unwrap().display().to_string(),
            )
        })
        .collect();
    assert_eq!(
        renames,
        [(
            "objects/wall-001/window-001.json".to_string(),
            "objects/wall-002/window-001.json".to_string()
        )]
    );
}
