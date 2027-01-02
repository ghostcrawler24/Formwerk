//! „Tür anlegen“ (#335) at Seam B (ADR 0001): a door through the orchestrator in the folder of
//! its wall, the opening in the scene of the wall's Storey with its own mesh (block frame and
//! leaf) and its pieces of the floor plan (the cut frame, the opened leaf and its swing arc as
//! symbol lines), the wall built again with its hole, Rückgängig, and the
//! Werkzeug-Voreinstellungen of the tool *Tür* in the user-local folder.

use application_orchestrator::{
    LineKind, NewDoor, OpeningAnchor, OpeningKind, ParameterSetting, ParameterValue, ProjectState,
    SceneOpening, StoreyScene, WallSide,
};
use geometry::Solid;

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, geometry_of, orchestrator_with,
    wall_from,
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

/// The door in `wall-001` with its centre 2 m along it, its hinge on `hinge`, swinging to
/// `swing`, with `parameters`.
fn door(hinge: WallSide, swing: WallSide, parameters: Vec<ParameterSetting>) -> NewDoor {
    NewDoor {
        host_ref: "wall-001".to_string(),
        distance: 2.0,
        anchor: OpeningAnchor::Center,
        hinge_side: hinge,
        swing_side: swing,
        parameters,
    }
}

#[test]
fn a_door_created_through_the_orchestrator_stands_in_the_scene_with_its_body_and_symbol() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    orchestrator
        .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
        .unwrap();
    let presets = orchestrator.tool_presets("door").unwrap();

    let result = orchestrator
        .create_door(&door(WallSide::Left, WallSide::Right, presets))
        .unwrap();

    assert_accepted(&result);
    assert_eq!(result.state.undo.as_deref(), Some("Tür anlegen"));
    assert!(
        folder
            .path()
            .join("objects/wall-001/door-001.json")
            .exists()
    );
    let scene = ground(&result.state);
    assert_eq!(
        scene.openings.iter().flatten().collect::<Vec<_>>(),
        [&SceneOpening {
            entity_id: "door-001".to_string(),
            host_id: "wall-001".to_string(),
            kind: OpeningKind::Door,
            center_distance: 2.0,
            width: 1.0,
            bottom: 0.0,
            top: 2.1,
            ends: [[1.5, 0.0], [2.5, 0.0]],
            exterior_side: None,
            hinge_side: Some(WallSide::Left),
            swing_side: Some(WallSide::Right),
            protrudes: None,
            locked: false,
            ai_access: Default::default(),
            reveal: None,
            corner: None,
            shape: None,
            arch_rise: None,
        }]
    );
    // One mesh of its own, its frame, its leaf and the handle of a new door (#336).
    let meshes: Vec<_> = scene
        .meshes
        .iter()
        .filter(|mesh| mesh.entity_id == "door-001")
        .collect();
    let [mesh] = meshes.as_slice() else {
        panic!("one mesh of the door: {meshes:?}");
    };
    let geometry = geometry_of(&orchestrator.mesh_store(), mesh);
    let groups: Vec<&str> = geometry
        .groups
        .iter()
        .map(|group| group.name.as_str())
        .collect();
    assert_eq!(groups, ["door-frame", "leaf", "handle"]);
    // In plan the cut jambs, the opened leaf and its arc, beside the area a click hits.
    let kinds: Vec<LineKind> = scene
        .lines
        .iter()
        .filter(|line| line.entity_id == "door-001")
        .map(|line| line.kind)
        .collect();
    assert_eq!(
        kinds,
        [
            LineKind::Contour,
            LineKind::Contour,
            LineKind::Symbol,
            LineKind::Symbol
        ]
    );
    let leaf = scene
        .lines
        .iter()
        .find(|line| line.entity_id == "door-001" && line.kind == LineKind::Symbol)
        .unwrap();
    // The hinge at the edge nearer the start, the leaf opened to the right face (−y).
    assert!(leaf.points[1][1] < -0.5, "{leaf:?}");
    assert!(
        scene
            .outlines
            .iter()
            .any(|outline| outline.entity_id == "door-001")
    );
    // The wall is built again, with the hole of its door.
    let solids = engine.built_solids("wall-001");
    assert!(
        matches!(solids.last(), Some(Solid::Difference(..))),
        "{solids:?}"
    );

    let undone = orchestrator.undo().unwrap();
    assert!(
        ground(&undone.state)
            .openings
            .iter()
            .flatten()
            .next()
            .is_none()
    );
    assert!(
        !folder
            .path()
            .join("objects/wall-001/door-001.json")
            .exists()
    );
}

