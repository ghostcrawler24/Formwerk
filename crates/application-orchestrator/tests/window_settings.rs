//! A window like the other components (#332) at Seam B (ADR 0001): in the floor plan it is the
//! area of its opening across the wall, which a click hits and the selection highlights; on a
//! hidden Layer it is not in the scene, and its hole in the wall stays.

use application_orchestrator::{
    CadAttributeEdit, CadAttributeKind, NewWindow, OpeningAnchor, Orchestrator, OutlineKind,
    ParameterSetting, ParameterValue, ProjectState, SceneOutline, StoreyScene, WallSide,
};
use geometry::Solid;

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, orchestrator_with, wall_from,
};

fn set(key: &str, value: ParameterValue) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(value),
    }
}

fn ground(state: &ProjectState) -> &StoreyScene {
    state
        .scenes
        .iter()
        .find(|scene| scene.storey_id == "storey-ground")
        .expect("the ground Storey has a scene")
}

/// The outlines of the floor plan of the ground Storey of `entity_id`.
fn outlines_of<'s>(state: &'s ProjectState, entity_id: &str) -> Vec<&'s SceneOutline> {
    ground(state)
        .outlines
        .iter()
        .filter(|outline| outline.entity_id == entity_id)
        .collect()
}

/// A new project with `wall-001` from (0, 0) to (4, 0), 0.24 m thick with its axis on its
/// right face, and the hidden Layer „Fenster“ (`layer-002`).
fn project(orchestrator: &mut Orchestrator) -> ProjectFixture {
    let folder = ProjectFixture::empty_folder("Musterhaus");
    orchestrator.create_project(folder.path()).unwrap();
    let created = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Create {
            kind: CadAttributeKind::Layer,
            settings: vec![
                set("name", ParameterValue::Text("Fenster".to_string())),
                set("visible", ParameterValue::Switch(false)),
            ],
        }])
        .unwrap();
    assert_accepted(&created);
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
            .unwrap(),
    );
    folder
}

/// A window 1.0 m wide with its centre 2.0 m along `wall-001` on the Layer `layer`.
fn window_on(layer: &str) -> NewWindow {
    NewWindow {
        host_ref: "wall-001".to_string(),
        distance: 2.0,
        anchor: OpeningAnchor::Center,
        exterior_side: WallSide::Left,
        parameters: vec![
            ParameterSetting::number("width", 1.0),
            set("layerRef", ParameterValue::Text(layer.to_string())),
        ],
    }
}

/// The corners of `outline` rounded to 1e-6 m.
fn rounded(outline: &SceneOutline) -> Vec<[f64; 2]> {
    let round = |value: f64| (value * 1e6).round() / 1e6 + 0.0;
    outline
        .points
        .iter()
        .map(|[x, y]| [round(*x), round(*y)])
        .collect()
}

#[test]
fn a_window_is_the_area_of_its_opening_across_its_wall_in_the_floor_plan() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let _folder = project(&mut orchestrator);
    let wall = outlines_of(&orchestrator.project_state().unwrap(), "wall-001")
        .iter()
        .flat_map(|outline| outline.points.iter().map(|point| point[1]))
        .fold([f64::MAX, f64::MIN], |[low, high], y| {
            [low.min(y), high.max(y)]
        });

    let result = orchestrator.create_window(&window_on("layer-001")).unwrap();

    assert_accepted(&result);
    let window = outlines_of(&result.state, "window-001");
    assert_eq!(window.len(), 1, "{window:?}");
    assert_eq!(window[0].kind, OutlineKind::Cut);
    // Between the ends of the opening, across the whole wall, counter-clockwise.
    assert_eq!(
        rounded(window[0]),
        [
            [1.5, wall[0]],
            [2.5, wall[0]],
            [2.5, wall[1]],
            [1.5, wall[1]]
        ]
    );
    // The wall is cut through at the window: two areas beside it.
    assert_eq!(outlines_of(&result.state, "wall-001").len(), 2);
}

#[test]
fn a_window_on_a_hidden_layer_is_not_in_the_scene_and_its_hole_stays() {
    let user_data = UserDataFolder::new();
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    let _folder = project(&mut orchestrator);

    let result = orchestrator.create_window(&window_on("layer-002")).unwrap();

    assert_accepted(&result);
    let scene = ground(&result.state);
    assert_eq!(scene.openings.as_deref(), Some(&[][..]));
    assert!(outlines_of(&result.state, "window-001").is_empty());
    // The hole stays: in the wall's body and in its floor plan.
    assert!(
        matches!(
            engine.built_solids("wall-001").last(),
            Some(Solid::Difference(..))
        ),
        "{:?}",
        engine.built_solids("wall-001")
    );
    assert_eq!(outlines_of(&result.state, "wall-001").len(), 2);
}
