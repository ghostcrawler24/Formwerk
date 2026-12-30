//! The orchestrator with the real `OpenCascadeEngine`, at Seam B (ADR 0001).
//!
//! Every test program that uses the engine links OpenCascade statically, which makes it
//! slow to build and large, so every test with the real engine lives in this one program.
//! All other test programs of the crate use a fake engine and do not name `geometry_occt`.
//!
//! The main flow makes a Model Commit; its author is set in the configuration of the
//! temporary repository, and this test program hides the machine's Git configuration from
//! libgit2 (see [`hide_machine_git_configuration`]).

use std::collections::BTreeSet;
use std::fs;

use application_orchestrator::{ChangeStatus, NewWall, Orchestrator};
use geometry_occt::OpenCascadeEngine;
use git2::Repository;
use project_kernel::{ComponentKind, PartPromotion, ProjectChange, apply_change, opening_details};
use serde_json::{Value, json};

mod support;
use support::{
    ProjectFixture, UserDataFolder, fixture_project, geometry_of, hide_machine_git_configuration,
    history, orchestrator_with, set_test_author,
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
    let geometry = geometry_of(&orchestrator.mesh_store(), mesh);
    assert_eq!(geometry.positions.len(), 24 * 3, "24 vertices");
    assert_eq!(geometry.normals.len(), 24 * 3, "one normal per vertex");
    assert_eq!(geometry.indices.len(), 12 * 3, "12 triangles");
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
    orchestrator.model_commit("Erste Wand", "").unwrap();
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
    let geometry = geometry_of(&orchestrator.mesh_store(), mesh);
    assert_eq!(geometry.indices.len(), 12 * 3, "a box of 12 triangles");
    assert_eq!(
        history(&Repository::open(folder.path()).unwrap()),
        ["Erste Wand\n"]
    );
}

