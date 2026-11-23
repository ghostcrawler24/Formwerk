//! The check of a merge result and its repairs (#369, ADR 0016), at Seam B (ADR 0001): with a
//! temporary project folder, the real Project Kernel and real libgit2. A window `main` moves
//! to the end of its wall, while `variante` shortens the wall: together the window no longer
//! touches the wall (`subblockDetached`, ADR 0018), an error that blocks „Merge abschließen“
//! until „Einpassen“ repairs it.
//! The finish checks again that the current branch still stands on the commit of the start.

use std::path::Path;

use application_orchestrator::{
    CornerMove, MergeFix, NewDoor, NewWindow, OpeningAnchor, OpeningMove, Orchestrator,
    ParameterSetting, WallEnd, WallEndRef, WallSide,
};
use git2::{Repository, Signature};
use serde_json::Value;

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, folder_contents,
    hide_machine_git_configuration, set_test_author, wall_from,
};

#[test]
fn an_error_in_the_result_blocks_the_finish_until_fitting_repairs_it() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let (mut orchestrator, on_main) = window_off_the_shortened_wall(&user_data, &folder);
    let before = project_files(folder.path());

    let state = answered(&mut orchestrator);
    let result = state.result.as_ref().expect("both steps are done");
    assert!(!result.can_finish);
    assert_eq!(result.fixable, ["window-001"]);
    assert_eq!(
        orchestrator.merge_finish().unwrap_err().to_string(),
        "Das Ergebnis hat 1 Fehler; der Merge lässt sich erst abschließen, wenn sie behoben sind."
    );
    assert_eq!(project_files(folder.path()), before, "nothing is written");
    assert_eq!(head(folder.path()), on_main);

    let state = orchestrator.merge_fix("window-001", MergeFix::Fit).unwrap();
    let result = state.result.as_ref().unwrap();
    assert!(result.can_finish, "{:?}", result.report);
    assert!(result.fixable.is_empty());

    let state = orchestrator.merge_finish().unwrap();

    let window = state
        .scenes
        .iter()
        .flat_map(|scene| scene.openings.iter().flatten())
        .find(|opening| opening.entity_id == "window-001")
        .unwrap();
    assert_eq!(window.center_distance, 3.9);
    let message = Repository::open(folder.path())
        .unwrap()
        .head()
        .unwrap()
        .peel_to_commit()
        .unwrap()
        .message()
        .unwrap()
        .to_string();
    assert!(
        message.starts_with("Merge variante in main\n\n- window-001: eingepasst\n"),
        "{message}"
    );
    // The narrow door of `variante` (with its Branch ID, #456) is a Validation Warning: it
    // does not block and stands in the message.
    assert!(
        message.contains(
            "\nWarnungen:\n- door~VA-m23ynw: door door~VA-m23ynw has a clear width of 0.78 m, \
             below the minimum of 0.8 m\n"
        ),
        "{message}"
    );
    assert_eq!(
        merge_provenance(folder.path())["answers"]["fixes"],
        serde_json::json!([{ "entityId": "window-001", "fix": "fit" }])
    );
}

#[test]
fn the_finish_is_refused_once_the_current_branch_has_a_new_commit() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let (mut orchestrator, _) = window_off_the_shortened_wall(&user_data, &folder);
    answered(&mut orchestrator);
    orchestrator
        .merge_fix("window-001", MergeFix::Omit)
        .unwrap();
    let moved_on = commit_elsewhere(folder.path());
    let before = project_files(folder.path());

    let error = orchestrator.merge_finish().unwrap_err();

    assert_eq!(
        error.to_string(),
        "Der Merge wurde nicht abgeschlossen: „main“ steht nicht mehr auf dem Commit vom Start."
    );
    assert_eq!(project_files(folder.path()), before, "nothing is written");
    assert_eq!(head(folder.path()), moved_on);
}

/// Both steps answered: every change of `main` kept, every one of `variante` taken.
fn answered(orchestrator: &mut Orchestrator) -> application_orchestrator::MergeState {
    orchestrator.merge_start("variante").unwrap();
    orchestrator.merge_keep_all().unwrap();
    orchestrator.merge_take_all_without_conflict().unwrap()
}

