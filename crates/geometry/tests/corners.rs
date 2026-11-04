//! L corners of the neutral wall code of `geometry` (ADR 0006), through its public
//! interface: two walls connected end to end are cut against each other in plan instead of
//! overlapping. Layers of the same intersection priority meet on a mitre; a layer of higher
//! priority runs through to the outer face of the other wall, and the lower one ends at it.
//! A core layer wins against a finish whatever their priorities (#179).

use geometry::{CutArea, LayerKind, PlanCut, Solid, WallBody, WallCorner, WallEnd};

/// Where the axis of a test wall lies: on its left face or in its middle.
#[derive(Clone, Copy)]
enum ReferenceSide {
    Left,
    Center,
}

/// A wall on z = 0 from `start` to `end`, 3 m high, with the layers `(thickness, priority)`
/// from its left face to its right one, each of the Building Material `material-<index>`.
fn wall(
    entity_id: &str,
    start: [f64; 2],
    end: [f64; 2],
    layers: &[(f64, u32)],
    reference_side: ReferenceSide,
) -> WallBody {
    WallBody {
        openings: Vec::new(),
        entity_id: entity_id.to_string(),
        axis_start: [start[0], start[1], 0.0],
        axis_end: [end[0], end[1], 0.0],
        arc_angle: 0.0,
        inclination: 0.0,
        layer_thicknesses: layers.iter().map(|(thickness, _)| *thickness).collect(),
        layer_materials: (0..layers.len())
            .map(|index| Some(format!("material-{index}")))
            .collect(),
        layer_priorities: layers.iter().map(|(_, priority)| *priority).collect(),
        height: 3.0,
        reference_offset: match reference_side {
            ReferenceSide::Left => 0.0,
            ReferenceSide::Center => {
                layers.iter().map(|(thickness, _)| thickness).sum::<f64>() / 2.0
            }
        },
        corners: Vec::new(),
        tees: Vec::new(),
        layer_kinds: Vec::new(),
    }
}

/// `first` and `second` with the L corner of the end `first_end` of `first` and the end
/// `second_end` of `second`, as each of them sees it.
fn connect(
    first: &WallBody,
    first_end: WallEnd,
    second: &WallBody,
    second_end: WallEnd,
) -> (WallBody, WallBody) {
    let mut joined_first = first.clone();
    joined_first.corners.push(WallCorner {
        end: first_end,
        partner: second.clone(),
        partner_end: second_end,
    });
    let mut joined_second = second.clone();
    joined_second.corners.push(WallCorner {
        end: second_end,
        partner: first.clone(),
        partner_end: first_end,
    });
    (joined_first, joined_second)
}

/// The polygons of the cut areas of `wall`, layer by layer, at the height 1.
fn cut_polygons(wall: &WallBody) -> Vec<Vec<[f64; 2]>> {
    match wall.plan_cut(1.0) {
        Ok(PlanCut::Cut(areas)) => areas
            .into_iter()
            .map(|area: CutArea| area.polygon)
            .collect(),
        other => panic!("the plane should cut {}: {other:?}", wall.entity_id),
    }
}

fn assert_polygon(actual: &[[f64; 2]], expected: &[[f64; 2]]) {
    let close = actual.len() == expected.len()
        && actual
            .iter()
            .zip(expected)
            .all(|(a, e)| (a[0] - e[0]).abs() < 1e-9 && (a[1] - e[1]).abs() < 1e-9);
    assert!(close, "polygon\n  {actual:?}\nshould be\n  {expected:?}");
}

/// Area of the footprint of each layer solid of `wall`.
fn layer_areas(wall: &WallBody) -> Vec<f64> {
    wall.layer_solids()
        .expect("the wall should have solids")
        .iter()
        .map(|solid| match solid {
            Solid::Extrude { profile, .. } => profile.area(),
            other => panic!("a layer should be an extrusion: {other:?}"),
        })
        .collect()
}

