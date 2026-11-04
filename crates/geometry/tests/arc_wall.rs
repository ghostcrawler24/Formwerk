//! Arc walls in the neutral wall code of `geometry` (ADR 0006): a wall with an arc angle
//! runs on a circular arc between the two points of its axis. Its layers are extrusions of
//! profiles with exact arcs, and its plan cut follows the arcs within the chord tolerance.

use std::f64::consts::PI;

use geometry::{CHORD_TOLERANCE, PlanCut, Profile, Segment, Solid, WallBody};

/// A half circle bulging to the left (+y) from (0, 0) to (4, 0): radius 2 around (2, 0),
/// 0.24 m thick around its axis, so between the radii 1.88 and 2.12.
fn half_circle_wall() -> WallBody {
    WallBody {
        openings: Vec::new(),
        entity_id: "wall-001".to_string(),
        axis_start: [0.0, 0.0, 0.5],
        axis_end: [4.0, 0.0, 0.5],
        arc_angle: 180.0,
        layer_thicknesses: vec![0.24],
        layer_materials: vec![None],
        layer_priorities: Vec::new(),
        height: 2.8,
        reference_offset: 0.12,
        corners: Vec::new(),
        tees: Vec::new(),
        layer_kinds: Vec::new(),
        inclination: 0.0,
    }
}

fn assert_near(actual: [f64; 2], expected: [f64; 2], what: &str) {
    assert!(
        (actual[0] - expected[0]).abs() < 1e-9 && (actual[1] - expected[1]).abs() < 1e-9,
        "{what}: {actual:?} is not {expected:?}"
    );
}

#[test]
fn an_arc_wall_is_a_profile_of_two_exact_arcs_and_two_radial_ends_extruded_up() {
    let solids = half_circle_wall().layer_solids().unwrap();

    let [
        Solid::Extrude {
            profile, vector, ..
        },
    ] = solids.as_slice()
    else {
        panic!("one extrusion per layer: {solids:?}");
    };
    assert_eq!(*vector, [0.0, 0.0, 2.8]);
    assert_eq!(profile.z, 0.5);
    // Counter-clockwise like a straight wall: along the right face (inside the bend) from
    // the start to the end, across the end, back along the left face, across the start.
    assert_near(profile.start, [0.12, 0.0], "right of the start");
    let [
        Segment::Arc {
            through: right_through,
            end: right_end,
        },
        Segment::Line { end: left_end },
        Segment::Arc {
            through: left_through,
            end: left_start,
        },
        Segment::Line { end: closing },
    ] = profile.segments.as_slice()
    else {
        panic!("two arcs and two lines: {profile:?}");
    };
    assert_near(*right_through, [2.0, 1.88], "right face at the apex");
    assert_near(*right_end, [3.88, 0.0], "right of the end");
    assert_near(*left_end, [4.12, 0.0], "left of the end");
    assert_near(*left_through, [2.0, 2.12], "left face at the apex");
    assert_near(*left_start, [-0.12, 0.0], "left of the start");
    assert_eq!(*closing, profile.start, "the profile is closed");
    let ring = PI / 2.0 * (2.12 * 2.12 - 1.88 * 1.88);
    assert!((profile.area() - ring).abs() < 1e-9, "{}", profile.area());
}

#[test]
fn the_layers_of_an_arc_wall_are_concentric_strips() {
    let wall = WallBody {
        layer_thicknesses: vec![0.1, 0.14],
        ..half_circle_wall()
    };

    let solids = wall.layer_solids().unwrap();

    // From the left face (outside the bend, radius 2.12) to the right one (1.88).
    let radii: Vec<[f64; 2]> = solids
        .iter()
        .map(|solid| {
            let Solid::Extrude { profile, .. } = solid else {
                panic!("an extrusion: {solid:?}");
            };
            let Segment::Arc { through, .. } = profile.segments[2] else {
                panic!("the left face is an arc: {profile:?}");
            };
            let left = (through[0] - 2.0).hypot(through[1]);
            let right = (profile.start[0] - 2.0).hypot(profile.start[1]);
            [right, left]
        })
        .collect();
    for (actual, expected) in radii.iter().zip([[2.02, 2.12], [1.88, 2.02]]) {
        assert_near(*actual, expected, "radii of a layer");
    }
}

#[test]
fn an_arc_bulging_to_the_right_lies_below_its_axis() {
    let wall = WallBody {
        arc_angle: -180.0,
        ..half_circle_wall()
    };

    let solids = wall.layer_solids().unwrap();

    let Solid::Extrude { profile, .. } = &solids[0] else {
        panic!("an extrusion");
    };
    // Bending left now, the left face is inside the bend.
    let Segment::Arc { through, .. } = profile.segments[0] else {
        panic!("the right face is an arc");
    };
    assert_near(through, [2.0, -2.12], "right face at the apex");
    assert!(profile.area() > 0.0, "counter-clockwise");
}

#[test]
fn the_plan_cut_of_an_arc_wall_follows_its_arcs_within_the_chord_tolerance() {
    let wall = half_circle_wall();

    let PlanCut::Cut(areas) = wall.plan_cut(1.6).unwrap() else {
        panic!("the plane cuts the wall");
    };

    let polygon = &areas[0].polygon;
    assert!(
        polygon.len() > 20,
        "the arcs are split into chords: {polygon:?}"
    );
    for &[x, y] in polygon {
        let radius = (x - 2.0).hypot(y);
        let on_an_arc = (radius - 1.88).abs() < 1e-9 || (radius - 2.12).abs() < 1e-9;
        assert!(
            on_an_arc,
            "({x}, {y}) lies on a face, {radius} from the centre"
        );
    }
    let polyline = Profile::polygon(0.5, polygon);
    let ring = PI / 2.0 * (2.12 * 2.12 - 1.88 * 1.88);
    // Each chord misses its arc by at most the tolerance over the arc's length.
    assert!(
        (polyline.area() - ring).abs() <= CHORD_TOLERANCE * PI * (2.12 + 1.88),
        "{} vs {ring}",
        polyline.area()
    );
}
