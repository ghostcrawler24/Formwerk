//! The body of a door in the neutral code of `geometry` (#335): the closed leaf and the block
//! frame as extrusions in the frame of reference of the wall, one solid with the ID of the
//! door whose faces carry the names of its parts, its box as the Project Kernel derives it
//! from the rough opening, the installation gap and position, and its lines in the floor
//! plan: the cut frame, the opened leaf and its swing arc on the swing side.

use geometry::{DisplayMesh, DoorBody, OpeningPocket, PlanLine, PlanLineKind, WallOpening};
use project_kernel::{OpeningParameters, derive_opening_parameters, load_project};
use serde_json::json;

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

mod support;
use support::PrismEngine;

/// The body of the door `door-001` in the wall `wall-001` from (0, 0) to (4, 0) on z = 0,
/// 0.24 m thick round its axis and 2.8 m high, centred 2 m along it, 0.9 m wide and 2.1 m
/// high, with its hinge on `hinge` and swinging to `swing`; a block frame 5 cm wide and 10 cm
/// deep in the middle of the wall, a leaf 4 cm thick, 1 cm of installation gap.
fn body(hinge: &str, swing: &str) -> DoorBody {
    body_with(json!({ "hingeSide": hinge, "swingSide": swing }))
}

/// The body of the door of [`body`] with its hinge on the left, swinging to the left, and the
/// parameters `more` in its record besides its rough opening and threshold height (#336).
fn body_with(more: serde_json::Value) -> DoorBody {
    DoorBody::from(&opening_with(more))
}

/// The typed opening parameters of the door of [`body_with`].
fn opening_with(more: serde_json::Value) -> OpeningParameters {
    let fixture = ProjectFixture::empty_project();
    let mut parameters = json!({
        "opening": { "centerDistanceAlongHost": 2.0, "width": 0.9, "height": 2.1 },
        "thresholdHeight": 0.0,
        "hingeSide": "left",
        "swingSide": "left"
    });
    for (key, value) in more.as_object().unwrap() {
        parameters[key] = value.clone();
    }
    fixture.write(
        "objects/wall-001/object.json",
        json!({
            "id": "wall-001", "recordSchemaVersion": 1, "type": "wall", "role": "block",
            "name": "Wand", "layerRef": "layer-001",
            "references": { "baseStorey": "storey-ground" },
            "placement": { "coordinateFrame": "project", "axis": [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]] },
            "parameters": { "height": 2.8, "thickness": 0.24 }
        })
        .to_string(),
    );
    fixture.write(
        "objects/wall-001/door-001.json",
        json!({
            "id": "door-001", "recordSchemaVersion": 1, "type": "door", "role": "subblock",
            "name": "Tür", "layerRef": "layer-001",
            "references": { "hostRef": "wall-001" },
            "placement": { "coordinateFrame": "host" },
            "parameters": parameters
        })
        .to_string(),
    );
    let snapshot = load_project(fixture.path()).unwrap();
    derive_opening_parameters(&snapshot).remove(0)
}

/// The display mesh of `body` by the engine without OpenCascade.
fn mesh(body: &DoorBody) -> DisplayMesh {
    body.display_mesh(&PrismEngine)
        .unwrap()
        .expect("the door has a body")
}

/// The box round the vertices of the triangles of the group `name` of `mesh`, as
/// `[min, max]`, rounded to 1e-6 m.
fn bounds(mesh: &DisplayMesh, name: &str) -> [[f64; 3]; 2] {
    let group = mesh
        .groups
        .iter()
        .find(|group| group.name == name)
        .unwrap_or_else(|| panic!("a group {name}"));
    let mut bounds = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
    for &index in &mesh.indices[group.start as usize..(group.start + group.count) as usize] {
        let start = index as usize * 3;
        let [low, high] = &mut bounds;
        for (axis, &value) in mesh.positions[start..start + 3].iter().enumerate() {
            low[axis] = low[axis].min(f64::from(value));
            high[axis] = high[axis].max(f64::from(value));
        }
    }
    bounds.map(|corner| corner.map(|value| (value * 1e6).round() / 1e6 + 0.0))
}

/// `point` rounded to 1e-6 m.
fn round([x, y]: [f64; 2]) -> [f64; 2] {
    [x, y].map(|value| (value * 1e6).round() / 1e6 + 0.0)
}

