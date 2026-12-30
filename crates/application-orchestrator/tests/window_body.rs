//! The body of a window in the scene (#333) at Seam B (ADR 0001): one mesh per window with
//! its own ID, its groups `frame`, `glass` and the sills with the Surface of their Building
//! Material (the glass transparent by its Surface), and its pieces of the floor plan: the cut
//! frame and glass as contour, the parts below the cut plane as view lines, beside the area
//! of the opening that a click hits.

use application_orchestrator::{
    CadAttributeEdit, LineKind, NewWindow, OpeningAnchor, Orchestrator, ParameterSetting,
    ParameterValue, ProjectState, SceneMesh, StoreyScene, WallSide,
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

fn ground(state: &ProjectState) -> &StoreyScene {
    state
        .scenes
        .iter()
        .find(|scene| scene.storey_id == "storey-ground")
        .expect("the ground Storey has a scene")
}

/// A new project with `wall-001` from (0, 0) to (4, 0), 0.24 m thick and 2.8 m high, whose
/// Surface `surface-003` (of the Building Material `material-003`) is 80 % transparent.
fn project(orchestrator: &mut Orchestrator) -> ProjectFixture {
    let folder = ProjectFixture::empty_folder("Musterhaus");
    orchestrator.create_project(folder.path()).unwrap();
    assert_accepted(
        &orchestrator
            .change_cad_attributes(&[CadAttributeEdit::Change {
                id: "surface-003".to_string(),
                settings: vec![set("transparency", ParameterValue::Number(0.8))],
            }])
            .unwrap(),
    );
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
            .unwrap(),
    );
    folder
}

/// The standard window, 1.0 × 1.25 m, 0.9 m above the floor, centred 2 m along `wall-001`,
/// with `parameters`.
fn window(parameters: Vec<ParameterSetting>) -> NewWindow {
    NewWindow {
        host_ref: "wall-001".to_string(),
        distance: 2.0,
        anchor: OpeningAnchor::Center,
        exterior_side: WallSide::Left,
        parameters,
    }
}

/// The meshes of the ground Storey of `entity_id`.
fn meshes_of<'s>(state: &'s ProjectState, entity_id: &str) -> Vec<&'s SceneMesh> {
    ground(state)
        .meshes
        .iter()
        .filter(|mesh| mesh.entity_id == entity_id)
        .collect()
}

#[test]
fn a_window_is_one_mesh_of_its_own_with_frame_glass_and_sills_and_the_surfaces_of_their_materials()
{
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let _folder = project(&mut orchestrator);

    let result = orchestrator
        .create_window(&window(vec![
            text("frame.materialRef", "material-005"),
            text("glazing.materialRef", "material-003"),
            set("sillExterior", ParameterValue::Switch(true)),
        ]))
        .unwrap();

    assert_accepted(&result);
    let meshes = meshes_of(&result.state, "window-001");
    let [mesh] = meshes.as_slice() else {
        panic!("one mesh of the window: {meshes:?}");
    };
    let geometry = geometry_of(&orchestrator.mesh_store(), mesh);
    let groups: Vec<(&str, Option<&str>)> = geometry
        .groups
        .iter()
        .map(|group| (group.name.as_str(), group.surface_id.as_deref()))
        .collect();
    assert_eq!(
        groups,
        [
            ("frame", Some("surface-005")),
            ("glass", Some("surface-003")),
            ("sill-exterior", None)
        ]
    );
    // The glass is transparent by the Surface of its Building Material.
    let transparency = |id: &str| {
        ground(&result.state)
            .surfaces
            .iter()
            .find(|surface| surface.id == id)
            .unwrap_or_else(|| panic!("{id} in the scene"))
            .transparency
    };
    assert_eq!(transparency("surface-003"), 0.8);
    assert_eq!(transparency("surface-005"), 0.0);
    // The wall keeps its own meshes, one per layer.
    assert_eq!(meshes_of(&result.state, "wall-001").len(), 1);
}

/// The mullions or transoms `key` of a division with a row per `[position, width]` (#341).
fn bars(key: &str, bars: &[[f64; 2]]) -> ParameterSetting {
    set(
        key,
        ParameterValue::Rows(
            bars.iter()
                .map(|&[position, width]| {
                    vec![
                        set("position", ParameterValue::Number(position)),
                        set("width", ParameterValue::Number(width)),
                    ]
                })
                .collect(),
        ),
    )
}

#[test]
fn the_mullions_of_a_divided_window_are_cut_in_the_floor_plan_and_have_the_surface_of_the_frame() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let _folder = project(&mut orchestrator);

    // The standard window, its frame 0.98 m wide, with two mullions 6 cm wide into three
    // fields.
    let result = orchestrator
        .create_window(&window(vec![
            text("frame.materialRef", "material-005"),
            set("division", ParameterValue::Switch(true)),
            bars("division.mullions", &[[0.35, 0.06], [0.63, 0.06]]),
        ]))
        .unwrap();

    assert_accepted(&result);
    let scene = ground(&result.state);
    let contours = scene
        .lines
        .iter()
        .filter(|line| line.entity_id == "window-001" && line.kind == LineKind::Contour)
        .count();
    // The two jambs, the two mullions and the glass of the three fields.
    assert_eq!(contours, 7);
    let meshes = meshes_of(&result.state, "window-001");
    let geometry = geometry_of(&orchestrator.mesh_store(), meshes[0]);
    let groups: Vec<(&str, Option<&str>)> = geometry
        .groups
        .iter()
        .map(|group| (group.name.as_str(), group.surface_id.as_deref()))
        .collect();
    assert_eq!(
        groups,
        [
            ("frame", Some("surface-005")),
            ("mullion", Some("surface-005")),
            ("glass", None)
        ]
    );
}

#[test]
fn an_empty_window_without_sills_has_no_mesh() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let _folder = project(&mut orchestrator);

    let result = orchestrator
        .create_window(&window(vec![text("windowKind", "empty")]))
        .unwrap();

    assert_accepted(&result);
    assert!(meshes_of(&result.state, "window-001").is_empty());
    assert_eq!(
        ground(&result.state).openings.as_ref().map(Vec::len),
        Some(1),
        "it is in the scene as an opening"
    );
}

#[test]
fn in_the_floor_plan_the_cut_frame_and_glass_are_contour_and_the_parts_below_view_lines() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let _folder = project(&mut orchestrator);

    let result = orchestrator
        .create_window(&window(vec![set(
            "sillInterior",
            ParameterValue::Switch(true),
        )]))
        .unwrap();

    assert_accepted(&result);
    let scene = ground(&result.state);
    let lines: Vec<_> = scene
        .lines
        .iter()
        .filter(|line| line.entity_id == "window-001")
        .collect();
    let of = |kind: LineKind| lines.iter().filter(|line| line.kind == kind).count();
    // The two jambs and the glass are cut at 1.10 m; the bottom of the frame and the sill lie
    // below, the head above.
    assert_eq!(of(LineKind::Contour), 3, "{lines:?}");
    assert_eq!(of(LineKind::View), 2, "{lines:?}");
    assert!(
        lines.iter().all(|line| line.pen == 1),
        "the wall's contour pen"
    );
    // The area of the opening stays, for a click.
    assert_eq!(
        scene
            .outlines
            .iter()
            .filter(|outline| outline.entity_id == "window-001")
            .count(),
        1
    );
}
