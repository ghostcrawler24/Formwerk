//! Eckfenster (#440) at Seam B (ADR 0001): a corner window through the orchestrator stands in
//! the scene with its corner and an area of each leg in the floor plan, and both walls are
//! built again with a hole, the partner wall although the window is not in its folder; the
//! cache key of the partner wall follows the corner window, so that it is built again when the
//! window changes.

use application_orchestrator::{
    CadAttributeKind, NewWindow, OpeningAnchor, Orchestrator, ParameterSetting, ParameterValue,
    ProjectState, SceneOpening, StoreyScene, WallEnd, WallSide,
};
use geometry::Solid;

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, combination, geometry_of,
    orchestrator_with, wall_from,
};

fn ground(state: &ProjectState) -> &StoreyScene {
    state
        .scenes
        .iter()
        .find(|scene| scene.storey_id == "storey-ground")
        .expect("the ground Storey has a scene")
}

fn window_001(state: &ProjectState) -> &SceneOpening {
    ground(state)
        .openings
        .iter()
        .flatten()
        .find(|opening| opening.entity_id == "window-001")
        .expect("the window stands in the scene")
}

fn number(key: &str, value: f64) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Number(value)),
    }
}

fn switch(key: &str, on: bool) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Switch(on)),
    }
}

/// A new project with `wall-001` from (0, 0) to (4, 0) and `wall-002` from (4, 0) to (4, 3),
/// joined at their corner, and in it the corner window `window-001` at the end of `wall-001`,
/// its own leg 1.0 m, its second leg 0.8 m wide.
fn corner_window(
    engine: &FakeEngine,
    user_data: &UserDataFolder,
) -> (Orchestrator, ProjectFixture) {
    let folder = ProjectFixture::empty_folder("Eckfenster");
    let mut orchestrator = orchestrator_with(engine.clone(), user_data);
    orchestrator.create_project(folder.path()).unwrap();
    orchestrator
        .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
        .unwrap();
    orchestrator
        .create_wall(&wall_from([4.0, 0.0], [4.0, 3.0]))
        .unwrap();
    assert_accepted(
        &orchestrator
            .join_corners(&["wall-001".to_string(), "wall-002".to_string()])
            .unwrap(),
    );
    let result = orchestrator
        .create_window(&NewWindow {
            host_ref: "wall-001".to_string(),
            distance: 3.5,
            anchor: OpeningAnchor::Center,
            exterior_side: WallSide::Right,
            parameters: vec![
                number("width", 1.0),
                number("height", 1.25),
                number("sillHeight", 0.9),
                switch("corner", true),
                number("corner.legWidth", 0.8),
            ],
        })
        .unwrap();
    assert_accepted(&result);
    (orchestrator, folder)
}

#[test]
fn a_corner_window_stands_in_the_scene_with_its_corner_and_cuts_both_walls() {
    let user_data = UserDataFolder::new();
    let engine = FakeEngine::new();
    let (orchestrator, _folder) = corner_window(&engine, &user_data);
    let state = orchestrator.project_state().unwrap();

    let window = window_001(&state);
    let corner = window
        .corner
        .as_ref()
        .expect("the window is a corner window");
    assert_eq!(corner.partner_id, "wall-002");
    assert_eq!(corner.end, WallEnd::End);
    assert_eq!(corner.leg_width, 0.8);
    assert_eq!(corner.leg_ends, [[4.0, 0.0], [4.0, 0.8]]);
    assert_eq!(corner.post_width, Some(0.1));
    // An area of each leg in the floor plan, which a click hits.
    let areas: Vec<_> = ground(&state)
        .outlines
        .iter()
        .filter(|outline| outline.entity_id == "window-001")
        .collect();
    assert_eq!(areas.len(), 2);
    // Both walls were built again with a hole.
    for wall in ["wall-001", "wall-002"] {
        let solids = engine.built_solids(wall);
        assert!(
            matches!(solids.last(), Some(Solid::Difference(..))),
            "{wall}: {solids:?}"
        );
    }
}

#[test]
fn the_partner_wall_is_built_again_when_the_corner_window_changes() {
    let user_data = UserDataFolder::new();
    let engine = FakeEngine::new();
    let (mut orchestrator, _folder) = corner_window(&engine, &user_data);
    let built = engine.built_solids("wall-002").len();

    assert_accepted(
        &orchestrator
            .change_object_parameters(
                &["window-001".to_string()],
                &[number("corner.legWidth", 0.9)],
            )
            .unwrap(),
    );

    assert!(engine.built_solids("wall-002").len() > built);
    assert_eq!(
        window_001(&orchestrator.project_state().unwrap())
            .corner
            .as_ref()
            .unwrap()
            .leg_ends,
        [[4.0, 0.0], [4.0, 0.9]]
    );
}

/// The Umbau-Filter closes the hole of a window it hides in the floor plan (#587) and in 3D (#655).
#[test]
fn both_walls_are_whole_where_the_umbau_filter_hides_a_new_corner_window() {
    let user_data = UserDataFolder::new();
    let engine = FakeEngine::new();
    let (mut orchestrator, _folder) = corner_window(&engine, &user_data);
    let existing = ParameterSetting {
        key: "renovationStatus".to_string(),
        value: Some(ParameterValue::Text("existing".to_string())),
    };
    let walls = ["wall-001".to_string(), "wall-002".to_string()];
    let changed = orchestrator
        .change_object_parameters(&walls, &[existing])
        .unwrap();
    assert_accepted(&changed);
    let with_window = ground(&changed.state).clone();

    // „Abbruch und Bestand“ hides the window, which is new without the field.
    let filter = combination(CadAttributeKind::RenovationFilter, "renovation-filter-003");
    let closed = orchestrator
        .change_saved_view("view-001", &[filter])
        .unwrap();
    let filtered = orchestrator
        .choose_renovation_filter("renovation-filter-003")
        .unwrap();
    let store = orchestrator.mesh_store();
    let bodies = ["wall-001", "wall-002"].map(|wall| {
        let meshes = &filtered.all_storeys_scene.meshes;
        let mesh = meshes.iter().find(|mesh| mesh.entity_id == wall).unwrap();
        geometry_of(&store, mesh)
    });
    let deleted = orchestrator
        .delete_objects(&["window-001".to_string()])
        .unwrap();
    assert_accepted(&deleted);

    let of = |scene: &StoreyScene, wall: &str| {
        let outlines = scene.outlines.iter();
        let lines = scene.lines.iter();
        (
            outlines
                .filter(|outline| outline.entity_id == wall)
                .cloned()
                .collect::<Vec<_>>(),
            lines
                .filter(|line| line.entity_id == wall)
                .cloned()
                .collect::<Vec<_>>(),
        )
    };
    for (wall, body) in ["wall-001", "wall-002"].into_iter().zip(bodies) {
        let meshes = &deleted.state.all_storeys_scene.meshes;
        let mesh = meshes.iter().find(|mesh| mesh.entity_id == wall).unwrap();
        assert_eq!(body, geometry_of(&store, mesh), "{wall}");
        let without = of(ground(&deleted.state), wall);
        assert_eq!(of(ground(&closed), wall), without, "{wall}");
        assert_ne!(of(&with_window, wall), without, "{wall}");
    }
}
