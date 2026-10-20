//! The orchestrator with the real `OpenCascadeEngine`, at Seam B (ADR 0001).
//!
//! Every test program that uses the engine links OpenCascade statically, which makes it
//! slow to build and large, so every test with the real engine lives in this one program.
//! All other test programs of the crate use a fake engine and do not name `geometry_occt`.
//!
//! The main flow makes a Model Commit; its author is set in the configuration of the
//! temporary repository, and this test program hides the machine's Git configuration from
//! libgit2 (see [`hide_machine_git_configuration`]).

use application_orchestrator::{ChangeStatus, NewWall, Orchestrator};
use geometry_occt::OpenCascadeEngine;
use git2::Repository;

mod support;
use support::{
    ProjectFixture, UserDataFolder, hide_machine_git_configuration, history, orchestrator_with,
    set_test_author,
};

#[test]
fn a_new_wall_appears_in_the_scene_of_the_ground_storey_as_a_box_of_opencascade() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();

    let state = orchestrator
        .create_wall(&ground_storey_wall())
        .unwrap()
        .state;

    assert_eq!(state.geometry_hints, []);
    let [scene] = state.scenes.as_slice() else {
        panic!("a new project has one Storey: {:?}", state.storeys);
    };
    assert_eq!(scene.storey_id, "storey-ground");
    let [mesh] = scene.meshes.as_slice() else {
        panic!("the scene should hold the wall's mesh only");
    };
    assert_eq!(mesh.entity_id, "wall-001");
    // A straight wall is a box: 6 faces with 4 vertices and 2 triangles each.
    assert_eq!(mesh.positions.len(), 24 * 3, "24 vertices");
    assert_eq!(mesh.normals.len(), 24 * 3, "one normal per vertex");
    assert_eq!(mesh.indices.len(), 12 * 3, "12 triangles");
}

#[test]
fn after_a_model_commit_and_reopening_from_the_recent_projects_the_wall_is_in_the_scene() {
    // The main flow of M1: create → wall → Model Commit → close → recently used → reopen.
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    let change = orchestrator.create_wall(&ground_storey_wall()).unwrap();
    assert_eq!(change.status, ChangeStatus::Accepted);
    orchestrator.model_commit("Erste Wand").unwrap();
    orchestrator.close_project();

    let recent_projects = orchestrator.recent_projects();
    let [recent] = recent_projects.as_slice() else {
        panic!("the project should be the only recently used one: {recent_projects:?}");
    };
    assert_eq!(
        (recent.folder.as_path(), recent.name.as_str()),
        (folder.path(), "Musterhaus")
    );
    let state = orchestrator.open_project(&recent.folder).unwrap();

    assert_eq!(state.geometry_hints, []);
    let ground = state
        .scenes
        .iter()
        .find(|scene| scene.storey_id == "storey-ground")
        .expect("the reopened project should have the scene of storey-ground");
    let [mesh] = ground.meshes.as_slice() else {
        panic!(
            "the scene should hold the wall's mesh only: {:?}",
            ground.meshes
        );
    };
    assert_eq!(mesh.entity_id, "wall-001");
    assert_eq!(mesh.indices.len(), 12 * 3, "a box of 12 triangles");
    assert_eq!(
        history(&Repository::open(folder.path()).unwrap()),
        ["Erste Wand\n"]
    );
}

/// An orchestrator over real Git and the real engine that sees no Git configuration of the
/// machine. Every test gets its orchestrator here before it touches Git in any other way.
fn orchestrator(user_data: &UserDataFolder) -> Orchestrator {
    hide_machine_git_configuration();
    orchestrator_with(OpenCascadeEngine, user_data)
}

/// A wall of 4 m on the Storey every new project has, with the start values of the wall
/// tool.
fn ground_storey_wall() -> NewWall {
    NewWall {
        base_storey: "storey-ground".to_string(),
        start: [0.0, 0.0],
        end: [4.0, 0.0],
        parameters: vec![
            application_orchestrator::ParameterSetting::number("height", 2.8),
            application_orchestrator::ParameterSetting::number("thickness", 0.24),
        ],
        connections: Default::default(),
    }
}