#[test]
fn a_right_angled_corner_of_two_walls_of_one_layer_meets_on_a_mitre() {
    // Along x to (4, 0), then along y up to (4, 3); 0.2 thick around the axis.
    let a = wall(
        "wall-a",
        [0.0, 0.0],
        [4.0, 0.0],
        &[(0.2, 500)],
        ReferenceSide::Center,
    );
    let b = wall(
        "wall-b",
        [4.0, 0.0],
        [4.0, 3.0],
        &[(0.2, 500)],
        ReferenceSide::Center,
    );

    let (a, b) = connect(&a, WallEnd::End, &b, WallEnd::Start);

    // The outer corner is (4.1, -0.1), the inner one (3.9, 0.1).
    assert_polygon(
        &cut_polygons(&a)[0],
        &[[0.0, -0.1], [4.1, -0.1], [3.9, 0.1], [0.0, 0.1]],
    );
    assert_polygon(
        &cut_polygons(&b)[0],
        &[[4.1, -0.1], [4.1, 3.0], [3.9, 3.0], [3.9, 0.1]],
    );
}

#[test]
fn layer_boundaries_of_the_same_priority_meet_on_the_mitre() {
    let layers = [(0.1, 500), (0.1, 500)];
    let a = wall(
        "wall-a",
        [0.0, 0.0],
        [4.0, 0.0],
        &layers,
        ReferenceSide::Center,
    );
    let b = wall(
        "wall-b",
        [4.0, 0.0],
        [4.0, 3.0],
        &layers,
        ReferenceSide::Center,
    );

    let (a, b) = connect(&a, WallEnd::End, &b, WallEnd::Start);

    // The mitre runs from (3.9, 0.1) through (4, 0) to (4.1, -0.1).
    let a = cut_polygons(&a);
    let b = cut_polygons(&b);
    assert_polygon(&a[0], &[[0.0, 0.0], [4.0, 0.0], [3.9, 0.1], [0.0, 0.1]]);
    assert_polygon(&a[1], &[[0.0, -0.1], [4.1, -0.1], [4.0, 0.0], [0.0, 0.0]]);
    assert_polygon(&b[0], &[[4.0, 0.0], [4.0, 3.0], [3.9, 3.0], [3.9, 0.1]]);
    assert_polygon(&b[1], &[[4.1, -0.1], [4.1, 3.0], [4.0, 3.0], [4.0, 0.0]]);
}

/// Wall A along x to (4, 0) and wall B from there along y up to (4, 3), their axes on their
/// inner faces (B turns left): A with plaster (100), masonry (500) and insulation (800)
/// from the inside out, B with plaster (100) and concrete (900); both 0.32 thick.
fn corner_of_different_priorities() -> (WallBody, WallBody) {
    let a = wall(
        "wall-a",
        [0.0, 0.0],
        [4.0, 0.0],
        &[(0.02, 100), (0.2, 500), (0.1, 800)],
        ReferenceSide::Left,
    );
    let b = wall(
        "wall-b",
        [4.0, 0.0],
        [4.0, 3.0],
        &[(0.02, 100), (0.3, 900)],
        ReferenceSide::Left,
    );
    connect(&a, WallEnd::End, &b, WallEnd::Start)
}

#[test]
fn a_layer_of_higher_priority_runs_through_to_the_outer_face_of_the_other_wall() {
    let (a, b) = corner_of_different_priorities();

    let a = cut_polygons(&a);
    let b = cut_polygons(&b);

    // The plasters of the same priority meet on the mitre from (4, 0) to (4.32, -0.32).
    assert_polygon(
        &a[0],
        &[[0.0, -0.02], [4.02, -0.02], [4.0, 0.0], [0.0, 0.0]],
    );
    assert_polygon(&b[0], &[[4.02, -0.02], [4.02, 3.0], [4.0, 3.0], [4.0, 0.0]]);
    // The concrete runs through to the outer face of A, masonry and insulation end at it.
    assert_polygon(
        &a[1],
        &[[0.0, -0.22], [4.02, -0.22], [4.02, -0.02], [0.0, -0.02]],
    );
    assert_polygon(
        &a[2],
        &[[0.0, -0.32], [4.02, -0.32], [4.02, -0.22], [0.0, -0.22]],
    );
    assert_polygon(
        &b[1],
        &[[4.32, -0.32], [4.32, 3.0], [4.02, 3.0], [4.02, -0.32]],
    );
}

