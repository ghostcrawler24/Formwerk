//! The simplified floor plan of windows and doors (#589) in the neutral code of `geometry`: the
//! outline of the opening as its wall is cut round it, with one line for the glass of a window
//! and the opened leaves of a door, without frame, division and sills; round the corner for a
//! corner window, and across the core of the wall only together with „nur Kern“ (#588). What
//! stands in the opening, frame, glass and leaf, is drawn whole and where it is in both stages,
//! also beside the core.

use geometry::{
    DoorBody, LayerKind, OpeningInWall, PlanCut, PlanLine, PlanLineKind, WallBody, WallOpening,
    WindowBody,
};
use project_kernel::{DerivedModel, load_project};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// The height of the cut plane.
const PLANE: f64 = 1.1;

/// A wall on z = 0, 0.24 m thick round its axis and 2.8 m high, with an arc for an `arc_angle`
/// other than 0 and connected at its end to the start of the walls `connected`.
fn wall(id: &str, axis: [[f64; 2]; 2], arc_angle: f64, connected: &[&str]) -> Value {
    let ends: Vec<Value> = connected
        .iter()
        .map(|partner| json!({ "wallRef": partner, "end": "start" }))
        .collect();
    json!({
        "id": id, "recordSchemaVersion": 1, "type": "wall", "role": "block",
        "name": "Wand", "layerRef": "layer-001",
        "references": { "baseStorey": "storey-ground", "connections": { "end": ends } },
        "placement": {
            "coordinateFrame": "project",
            "axis": axis.map(|[x, y]| [x, y, 0.0]),
            "arcAngle": arc_angle
        },
        "parameters": { "height": 2.8, "thickness": 0.24 }
    })
}

/// The project with `walls` and in `wall-001` the opening `parameters` of the type `kind`.
fn derived(walls: &[Value], kind: &str, parameters: Value) -> DerivedModel {
    let fixture = ProjectFixture::empty_project();
    for wall in walls {
        let id = wall["id"].as_str().unwrap();
        fixture.write(&format!("objects/{id}/object.json"), wall.to_string());
    }
    fixture.write(
        &format!("objects/wall-001/{kind}-001.json"),
        json!({
            "id": format!("{kind}-001"), "recordSchemaVersion": 1, "type": kind,
            "role": "subblock", "name": "Öffnung", "layerRef": "layer-001",
            "references": { "hostRef": "wall-001" },
            "placement": { "coordinateFrame": "host" },
            "parameters": parameters
        })
        .to_string(),
    );
    DerivedModel::of(&load_project(fixture.path()).unwrap())
}

/// The straight wall `wall-001` from (0, 0) to (4, 0).
fn straight() -> Value {
    wall("wall-001", [[0.0, 0.0], [4.0, 0.0]], 0.0, &[])
}

/// A window from 1.4 to 2.6 m along `wall`, from 0.8 to 2.2 m up, the exterior on the left,
/// with its hole and its wall, as they are drawn; `more` are further parameters.
fn window_in(wall: Value, center: f64, more: Value) -> (WindowBody, WallOpening, WallBody) {
    let mut parameters = json!({
        "opening": { "centerDistanceAlongHost": center, "width": 1.2, "height": 1.4 },
        "sillHeight": 0.8,
        "exteriorSide": "left"
    });
    for (key, value) in more.as_object().unwrap() {
        parameters[key] = value.clone();
    }
    let derived = derived(&[wall], "window", parameters);
    let opening = &derived.openings()[0];
    (
        WindowBody::from(opening),
        WallOpening::from(opening),
        WallBody::from(derived.wall("wall-001").unwrap()),
    )
}

fn window(more: Value) -> (WindowBody, WallOpening, WallBody) {
    window_in(straight(), 2.0, more)
}

/// A door from 1.55 to 2.45 m along the straight wall, 2.1 m high, with its hole and its wall.
fn door(more: Value) -> (DoorBody, WallOpening, WallBody) {
    let mut parameters = json!({
        "opening": { "centerDistanceAlongHost": 2.0, "width": 0.9, "height": 2.1 },
        "thresholdHeight": 0.0,
        "hingeSide": "left",
        "swingSide": "left"
    });
    for (key, value) in more.as_object().unwrap() {
        parameters[key] = value.clone();
    }
    let derived = derived(&[straight()], "door", parameters);
    let opening = &derived.openings()[0];
    (
        DoorBody::from(opening),
        WallOpening::from(opening),
        WallBody::from(derived.wall("wall-001").unwrap()),
    )
}

