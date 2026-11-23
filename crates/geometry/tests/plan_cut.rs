//! Floor plan cut of the neutral wall code of `geometry` (ADR 0006), through its public
//! interface: at the height of the cut plane a wall shows one polygon per layer, neighbouring
//! layers of the same Building Material as one; a wall below the plane shows its outline,
//! one above it nothing.

use geometry::{CUT_PLANE_HEIGHT, CutArea, GeometryError, PlanCut, Reveal, WallBody, WallOpening};
use project_kernel::{OpeningShape, ShapeOutline, WallSide};

/// A wall along x from 0 to 4 on z = 0.5, 2.8 high, its axis its left face (the layers lie
/// below y = 0): plaster 0.25, concrete 0.5, plaster 0.125.
fn wall() -> WallBody {
    WallBody {
        openings: Vec::new(),
        entity_id: "wall-001".to_string(),
        axis_start: [0.0, 0.0, 0.5],
        axis_end: [4.0, 0.0, 0.5],
        arc_angle: 0.0,
        layer_thicknesses: vec![0.25, 0.5, 0.125],
        layer_materials: vec![
            Some("material-plaster".to_string()),
            Some("material-concrete".to_string()),
            Some("material-plaster".to_string()),
        ],
        layer_priorities: Vec::new(),
        height: 2.8,
        reference_offset: 0.0,
        corners: Vec::new(),
        tees: Vec::new(),
        layer_kinds: Vec::new(),
        inclination: 0.0,
    }
}

/// The polygon of a wall along x from 0 to 4 between `right` and `left` across the axis,
/// counter-clockwise from the right face at the start.
fn strip(right: f64, left: f64) -> Vec<[f64; 2]> {
    vec![[0.0, right], [4.0, right], [4.0, left], [0.0, left]]
}

fn area(layers: &[usize], material: Option<&str>, polygon: Vec<[f64; 2]>) -> CutArea {
    CutArea {
        layers: layers.to_vec(),
        material: material.map(str::to_string),
        polygon,
    }
}

#[test]
fn the_cut_plane_lies_1_10_m_above_the_storey() {
    assert_eq!(CUT_PLANE_HEIGHT, 1.1);
}

#[test]
fn a_wall_the_plane_cuts_shows_one_polygon_per_layer_from_its_left_face_to_its_right() {
    let cut = wall().plan_cut(0.5 + CUT_PLANE_HEIGHT);

    assert_eq!(
        cut,
        Ok(PlanCut::Cut(vec![
            area(&[0], Some("material-plaster"), strip(-0.25, 0.0)),
            area(&[1], Some("material-concrete"), strip(-0.75, -0.25)),
            area(&[2], Some("material-plaster"), strip(-0.875, -0.75)),
        ]))
    );
}

#[test]
fn neighbouring_layers_of_the_same_building_material_form_one_polygon() {
    let wall = WallBody {
        layer_materials: vec![
            Some("material-plaster".to_string()),
            Some("material-plaster".to_string()),
            Some("material-concrete".to_string()),
        ],
        ..wall()
    };

    assert_eq!(
        wall.plan_cut(1.0),
        Ok(PlanCut::Cut(vec![
            area(&[0, 1], Some("material-plaster"), strip(-0.75, 0.0)),
            area(&[2], Some("material-concrete"), strip(-0.875, -0.75)),
        ]))
    );
}

#[test]
fn a_wall_without_building_material_is_one_polygon_without_material() {
    let wall = WallBody {
        layer_thicknesses: vec![0.24],
        layer_materials: vec![None],
        reference_offset: 0.12,
        inclination: 0.0,
        ..wall()
    };

    assert_eq!(
        wall.plan_cut(1.6),
        Ok(PlanCut::Cut(vec![area(&[0], None, strip(-0.12, 0.12))]))
    );
}

#[test]
fn a_wall_below_the_plane_shows_its_outline_and_one_above_it_nothing() {
    let wall = wall();

    // The wall reaches from z = 0.5 to 3.3.
    assert_eq!(
        wall.plan_cut(3.3),
        Ok(PlanCut::Below(strip(-0.875, 0.0))),
        "a plane at the top of the wall does not cut it"
    );
    assert_eq!(wall.plan_cut(10.0), Ok(PlanCut::Below(strip(-0.875, 0.0))));
    assert_eq!(wall.plan_cut(0.4), Ok(PlanCut::Above));
    assert!(
        matches!(wall.plan_cut(0.5), Ok(PlanCut::Cut(_))),
        "a plane at the bottom of the wall cuts it"
    );
}

#[test]
fn a_wall_with_an_inclined_axis_has_no_plan_cut() {
    let wall = WallBody {
        axis_end: [4.0, 0.0, 0.6],
        ..wall()
    };

    assert_eq!(
        wall.plan_cut(1.6),
        Err(GeometryError::InclinedWallAxis {
            entity_id: "wall-001".to_string()
        })
    );
}