#[test]
fn the_layers_of_a_corner_fill_it_without_overlap() {
    let (a, b) = corner_of_different_priorities();

    let total: f64 = layer_areas(&a).iter().chain(&layer_areas(&b)).sum();

    // The L: A up to the outer face of B (4.32 × 0.32) and B above it (0.32 × 3).
    assert!((total - (4.32 * 0.32 + 0.32 * 3.0)).abs() < 1e-9, "{total}");
}

/// `wall` with the Schichtart `kinds` of its layers, from its left face to its right one.
fn with_kinds(wall: WallBody, kinds: &[LayerKind]) -> WallBody {
    WallBody {
        layer_kinds: kinds.to_vec(),
        ..wall
    }
}

/// Wall A along x to (4, 0) and wall B from there along y up to (4, 3), their axes on their
/// inner faces (B turns left): A with an inner plaster as finish of the high priority 950
/// and a core of masonry (500), B one layer of concrete (600) of the kind `b_kind`.
fn corner_of_a_plaster_of_high_priority(b_kind: LayerKind) -> (WallBody, WallBody) {
    let a = with_kinds(
        wall(
            "wall-a",
            [0.0, 0.0],
            [4.0, 0.0],
            &[(0.02, 950), (0.2, 500)],
            ReferenceSide::Left,
        ),
        &[LayerKind::Finish, LayerKind::Core],
    );
    let b = with_kinds(
        wall(
            "wall-b",
            [4.0, 0.0],
            [4.0, 3.0],
            &[(0.3, 600)],
            ReferenceSide::Left,
        ),
        &[b_kind],
    );
    connect(&a, WallEnd::End, &b, WallEnd::Start)
}

#[test]
fn a_finish_of_higher_priority_ends_at_the_core_of_the_other_wall() {
    let (a, b) = corner_of_a_plaster_of_high_priority(LayerKind::Core);

    let a = cut_polygons(&a);
    let b = cut_polygons(&b);

    // The concrete core of B wins against the plaster and by priority against the
    // masonry: it runs through to the outer face of A, and A ends at B's inner face.
    assert_polygon(&a[0], &[[0.0, -0.02], [4.0, -0.02], [4.0, 0.0], [0.0, 0.0]]);
    assert_polygon(
        &a[1],
        &[[0.0, -0.22], [4.0, -0.22], [4.0, -0.02], [0.0, -0.02]],
    );
    assert_polygon(&b[0], &[[4.3, -0.22], [4.3, 3.0], [4.0, 3.0], [4.0, -0.22]]);
}

#[test]
fn a_finish_and_another_layer_meet_by_priority_as_before() {
    let (a, b) = corner_of_a_plaster_of_high_priority(LayerKind::Other);

    let a = cut_polygons(&a);
    let b = cut_polygons(&b);

    // The plaster wins by priority and runs through B; the masonry follows it, and B ends at
    // the inner face of A.
    assert_polygon(&a[0], &[[0.0, -0.02], [4.3, -0.02], [4.3, 0.0], [0.0, 0.0]]);
    assert_polygon(
        &a[1],
        &[[0.0, -0.22], [4.3, -0.22], [4.3, -0.02], [0.0, -0.02]],
    );
    assert_polygon(&b[0], &[[4.3, 0.0], [4.3, 3.0], [4.0, 3.0], [4.0, 0.0]]);
}