#[test]
fn at_l_and_t_joints_of_walls_of_several_layers_and_of_one_layer_each_cut_area_shows_its_material()
{
    // The fixture (#191): the exterior wall (plaster, concrete core, plaster; faces at
    // y = 0.115, 0.1, -0.1, -0.115) along x to its L corner with a masonry wall of one layer
    // (core, 0.24, up from (4, 0)); a masonry wall butts into it from above, flush with the
    // inner face x = 3.88 of the corner; a second exterior wall butts into the masonry wall
    // from the right at y = 1.5.
    let user_data = UserDataFolder::new();
    let project = fixture_project("valid-multilayer-joints");
    let mut orchestrator = orchestrator(&user_data);

    let state = orchestrator.open_project(project.path()).unwrap();

    assert_eq!(state.diagnostics, [], "the fixture is valid");
    assert_eq!(state.geometry_hints, [], "the engine builds every wall");
    let extent = |points: &[[f64; 2]]| {
        let range = |axis: usize| {
            let values = points.iter().map(|point| point[axis] + 0.0);
            let min = values.clone().fold(f64::INFINITY, f64::min);
            let max = values.fold(f64::NEG_INFINITY, f64::max);
            format!("{min:.3}..{max:.3}")
        };
        format!("{} × {}", range(0), range(1))
    };
    // Per cut area: wall, layers, Hatch Pattern, foreground/background pen, extent in x × y.
    let mut areas: Vec<String> = state.scenes[0]
        .cut_polygons
        .iter()
        .map(|polygon| {
            format!(
                "{} {:?} {} {}/{:?} {}",
                polygon.entity_id,
                polygon.layers,
                polygon.hatch_pattern_id,
                polygon.foreground_pen,
                polygon.background_pen,
                extent(&polygon.points)
            )
        })
        .collect();
    areas.sort();
    assert_eq!(
        areas,
        [
            // The masonry runs through the inner plaster up to the concrete, which runs
            // through it to its outer face; the concrete of the second exterior wall runs
            // through it, its plasters end at it.
            "wall-corner-001 [0] hatch-cross 1/Some(9) 3.880..4.120 × 0.100..1.400",
            "wall-corner-001 [0] hatch-cross 1/Some(9) 3.880..4.120 × 1.600..3.000",
            // The inner plaster ends at the masonry, left of the masonry wall butting into it.
            "wall-exterior-001 [0] hatch-solid 1/None 0.000..3.640 × 0.100..0.115",
            "wall-exterior-001 [1] hatch-diagonal 1/Some(9) 0.000..4.120 × -0.100..0.100",
            "wall-exterior-001 [2] hatch-solid 1/None 0.000..4.120 × -0.115..-0.100",
            "wall-exterior-002 [0] hatch-solid 1/None 4.120..7.000 × 1.385..1.400",
            "wall-exterior-002 [1] hatch-diagonal 1/Some(9) 3.880..7.000 × 1.400..1.600",
            "wall-exterior-002 [2] hatch-solid 1/None 4.120..7.000 × 1.600..1.615",
            "wall-inner-001 [0] hatch-cross 1/Some(9) 3.640..3.880 × 0.100..3.000",
        ],
        "each cut area with the hatch and pens of its Building Material, none missing or twice"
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

/// „Detail fördern“ (#643, ADR 0022) changes no shape: with every detail of a window with a type
/// and of a door promoted, each with values of its own, the scenes have the same meshes, outlines
/// and lines as before, and so they do once all are taken back.
#[test]
fn promoted_details_leave_the_scene_as_it_was() {
    let folder = fixture_project("valid-wall-hosted-opening");
    let record = |path: &str| -> Value {
        serde_json::from_str(&fs::read_to_string(folder.path().join(path)).unwrap()).unwrap()
    };
    let window_path = "objects/wall-001/window-001.json";
    let mut window = record(window_path);
    window["references"]["typeRef"] = json!("window-type-001");
    window["parameters"]["frame"] = json!({ "width": 0.09, "depth": 0.1 });
    window["parameters"]["glazing"] = json!({ "thickness": 0.05 });
    window["parameters"]["sillExterior"] = json!({ "projection": 0.07 });
    window["parameters"]["division"] = json!({ "mullions": [{ "position": 0.5, "width": 0.08 }] });
    folder.write(window_path, window.to_string());
    folder.write(
        "cad/window-types.json",
        json!({ "recordSchemaVersion": 1, "entries": [{
            "id": "window-type-001", "code": "F01", "name": "Holz", "values": {
                "frame": { "depth": 0.12 }, "sillInterior": { "projection": 0.2 }
            }
        }] })
        .to_string(),
    );
    let door_path = "objects/wall-001/door-001.json";
    let mut door = record(door_path);
    door["parameters"]["doorFrame"] = json!({ "width": 0.07 });
    door["parameters"]["leaf"] = json!({ "kind": "glazedCutout", "thickness": 0.05 });
    folder.write(door_path, door.to_string());

    // Each time without the meshes of the other state.
    let scenes = || {
        let user_data = UserDataFolder::new();
        let mut orchestrator = orchestrator(&user_data);
        let mut state = orchestrator.open_project(folder.path()).unwrap();
        assert_eq!(state.geometry_hints, []);
        // The scenes only name the geometry, so it comes with them. The names are others with a
        // detail promoted, as its record is in the cache key of its host (ADR 0022).
        let store = orchestrator.mesh_store();
        let meshes = state.scenes.iter().flat_map(|scene| &scene.meshes);
        let geometry: Vec<_> = meshes.map(|mesh| geometry_of(&store, mesh)).collect();
        for mesh in state.scenes.iter_mut().flat_map(|scene| &mut scene.meshes) {
            mesh.mesh_key.clear();
        }
        (state.scenes, geometry)
    };
    let apply = |change: ProjectChange| {
        let outcome = apply_change(folder.path(), &change).unwrap();
        let report = outcome.report().diagnostics();
        assert_eq!(
            outcome.status(),
            project_kernel::ChangeStatus::Accepted,
            "{report:?}"
        );
    };
    let before = scenes();
    let groups: BTreeSet<&str> = before
        .1
        .iter()
        .flat_map(|geometry| &geometry.groups)
        .map(|group| group.name.as_str())
        .collect();
    for detail in opening_details() {
        assert!(
            detail
                .mesh_groups()
                .iter()
                .any(|group| groups.contains(group)),
            "{} is drawn: {groups:?}",
            detail.name()
        );
    }

    for detail in opening_details() {
        let host = if *detail.host() == ComponentKind::Window {
            "window-001"
        } else {
            "door-001"
        };
        apply(ProjectChange::PromotePart(PartPromotion {
            entity_id: host.to_string(),
            part: detail.name().to_string(),
        }));
        // Only `parts` names the detail (#646).
        let mut promoted = scenes();
        let parts: Vec<_> = promoted
            .0
            .iter_mut()
            .flat_map(|scene| &mut scene.meshes)
            .filter_map(|mesh| Some((mesh.entity_id.clone(), mesh.parts.take()?)))
            .collect();
        assert_eq!(promoted, before, "{} promoted", detail.name());
        let named = parts
            .iter()
            .filter(|(id, _)| id == host)
            .flat_map(|(_, parts)| parts.iter().flat_map(|part| &part.groups))
            .any(|group| detail.mesh_groups().contains(&group.as_str()));
        assert!(named, "{} has its groups: {parts:?}", detail.name());
    }
    for number in 1..=opening_details().len() {
        apply(ProjectChange::DemotePart(format!("part-{number:03}")));
    }
    assert_eq!(scenes(), before);
}
