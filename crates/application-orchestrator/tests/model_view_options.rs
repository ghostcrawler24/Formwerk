//! The Modellansichtsoptionen of the floor plan (#588), at Seam B (ADR 0001): without hatches
//! the plan has no hatched areas; with „nur Kern“ a composite wall shows only its core layers,
//! also at corners and openings, and one without a core stays full. 3D and the walls stay as
//! they are. The choice holds for the session: it writes nothing and is no Undo Step.

use application_orchestrator::{
    CadAttributeEdit, LineKind, NewDoor, NewWall, NewWindow, OpeningAnchor, Orchestrator,
    ParameterSetting, ParameterValue, ProjectState, SceneCutPolygon, StoreyScene, WallSide,
};

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, orchestrator_with};

/// The supplied options „Detailliert“.
const DETAILED: &str = "model-view-options-001";
/// The supplied options „Übersicht“: no hatches, core only.
const OVERVIEW: &str = "model-view-options-002";
/// „Außenwand verputzt“ of a new project: plaster 15 mm, masonry 175 mm (core), insulation
/// 160 mm, plaster 10 mm.
const EXTERIOR_WALL: &str = "assembly-001";

fn set(key: &str, value: ParameterValue) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(value),
    }
}

fn text(text: &str) -> ParameterValue {
    ParameterValue::Text(text.to_string())
}

/// A composite wall of „Außenwand verputzt“ on the ground Storey.
fn composite(start: [f64; 2], end: [f64; 2], height: f64) -> NewWall {
    NewWall {
        base_storey: "storey-ground".to_string(),
        start,
        end,
        parameters: vec![
            ParameterSetting::number("height", height),
            set("structure", text("assembly")),
            set("assemblyRef", text(EXTERIOR_WALL)),
        ],
        connections: Default::default(),
    }
}

/// A new project with the composite walls `walls`.
fn project(walls: &[NewWall]) -> (Orchestrator, ProjectFixture, UserDataFolder) {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    for wall in walls {
        orchestrator.create_wall(wall).unwrap();
    }
    (orchestrator, folder, user_data)
}

fn ground(state: &ProjectState) -> &StoreyScene {
    state
        .scenes
        .iter()
        .find(|scene| scene.storey_id == "storey-ground")
        .unwrap()
}

/// Chooses the options `id` and returns the ground Storey's scene.
fn chosen(orchestrator: &mut Orchestrator, id: &str) -> StoreyScene {
    let state = orchestrator.choose_model_view_options(id).unwrap();
    ground(&state).clone()
}

/// The lowest and highest y of `points`, rounded to millimetres.
fn across(points: &[[f64; 2]]) -> [f64; 2] {
    let millimetres = |y: f64| (y * 1000.0).round() / 1000.0;
    let ys = points.iter().map(|point| point[1]);
    [
        millimetres(ys.clone().fold(f64::INFINITY, f64::min)),
        millimetres(ys.fold(f64::NEG_INFINITY, f64::max)),
    ]
}

/// The lowest and highest coordinate `axis` of `points`, rounded to millimetres.
fn span<'a>(points: impl Iterator<Item = &'a [f64; 2]>, axis: usize) -> [f64; 2] {
    let values: Vec<f64> = points
        .map(|point| (point[axis] * 1000.0).round() / 1000.0)
        .collect();
    [
        values.iter().copied().fold(f64::INFINITY, f64::min),
        values.iter().copied().fold(f64::NEG_INFINITY, f64::max),
    ]
}

/// The areas of `scene` of the core of „Außenwand verputzt“ (layer 1).
fn core_areas(scene: &StoreyScene) -> Vec<SceneCutPolygon> {
    scene
        .cut_polygons
        .iter()
        .filter(|area| area.layers == [1])
        .cloned()
        .collect()
}

#[test]
fn without_hatches_the_plan_has_no_hatched_areas_and_keeps_its_lines() {
    let (mut orchestrator, _folder, _user_data) =
        project(&[composite([0.0, 0.0], [4.0, 0.0], 2.8)]);
    let full = ground(&orchestrator.project_state().unwrap()).clone();
    assert_eq!(full.cut_polygons.len(), 4);
    assert!(!full.hatch_patterns.is_empty());

    orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Change {
            id: DETAILED.to_string(),
            settings: vec![set("hatches", ParameterValue::Switch(false))],
        }])
        .unwrap();
    let plain = ground(&orchestrator.project_state().unwrap()).clone();

    assert_eq!(plain.cut_polygons, []);
    assert_eq!(plain.hatch_patterns, []);
    // Clicking and the lines stay.
    assert_eq!(plain.outlines, full.outlines);
    assert_eq!(plain.lines, full.lines);
}