/// The lines of `lines` of the kind `kind`.
fn of_kind(lines: &[PlanLine], kind: PlanLineKind) -> Vec<&PlanLine> {
    lines.iter().filter(|line| line.kind == kind).collect()
}

#[test]
fn the_body_of_a_door_is_its_block_frame_and_its_closed_leaf_inside_the_rough_opening() {
    let body = body("left", "left");

    let mesh = mesh(&body);

    assert_eq!(mesh.entity_id, "door-001");
    let names: Vec<&str> = mesh
        .groups
        .iter()
        .map(|group| group.name.as_str())
        .collect();
    assert_eq!(names, ["door-frame", "leaf"]);
    // The rough opening from 1.55 to 2.45 along x and up to 2.1, less 1 cm of gap; the frame
    // 10 cm deep in the middle of the wall, without a piece at the threshold.
    assert_eq!(
        bounds(&mesh, "door-frame"),
        [[1.56, -0.05, 0.0], [2.44, 0.05, 2.09]]
    );
    // The leaf fills the frame, flush with its face on the swing side (left, +y).
    assert_eq!(
        bounds(&mesh, "leaf"),
        [[1.61, 0.01, 0.0], [2.39, 0.05, 2.04]]
    );
}

#[test]
fn the_leaf_lies_at_the_face_of_the_frame_on_the_swing_side() {
    let mesh = mesh(&body("left", "right"));

    assert_eq!(
        bounds(&mesh, "leaf"),
        [[1.61, -0.05, 0.0], [2.39, -0.01, 2.04]]
    );
}

#[test]
fn in_plan_the_cut_jambs_are_contour_and_the_opened_leaf_with_its_arc_a_symbol() {
    let body = body("left", "left");

    let lines = body.plan_lines(1.1);

    // The two jambs, cut; the head lies above the cut plane, the closed leaf is not drawn.
    let contours = of_kind(&lines, PlanLineKind::Contour);
    assert_eq!(contours.len(), 2, "{lines:?}");
    assert_eq!(
        round(contours[0].points[0]),
        [1.56, -0.05],
        "{:?}",
        contours[0]
    );
    let symbols = of_kind(&lines, PlanLineKind::Symbol);
    let [leaf, arc] = symbols.as_slice() else {
        panic!("the leaf and its arc: {lines:?}");
    };
    // The leaf opened square to the wall from its hinge at the jamb nearer the start, on the
    // face of the frame on the swing side, as long as the clear width.
    assert_eq!(
        leaf.points.iter().copied().map(round).collect::<Vec<_>>(),
        [[1.61, 0.05], [1.61, 0.83]]
    );
    // The arc from the opened leaf to the closed one round the hinge, its chords within 1 mm.
    assert_eq!(round(arc.points[0]), [1.61, 0.83]);
    assert_eq!(round(*arc.points.last().unwrap()), [2.39, 0.05]);
    for point in &arc.points {
        let radius = (point[0] - 1.61).hypot(point[1] - 0.05);
        assert!((radius - 0.78).abs() < 1e-9, "{point:?}");
    }
    let chord = (arc.points[1][0] - arc.points[0][0]).hypot(arc.points[1][1] - arc.points[0][1]);
    let sagitta = 0.78 - (0.78_f64.powi(2) - (chord / 2.0).powi(2)).sqrt();
    assert!(sagitta <= 0.001, "{sagitta}");
}

#[test]
fn the_symbol_follows_the_hinge_side_and_the_swing_side() {
    let lines = body("right", "right").plan_lines(1.1);

    let symbols = of_kind(&lines, PlanLineKind::Symbol);
    assert_eq!(
        symbols[0]
            .points
            .iter()
            .copied()
            .map(round)
            .collect::<Vec<_>>(),
        [[2.39, -0.05], [2.39, -0.83]]
    );
    assert_eq!(round(*symbols[1].points.last().unwrap()), [1.61, -0.05]);
}

/// The names of the groups of `mesh`, in their order.
fn names(mesh: &DisplayMesh) -> Vec<&str> {
    mesh.groups
        .iter()
        .map(|group| group.name.as_str())
        .collect()
}