/// The layers `[0.04, 0.16, 0.04]` of a plastered wall: its core between two finishes.
fn plastered(wall: &mut WallBody) {
    wall.layer_thicknesses = vec![0.04, 0.16, 0.04];
    wall.layer_kinds = vec![LayerKind::Finish, LayerKind::Core, LayerKind::Finish];
    wall.layer_materials = Vec::new();
    wall.layer_priorities = Vec::new();
}

fn rounded(line: &PlanLine) -> Vec<[f64; 2]> {
    line.points
        .iter()
        .map(|point| point.map(|value| (value * 1e6).round() / 1e6 + 0.0))
        .collect()
}

/// The kinds and rounded points of `lines`.
fn drawn(lines: &[PlanLine]) -> Vec<(PlanLineKind, Vec<[f64; 2]>)> {
    lines
        .iter()
        .map(|line| (line.kind, rounded(line)))
        .collect()
}

/// The closed rectangle from `x` to `x` and `y` to `y`, as an outline runs.
fn rectangle([x0, x1]: [f64; 2], [y0, y1]: [f64; 2]) -> Vec<[f64; 2]> {
    vec![[x0, y0], [x0, y1], [x1, y1], [x1, y0], [x0, y0]]
}

fn in_wall<'a>(opening: &'a WallOpening, wall: &'a WallBody) -> OpeningInWall<'a> {
    OpeningInWall { opening, wall }
}

/// Asserts that every corner of the first of `lines`, the outline of the opening, is one of the
/// areas the plan cuts of `wall` round it.
fn assert_on_the_cut(lines: &[PlanLine], wall: &WallBody) {
    let PlanCut::Cut(areas) = wall.plan_cut(PLANE).unwrap() else {
        panic!("the plane cuts the wall");
    };
    let corners: Vec<[f64; 2]> = areas.into_iter().flat_map(|area| area.polygon).collect();
    for point in &lines[0].points {
        assert!(
            corners
                .iter()
                .any(|corner| (corner[0] - point[0]).hypot(corner[1] - point[1]) < 1e-6),
            "{point:?} on {corners:?}"
        );
    }
}

#[test]
fn a_simplified_window_is_the_outline_of_its_opening_with_one_line_for_the_glass() {
    let (body, opening, wall) = window(json!({ "sillExterior": {}, "sillInterior": {} }));
    let simplified =
        |cut_z: f64| body.simplified_plan_lines(in_wall(&opening, &wall), None, cut_z, false);
    let outline = rectangle([1.4, 2.6], [-0.12, 0.12]);
    let glass = vec![[1.4, 0.0], [2.6, 0.0]];

    // Neither frame nor sills.
    assert_eq!(
        drawn(&simplified(PLANE)),
        [
            (PlanLineKind::View, outline.clone()),
            (PlanLineKind::Contour, glass.clone())
        ]
    );
    // Below the plane it is seen from above, above the plane it does not appear.
    assert_eq!(
        drawn(&simplified(2.5)),
        [(PlanLineKind::View, outline), (PlanLineKind::View, glass)]
    );
    assert_eq!(simplified(0.5), []);
}

#[test]
fn an_empty_window_is_the_outline_of_its_opening_only() {
    let (body, opening, wall) = window(json!({ "windowKind": "empty" }));

    let lines = body.simplified_plan_lines(in_wall(&opening, &wall), None, PLANE, false);

    assert_eq!(
        drawn(&lines),
        [(PlanLineKind::View, rectangle([1.4, 2.6], [-0.12, 0.12]))]
    );
}

