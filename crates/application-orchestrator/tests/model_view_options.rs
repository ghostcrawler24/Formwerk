//! The Modellansichtsoptionen of the floor plan (#588), at Seam B (ADR 0001): without hatches
//! the plan has no hatched areas; with „nur Kern“ a composite wall shows only its core layers,
//! also at corners and openings, and one without a core stays full; windows and doors are drawn
//! with all their parts or simplified (#589). 3D, the walls and what a click hits stay as they
//! are. Every floor plan has its own like its Pen Set (#593); chosen, they write nothing and are
//! no Undo Step.

use application_orchestrator::{
    CadAttributeEdit, CadAttributeKind, LineKind, NewDoor, NewWall, NewWindow, OpeningAnchor,
    Orchestrator, ParameterSetting, ParameterValue, ProjectState, SceneCutPolygon, SceneLine,
    StoreyScene, ViewCombination, WallSide,
};

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, combination, orchestrator_with};

/// The supplied options „Detailliert“.
const DETAILED: &str = "model-view-options-001";
/// The supplied options „Übersicht“: no hatches, core only, windows and doors simplified.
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
    ground(&choose(orchestrator, id)).clone()
}

/// Draws the floor plan of the ground Storey with the options `id`.
fn choose(orchestrator: &mut Orchestrator, id: &str) -> ProjectState {
    let options = combination(CadAttributeKind::ModelViewOptions, id);
    orchestrator
        .change_saved_view("view-001", &[options])
        .unwrap()
}

/// The options the floor plan of the ground Storey is set to; `None` for the standard.
fn options_of(state: &ProjectState) -> Option<&str> {
    let shown = state.views[0].shown.as_ref()?;
    let named =
        |combination: &&ViewCombination| combination.kind == CadAttributeKind::ModelViewOptions;
    let options = shown.combinations.iter().find(named)?;
    Some(&options.id)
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

    let state = choose(&mut orchestrator, OVERVIEW);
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
            settings: vec![
                set("hatches", ParameterValue::Switch(true)),
                // With their frames; simplified see below (#589).
                set("window.display", text("detailed")),
                set("door.display", text("detailed")),
            ],
        }])
        .unwrap();
    let before = orchestrator.project_state().unwrap();
    let full = ground(&before).clone();
    let counted = orchestrator.component_list().unwrap();

    let state = choose(&mut orchestrator, OVERVIEW);
    let core = ground(&state).clone();

    // The window in the wall along x and the door in the one along y are drawn whole and where
    // they are, and a click hits them across the whole wall as in the full plan (#589), beyond
    // the faces of the core their wall is drawn with.
    for (opening, wall, axis) in [("window-001", "wall-001", 1), ("door-001", "wall-002", 0)] {
        let faces = span(
            core.cut_polygons
                .iter()
                .filter(|area| area.entity_id == wall)
                .flat_map(|area| &area.points),
            axis,
        );
        let hole = |scene: &StoreyScene| {
            let outlines = scene
                .outlines
                .iter()
                .filter(|outline| outline.entity_id == opening)
                .flat_map(|outline| &outline.points);
            span(outlines, axis)
        };
        let [low, high] = hole(&core);
        assert!(low < faces[0] || high > faces[1], "{opening}");
        assert_eq!([low, high], hole(&full), "{opening}");
        assert!(!lines_of(&full, opening).is_empty(), "{opening}");
        assert_eq!(lines_of(&core, opening), lines_of(&full, opening));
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

/// The lines of the component `entity_id` in `scene`.
fn lines_of<'a>(scene: &'a StoreyScene, entity_id: &str) -> Vec<&'a SceneLine> {
    scene
        .lines
        .iter()
        .filter(|line| line.entity_id == entity_id)
        .collect()
}

/// How many `lines` are of the kind `kind`.
fn count(lines: &[&SceneLine], kind: LineKind) -> usize {
    lines.iter().filter(|line| line.kind == kind).count()
}