#[test]
fn the_presets_of_the_door_start_with_the_standard_values_and_live_in_the_user_folder() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();

    let presets = orchestrator.tool_presets("door").unwrap();

    assert_eq!(
        presets,
        [
            set("width", number(1.0)),
            set("height", number(2.1)),
            set("installationGap", number(0.01)),
            set("heightReference", text("slabTop")),
            set("heightAnchor", text("bottom")),
            set("thresholdHeight", number(0.0)),
            set("headHeight", None),
            set("doorKind", text("single")),
            set("slidingKind", text("surface")),
            set("slideTo", text("left")),
            set("overlap", number(0.05)),
            set("hingeSide", text("left")),
            set("swingSide", text("left")),
            set("insetReference", text("center")),
            set("insetOffset", number(0.0)),
            set("activeLeafShare", number(0.5)),
            set("leaf.kind", text("plain")),
            set("leaf.thickness", number(0.04)),
            set("leaf.materialRef", None),
            set("leaf.cutout.x", number(0.2)),
            set("leaf.cutout.y", number(1.0)),
            set("leaf.cutout.width", number(0.4)),
            set("leaf.cutout.height", number(0.8)),
            set("leaf.cutout.glazing", None),
            // The panels of a panelled leaf (#444).
            set("leaf.panels.rows", number(2.0)),
            set("leaf.panels.columns", number(1.0)),
            set("leaf.panels.stileWidth", number(0.12)),
            set("leaf.panels.depth", number(0.01)),
            set("undercut", number(0.01)),
            set("handle", Some(ParameterValue::Switch(true))),
            set("doorFrame.kind", text("block")),
            set("doorFrame.width", number(0.05)),
            set("doorFrame.depth", number(0.1)),
            set("doorFrame.materialRef", None),
            set("swingSymbol.angle", number(90.0)),
            set("swingSymbol.arc", text("solid")),
            set("swingSymbol.pen", None),
            // The straight reveal a new door reads without one, so that the dialog has a value
            // for every required field (#446).
            set("interiorAngle", number(0.0)),
            set("exteriorAngle", number(0.0)),
            set("headAngle", number(0.0)),
            set("sillAngle", number(0.0)),
            set("rebateDepth", number(0.0)),
            set("wrapLayer", None),
            set("layerRef", text("layer-001")),
            // The Door Type (#344), none.
            set("typeRef", None),
            set("renovationStatus", text("new")),
        ]
    );
    orchestrator
        .save_tool_presets("door", &[set("width", number(0.9))])
        .unwrap();
    let mut restarted = orchestrator_with(FakeEngine::new(), &user_data);
    assert_eq!(restarted.has_saved_tool_presets("door"), Ok(true));
    restarted.open_project(folder.path()).unwrap();
    assert_eq!(
        restarted.tool_presets("door").unwrap()[0],
        set("width", number(0.9))
    );
}

#[test]
fn the_spray_gives_a_door_the_presets_of_the_door_without_its_place() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    orchestrator
        .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
        .unwrap();
    let presets = orchestrator.tool_presets("door").unwrap();
    orchestrator
        .create_door(&door(WallSide::Left, WallSide::Left, presets))
        .unwrap();
    orchestrator
        .save_tool_presets("door", &[set("leaf.thickness", number(0.06))])
        .unwrap();

    let result = orchestrator.spray_tool_presets("door-001").unwrap();

    assert_accepted(&result);
    let record =
        std::fs::read_to_string(folder.path().join("objects/wall-001/door-001.json")).unwrap();
    assert!(record.contains("\"thickness\": 0.06"), "{record}");
    assert!(
        record.contains("\"centerDistanceAlongHost\": 2.0"),
        "{record}"
    );
}
