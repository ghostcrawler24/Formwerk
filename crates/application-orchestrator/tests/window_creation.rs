//! „Fenster anlegen“ (#331) at Seam B (ADR 0001): a window through the orchestrator in the
//! folder of its wall, the opening in the scene of the wall's Storey and the wall built again
//! with its hole, Rückgängig and Wiederholen, and the Werkzeug-Voreinstellungen of the tool
//! *Fenster* in the user-local folder.

use application_orchestrator::{
    NewWindow, OpeningAnchor, OpeningKind, ParameterSetting, ParameterValue, ProjectState,
    SceneOpening, StoreyScene, WallSide,
};
use geometry::Solid;

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, orchestrator_with, wall_from,
};

fn set(key: &str, value: Option<ParameterValue>) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value,
    }
}

fn number(value: f64) -> Option<ParameterValue> {
    Some(ParameterValue::Number(value))
}

fn text(value: &str) -> Option<ParameterValue> {
    Some(ParameterValue::Text(value.to_string()))
}

fn ground(state: &ProjectState) -> &StoreyScene {
    state
        .scenes
        .iter()
        .find(|scene| scene.storey_id == "storey-ground")
        .expect("the ground Storey has a scene")
}

/// The openings of the ground Storey's scene.
fn openings(state: &ProjectState) -> Vec<&SceneOpening> {
    ground(state).openings.iter().flatten().collect()
}

/// The window in `wall-001` with its centre `center` metres along it, with `parameters`.
fn window(center: f64, parameters: Vec<ParameterSetting>) -> NewWindow {
    NewWindow {
        host_ref: "wall-001".to_string(),
        distance: center,
        anchor: OpeningAnchor::Center,
        exterior_side: WallSide::Left,
        parameters,
    }
}

#[test]
fn a_window_created_through_the_orchestrator_stands_in_the_scene_and_cuts_its_wall() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    orchestrator
        .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
        .unwrap();
    let presets = orchestrator.tool_presets("window").unwrap();

    let result = orchestrator.create_window(&window(2.0, presets)).unwrap();

    assert_accepted(&result);
    assert_eq!(result.state.undo.as_deref(), Some("Fenster anlegen"));
    assert!(
        folder
            .path()
            .join("objects/wall-001/window-001.json")
            .exists()
    );
    assert_eq!(
        openings(&result.state),
        [&SceneOpening {
            entity_id: "window-001".to_string(),
            host_id: "wall-001".to_string(),
            kind: OpeningKind::Window,
            center_distance: 2.0,
            width: 1.0,
            bottom: 0.9,
            top: 2.15,
            ends: [[1.5, 0.0], [2.5, 0.0]],
            exterior_side: Some(WallSide::Left),
            hinge_side: None,
            swing_side: None,
            protrudes: None,
            locked: false,
            ai_access: Default::default(),
            reveal: None,
            corner: None,
            shape: None,
            arch_rise: None,
        }]
    );
    // The wall is built again, with the hole of its window.
    let solids = engine.built_solids("wall-001");
    assert!(
        matches!(solids.last(), Some(Solid::Difference(..))),
        "{solids:?}"
    );
}

#[test]
fn a_window_that_does_not_touch_its_wall_is_blocked_with_the_kernels_text() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    orchestrator
        .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
        .unwrap();
    let presets = orchestrator.tool_presets("window").unwrap();

    // Wholly beyond the end of the 4 m wall; one only reaching beyond it is allowed (ADR 0018).
    let result = orchestrator.create_window(&window(5.0, presets)).unwrap();

    assert_eq!(
        result.status,
        application_orchestrator::ChangeStatus::Blocked
    );
    assert_eq!(
        result.message.as_deref(),
        Some(
            "Das Fenster wurde nicht angelegt: window opening window-001 does not touch its host wall wall-001."
        )
    );
    assert!(openings(&result.state).is_empty());
}

#[test]
fn undo_and_redo_take_the_window_out_of_the_scene_and_back() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    orchestrator
        .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
        .unwrap();
    let presets = orchestrator.tool_presets("window").unwrap();
    orchestrator.create_window(&window(2.0, presets)).unwrap();

    let undone = orchestrator.undo().unwrap();
    assert!(openings(&undone.state).is_empty());
    assert!(
        !folder
            .path()
            .join("objects/wall-001/window-001.json")
            .exists()
    );

    let redone = orchestrator.redo().unwrap();
    assert_eq!(openings(&redone.state).len(), 1);
    assert_eq!(redone.state.undo.as_deref(), Some("Fenster anlegen"));
}