#[test]
fn core_only_shows_the_core_of_a_composite_wall_and_leaves_3d_and_the_wall() {
    let (mut orchestrator, _folder, _user_data) =
        project(&[composite([0.0, 0.0], [4.0, 0.0], 2.8)]);
    orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Change {
            id: OVERVIEW.to_string(),
            settings: vec![set("hatches", ParameterValue::Switch(true))],
        }])
        .unwrap();
    let before = orchestrator.project_state().unwrap();
    let full = ground(&before).clone();

    let state = orchestrator.choose_model_view_options(OVERVIEW).unwrap();
    let core = ground(&state).clone();

    assert_eq!(core.cut_polygons, core_areas(&full));
    assert_eq!(core.cut_polygons.len(), 1);
    let [low, high] = across(&core.cut_polygons[0].points);
    assert_eq!(((high - low) * 1000.0).round(), 175.0);
    assert_eq!(core.outlines.len(), 1);
    assert_eq!(across(&core.outlines[0].points), [low, high]);
    // Only contour and ends: the faces of the core are the outline of the wall.
    assert!(
        core.lines
            .iter()
            .all(|line| line.kind != LineKind::Boundary)
    );
    let ys: Vec<[f64; 2]> = core.lines.iter().map(|line| across(&line.points)).collect();
    assert!(
        ys.contains(&[low, low]) && ys.contains(&[high, high]),
        "{ys:?}"
    );
    assert!(ys.iter().all(|[from, to]| *from >= low && *to <= high));
    // 3D, the walls and what is counted stay.
    assert_eq!(core.meshes, full.meshes);
    assert_eq!(core.walls, full.walls);
    assert_eq!(state.all_storeys_scene, before.all_storeys_scene);
}

#[test]
fn core_only_holds_at_corners_and_openings() {
    let (mut orchestrator, _folder, _user_data) = project(&[
        composite([0.0, 0.0], [4.0, 0.0], 2.8),
        composite([4.0, 0.0], [4.0, 3.0], 2.8),
    ]);
    orchestrator
        .join_corners(&["wall-001".to_string(), "wall-002".to_string()])
        .unwrap();
    orchestrator
        .create_window(&NewWindow {
            host_ref: "wall-001".to_string(),
            distance: 2.0,
            anchor: OpeningAnchor::Center,
            exterior_side: WallSide::Left,
            parameters: Vec::new(),
        })
        .unwrap();
    orchestrator
        .create_door(&NewDoor {
            host_ref: "wall-002".to_string(),
            distance: 1.5,
            anchor: OpeningAnchor::Center,
            hinge_side: WallSide::Left,
            swing_side: WallSide::Left,
            parameters: Vec::new(),
        })
        .unwrap();
    orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Change {
            id: OVERVIEW.to_string(),
            settings: vec![set("hatches", ParameterValue::Switch(true))],
        }])
        .unwrap();
    let before = orchestrator.project_state().unwrap();
    let full = ground(&before).clone();
    let counted = orchestrator.component_list().unwrap();

    let state = orchestrator.choose_model_view_options(OVERVIEW).unwrap();
    let core = ground(&state).clone();

    // The window in the wall along x and the door in the one along y end at the faces of the
    // core their wall is drawn with: the hole, the frames and the sills. Only the swing symbol
    // of the door reaches into the room.
    for (opening, wall, axis) in [("window-001", "wall-001", 1), ("door-001", "wall-002", 0)] {
        let faces = span(
            core.cut_polygons
                .iter()
                .filter(|area| area.entity_id == wall)
                .flat_map(|area| &area.points),
            axis,
        );
        let drawn = |scene: &StoreyScene| {
            let lines = scene
                .lines
                .iter()
                .filter(|line| line.entity_id == opening && line.kind != LineKind::Symbol)
                .flat_map(|line| &line.points);
            let outlines = scene
                .outlines
                .iter()
                .filter(|outline| outline.entity_id == opening)
                .flat_map(|outline| &outline.points);
            [span(lines, axis), span(outlines, axis)]
        };
        for [low, high] in drawn(&core) {
            assert!(
                low >= faces[0] && high <= faces[1],
                "{opening}: {low} to {high} beyond {faces:?}"
            );
        }
        let [_, hole] = drawn(&full);
        assert!(hole[0] < faces[0] || hole[1] > faces[1], "{opening}");
    }
    // The core as the full plan cuts it: two pieces beside the window and two beside the door.
    assert_eq!(core.cut_polygons, core_areas(&full));
    assert_eq!(core.cut_polygons.len(), 4);
    for wall in ["wall-001", "wall-002"] {
        let outlines = core
            .outlines
            .iter()
            .filter(|outline| outline.entity_id == wall)
            .count();
        let areas = core
            .cut_polygons
            .iter()
            .filter(|area| area.entity_id == wall)
            .count();
        assert_eq!(outlines, areas, "{wall}");
    }
    // 3D and what is counted stay.
    assert_eq!(core.meshes, full.meshes);
    assert_eq!(state.all_storeys_scene, before.all_storeys_scene);
    assert_eq!(orchestrator.component_list().unwrap(), counted);
}