/// The points of `line` rounded to 1e-6 m.
fn points(line: &PlanLine) -> Vec<[f64; 2]> {
    line.points.iter().copied().map(round).collect()
}

#[test]
fn the_leaf_stands_its_undercut_above_the_threshold_and_has_a_handle_on_either_face() {
    // #336: 2 cm of undercut; the handle at the jamb away from the hinge, 1.05 m above the
    // threshold, 12 cm long from 4 cm off the edge of the leaf, 5 cm off either face.
    let mesh = mesh(&body_with(json!({ "undercut": 0.02, "handle": true })));

    assert_eq!(names(&mesh), ["door-frame", "leaf", "handle"]);
    assert_eq!(
        bounds(&mesh, "leaf"),
        [[1.61, 0.01, 0.02], [2.39, 0.05, 2.04]]
    );
    assert_eq!(
        bounds(&mesh, "handle"),
        [[2.23, -0.04, 1.04], [2.35, 0.1, 1.06]]
    );
}

#[test]
fn a_leaf_of_glass_is_one_part_of_glass_and_a_glazed_cutout_holds_its_own() {
    let all_glass = mesh(&body_with(json!({ "leaf": { "kind": "allGlass" } })));
    assert_eq!(names(&all_glass), ["door-frame", "leaf-glass"]);
    assert_eq!(
        bounds(&all_glass, "leaf-glass"),
        [[1.61, 0.01, 0.0], [2.39, 0.05, 2.04]]
    );

    // The cutout 0.2 m from the hinge edge and 1 m above the bottom of the leaf, 0.4 × 0.8 m;
    // its glass 1 cm thick in the middle of the leaf.
    let glazed = mesh(&body_with(json!({ "leaf": { "kind": "glazedCutout" } })));
    assert_eq!(names(&glazed), ["door-frame", "leaf", "leaf-glass"]);
    assert_eq!(
        bounds(&glazed, "leaf-glass"),
        [[1.81, 0.025, 1.0], [2.21, 0.035, 1.8]]
    );
    // With the hinge at the other jamb the cutout lies from there.
    let mirrored = mesh(&body_with(
        json!({ "hingeSide": "right", "leaf": { "kind": "glazedCutout" } }),
    ));
    assert_eq!(
        bounds(&mirrored, "leaf-glass"),
        [[1.79, 0.025, 1.0], [2.19, 0.035, 1.8]]
    );
}

#[test]
fn a_wraparound_frame_reaches_from_face_to_face_of_the_wall() {
    let mesh = mesh(&body_with(
        json!({ "doorFrame": { "kind": "wraparound", "depth": 0.1 } }),
    ));

    assert_eq!(
        bounds(&mesh, "door-frame"),
        [[1.56, -0.12, 0.0], [2.44, 0.12, 2.09]]
    );
    assert_eq!(
        bounds(&mesh, "leaf"),
        [[1.61, 0.08, 0.0], [2.39, 0.12, 2.04]]
    );
}

#[test]
fn a_double_door_opens_its_active_leaf_at_the_hinge_side_and_its_standing_leaf_at_the_other() {
    // 0.78 m between the jambs: the active leaf 0.468 m, the standing leaf 0.312 m.
    let body = body_with(json!({ "doorKind": "double", "activeLeafShare": 0.6 }));

    let lines = body.plan_lines(1.1);

    let symbols = of_kind(&lines, PlanLineKind::Symbol);
    let [active, active_arc, standing, standing_arc] = symbols.as_slice() else {
        panic!("two leaves and their arcs: {symbols:?}");
    };
    assert_eq!(points(active), [[1.61, 0.05], [1.61, 0.518]]);
    assert_eq!(round(*active_arc.points.last().unwrap()), [2.078, 0.05]);
    assert_eq!(points(standing), [[2.39, 0.05], [2.39, 0.362]]);
    assert_eq!(round(standing_arc.points[0]), [2.39, 0.362]);
    assert_eq!(round(*standing_arc.points.last().unwrap()), [2.078, 0.05]);
}