#[test]
fn an_oblique_corner_of_one_layer_meets_on_the_bisector() {
    // B turns 45° to the left at (4, 0); both 0.2 thick around the axis.
    let a = wall(
        "wall-a",
        [0.0, 0.0],
        [4.0, 0.0],
        &[(0.2, 500)],
        ReferenceSide::Center,
    );
    let b = wall(
        "wall-b",
        [4.0, 0.0],
        [6.0, 2.0],
        &[(0.2, 500)],
        ReferenceSide::Center,
    );

    let (a, b) = connect(&a, WallEnd::End, &b, WallEnd::Start);

    // The mitre halves the angle: it leaves each face 0.1 · tan(22.5°) beyond (4, 0).
    let shift = 0.1 * (std::f64::consts::SQRT_2 - 1.0);
    assert_polygon(
        &cut_polygons(&a)[0],
        &[
            [0.0, -0.1],
            [4.0 + shift, -0.1],
            [4.0 - shift, 0.1],
            [0.0, 0.1],
        ],
    );
    let total: f64 = layer_areas(&a).iter().chain(&layer_areas(&b)).sum();
    assert!(
        (total - (4.0 * 0.2 + 8f64.sqrt() * 0.2)).abs() < 1e-9,
        "{total}"
    );
}

#[test]
fn an_oblique_corner_of_layers_of_different_priorities_fills_it_without_overlap() {
    // B comes in at 45° to the start of A; the axes in the middle, both 0.2 thick, so
    // together they cover the same L as walls of one layer each.
    let a = wall(
        "wall-a",
        [0.0, 0.0],
        [4.0, 0.0],
        &[(0.05, 100), (0.1, 900), (0.05, 300)],
        ReferenceSide::Center,
    );
    let b = wall(
        "wall-b",
        [-2.0, 2.0],
        [0.0, 0.0],
        &[(0.12, 300), (0.08, 600)],
        ReferenceSide::Center,
    );

    let (a, b) = connect(&a, WallEnd::Start, &b, WallEnd::End);

    let total: f64 = layer_areas(&a).iter().chain(&layer_areas(&b)).sum();
    assert!(
        (total - (4.0 * 0.2 + 8f64.sqrt() * 0.2)).abs() < 1e-9,
        "{total}"
    );
    // The core of A (900) runs through B up to its outer face.
    let core = &cut_polygons(&a)[1];
    assert!(
        core.iter().any(|point| point[0] < -0.1),
        "the core of A should reach into B: {core:?}"
    );
}

/// An arc wall from (4, 0) to (8, 4) on the quarter circle around (8, 0) of radius 4: it
/// leaves (4, 0) along y, at a right angle to a wall along x ending there.
fn quarter_circle(layers: &[(f64, u32)]) -> WallBody {
    WallBody {
        arc_angle: 90.0,
        ..wall(
            "wall-b",
            [4.0, 0.0],
            [8.0, 4.0],
            layers,
            ReferenceSide::Center,
        )
    }
}

fn assert_near(actual: [f64; 2], expected: [f64; 2]) {
    assert!(
        (actual[0] - expected[0]).abs() < 1e-6 && (actual[1] - expected[1]).abs() < 1e-6,
        "{actual:?} should be {expected:?}"
    );
}

#[test]
fn an_arc_wall_meets_a_straight_one_on_the_mitre_between_the_crossings_of_their_faces() {
    let a = wall(
        "wall-a",
        [0.0, 0.0],
        [4.0, 0.0],
        &[(0.2, 500)],
        ReferenceSide::Center,
    );
    let b = quarter_circle(&[(0.2, 500)]);

    let (a, b) = connect(&a, WallEnd::End, &b, WallEnd::Start);

    // The faces of B are the circles of radius 4.1 (inside the L) and 3.9 around (8, 0);
    // they cross the faces y = 0.1 and y = -0.1 of A.
    let inner = [8.0 - (4.1f64 * 4.1 - 0.01).sqrt(), 0.1];
    let outer = [8.0 - (3.9f64 * 3.9 - 0.01).sqrt(), -0.1];
    let a = &cut_polygons(&a)[0];
    assert_eq!(a.len(), 4, "{a:?}");
    for (actual, expected) in a.iter().zip([[0.0, -0.1], outer, inner, [0.0, 0.1]]) {
        assert_near(*actual, expected);
    }
    // B starts on the same mitre: its first corner is the outer, its last the inner one.
    let b = &cut_polygons(&b)[0];
    assert_near(b[0], outer);
    assert_near(b[b.len() - 1], inner);
}

