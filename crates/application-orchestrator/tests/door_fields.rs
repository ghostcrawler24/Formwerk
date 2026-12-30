//! Die Tür im Detail (#336) at Seam B (ADR 0001): the pieces of the floor plan of a double
//! door, each leaf with its swing arc, dashed or left out, in the pen of the symbol; and the
//! groups of its mesh, the glass of a glazed cutout with the Surface of its glazing.

use application_orchestrator::{
    LineKind, NewDoor, OpeningAnchor, Orchestrator, ParameterSetting, ParameterValue, ProjectState,
    SceneLine, StoreyScene, WallSide,
};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, geometry_of, orchestrator_with,
    wall_from,
};

fn set(key: &str, value: ParameterValue) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(value),
    }
}

fn text(key: &str, value: &str) -> ParameterSetting {
    set(key, ParameterValue::Text(value.to_string()))
}

fn number(key: &str, value: f64) -> ParameterSetting {
    set(key, ParameterValue::Number(value))
}

fn ground(state: &ProjectState) -> &StoreyScene {
    state
        .scenes
        .iter()
        .find(|scene| scene.storey_id == "storey-ground")
        .expect("the ground Storey has a scene")
}

/// A new project with `wall-001` from (0, 0) to (4, 0), 0.24 m thick and 2.8 m high.
fn project(orchestrator: &mut Orchestrator) -> ProjectFixture {
    let folder = ProjectFixture::empty_folder("Musterhaus");
    orchestrator.create_project(folder.path()).unwrap();
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
            .unwrap(),
    );
    folder
}

/// „Tür anlegen“ of the standard door, 1.0 × 2.1 m, centred 2 m along `wall-001`, its hinge
/// on the left, swinging to the left, with `parameters`.
fn create_door(orchestrator: &mut Orchestrator, parameters: Vec<ParameterSetting>) -> ProjectState {
    let result = orchestrator
        .create_door(&NewDoor {
            host_ref: "wall-001".to_string(),
            distance: 2.0,
            anchor: OpeningAnchor::Center,
            hinge_side: WallSide::Left,
            swing_side: WallSide::Left,
            parameters,
        })
        .unwrap();
    assert_accepted(&result);
    result.state
}

/// The lines of `door-001` in the floor plan of the ground Storey.
fn lines(state: &ProjectState) -> Vec<&SceneLine> {
    ground(state)
        .lines
        .iter()
        .filter(|line| line.entity_id == "door-001")
        .collect()
}

#[test]
fn a_double_door_without_arcs_shows_both_leaves_opened_in_the_pen_of_its_symbol() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let _folder = project(&mut orchestrator);

    let state = create_door(
        &mut orchestrator,
        vec![
            text("doorKind", "double"),
            number("activeLeafShare", 0.6),
            text("swingSymbol.arc", "none"),
            number("swingSymbol.pen", 3.0),
        ],
    );

    let lines = lines(&state);
    let pieces: Vec<(LineKind, u32)> = lines.iter().map(|line| (line.kind, line.pen)).collect();
    // The cut jambs in the pen of the wall's contour, the two leaves in that of the symbol.
    assert_eq!(
        pieces,
        [
            (LineKind::Contour, 1),
            (LineKind::Contour, 1),
            (LineKind::Symbol, 3),
            (LineKind::Symbol, 3)
        ]
    );
    // 0.88 m between the jambs: the active leaf 0.528 m from the jamb at the start, the
    // standing leaf 0.352 m from the other one, both opened square to the wall.
    let round = |value: f64| (value * 1e6).round() / 1e6;
    let length = |line: &SceneLine| {
        let [from, to] = [line.points[0], line.points[1]];
        round((to[0] - from[0]).hypot(to[1] - from[1]))
    };
    assert_eq!(length(lines[2]), 0.528);
    assert_eq!(length(lines[3]), 0.352);
    assert_eq!(round(lines[2].points[0][0]), 1.56);
    assert_eq!(round(lines[3].points[0][0]), 2.44);
}

#[test]
fn a_dashed_arc_is_drawn_in_dashes_and_the_glass_of_a_cutout_has_the_surface_of_its_glazing() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let _folder = project(&mut orchestrator);

    let state = create_door(
        &mut orchestrator,
        vec![
            text("swingSymbol.arc", "dashed"),
            text("leaf.kind", "glazedCutout"),
            text("leaf.materialRef", "material-005"),
            text("leaf.cutout.glazing", "material-003"),
        ],
    );

    // The leaf 0.88 m wide: a quarter circle of 1.382 m in 14 dashes of at most 5 cm, each a
    // line of its own, in the pen of the wall's contour without a pen of the symbol.
    let symbols: Vec<&SceneLine> = lines(&state)
        .into_iter()
        .filter(|line| line.kind == LineKind::Symbol)
        .collect();
    assert_eq!(symbols.len(), 1 + 14, "{symbols:?}");
    assert!(symbols.iter().all(|line| line.pen == 1));
    let mesh = ground(&state)
        .meshes
        .iter()
        .find(|mesh| mesh.entity_id == "door-001")
        .expect("the door has a mesh");
    let geometry = geometry_of(&orchestrator.mesh_store(), mesh);
    let groups: Vec<(&str, Option<&str>)> = geometry
        .groups
        .iter()
        .map(|group| (group.name.as_str(), group.surface_id.as_deref()))
        .collect();
    assert_eq!(
        groups,
        [
            ("door-frame", None),
            ("leaf", Some("surface-005")),
            ("leaf-glass", Some("surface-003")),
            ("handle", None)
        ]
    );
}
