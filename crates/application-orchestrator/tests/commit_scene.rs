//! The scene of a state (#382, „Szene eines Stands“), at Seam B (ADR 0001): with a temporary
//! project folder, the real Project Kernel and real libgit2. The orchestrator draws the floor
//! plan of a Storey and the 3D view of a commit from its state in `.cache/commits/`, without a
//! checkout: the project folder and the open project stay as they are. Like `merge.rs`, this
//! test program hides the machine's Git configuration and sets the author in each repository.

use std::path::Path;

use application_orchestrator::{AllStoreysScene, Orchestrator, ParameterSetting, StoreyScene};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, folder_contents,
    hide_machine_git_configuration, set_test_author, wall_from, walls_on,
};

#[test]
fn the_scene_of_a_commit_shows_its_state_without_a_checkout() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let (mut orchestrator, first) = two_commits(&user_data, &folder);
    let files = project_files(folder.path());

    let plan = orchestrator
        .commit_scene(&first, "storey-ground")
        .expect("the first commit has the ground Storey");
    let model = orchestrator.commit_model_scene(&first).unwrap();

    // The first commit has both walls, wall-001 still 2.8 m high.
    assert_eq!(walls(&plan), ["wall-001", "wall-002"]);
    assert_eq!(height(&plan, "wall-001"), 2.8);
    assert_eq!(shown(&model), ["wall-001", "wall-002"]);
    // Nothing was checked out: the folder and the open project are as they were.
    assert_eq!(project_files(folder.path()), files);
    assert_eq!(
        walls_on(&orchestrator.project_state().unwrap(), "storey-ground"),
        ["wall-001", "wall-003"]
    );
}

#[test]
fn the_scene_of_a_commit_needs_a_storey_of_its_state() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let (mut orchestrator, first) = two_commits(&user_data, &folder);

    assert_eq!(
        orchestrator
            .commit_scene(&first, "storey-x")
            .unwrap_err()
            .to_string(),
        format!("Im Commit {first} gibt es keinen Storey „storey-x“.")
    );
}

/// A new project with the walls wall-001 from (0, 0) to (4, 0) and wall-002 from (0, 3) to
/// (4, 3), both 2.8 m high, in its first Model Commit, whose ID it returns; then a second
/// commit that makes wall-001 3 m high and deletes wall-002, and wall-003 from (0, 6) to
/// (4, 6) as a Working Change.
fn two_commits(user_data: &UserDataFolder, folder: &ProjectFixture) -> (Orchestrator, String) {
    hide_machine_git_configuration();
    let mut orchestrator = support::orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    for (start, end) in [([0.0, 0.0], [4.0, 0.0]), ([0.0, 3.0], [4.0, 3.0])] {
        assert_accepted(&orchestrator.create_wall(&wall_from(start, end)).unwrap());
    }
    let first = orchestrator
        .model_commit("Zwei Wände", "")
        .unwrap()
        .commit_id;
    assert_accepted(
        &orchestrator
            .change_object_parameters(
                &["wall-001".to_string()],
                &[ParameterSetting::number("height", 3.0)],
            )
            .unwrap(),
    );
    assert_accepted(
        &orchestrator
            .delete_objects(&["wall-002".to_string()])
            .unwrap(),
    );
    orchestrator
        .model_commit("Höher, ohne wall-002", "")
        .unwrap();
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 6.0], [4.0, 6.0]))
            .unwrap(),
    );
    (orchestrator, first)
}

/// The files of the project folder with their bytes, without the repository and without
/// `.cache/`, where the states of commits are kept.
fn project_files(folder: &Path) -> Vec<(String, Vec<u8>)> {
    folder_contents(folder)
        .into_iter()
        .filter(|(path, _)| !path.starts_with(".git/") && !path.starts_with(".cache/"))
        .collect()
}

/// The IDs of the walls the floor plan shows, in its order.
fn walls(scene: &StoreyScene) -> Vec<&str> {
    scene
        .walls
        .iter()
        .map(|wall| wall.entity_id.as_str())
        .collect()
}

fn height(scene: &StoreyScene, entity_id: &str) -> f64 {
    scene
        .walls
        .iter()
        .find(|wall| wall.entity_id == entity_id)
        .unwrap()
        .height
}

/// The IDs of the components the 3D scene shows, each once, in its order.
fn shown(scene: &AllStoreysScene) -> Vec<&str> {
    let mut ids: Vec<&str> = scene
        .meshes
        .iter()
        .map(|mesh| mesh.entity_id.as_str())
        .collect();
    ids.dedup();
    ids
}
