//! „Aussparung anlegen“ (#307) at Seam B (ADR 0001): a cut-out through the orchestrator, the
//! slab of the scene with its cut-out, the contour of the hole in the floor plan, its bodies
//! built as differences, Rückgängig, and a ring outside the slab as an error.

use application_orchestrator::{
    NewSlab, NewSlabCutout, OutlinePoint, ProjectState, SceneSlab, StoreyScene,
};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, geometry_of, orchestrator_with,
};

/// A ring of straight pieces through `points`.
fn ring(points: &[[f64; 2]]) -> Vec<OutlinePoint> {
    points
        .iter()
        .map(|&point| OutlinePoint {
            point,
            bulge: 0.0,
            edge_angle: None,
        })
        .collect()
}

const HOLE: [[f64; 2]; 4] = [[1.0, 1.0], [2.0, 1.0], [2.0, 2.0], [1.0, 2.0]];

fn ground(state: &ProjectState) -> &StoreyScene {
    state
        .scenes
        .iter()
        .find(|scene| scene.storey_id == "storey-ground")
        .expect("the ground Storey has a scene")
}

fn slab_001(state: &ProjectState) -> &SceneSlab {
    ground(state)
        .slabs
        .iter()
        .flatten()
        .find(|slab| slab.entity_id == "slab-001")
        .expect("the scene has slab-001")
}

fn cut_out(points: &[[f64; 2]]) -> NewSlabCutout {
    NewSlabCutout {
        slab_id: "slab-001".to_string(),
        ring: ring(points),
    }
}

#[test]
fn a_cut_out_shows_in_the_scene_with_its_contour_and_goes_with_undo() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    let presets = orchestrator.tool_presets("slab").unwrap();
    orchestrator
        .create_slab(&NewSlab {
            base_storey: "storey-ground".to_string(),
            outline: ring(&[[0.0, 0.0], [6.0, 0.0], [6.0, 4.0], [0.0, 4.0]]),
            parameters: presets,
        })
        .unwrap();

    let result = orchestrator.create_slab_cutout(&cut_out(&HOLE)).unwrap();

    assert_accepted(&result);
    assert_eq!(result.state.undo.as_deref(), Some("Aussparung anlegen"));
    assert_eq!(slab_001(&result.state).cutouts, Some(vec![ring(&HOLE)]));
    let scene = ground(&result.state);
    let mesh = scene
        .meshes
        .iter()
        .find(|mesh| mesh.entity_id == "slab-001")
        .expect("the slab has a mesh");
    let groups = &geometry_of(&orchestrator.mesh_store(), mesh).groups;
    assert!(
        groups.iter().any(|group| group.name == "cutout-1-edge-1"),
        "{groups:?}"
    );
    // The outline and the hole, each closed.
    let lines: Vec<&Vec<[f64; 2]>> = scene
        .lines
        .iter()
        .filter(|line| line.entity_id == "slab-001")
        .map(|line| &line.points)
        .collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(
        lines[1],
        &[[1.0, 1.0], [2.0, 1.0], [2.0, 2.0], [1.0, 2.0], [1.0, 1.0]]
    );

    let undone = orchestrator.undo().unwrap();
    assert_eq!(slab_001(&undone.state).cutouts, None);
}

#[test]
fn a_cut_out_outside_the_slab_is_refused_with_the_reason() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    let presets = orchestrator.tool_presets("slab").unwrap();
    orchestrator
        .create_slab(&NewSlab {
            base_storey: "storey-ground".to_string(),
            outline: ring(&[[0.0, 0.0], [6.0, 0.0], [6.0, 4.0], [0.0, 4.0]]),
            parameters: presets,
        })
        .unwrap();

    let error = orchestrator
        .create_slab_cutout(&cut_out(&[[7.0, 1.0], [8.0, 1.0], [8.0, 2.0], [7.0, 2.0]]))
        .unwrap_err();

    assert!(
        error
            .to_string()
            .contains("the cut-out lies outside slab-001"),
        "{error}"
    );
}