#[test]
fn a_wall_below_the_cut_plane_shows_its_core_from_above() {
    let (mut orchestrator, _folder, _user_data) =
        project(&[composite([0.0, 0.0], [4.0, 0.0], 0.9)]);

    let core = chosen(&mut orchestrator, OVERVIEW);

    let [low, high] = across(&core.outlines[0].points);
    assert_eq!(((high - low) * 1000.0).round(), 175.0);
}

#[test]
fn two_cores_apart_show_their_own_outlines_and_an_assembly_without_core_stays_full() {
    let (mut orchestrator, _folder, _user_data) =
        project(&[composite([0.0, 0.0], [4.0, 0.0], 2.8)]);
    let layers = |kinds: [&str; 3]| {
        let rows = kinds
            .iter()
            .zip(["material-001", "material-002", "material-003"])
            .map(|(kind, material)| {
                vec![
                    set("materialRef", text(material)),
                    set("thickness", ParameterValue::Number(0.1)),
                    set("kind", text(kind)),
                ]
            })
            .collect();
        CadAttributeEdit::Change {
            id: EXTERIOR_WALL.to_string(),
            settings: vec![set("layers", ParameterValue::Rows(rows))],
        }
    };

    // A cavity wall: the faces on the gap are contour of each core.
    orchestrator
        .change_cad_attributes(&[layers(["core", "other", "core"])])
        .unwrap();
    let cavity = chosen(&mut orchestrator, OVERVIEW);
    assert_eq!(cavity.outlines.len(), 2);
    let faces = cavity
        .lines
        .iter()
        .filter(|line| line.kind == LineKind::Contour)
        .count();
    assert_eq!(faces, 4);

    orchestrator
        .change_cad_attributes(&[layers(["finish", "other", "finish"])])
        .unwrap();
    let detailed = chosen(&mut orchestrator, DETAILED);
    let overview = chosen(&mut orchestrator, OVERVIEW);
    assert_eq!(overview.outlines, detailed.outlines);
    assert_eq!(overview.lines, detailed.lines);
}

#[test]
fn the_choice_writes_nothing_and_ends_when_the_project_is_opened_again() {
    let (mut orchestrator, folder, _user_data) = project(&[composite([0.0, 0.0], [4.0, 0.0], 2.8)]);
    let before = orchestrator.project_state().unwrap();
    assert_eq!(before.model_view_options_id, DETAILED);
    let names: Vec<&str> = before
        .model_view_options
        .iter()
        .map(|options| options.name.as_str())
        .collect();
    assert_eq!(names, ["Detailliert", "Übersicht"]);
    let files = support::folder_contents(folder.path());

    let overview = orchestrator.choose_model_view_options(OVERVIEW).unwrap();

    assert_eq!(overview.model_view_options_id, OVERVIEW);
    assert_eq!(overview.undo_steps, before.undo_steps);
    assert_eq!(support::folder_contents(folder.path()), files);
    // It holds through a change.
    let changed = orchestrator
        .create_wall(&composite([0.0, 2.0], [4.0, 2.0], 2.8))
        .unwrap();
    assert_eq!(changed.state.model_view_options_id, OVERVIEW);
    assert_eq!(ground(&changed.state).cut_polygons, []);

    orchestrator.close_project();
    let reopened = orchestrator.open_project(folder.path()).unwrap();
    assert_eq!(reopened.model_view_options_id, DETAILED);
    assert_eq!(ground(&reopened).cut_polygons.len(), 8);
}