#[test]
fn a_simplified_door_is_the_outline_of_its_opening_with_each_leaf_and_its_arc() {
    for (kind, leaves) in [("single", 1), ("double", 2)] {
        let (body, opening, wall) = door(json!({ "doorKind": kind }));

        let lines = body.simplified_plan_lines(in_wall(&opening, &wall), PLANE, false);

        assert_eq!(
            (lines[0].kind, rounded(&lines[0])),
            (PlanLineKind::View, rectangle([1.55, 2.45], [-0.12, 0.12])),
            "{kind}"
        );
        // The symbols as in detail, no frame.
        let symbols: Vec<PlanLine> = body
            .plan_lines(PLANE)
            .into_iter()
            .filter(|line| line.kind == PlanLineKind::Symbol)
            .collect();
        assert_eq!(symbols.len(), 2 * leaves, "{kind}");
        assert_eq!(lines[1..], symbols, "{kind}");
        // Below the plane only the opening is seen.
        assert_eq!(
            body.simplified_plan_lines(in_wall(&opening, &wall), 2.5, false)
                .len(),
            1
        );
    }
}

#[test]
fn with_the_core_only_the_opening_ends_at_the_faces_of_the_core() {
    let (body, opening, mut wall) = window(json!({}));
    plastered(&mut wall);
    let lines = body.simplified_plan_lines(in_wall(&opening, &wall), None, PLANE, true);
    assert_eq!(
        drawn(&lines),
        [
            (PlanLineKind::View, rectangle([1.4, 2.6], [-0.08, 0.08])),
            (PlanLineKind::Contour, vec![[1.4, 0.0], [2.6, 0.0]])
        ]
    );

    let (body, opening, mut wall) = door(json!({}));
    plastered(&mut wall);
    let core = body.simplified_plan_lines(in_wall(&opening, &wall), PLANE, true);
    let whole = body.simplified_plan_lines(in_wall(&opening, &wall), PLANE, false);
    assert_eq!(rounded(&core[0]), rectangle([1.55, 2.45], [-0.08, 0.08]));
    // Leaf and arc stay whole.
    assert_eq!(core[1..], whole[1..]);
}

/// The layers `[0.16, 0.08]` of an insulated wall: the insulation on its left face, which is the
/// exterior one, before its core.
fn insulated(wall: &mut WallBody) {
    wall.layer_thicknesses = vec![0.16, 0.08];
    wall.layer_kinds = vec![LayerKind::Other, LayerKind::Core];
    wall.layer_materials = Vec::new();
    wall.layer_priorities = Vec::new();
}

#[test]
fn with_the_core_only_a_window_in_the_insulation_keeps_its_frame_and_glass() {
    // The frame from 0.08 to 0.01, the core from -0.04 on.
    let (body, opening, mut wall) = window(json!({
        "insetReference": "exterior", "insetOffset": 0.04,
        "sillExterior": {}, "sillInterior": {}
    }));
    insulated(&mut wall);
    let cut_off = wall.plan_faces_cut_off(true);
    assert_eq!(cut_off[0], None);
    let without_sills = WindowBody {
        sills: [None, None],
        ..body.clone()
    };

    let detailed = body.plan_lines_between(PLANE, cut_off, [None; 2]);

    // Jambs, bottom of the frame and glass, as without „nur Kern“.
    let whole = without_sills.plan_lines(PLANE);
    assert!(whole.len() >= 4, "{whole:?}");
    for line in &whole {
        assert!(detailed.contains(line), "{line:?} in {detailed:?}");
        assert!(line.points.iter().all(|point| point[1] > -0.04));
    }
    // Of the sills, which lie on the wall, only what lies on the core.
    let sills: Vec<&PlanLine> = detailed
        .iter()
        .filter(|line| !whole.contains(line))
        .collect();
    let [sill] = sills.as_slice() else {
        panic!("the sill inside: {sills:?}");
    };
    assert_eq!(sill.kind, PlanLineKind::View);
    assert!(rounded(sill).iter().all(|point| point[1] <= -0.04));

    let simplified = body.simplified_plan_lines(in_wall(&opening, &wall), None, PLANE, true);
    assert_eq!(
        drawn(&simplified),
        [
            (PlanLineKind::View, rectangle([1.4, 2.6], [-0.12, -0.04])),
            (PlanLineKind::Contour, vec![[1.4, 0.045], [2.6, 0.045]])
        ]
    );
}