/// A project with a composite wall along x with `window-001`, the door `door-001` with one leaf
/// and `door-002` with two.
fn project_with_openings() -> (Orchestrator, ProjectFixture, UserDataFolder) {
    let (mut orchestrator, folder, user_data) = project(&[composite([0.0, 0.0], [8.0, 0.0], 2.8)]);
    orchestrator
        .create_window(&NewWindow {
            host_ref: "wall-001".to_string(),
            distance: 1.5,
            anchor: OpeningAnchor::Center,
            exterior_side: WallSide::Left,
            parameters: Vec::new(),
        })
        .unwrap();
    for (distance, kind) in [(4.0, "single"), (6.5, "double")] {
        orchestrator
            .create_door(&NewDoor {
                host_ref: "wall-001".to_string(),
                distance,
                anchor: OpeningAnchor::Center,
                hinge_side: WallSide::Left,
                swing_side: WallSide::Left,
                parameters: vec![set("doorKind", text(kind))],
            })
            .unwrap();
    }
    (orchestrator, folder, user_data)
}

#[test]
fn windows_and_doors_are_drawn_in_detail_or_simplified_and_hit_and_snapped_to_alike() {
    let (mut orchestrator, _folder, _user_data) = project_with_openings();
    let before = orchestrator.project_state().unwrap();
    let detailed = ground(&before).clone();

    orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Change {
            id: DETAILED.to_string(),
            settings: vec![
                set("window.display", text("simplified")),
                set("door.display", text("simplified")),
            ],
        }])
        .unwrap();
    let state = orchestrator.project_state().unwrap();
    let simplified = ground(&state).clone();

    // In detail the window shows its frame and glass, a door its two jambs.
    let window = lines_of(&detailed, "window-001");
    assert!(count(&window, LineKind::Contour) >= 3, "{window:?}");
    for door in ["door-001", "door-002"] {
        assert_eq!(count(&lines_of(&detailed, door), LineKind::Contour), 2);
    }
    // Simplified the window is the outline of its opening and one line for the glass across it.
    let window = lines_of(&simplified, "window-001");
    let [outline, glass] = window.as_slice() else {
        panic!("outline and glass: {window:?}");
    };
    assert_eq!(outline.kind, LineKind::View);
    assert_eq!(outline.points.len(), 5);
    assert_eq!(glass.kind, LineKind::Contour);
    assert_eq!(glass.points.len(), 2);
    assert_eq!(span(glass.points.iter(), 0), span(outline.points.iter(), 0));
    // A door is the outline of its opening with the same leaves and arcs as in detail.
    for (door, leaves) in [("door-001", 1), ("door-002", 2)] {
        let lines = lines_of(&simplified, door);
        assert_eq!(count(&lines, LineKind::View), 1, "{door}");
        assert_eq!(count(&lines, LineKind::Contour), 0, "{door}");
        assert_eq!(count(&lines, LineKind::Symbol), 2 * leaves, "{door}");
        let symbols = |scene: &StoreyScene| -> Vec<SceneLine> {
            lines_of(scene, door)
                .into_iter()
                .filter(|line| line.kind == LineKind::Symbol)
                .cloned()
                .collect()
        };
        assert_eq!(symbols(&simplified), symbols(&detailed), "{door}");
    }
    // In the whole wall the outline runs round the area of the hole, which a click hits.
    for opening in ["window-001", "door-001", "door-002"] {
        let area = simplified
            .outlines
            .iter()
            .find(|outline| outline.entity_id == opening)
            .unwrap();
        let outline = lines_of(&simplified, opening)[0];
        for axis in [0, 1] {
            assert_eq!(
                span(outline.points.iter(), axis),
                span(area.points.iter(), axis),
                "{opening}"
            );
        }
    }
    // Clicking, snapping, the wall and 3D stay as they are.
    assert_eq!(simplified.outlines, detailed.outlines);
    assert_eq!(simplified.openings, detailed.openings);
    assert_eq!(simplified.walls, detailed.walls);
    assert_eq!(simplified.cut_polygons, detailed.cut_polygons);
    assert_eq!(
        lines_of(&simplified, "wall-001"),
        lines_of(&detailed, "wall-001")
    );
    assert_eq!(simplified.meshes, detailed.meshes);
    assert_eq!(state.all_storeys_scene, before.all_storeys_scene);
}