/// A window from 1.4 m to 2.6 m along the wall, `bottom` to `top` above its axis.
fn window(bottom: f64, top: f64) -> WallOpening {
    WallOpening {
        entity_id: "window-001".to_string(),
        ends: [[1.4, 0.0], [2.6, 0.0]],
        bottom,
        top,
        exterior_side: None,
        reveal: Default::default(),
        outline: None,
        pocket: None,
    }
}

/// The polygon of the wall between `right` and `left` across the axis from `from` to `to`
/// along it, counter-clockwise from the right face at `from`.
fn piece(from: f64, to: f64, right: f64, left: f64) -> Vec<[f64; 2]> {
    vec![[from, right], [to, right], [to, left], [from, left]]
}

#[test]
fn a_window_the_plane_passes_through_cuts_every_layer_in_two() {
    // #331: the window from 0.9 to 2.1 above the axis, the plane 1.1 above it.
    let wall = WallBody {
        openings: vec![window(0.9, 2.1)],
        ..wall()
    };

    let cut = wall.plan_cut(0.5 + CUT_PLANE_HEIGHT);

    assert_eq!(
        cut,
        Ok(PlanCut::Cut(vec![
            area(&[0], Some("material-plaster"), piece(0.0, 1.4, -0.25, 0.0)),
            area(&[0], Some("material-plaster"), piece(2.6, 4.0, -0.25, 0.0)),
            area(
                &[1],
                Some("material-concrete"),
                piece(0.0, 1.4, -0.75, -0.25)
            ),
            area(
                &[1],
                Some("material-concrete"),
                piece(2.6, 4.0, -0.75, -0.25)
            ),
            area(
                &[2],
                Some("material-plaster"),
                piece(0.0, 1.4, -0.875, -0.75)
            ),
            area(
                &[2],
                Some("material-plaster"),
                piece(2.6, 4.0, -0.875, -0.75)
            ),
        ]))
    );
}

/// Whether `cut` has the areas `expected`, their corners within 1e-9 m.
fn assert_areas_near(cut: Result<PlanCut, GeometryError>, expected: Vec<CutArea>) {
    let Ok(PlanCut::Cut(areas)) = cut else {
        panic!("the plane should cut the wall: {cut:?}");
    };
    let near = |a: &CutArea, b: &CutArea| {
        a.layers == b.layers
            && a.material == b.material
            && a.polygon.len() == b.polygon.len()
            && a.polygon
                .iter()
                .zip(&b.polygon)
                .all(|(p, q)| (p[0] - q[0]).abs() <= 1e-9 && (p[1] - q[1]).abs() <= 1e-9)
    };
    assert!(
        areas.len() == expected.len() && areas.iter().zip(&expected).all(|(a, b)| near(a, b)),
        "{areas:#?}\nshould be\n{expected:#?}"
    );
}

#[test]
fn a_splayed_reveal_bends_at_the_middle_of_the_wall_and_a_rebate_steps_the_outer_layer() {
    // #343: the window outside on the left face (y = 0), its reveal splayed by 45° outside
    // and by atan 0.5 inside, with a rebate of 0.05 m in the outer layer (plaster, from
    // y = -0.25 to 0). The reveal bends at the middle of the wall, y = -0.4375, in the
    // concrete; there the hole is the rough opening from 1.4 to 2.6. Towards the left face
    // each side gives way by the depth, towards the right face by half the depth.
    let wall = WallBody {
        openings: vec![WallOpening {
            exterior_side: Some(WallSide::Left),
            reveal: Reveal {
                exterior_angle: 45.0,
                interior_angle: 0.5f64.atan().to_degrees(),
                rebate_depth: 0.05,
                ..Reveal::default()
            },
            ..window(0.9, 2.1)
        }],
        ..wall()
    };

    let cut = wall.plan_cut(0.5 + CUT_PLANE_HEIGHT);

    let plaster = Some("material-plaster");
    let concrete = Some("material-concrete");
    assert_areas_near(
        cut,
        vec![
            area(
                &[0],
                plaster,
                vec![[0.0, -0.25], [1.2625, -0.25], [1.0125, 0.0], [0.0, 0.0]],
            ),
            area(
                &[0],
                plaster,
                vec![[2.7375, -0.25], [4.0, -0.25], [4.0, 0.0], [2.9875, 0.0]],
            ),
            area(
                &[1],
                concrete,
                vec![
                    [0.0, -0.75],
                    [1.24375, -0.75],
                    [1.4, -0.4375],
                    [1.2125, -0.25],
                    [0.0, -0.25],
                ],
            ),
            area(
                &[1],
                concrete,
                vec![
                    [2.75625, -0.75],
                    [4.0, -0.75],
                    [4.0, -0.25],
                    [2.7875, -0.25],
                    [2.6, -0.4375],
                ],
            ),
            area(
                &[2],
                plaster,
                vec![
                    [0.0, -0.875],
                    [1.18125, -0.875],
                    [1.24375, -0.75],
                    [0.0, -0.75],
                ],
            ),
            area(
                &[2],
                plaster,
                vec![
                    [2.81875, -0.875],
                    [4.0, -0.875],
                    [4.0, -0.75],
                    [2.75625, -0.75],
                ],
            ),
        ],
    );
}