#[test]
fn the_swing_symbol_opens_by_its_angle_with_a_dashed_arc_or_none() {
    let none = body_with(json!({ "swingSymbol": { "angle": 30.0, "arc": "none" } }));

    let lines = none.plan_lines(1.1);

    let [leaf] = of_kind(&lines, PlanLineKind::Symbol)[..] else {
        panic!("only the leaf: {lines:?}");
    };
    // 0.78 long at 30° from the closed leaf, towards the swing side.
    assert_eq!(points(leaf), [[1.61, 0.05], [2.2855, 0.44]]);

    let dashed = body_with(json!({ "swingSymbol": { "arc": "dashed" } })).plan_lines(1.1);
    let symbols = of_kind(&dashed, PlanLineKind::Symbol);
    let dashes = &symbols[1..];
    // The quarter circle of 0.78 m radius, 1.225 m long, in dashes of 5 cm with 5 cm between
    // them from the opened leaf: 13 dashes, the last one 2.5 cm.
    assert_eq!(dashes.len(), 13, "{symbols:?}");
    assert_eq!(round(dashes[0].points[0]), [1.61, 0.83]);
    for dash in dashes {
        let length: f64 = dash
            .points
            .windows(2)
            .map(|pair| (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]))
            .sum();
        assert!(length <= 0.05 + 1e-9, "{dash:?}");
        for point in &dash.points {
            let radius = (point[0] - 1.61).hypot(point[1] - 0.05);
            assert!((radius - 0.78).abs() < 1e-9, "{point:?}");
        }
    }
}

#[test]
fn a_panelled_leaf_leaves_the_floor_plan_as_it_is() {
    // #444: the panels are recesses in either face of the closed leaf, which the plan does not
    // draw.
    let plain = body_with(json!({}));
    let panelled = body_with(json!({
        "leaf": {
            "kind": "panelled",
            "panels": { "rows": 3, "columns": 2, "stileWidth": 0.1, "depth": 0.01 }
        }
    }));

    for cut_z in [0.5, 1.1] {
        assert_eq!(panelled.plan_lines(cut_z), plain.plan_lines(cut_z));
    }
    assert_eq!(names(&mesh(&panelled)), ["door-frame", "leaf"]);
}

/// The body of a sliding door (#442) of [`body_with`], running to `slide_to` in front of the
/// face of the wall on `swing`, with `more` besides.
fn sliding(slide_to: &str, swing: &str, more: serde_json::Value) -> DoorBody {
    let mut parameters = json!({
        "doorKind": "sliding", "slideTo": slide_to, "swingSide": swing
    });
    for (key, value) in more.as_object().unwrap() {
        parameters[key] = value.clone();
    }
    body_with(parameters)
}

#[test]
fn a_sliding_door_is_one_leaf_without_a_frame_in_front_of_the_face_of_the_wall() {
    // The wall is 0.24 m thick round its axis: its faces lie at y = 0.12 and y = -0.12. The leaf
    // 4 cm thick stands 6 cm from the face on the swing side, as wide as the opening 0.9 m and
    // 5 cm of overlap on either side, from the floor to the top of the opening.
    let left = mesh(&sliding("left", "left", json!({})));
    let right = mesh(&sliding("left", "right", json!({})));

    assert_eq!(names(&left), ["leaf"]);
    assert_eq!(bounds(&left, "leaf"), [[1.5, 0.18, 0.0], [2.5, 0.22, 2.1]]);
    assert_eq!(
        bounds(&right, "leaf"),
        [[1.5, -0.22, 0.0], [2.5, -0.18, 2.1]]
    );
}

#[test]
fn the_leaf_of_a_sliding_door_has_the_kinds_of_a_hinged_one_and_its_handle_where_it_runs_to() {
    let to_left = mesh(&sliding(
        "left",
        "left",
        json!({ "leaf": { "kind": "glazedCutout" }, "handle": true, "undercut": 0.02 }),
    ));
    let to_right = mesh(&sliding(
        "right",
        "left",
        json!({ "leaf": { "kind": "glazedCutout" }, "handle": true }),
    ));

    assert_eq!(names(&to_left), ["leaf", "leaf-glass", "handle"]);
    // The cutout 0.2 m from the edge away from the way the leaf runs, 0.4 m wide.
    assert_eq!(bounds(&to_left, "leaf-glass")[0][0..2], [1.9, 0.195]);
    assert_eq!(bounds(&to_right, "leaf-glass")[0][0..2], [1.7, 0.195]);
    // The handle 4 cm from the edge it runs to, 12 cm long, standing off either face.
    assert_eq!(
        bounds(&to_left, "handle"),
        [[1.54, 0.13, 1.04], [1.66, 0.27, 1.06]]
    );
    assert_eq!(bounds(&to_right, "handle")[0][0], 2.34);
    assert_eq!(bounds(&to_left, "leaf")[0][2], 0.02);
    let glass = mesh(&sliding(
        "left",
        "left",
        json!({ "leaf": { "kind": "allGlass" } }),
    ));
    assert_eq!(names(&glass), ["leaf-glass"]);
}