#[test]
fn the_presets_of_the_window_start_with_the_standard_values_and_live_in_the_user_folder() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();

    let presets = orchestrator.tool_presets("window").unwrap();

    assert_eq!(
        presets,
        [
            set("width", number(1.0)),
            set("height", number(1.25)),
            set("installationGap", number(0.01)),
            // The shape (#439): none, a rectangle.
            set("shape", text("rectangle")),
            set("archRise", None),
            set("heightReference", text("wallBase")),
            set("heightAnchor", text("bottom")),
            set("sillHeight", number(0.9)),
            set("headHeight", None),
            set("exteriorSide", text("left")),
            set("insetReference", text("center")),
            set("insetOffset", number(0.0)),
            set("windowKind", text("standard")),
            set("frame.sides", text("coupled")),
            set("frame.width", number(0.07)),
            set("frame.widths.top", number(0.07)),
            set("frame.widths.bottom", number(0.07)),
            set("frame.widths.left", number(0.07)),
            set("frame.widths.right", number(0.07)),
            set("frame.depth", number(0.07)),
            set("frame.materialRef", None),
            set("division", Some(ParameterValue::Switch(false))),
            set("division.mullions", Some(ParameterValue::Rows(Vec::new()))),
            set("division.transoms", Some(ParameterValue::Rows(Vec::new()))),
            set("division.fields", Some(ParameterValue::Rows(Vec::new()))),
            set("glazing.thickness", number(0.024)),
            set("glazing.materialRef", None),
            set("glazing.panes", number(2.0)),
            set("sillInterior", Some(ParameterValue::Switch(false))),
            set("sillInterior.projection", number(0.03)),
            set("sillInterior.thickness", number(0.025)),
            set("sillInterior.sideOverhang", number(0.02)),
            set("sillInterior.materialRef", None),
            set("sillExterior", Some(ParameterValue::Switch(false))),
            set("sillExterior.projection", number(0.05)),
            set("sillExterior.thickness", number(0.03)),
            set("sillExterior.sideOverhang", number(0.02)),
            set("sillExterior.materialRef", None),
            // The reveal (#343): a new window leaves it out and so has a straight one.
            set("interiorAngle", number(0.0)),
            set("exteriorAngle", number(0.0)),
            set("headAngle", number(0.0)),
            set("sillAngle", number(0.0)),
            set("rebateDepth", number(0.0)),
            set("wrapLayer", None),
            // The corner of a corner window (#440): a new window has none.
            set("corner", Some(ParameterValue::Switch(false))),
            set("corner.end", None),
            set("corner.legWidth", None),
            set("corner.post", None),
            set("corner.post.width", None),
            // The division of the second leg (#441): off like the window's.
            set("corner.division", Some(ParameterValue::Switch(false))),
            set(
                "corner.division.mullions",
                Some(ParameterValue::Rows(Vec::new()))
            ),
            set(
                "corner.division.transoms",
                Some(ParameterValue::Rows(Vec::new()))
            ),
            set("layerRef", text("layer-001")),
            // The Window Type (#344), none.
            set("typeRef", None),
            set("renovationStatus", text("new")),
        ]
    );
    orchestrator
        .save_tool_presets("window", &[set("width", number(1.5))])
        .unwrap();
    let restarted = orchestrator_with(FakeEngine::new(), &user_data);
    assert_eq!(restarted.has_saved_tool_presets("window"), Ok(true));
    assert_eq!(restarted.has_saved_tool_presets("wall"), Ok(false));
}

#[test]
fn a_layer_of_the_presets_the_project_lacks_falls_back_with_a_notice() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    orchestrator
        .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
        .unwrap();
    orchestrator
        .save_tool_presets("window", &[set("layerRef", text("layer-099"))])
        .unwrap();
    let presets = orchestrator.tool_presets("window").unwrap();

    let result = orchestrator.create_window(&window(2.0, presets)).unwrap();

    assert_eq!(
        result.notice.as_deref(),
        Some(
            "Den Layer „layer-099“ der Voreinstellung gibt es im Projekt nicht; \
             das Fenster liegt auf „Wand“."
        )
    );
    let record: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(folder.path().join("objects/wall-001/window-001.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(record["layerRef"], "layer-001");
}