#[test]
fn each_kind_has_its_own_stage_and_the_overview_simplifies_both_at_the_core() {
    let (mut orchestrator, _folder, _user_data) = project_with_openings();
    orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Change {
            id: DETAILED.to_string(),
            settings: vec![set("window.display", text("simplified"))],
        }])
        .unwrap();
    let windows = ground(&orchestrator.project_state().unwrap()).clone();
    assert_eq!(lines_of(&windows, "window-001").len(), 2);
    assert_eq!(count(&lines_of(&windows, "door-001"), LineKind::Contour), 2);

    let overview = chosen(&mut orchestrator, OVERVIEW);

    let faces = across(
        &overview
            .outlines
            .iter()
            .find(|outline| outline.entity_id == "wall-001")
            .unwrap()
            .points,
    );
    for opening in ["window-001", "door-001", "door-002"] {
        let lines = lines_of(&overview, opening);
        assert_eq!(lines[0].kind, LineKind::View, "{opening}");
        assert_eq!(across(&lines[0].points), faces, "{opening}");
    }
    assert_eq!(lines_of(&overview, "window-001").len(), 2);
    assert_eq!(count(&lines_of(&overview, "door-002"), LineKind::Symbol), 4);
}

#[test]
fn a_window_in_the_insulation_stays_in_the_plan_of_the_core_with_frame_and_glass() {
    let (mut orchestrator, _folder, _user_data) =
        project(&[composite([0.0, 0.0], [4.0, 0.0], 2.8)]);
    // The insulation lies on the right of the masonry, 1 to 17 cm behind the exterior face; the
    // frame of 7 cm stands in it.
    orchestrator
        .create_window(&NewWindow {
            host_ref: "wall-001".to_string(),
            distance: 2.0,
            anchor: OpeningAnchor::Center,
            exterior_side: WallSide::Right,
            parameters: vec![
                set("insetReference", text("exterior")),
                ParameterSetting::number("insetOffset", 0.05),
            ],
        })
        .unwrap();
    let full = ground(&orchestrator.project_state().unwrap()).clone();

    let simplified = chosen(&mut orchestrator, OVERVIEW);
    orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Change {
            id: OVERVIEW.to_string(),
            settings: vec![set("window.display", text("detailed"))],
        }])
        .unwrap();
    let detailed = ground(&orchestrator.project_state().unwrap()).clone();

    let core = across(
        &detailed
            .outlines
            .iter()
            .find(|outline| outline.entity_id == "wall-001")
            .unwrap()
            .points,
    );
    // Frame and glass whole and where they are, beside the core.
    let window = lines_of(&detailed, "window-001");
    assert!(count(&window, LineKind::Contour) >= 3, "{window:?}");
    assert_eq!(window, lines_of(&full, "window-001"));
    assert!(window.iter().all(|line| across(&line.points)[1] < core[0]));
    // Simplified the opening in the core and the glass beside it.
    let window = lines_of(&simplified, "window-001");
    let [outline, glass] = window.as_slice() else {
        panic!("outline and glass: {window:?}");
    };
    assert_eq!(across(&outline.points), core);
    assert_eq!(glass.kind, LineKind::Contour);
    assert!(across(&glass.points)[1] < core[0]);
    // A click on the middle of the glass hits the window and not its wall, in both stages.
    let [from, to] = [glass.points[0], glass.points[1]];
    let click = [(from[0] + to[0]) / 2.0, (from[1] + to[1]) / 2.0];
    for scene in [&simplified, &detailed] {
        let hit: Vec<&str> = scene
            .outlines
            .iter()
            .filter(|outline| {
                [0, 1].into_iter().all(|axis| {
                    let [low, high] = span(outline.points.iter(), axis);
                    low < click[axis] && click[axis] < high
                })
            })
            .map(|outline| outline.entity_id.as_str())
            .collect();
        assert_eq!(hit, ["window-001"]);
    }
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
    assert_eq!(options_of(&before), None);
    let names: Vec<&str> = before
        .model_view_options
        .iter()
        .map(|options| options.name.as_str())
        .collect();
    assert_eq!(names, ["Detailliert", "Übersicht"]);
    let files = support::folder_contents(folder.path());

    let overview = choose(&mut orchestrator, OVERVIEW);

    assert_eq!(options_of(&overview), Some(OVERVIEW));
    assert_eq!(overview.undo_steps, before.undo_steps);
    assert_eq!(support::folder_contents(folder.path()), files);
    // It holds through a change.
    let changed = orchestrator
        .create_wall(&composite([0.0, 2.0], [4.0, 2.0], 2.8))
        .unwrap();
    assert_eq!(options_of(&changed.state), Some(OVERVIEW));
    assert_eq!(ground(&changed.state).cut_polygons, []);

    orchestrator.close_project();
    let reopened = orchestrator.open_project(folder.path()).unwrap();
    assert_eq!(options_of(&reopened), None);
    assert_eq!(ground(&reopened).cut_polygons.len(), 8);
}