#[test]
fn in_plan_a_sliding_door_shows_its_closed_leaf_cut_and_where_it_runs_to_dashed_with_an_arrow() {
    let body = sliding("left", "left", json!({}));

    let lines = body.plan_lines(1.1);

    let contours = of_kind(&lines, PlanLineKind::Contour);
    let [leaf] = contours.as_slice() else {
        panic!("the cut leaf alone: {lines:?}");
    };
    assert_eq!(
        points(leaf),
        [
            [1.5, 0.18],
            [2.5, 0.18],
            [2.5, 0.22],
            [1.5, 0.22],
            [1.5, 0.18]
        ]
    );
    assert!(of_kind(&lines, PlanLineKind::View).is_empty());
    // The leaf runs the opening's width and the overlap, 0.95 m, to the start of the axis: its
    // dashes lie from 0.55 to 1.55 m, the arrow from the middle of the leaf to its middle there.
    let symbols = of_kind(&lines, PlanLineKind::Symbol);
    let [dashes @ .., shaft, head] = symbols.as_slice() else {
        panic!("dashes and an arrow: {lines:?}");
    };
    assert!(dashes.len() > 10, "{}", dashes.len());
    let xs: Vec<f64> = dashes
        .iter()
        .flat_map(|dash| points(dash))
        .map(|[x, _]| x)
        .collect();
    assert_eq!(xs.iter().copied().fold(f64::INFINITY, f64::min), 0.55);
    assert_eq!(xs.iter().copied().fold(f64::NEG_INFINITY, f64::max), 1.55);
    assert!(dashes.iter().all(|dash| dash.points.len() == 2));
    assert_eq!(points(shaft), [[2.0, 0.2], [1.05, 0.2]]);
    assert_eq!(points(head), [[1.17, 0.25], [1.05, 0.2], [1.17, 0.15]]);
}

#[test]
fn the_plan_of_a_sliding_door_follows_the_direction_and_shows_its_leaf_seen_below_the_plane() {
    let body = sliding("right", "right", json!({}));

    let seen = body.plan_lines(2.5);
    let cut = body.plan_lines(1.1);

    // Above the top of the leaf only a view line is left, and no symbol: the plane lies above
    // the opening.
    assert_eq!(of_kind(&seen, PlanLineKind::View).len(), 1);
    assert!(of_kind(&seen, PlanLineKind::Symbol).is_empty());
    let symbols = of_kind(&cut, PlanLineKind::Symbol);
    let shaft = symbols[symbols.len() - 2];
    assert_eq!(points(shaft), [[2.0, -0.2], [2.95, -0.2]]);
    // The leaf open lies from 2.45 to 3.45 m.
    let xs: Vec<f64> = symbols[..symbols.len() - 2]
        .iter()
        .flat_map(|line| points(line))
        .map(|[x, _]| x)
        .collect();
    assert_eq!(xs.iter().copied().fold(f64::INFINITY, f64::min), 2.45);
    assert_eq!(xs.iter().copied().fold(f64::NEG_INFINITY, f64::max), 3.45);
}

#[test]
fn a_hinged_door_has_no_sliding_leaf() {
    let body = body("left", "left");

    assert_eq!(body.sliding, None);
}

/// The body of a pocket door (#443) of [`sliding`], running to `slide_to` into its wall, with
/// `more` besides; the door centred `center` along the wall.
fn pocket(slide_to: &str, center: f64) -> DoorBody {
    sliding(
        slide_to,
        "left",
        json!({
            "slidingKind": "pocket",
            "opening": { "centerDistanceAlongHost": center, "width": 0.9, "height": 2.1 }
        }),
    )
}

