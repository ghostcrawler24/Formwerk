//! The orchestrator with the real `OpenCascadeEngine`, at Seam B (ADR 0001).
//!
//! Every test program that uses the engine links OpenCascade statically, which makes it
//! slow to build and large, so every test with the real engine lives in this one program.
//! All other test programs of the crate use a fake engine and do not name `geometry_occt`.

use application_orchestrator::NewWall;
use geometry_occt::OpenCascadeEngine;

mod support;
use support::{ProjectFixture, UserDataFolder, orchestrator_with};

#[test]
fn a_new_wall_appears_in_the_scene_of_the_ground_storey_as_a_box_of_opencascade() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(OpenCascadeEngine, &user_data);
    orchestrator.create_project(folder.path()).unwrap();

    let state = orchestrator
        .create_wall(&NewWall {
            base_storey: "storey-ground".to_string(),
            start: [0.0, 0.0],
            end: [4.0, 0.0],
            thickness: 0.24,
            height: 2.8,
        })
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