#[test]
fn with_the_core_only_a_door_in_the_insulation_keeps_its_frame_and_leaf() {
    let (body, opening, mut wall) = door(json!({
        "insetReference": "exterior", "insetOffset": 0.02
    }));
    insulated(&mut wall);

    let whole = body.plan_lines(PLANE);
    assert_eq!(
        body.plan_lines_between(PLANE, wall.plan_faces_cut_off(true)),
        whole
    );
    // The two jambs, then leaf and arc.
    assert_eq!(
        body.simplified_plan_lines(in_wall(&opening, &wall), PLANE, true)[1..],
        whole[2..]
    );
}

#[test]
fn a_sliding_door_keeps_its_leaf_and_where_it_runs_to() {
    for sliding_kind in ["surface", "pocket"] {
        let (body, opening, mut wall) =
            door(json!({ "doorKind": "sliding", "slidingKind": sliding_kind }));
        plastered(&mut wall);

        let whole = body.simplified_plan_lines(in_wall(&opening, &wall), PLANE, false);
        assert_eq!(whole[1..], body.plan_lines(PLANE), "{sliding_kind}");

        // The leaf does not end at the core of the wall, alike in both stages.
        let core = body.simplified_plan_lines(in_wall(&opening, &wall), PLANE, true);
        assert_eq!(core[1].kind, PlanLineKind::Contour, "{sliding_kind}");
        assert_eq!(core[1], whole[1], "{sliding_kind}");
        assert_eq!(
            core[1..],
            body.plan_lines_between(PLANE, wall.plan_faces_cut_off(true)),
            "{sliding_kind}"
        );
        if sliding_kind == "surface" {
            assert_eq!(core[1..], whole[1..]);
        }
    }
}

#[test]
fn the_outline_follows_a_splayed_reveal_its_rebate_and_a_wrapped_layer() {
    // Splayed by 45° inside, from the middle of the frame; a rebate of 2 cm in the outer layer.
    let (body, mut opening, mut wall) = window(json!({}));
    plastered(&mut wall);
    opening.reveal.interior_angle = 45.0;
    opening.reveal.rebate_depth = 0.02;
    wall.openings = vec![opening.clone()];
    let lines = body.simplified_plan_lines(in_wall(&opening, &wall), None, PLANE, false);
    assert_eq!(
        rounded(&lines[0]),
        [
            [1.28, -0.12],
            [1.4, 0.0],
            [1.4, 0.08],
            [1.42, 0.08],
            [1.42, 0.12],
            [2.58, 0.12],
            [2.58, 0.08],
            [2.6, 0.08],
            [2.6, 0.0],
            [2.72, -0.12],
            [1.28, -0.12]
        ]
    );
    // The glass where the opening is narrowest.
    assert_eq!(rounded(&lines[1]), [[1.4, 0.0], [2.6, 0.0]]);
    assert_on_the_cut(&lines, &wall);

    // The outer plaster wrapped round into the reveal up to the frame, 3.5 cm off the middle.
    let (body, mut opening, mut wall) = window(json!({}));
    plastered(&mut wall);
    opening.reveal.wrap_layer = Some(0);
    wall.openings = vec![opening.clone()];
    let lines = body.simplified_plan_lines(in_wall(&opening, &wall), None, PLANE, false);
    assert_eq!(
        rounded(&lines[0]),
        [
            [1.4, -0.12],
            [1.4, 0.035],
            [1.44, 0.035],
            [1.44, 0.12],
            [2.56, 0.12],
            [2.56, 0.035],
            [2.6, 0.035],
            [2.6, -0.12],
            [1.4, -0.12]
        ]
    );
    assert_on_the_cut(&lines, &wall);
}