#[test]
fn a_wrapped_layer_runs_round_into_the_reveal_of_the_other_layers_up_to_the_frame() {
    // #343, #302: the window outside on the left face, its frame from y = -0.35 to -0.45 in
    // the concrete; the outer plaster (y = 0 to -0.25) wraps round into the reveal. In its own
    // layer it stands 0.25 m into the hole; on the reveal of the concrete it goes on as a strip
    // 0.25 m thick from y = -0.25 to the frame at y = -0.35, on either side.
    let wall = WallBody {
        openings: vec![WallOpening {
            exterior_side: Some(WallSide::Left),
            reveal: Reveal {
                wrap_layer: Some(0),
                frame: Some([-0.35, -0.45]),
                ..Reveal::default()
            },
            ..window(0.9, 2.1)
        }],
        ..wall()
    };

    let cut = wall.plan_cut(0.5 + CUT_PLANE_HEIGHT);

    let plaster = Some("material-plaster");
    let concrete = Some("material-concrete");
    assert_areas_near(
        cut,
        vec![
            area(&[0], plaster, piece(0.0, 1.65, -0.25, 0.0)),
            area(&[0], plaster, piece(2.35, 4.0, -0.25, 0.0)),
            area(&[1], concrete, piece(0.0, 1.4, -0.75, -0.25)),
            area(&[1], concrete, piece(2.6, 4.0, -0.75, -0.25)),
            area(&[2], plaster, piece(0.0, 1.4, -0.875, -0.75)),
            area(&[2], plaster, piece(2.6, 4.0, -0.875, -0.75)),
            area(&[0], plaster, piece(1.4, 1.65, -0.35, -0.25)),
            area(&[0], plaster, piece(2.35, 2.6, -0.35, -0.25)),
        ],
    );
}

#[test]
fn a_window_above_or_below_the_plane_leaves_the_cut_of_the_wall_as_it_is() {
    for opening in [window(1.5, 2.5), window(0.2, 1.1)] {
        let with_window = WallBody {
            openings: vec![opening.clone()],
            ..wall()
        };

        assert_eq!(
            with_window.plan_cut(0.5 + CUT_PLANE_HEIGHT),
            wall().plan_cut(0.5 + CUT_PLANE_HEIGHT),
            "{opening:?}"
        );
    }
}

#[test]
fn a_round_or_arched_window_cuts_a_notch_as_wide_as_its_outline_at_the_plane() {
    // #439: the window from 0.9 to 2.1 above the axis, 1.2 m wide, round or with a
    // segmental arch rising 0.3 m from 1.8 m.
    let shaped = |shape: OpeningShape, rise: f64| WallBody {
        openings: vec![WallOpening {
            outline: Some(ShapeOutline::new(shape, rise, [0.0, 1.2], [0.9, 2.1])),
            ..window(0.9, 2.1)
        }],
        ..wall()
    };
    let notched = |from: f64, to: f64| {
        let mut areas = Vec::new();
        for (layer, material, right, left) in [
            (0, "material-plaster", -0.25, 0.0),
            (1, "material-concrete", -0.75, -0.25),
            (2, "material-plaster", -0.875, -0.75),
        ] {
            areas.push(area(
                &[layer],
                Some(material),
                piece(0.0, from, right, left),
            ));
            areas.push(area(&[layer], Some(material), piece(to, 4.0, right, left)));
        }
        areas
    };

    // The circle of 0.6 m round 1.5 m, 0.4 m below its centre: half the chord √0.2.
    let half = 0.2f64.sqrt();
    assert_areas_near(
        shaped(OpeningShape::Round, 0.6).plan_cut(0.5 + 1.1),
        notched(2.0 - half, 2.0 + half),
    );
    // The arch of 0.75 m radius round 1.35 m, 0.6 m above its centre: half the chord 0.45.
    assert_areas_near(
        shaped(OpeningShape::SegmentalArch, 0.3).plan_cut(0.5 + 1.95),
        notched(1.55, 2.45),
    );
    // Below the springline the arched window is as wide as its rectangle.
    assert_areas_near(
        shaped(OpeningShape::SegmentalArch, 0.3).plan_cut(0.5 + 1.1),
        notched(1.4, 2.6),
    );
}