#[test]
fn a_layer_of_higher_priority_runs_through_an_arc_wall_to_its_outer_face() {
    let a = wall(
        "wall-a",
        [0.0, 0.0],
        [4.0, 0.0],
        &[(0.1, 100), (0.1, 900)],
        ReferenceSide::Center,
    );
    let b = quarter_circle(&[(0.2, 500)]);

    let (a, _) = connect(&a, WallEnd::End, &b, WallEnd::Start);

    // The core of A ends on the outer face of B, the circle of radius 3.9 around (8, 0).
    let core = &cut_polygons(&a)[1];
    assert_near(core[1], [8.0 - (3.9f64 * 3.9 - 0.01).sqrt(), -0.1]);
    assert_near(core[core.len() - 2], [4.1, 0.0]);
}

#[test]
fn layers_of_different_priorities_at_an_arc_wall_fill_the_same_corner_as_one_layer_each() {
    let area = |a_layers: &[(f64, u32)], b_layers: &[(f64, u32)]| -> f64 {
        let a = wall(
            "wall-a",
            [0.0, 0.0],
            [4.0, 0.0],
            a_layers,
            ReferenceSide::Center,
        );
        let (a, b) = connect(&a, WallEnd::End, &quarter_circle(b_layers), WallEnd::Start);
        layer_areas(&a).iter().chain(&layer_areas(&b)).sum()
    };

    // Walls of one layer each meet on one mitre and cover the corner once.
    let one_layer = area(&[(0.2, 500)], &[(0.2, 500)]);
    let layered = area(&[(0.1, 100), (0.1, 900)], &[(0.08, 300), (0.12, 700)]);

    assert!((layered - one_layer).abs() < 1e-6, "{layered} {one_layer}");
}

#[test]
fn an_inclined_wall_is_not_cut_at_its_corner_in_m3() {
    let a = WallBody {
        inclination: 10.0,
        ..wall(
            "wall-a",
            [0.0, 0.0],
            [4.0, 0.0],
            &[(0.2, 500)],
            ReferenceSide::Center,
        )
    };
    let b = wall(
        "wall-b",
        [4.0, 0.0],
        [4.0, 3.0],
        &[(0.2, 500)],
        ReferenceSide::Center,
    );

    let (joined_a, joined_b) = connect(&a, WallEnd::End, &b, WallEnd::Start);

    // Both keep their square ends and overlap as before.
    assert_eq!(joined_a.layer_solids(), a.layer_solids());
    assert_eq!(joined_b.layer_solids(), b.layer_solids());
}

#[test]
fn a_wall_below_the_cut_plane_shows_its_outline_with_the_mitre() {
    let a = wall(
        "wall-a",
        [0.0, 0.0],
        [4.0, 0.0],
        &[(0.1, 100), (0.1, 900)],
        ReferenceSide::Center,
    );
    let b = wall(
        "wall-b",
        [4.0, 0.0],
        [4.0, 3.0],
        &[(0.2, 500)],
        ReferenceSide::Center,
    );

    let (a, _) = connect(&a, WallEnd::End, &b, WallEnd::Start);

    let Ok(PlanCut::Below(outline)) = a.plan_cut(10.0) else {
        panic!("the wall should lie below the plane");
    };
    assert_polygon(
        &outline,
        &[[0.0, -0.1], [4.1, -0.1], [3.9, 0.1], [0.0, 0.1]],
    );
}