#[test]
fn the_leaf_of_a_pocket_door_closes_at_the_far_edge_in_the_middle_of_the_wall() {
    // The leaf 4 cm thick in the middle of the wall, from the edge of the opening at 1.55 m
    // 0.95 m long, 5 cm into the pocket; the handle near the edge away from the pocket.
    let to_end = mesh(&body_pocket_with_handle("right"));
    let to_start = mesh(&pocket("left", 2.0));

    assert_eq!(
        bounds(&to_end, "leaf"),
        [[1.55, -0.02, 0.0], [2.5, 0.02, 2.1]]
    );
    assert_eq!(
        bounds(&to_end, "handle"),
        [[1.59, -0.07, 1.04], [1.71, 0.07, 1.06]]
    );
    assert_eq!(
        bounds(&to_start, "leaf"),
        [[1.5, -0.02, 0.0], [2.45, 0.02, 2.1]]
    );
}

/// The body of a pocket door of [`sliding`] centred 2 m along the wall, with a handle.
fn body_pocket_with_handle(slide_to: &str) -> DoorBody {
    sliding(
        slide_to,
        "left",
        json!({ "slidingKind": "pocket", "handle": true }),
    )
}

#[test]
fn in_plan_a_pocket_door_shows_its_leaf_cut_the_lines_of_its_pocket_and_an_arrow_into_it() {
    let lines = pocket("right", 2.0).plan_lines(1.1);

    // The leaf, then the two faces of the pocket from the opening at 2.45 m to its end at
    // 3.4 m, 6 cm apart (the leaf and 1 cm on either side), and its end.
    let contours = of_kind(&lines, PlanLineKind::Contour);
    let contours: Vec<Vec<[f64; 2]>> = contours.iter().map(|line| points(line)).collect();
    assert_eq!(
        contours,
        [
            vec![
                [1.55, -0.02],
                [2.5, -0.02],
                [2.5, 0.02],
                [1.55, 0.02],
                [1.55, -0.02]
            ],
            vec![[2.45, -0.03], [3.4, -0.03]],
            vec![[2.45, 0.03], [3.4, 0.03]],
            vec![[3.4, -0.03], [3.4, 0.03]],
        ]
    );
    // No dashed end position, which the pocket shows; the arrow runs the width of the opening.
    let symbols = of_kind(&lines, PlanLineKind::Symbol);
    let [shaft, head] = symbols.as_slice() else {
        panic!("only an arrow: {lines:?}");
    };
    assert_eq!(points(shaft), [[2.025, 0.0], [2.925, 0.0]]);
    assert_eq!(points(head)[1], [2.925, 0.0]);
}

#[test]
fn the_lines_of_a_pocket_beyond_the_wall_end_at_the_end_of_the_wall() {
    // The pocket from 3.45 to 4.4 m, the wall ends at 4 m: open there, without a line across.
    let lines = pocket("right", 3.0).plan_lines(1.1);

    let contours = of_kind(&lines, PlanLineKind::Contour);
    let pocket: Vec<Vec<[f64; 2]>> = contours[1..].iter().map(|line| points(line)).collect();
    assert_eq!(
        pocket,
        [
            vec![[3.45, -0.03], [4.0, -0.03]],
            vec![[3.45, 0.03], [4.0, 0.03]]
        ]
    );
}

#[test]
fn the_hole_of_a_pocket_door_and_its_leaf_carry_its_pocket() {
    let opening = opening_with(json!({
        "doorKind": "sliding", "slidingKind": "pocket", "slideTo": "right"
    }));
    let pocket = Some(OpeningPocket {
        along: [0.9, 1.85],
        along_in_wall: Some([0.9, 1.85]),
        across: [-0.03, 0.03],
    });

    assert_eq!(WallOpening::from(&opening).pocket, pocket);
    let sliding = DoorBody::from(&opening).sliding.unwrap();
    assert_eq!(sliding.pocket, pocket);
    assert_eq!(sliding.travel, 0.9);
    // A sliding door in front of the wall has none.
    let surface = opening_with(json!({ "doorKind": "sliding" }));
    assert_eq!(WallOpening::from(&surface).pocket, None);
}