/// A project with wall-001 from (0, 0) to (6, 0) and the 1.2 m wide window-001 at 2 m in its
/// first Model Commit. On `variante` the wall ends at (5, 0) and gets the 0.9 m wide door
/// door~VA-m23ynw at 1 m, too narrow for the standard (a Validation Warning); on `main` the window moves to
/// 5.2 m. Each committed, `main` current, with the ID of its last commit.
fn window_off_the_shortened_wall(
    user_data: &UserDataFolder,
    folder: &ProjectFixture,
) -> (Orchestrator, String) {
    hide_machine_git_configuration();
    let mut orchestrator = support::orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 0.0], [6.0, 0.0]))
            .unwrap(),
    );
    assert_accepted(
        &orchestrator
            .create_window(&NewWindow {
                host_ref: "wall-001".to_string(),
                distance: 2.0,
                anchor: OpeningAnchor::Center,
                exterior_side: WallSide::Left,
                parameters: vec![ParameterSetting::number("width", 1.2)],
            })
            .unwrap(),
    );
    orchestrator.model_commit("Wand mit Fenster", "").unwrap();

    orchestrator.create_branch("variante", None).unwrap();
    assert_accepted(
        &orchestrator
            .move_corner(&CornerMove {
                corner: WallEndRef {
                    wall_id: "wall-001".to_string(),
                    end: WallEnd::End,
                },
                target: [4.5, 0.0],
                connections: Vec::new(),
                bodies: Vec::new(),
                staying: Vec::new(),
            })
            .unwrap(),
    );
    assert_accepted(
        &orchestrator
            .create_door(&NewDoor {
                host_ref: "wall-001".to_string(),
                distance: 0.7,
                anchor: OpeningAnchor::Center,
                hinge_side: WallSide::Left,
                swing_side: WallSide::Left,
                parameters: vec![ParameterSetting::number("width", 0.9)],
            })
            .unwrap(),
    );
    orchestrator.model_commit("Kürzer", "").unwrap();

    orchestrator.switch_branch("main", None).unwrap();
    assert_accepted(
        &orchestrator
            .move_openings(&[OpeningMove {
                entity_id: "window-001".to_string(),
                center_distance: 5.2,
            }])
            .unwrap(),
    );
    orchestrator.model_commit("Fenster ans Ende", "").unwrap();
    (orchestrator, head(folder.path()))
}

/// A commit on the current branch from outside the app, with the same files; its ID.
fn commit_elsewhere(folder: &Path) -> String {
    let repository = Repository::open(folder).unwrap();
    let parent = repository.head().unwrap().peel_to_commit().unwrap();
    let signature = Signature::now("Andere", "andere@example.com").unwrap();
    repository
        .commit(
            Some("HEAD"),
            &signature,
            &signature,
            "Von außen",
            &parent.tree().unwrap(),
            &[&parent],
        )
        .unwrap()
        .to_string()
}

/// The one Provenance file below `provenance/merge/` of the project in `folder`.
fn merge_provenance(folder: &Path) -> Value {
    let files: Vec<_> = folder_contents(folder)
        .into_iter()
        .filter(|(path, _)| path.starts_with("provenance/merge/"))
        .collect();
    let [(_, bytes)] = files.as_slice() else {
        panic!("one Provenance file of the merge: {files:?}");
    };
    serde_json::from_slice(bytes).unwrap()
}

/// ID of the last commit of the current branch of the repository in `folder`.
fn head(folder: &Path) -> String {
    Repository::open(folder)
        .unwrap()
        .head()
        .unwrap()
        .peel_to_commit()
        .unwrap()
        .id()
        .to_string()
}

/// Every file of the project in `folder` with its bytes, without the repository and
/// `.cache/`.
fn project_files(folder: &Path) -> Vec<(String, Vec<u8>)> {
    folder_contents(folder)
        .into_iter()
        .filter(|(path, _)| !path.starts_with(".git/") && !path.starts_with(".cache/"))
        .collect()
}