#[test]
fn a_round_window_is_as_wide_as_its_outline_at_the_plane() {
    // A circle of 1.2 m round 1.4 m above the floor.
    let (body, opening, wall) = window(json!({ "shape": "round", "opening": {
        "centerDistanceAlongHost": 2.0, "width": 1.2, "height": 1.2
    } }));
    let half = |cut_z: f64| {
        let half = (0.36 - (cut_z - 1.4_f64).powi(2)).sqrt();
        ((half * 1e6).round()) / 1e6
    };
    let round = |value: f64| (value * 1e6).round() / 1e6;

    let lines = body.simplified_plan_lines(in_wall(&opening, &wall), None, PLANE, false);

    let [from, to] = [2.0 - half(PLANE), 2.0 + half(PLANE)].map(round);
    assert_eq!(
        drawn(&lines),
        [
            (PlanLineKind::View, rectangle([from, to], [-0.12, 0.12])),
            (PlanLineKind::Contour, vec![[from, 0.0], [to, 0.0]])
        ]
    );
    // Below the plane it is seen as wide as it is.
    let below = body.simplified_plan_lines(in_wall(&opening, &wall), None, 2.5, false);
    assert_eq!(rounded(&below[0]), rectangle([1.4, 2.6], [-0.12, 0.12]));
}

#[test]
fn in_an_arc_wall_the_outline_ends_on_the_faces_of_the_wall() {
    // A half circle of radius 2 round (2, 0), the window in its middle.
    let arc = wall("wall-001", [[4.0, 0.0], [0.0, 0.0]], -180.0, &[]);
    let (body, opening, wall) = window_in(arc, std::f64::consts::PI, json!({}));

    let lines = body.simplified_plan_lines(in_wall(&opening, &wall), None, PLANE, false);

    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].points.len(), 5);
    assert_on_the_cut(&lines, &wall);
    for point in &lines[0].points {
        let radius = (point[0] - 2.0).hypot(point[1]);
        assert!(((radius - 2.0).abs() - 0.12).abs() < 1e-6, "{radius}");
    }
}

#[test]
fn a_corner_window_is_one_outline_round_the_corner_whose_glass_meets_on_the_mitre() {
    let walls = [
        wall("wall-001", [[0.0, 0.0], [4.0, 0.0]], 0.0, &["wall-002"]),
        wall("wall-002", [[4.0, 0.0], [4.0, 3.0]], 0.0, &[]),
    ];
    let derived = derived(
        &walls,
        "window",
        json!({
            "opening": { "centerDistanceAlongHost": 3.5, "width": 1.0, "height": 1.25 },
            "sillHeight": 0.9,
            "exteriorSide": "right",
            "corner": { "end": "end", "legWidth": 0.8, "post": { "width": 0.1 } }
        }),
    );
    let opening = &derived.openings()[0];
    let leg = opening.corner().unwrap().leg().unwrap();
    let [hole, leg_hole] = [opening, leg].map(WallOpening::from);
    let [mut wall, mut leg_wall] =
        ["wall-001", "wall-002"].map(|id| WallBody::from(derived.wall(id).unwrap()));
    let body = WindowBody::from(opening);

    let lines = body.simplified_plan_lines(
        in_wall(&hole, &wall),
        Some(in_wall(&leg_hole, &leg_wall)),
        PLANE,
        false,
    );

    // Along the outer faces round (4.12, -0.12), along the inner ones round (3.88, 0.12).
    let glass = [
        (PlanLineKind::Contour, vec![[3.0, 0.0], [4.0, 0.0]]),
        (PlanLineKind::Contour, vec![[4.0, 0.0], [4.0, 0.8]]),
    ];
    assert_eq!(
        drawn(&lines),
        [
            vec![(
                PlanLineKind::View,
                vec![
                    [3.0, 0.12],
                    [3.0, -0.12],
                    [4.12, -0.12],
                    [4.12, 0.8],
                    [3.88, 0.8],
                    [3.88, 0.12],
                    [3.0, 0.12]
                ]
            )],
            glass.to_vec()
        ]
        .concat()
    );

    // With the core only round the corners of the core.
    plastered(&mut wall);
    plastered(&mut leg_wall);
    let core = body.simplified_plan_lines(
        in_wall(&hole, &wall),
        Some(in_wall(&leg_hole, &leg_wall)),
        PLANE,
        true,
    );
    assert_eq!(
        rounded(&core[0]),
        [
            [3.0, 0.08],
            [3.0, -0.08],
            [4.08, -0.08],
            [4.08, 0.8],
            [3.92, 0.8],
            [3.92, 0.08],
            [3.0, 0.08]
        ]
    );
    assert_eq!(drawn(&core[1..]), glass);
}
