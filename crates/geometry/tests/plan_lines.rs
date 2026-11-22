//! Lines of the floor plan cut of the neutral wall code of `geometry` (ADR 0006), through its
//! public interface: a cut wall shows its contour, the boundaries between its layers and the
//! ends of its layers at a free end, each as its own line; a wall below the cut plane its
//! view line. Together they draw the same as the outlines of the cut areas.

use geometry::{
    PlanCut, PlanLine, PlanLineKind, Reveal, WallBody, WallCorner, WallEnd, WallOpening, WallTee,
};
use project_kernel::WallSide;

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

/// A wall on z = 0 from `start` to `end`, 3 m high, its axis in the middle, with the layers
/// `(thickness, priority)` from its left face to its right one, each of the Building Material
/// `<entity_id>-material-<index>`.
fn layered(entity_id: &str, start: [f64; 2], end: [f64; 2], layers: &[(f64, u32)]) -> WallBody {
    WallBody {
        openings: Vec::new(),
        entity_id: entity_id.to_string(),
        axis_start: [start[0], start[1], 0.0],
        axis_end: [end[0], end[1], 0.0],
        arc_angle: 0.0,
        inclination: 0.0,
        layer_thicknesses: layers.iter().map(|(thickness, _)| *thickness).collect(),
        layer_materials: (0..layers.len())
            .map(|index| Some(format!("{entity_id}-material-{index}")))
            .collect(),
        layer_priorities: layers.iter().map(|(_, priority)| *priority).collect(),
        height: 3.0,
        reference_offset: layers.iter().map(|(thickness, _)| thickness).sum::<f64>() / 2.0,
        corners: Vec::new(),
        tees: Vec::new(),
        layer_kinds: Vec::new(),
    }
}

/// `first` and `second` with the L corner of the end `first_end` of `first` and the end
/// `second_end` of `second`, as each of them sees it.
fn corner(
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

/// `through` and `butting` with the T joint of the end `end` of `butting` at the body of
/// `through`, as each of them sees it.
fn tee(through: &WallBody, butting: &WallBody, end: WallEnd) -> (WallBody, WallBody) {
    let mut joined_through = through.clone();
    joined_through.tees.push(WallTee::Receives {
        partner: butting.clone(),
        partner_end: end,
    });
    let mut joined_butting = butting.clone();
    joined_butting.tees.push(WallTee::Butts {
        end,
        through: through.clone(),
    });
    (joined_through, joined_butting)
}

/// The lines of `wall` with the cut plane at the height `cut_z`.
#[track_caller]
fn plan_lines(wall: &WallBody, cut_z: f64) -> Vec<PlanLine> {
    wall.plan_lines(cut_z)
        .unwrap_or_else(|error| panic!("{} should have lines: {error}", wall.entity_id))
}

/// The points of the lines of the kind `kind` among `lines`, in their order.
fn of_kind(lines: &[PlanLine], kind: PlanLineKind) -> Vec<Vec<[f64; 2]>> {
    lines
        .iter()
        .filter(|line| line.kind == kind)
        .map(|line| line.points.clone())
        .collect()
}

fn same_point(a: [f64; 2], b: [f64; 2]) -> bool {
    (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9
}

/// Whether the polyline `actual` runs through the points `expected`, in either direction.
fn same_line(actual: &[[f64; 2]], expected: &[[f64; 2]]) -> bool {
    let along = |points: &mut dyn Iterator<Item = &[f64; 2]>| {
        actual.len() == expected.len() && actual.iter().zip(points).all(|(a, e)| same_point(*a, *e))
    };
    along(&mut expected.iter()) || along(&mut expected.iter().rev())
}

/// Asserts that `actual` are the polylines `expected`, in any order and either direction.
#[track_caller]
fn assert_lines(actual: &[Vec<[f64; 2]>], expected: &[&[[f64; 2]]]) {
    let mut left: Vec<&Vec<[f64; 2]>> = actual.iter().collect();
    let all_found = expected.iter().all(|line| {
        match left.iter().position(|candidate| same_line(candidate, line)) {
            Some(index) => {
                left.remove(index);
                true
            }
            None => false,
        }
    });
    assert!(
        all_found && left.is_empty(),
        "lines\n  {actual:?}\nshould be\n  {expected:?}"
    );
}

#[test]
fn a_straight_wall_of_three_layers_has_two_contour_lines_two_boundaries_and_three_end_lines_at_each_free_end()
 {
    let lines = plan_lines(&wall(), 0.5 + 1.1);

    assert_lines(
        &of_kind(&lines, PlanLineKind::Contour),
        &[&[[0.0, 0.0], [4.0, 0.0]], &[[0.0, -0.875], [4.0, -0.875]]],
    );
    assert_lines(
        &of_kind(&lines, PlanLineKind::Boundary { layer: 0 }),
        &[&[[0.0, -0.25], [4.0, -0.25]]],
    );
    assert_lines(
        &of_kind(&lines, PlanLineKind::Boundary { layer: 1 }),
        &[&[[0.0, -0.75], [4.0, -0.75]]],
    );
    assert_lines(
        &of_kind(&lines, PlanLineKind::End { layer: 0 }),
        &[&[[0.0, -0.25], [0.0, 0.0]], &[[4.0, -0.25], [4.0, 0.0]]],
    );
    assert_lines(
        &of_kind(&lines, PlanLineKind::End { layer: 1 }),
        &[&[[0.0, -0.75], [0.0, -0.25]], &[[4.0, -0.75], [4.0, -0.25]]],
    );
    assert_lines(
        &of_kind(&lines, PlanLineKind::End { layer: 2 }),
        &[
            &[[0.0, -0.875], [0.0, -0.75]],
            &[[4.0, -0.875], [4.0, -0.75]],
        ],
    );
    assert_eq!(lines.len(), 2 + 2 + 6, "no other lines: {lines:?}");
}

#[test]
fn neighbouring_layers_of_the_same_building_material_have_no_boundary_between_them() {
    let wall = WallBody {
        layer_materials: vec![
            Some("material-plaster".to_string()),
            Some("material-plaster".to_string()),
            Some("material-concrete".to_string()),
        ],
        ..wall()
    };

    let lines = plan_lines(&wall, 1.0);

    assert_lines(&of_kind(&lines, PlanLineKind::Boundary { layer: 0 }), &[]);
    assert_lines(
        &of_kind(&lines, PlanLineKind::Boundary { layer: 1 }),
        &[&[[0.0, -0.75], [4.0, -0.75]]],
    );
    // Each layer still ends on its own at a free end.
    assert_lines(
        &of_kind(&lines, PlanLineKind::End { layer: 0 }),
        &[&[[0.0, -0.25], [0.0, 0.0]], &[[4.0, -0.25], [4.0, 0.0]]],
    );
    assert_lines(
        &of_kind(&lines, PlanLineKind::End { layer: 1 }),
        &[&[[0.0, -0.75], [0.0, -0.25]], &[[4.0, -0.75], [4.0, -0.25]]],
    );
}

#[test]
fn an_end_cut_at_an_l_corner_has_no_end_lines_but_contour() {
    // Along x to (4, 0), then along y up to (4, 3); 0.2 thick around the axis.
    let a = layered("wall-a", [0.0, 0.0], [4.0, 0.0], &[(0.2, 500)]);
    let b = layered("wall-b", [4.0, 0.0], [4.0, 3.0], &[(0.2, 500)]);

    let (a, b) = corner(&a, WallEnd::End, &b, WallEnd::Start);

    let a = plan_lines(&a, 1.0);
    // The outer corner is (4.1, -0.1), the inner one (3.9, 0.1): the mitre is contour.
    assert_lines(
        &of_kind(&a, PlanLineKind::Contour),
        &[
            &[[0.0, 0.1], [3.9, 0.1]],
            &[[0.0, -0.1], [4.1, -0.1]],
            &[[4.1, -0.1], [3.9, 0.1]],
        ],
    );
    assert_lines(
        &of_kind(&a, PlanLineKind::End { layer: 0 }),
        &[&[[0.0, -0.1], [0.0, 0.1]]],
    );
    assert_eq!(a.len(), 4, "{a:?}");
    assert_lines(
        &of_kind(&plan_lines(&b, 1.0), PlanLineKind::End { layer: 0 }),
        &[&[[4.1, 3.0], [3.9, 3.0]]],
    );
}

#[test]
fn the_butting_end_of_a_t_joint_has_no_end_lines_and_a_cut_away_layer_no_boundary() {
    // The through wall: plaster (0.05, priority 100) on its left face (+y), core (0.2,
    // priority 500); its faces at y = 0.125, 0.075 and -0.125. The butting wall from its
    // start at (3, 0) up to (3, 3): plaster, core, plaster; its faces at x = 2.9, 2.92,
    // 3.08 and 3.1. Its core reaches through the plaster up to the core.
    let through = layered("wall-a", [0.0, 0.0], [6.0, 0.0], &[(0.05, 100), (0.2, 500)]);
    let butting = layered(
        "wall-b",
        [3.0, 0.0],
        [3.0, 3.0],
        &[(0.02, 100), (0.16, 500), (0.02, 100)],
    );

    let (through, butting) = tee(&through, &butting, WallEnd::Start);

    let butting = plan_lines(&butting, 1.0);
    assert_lines(
        &of_kind(&butting, PlanLineKind::End { layer: 0 }),
        &[&[[2.92, 3.0], [2.9, 3.0]]],
    );
    assert_lines(
        &of_kind(&butting, PlanLineKind::End { layer: 1 }),
        &[&[[3.08, 3.0], [2.92, 3.0]]],
    );
    assert_lines(
        &of_kind(&butting, PlanLineKind::End { layer: 2 }),
        &[&[[3.1, 3.0], [3.08, 3.0]]],
    );
    // The boundaries run where both layers are; below them the core alone meets the
    // through wall.
    assert_lines(
        &of_kind(&butting, PlanLineKind::Boundary { layer: 0 }),
        &[&[[2.92, 0.125], [2.92, 3.0]]],
    );
    assert_lines(
        &of_kind(&butting, PlanLineKind::Boundary { layer: 1 }),
        &[&[[3.08, 0.125], [3.08, 3.0]]],
    );
    assert_lines(
        &of_kind(&butting, PlanLineKind::Contour),
        &[
            &[[2.9, 0.125], [2.9, 3.0]],
            &[[3.1, 0.125], [3.1, 3.0]],
            &[[2.92, 0.125], [2.9, 0.125]],
            &[[3.08, 0.075], [2.92, 0.075]],
            &[[3.1, 0.125], [3.08, 0.125]],
            &[[2.92, 0.075], [2.92, 0.125]],
            &[[3.08, 0.075], [3.08, 0.125]],
        ],
    );

    // The through wall's plaster is cut away between x = 2.92 and 3.08: there it has no
    // boundary to the core, and the notch is contour.
    let through = plan_lines(&through, 1.0);
    assert_lines(
        &of_kind(&through, PlanLineKind::Boundary { layer: 0 }),
        &[
            &[[0.0, 0.075], [2.92, 0.075]],
            &[[3.08, 0.075], [6.0, 0.075]],
        ],
    );
    assert_lines(
        &of_kind(&through, PlanLineKind::Contour),
        &[
            &[[0.0, 0.125], [2.92, 0.125]],
            &[[3.08, 0.125], [6.0, 0.125]],
            &[[2.92, 0.075], [2.92, 0.125]],
            &[[3.08, 0.075], [3.08, 0.125]],
            &[[2.92, 0.075], [3.08, 0.075]],
            &[[0.0, -0.125], [6.0, -0.125]],
        ],
    );
    assert_lines(
        &of_kind(&through, PlanLineKind::End { layer: 0 }),
        &[&[[0.0, 0.075], [0.0, 0.125]], &[[6.0, 0.075], [6.0, 0.125]]],
    );
    assert_lines(
        &of_kind(&through, PlanLineKind::End { layer: 1 }),
        &[
            &[[0.0, -0.125], [0.0, 0.075]],
            &[[6.0, -0.125], [6.0, 0.075]],
        ],
    );
}

#[test]
fn on_an_arc_wall_contour_and_boundaries_lie_on_arcs() {
    // A half circle bulging to the left from (0, 0) to (4, 0) around (2, 0): its faces on
    // the radii 2.12 (left), 2.02 and 1.88 (right).
    let wall = WallBody {
        arc_angle: 180.0,
        layer_thicknesses: vec![0.1, 0.14],
        reference_offset: 0.12,
        ..wall()
    };

    let lines = plan_lines(&wall, 1.6);

    let radii = |kind| -> Vec<Vec<f64>> {
        of_kind(&lines, kind)
            .iter()
            .map(|points| {
                assert!(
                    points.len() > 20,
                    "the arc is split into chords: {points:?}"
                );
                points.iter().map(|&[x, y]| (x - 2.0).hypot(y)).collect()
            })
            .collect()
    };
    let on = |radii: &[f64], radius: f64| radii.iter().all(|r| (r - radius).abs() < 1e-9);
    let contour = radii(PlanLineKind::Contour);
    assert_eq!(contour.len(), 2);
    assert!(contour.iter().any(|line| on(line, 2.12)), "{contour:?}");
    assert!(contour.iter().any(|line| on(line, 1.88)), "{contour:?}");
    let boundary = radii(PlanLineKind::Boundary { layer: 0 });
    assert_eq!(boundary.len(), 1);
    assert!(on(&boundary[0], 2.02), "{boundary:?}");
    // The ends are radial lines.
    assert_lines(
        &of_kind(&lines, PlanLineKind::End { layer: 0 }),
        &[&[[-0.02, 0.0], [-0.12, 0.0]], &[[4.02, 0.0], [4.12, 0.0]]],
    );
    assert_lines(
        &of_kind(&lines, PlanLineKind::End { layer: 1 }),
        &[&[[0.12, 0.0], [-0.02, 0.0]], &[[3.88, 0.0], [4.02, 0.0]]],
    );
}

#[test]
fn a_wall_below_the_cut_plane_has_its_closed_view_line_and_one_above_it_none() {
    let wall = wall();

    // The wall reaches from z = 0.5 to 3.3.
    assert_eq!(
        plan_lines(&wall, 3.3),
        [PlanLine {
            kind: PlanLineKind::View,
            points: vec![
                [0.0, -0.875],
                [4.0, -0.875],
                [4.0, 0.0],
                [0.0, 0.0],
                [0.0, -0.875]
            ],
        }]
    );
    assert_eq!(plan_lines(&wall, 0.4), []);
}

/// Distance of `point` from the segment from `a` to `b`.
fn distance_to(point: [f64; 2], [a, b]: [[f64; 2]; 2]) -> f64 {
    let [dx, dy] = [b[0] - a[0], b[1] - a[1]];
    let length_squared = dx * dx + dy * dy;
    let share = if length_squared == 0.0 {
        0.0
    } else {
        (((point[0] - a[0]) * dx + (point[1] - a[1]) * dy) / length_squared).clamp(0.0, 1.0)
    };
    (point[0] - a[0] - share * dx).hypot(point[1] - a[1] - share * dy)
}

/// A point of one of `segments` that lies on none of `others`, tried at both ends, the
/// middle and the quarters of each; `None` if they all do.
fn off(segments: &[[[f64; 2]; 2]], others: &[[[f64; 2]; 2]]) -> Option<[f64; 2]> {
    segments.iter().find_map(|&[a, b]| {
        [0.0, 0.25, 0.5, 0.75, 1.0]
            .map(|t| [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])])
            .into_iter()
            .find(|&point| others.iter().all(|&other| distance_to(point, other) > 1e-9))
    })
}

/// Asserts that the lines of `wall` cut at the height 1 run along the outlines of its cut
/// areas and nowhere else, so that they draw the same.
#[track_caller]
fn assert_draws_like_the_cut_areas(wall: &WallBody) {
    let Ok(PlanCut::Cut(areas)) = wall.plan_cut(1.0) else {
        panic!("the plane should cut {}", wall.entity_id);
    };
    let outlines: Vec<[[f64; 2]; 2]> = areas
        .iter()
        .flat_map(|area| {
            let polygon = &area.polygon;
            (0..polygon.len()).map(|index| [polygon[index], polygon[(index + 1) % polygon.len()]])
        })
        .collect();
    let lines: Vec<[[f64; 2]; 2]> = plan_lines(wall, 1.0)
        .iter()
        .flat_map(|line| {
            line.points
                .windows(2)
                .map(|pair| [pair[0], pair[1]])
                .collect::<Vec<_>>()
        })
        .collect();

    if let Some(point) = off(&outlines, &lines) {
        panic!(
            "{point:?} on an outline of {} lies on no line",
            wall.entity_id
        );
    }
    if let Some(point) = off(&lines, &outlines) {
        panic!(
            "{point:?} on a line of {} lies on no outline",
            wall.entity_id
        );
    }
}

#[test]
fn the_lines_draw_the_same_as_the_outlines_of_the_cut_areas() {
    assert_draws_like_the_cut_areas(&WallBody {
        axis_start: [0.0, 0.0, 0.0],
        axis_end: [4.0, 0.0, 0.0],
        ..wall()
    });

    // An L corner of layers of different priorities: the concrete of B runs through to the
    // outer face of A.
    let (a, b) = corner(
        &layered(
            "wall-a",
            [0.0, 0.0],
            [4.0, 0.0],
            &[(0.02, 100), (0.2, 500), (0.1, 800)],
        ),
        WallEnd::End,
        &layered("wall-b", [4.0, 0.0], [4.0, 3.0], &[(0.02, 100), (0.3, 900)]),
        WallEnd::Start,
    );
    assert_draws_like_the_cut_areas(&a);
    assert_draws_like_the_cut_areas(&b);

    // An oblique corner at the start of A.
    let (a, b) = corner(
        &layered(
            "wall-a",
            [0.0, 0.0],
            [4.0, 0.0],
            &[(0.05, 100), (0.1, 900), (0.05, 300)],
        ),
        WallEnd::Start,
        &layered(
            "wall-b",
            [-2.0, 2.0],
            [0.0, 0.0],
            &[(0.12, 300), (0.08, 600)],
        ),
        WallEnd::End,
    );
    assert_draws_like_the_cut_areas(&a);
    assert_draws_like_the_cut_areas(&b);

    // A T joint whose butting core cuts the plaster of the through wall away.
    let (through, butting) = tee(
        &layered("wall-a", [0.0, 0.0], [6.0, 0.0], &[(0.05, 100), (0.2, 500)]),
        &layered(
            "wall-b",
            [3.0, 0.0],
            [3.0, 3.0],
            &[(0.02, 100), (0.16, 500), (0.02, 100)],
        ),
        WallEnd::Start,
    );
    assert_draws_like_the_cut_areas(&through);
    assert_draws_like_the_cut_areas(&butting);

    // A straight wall at the corner of a quarter circle from (4, 0) to (8, 4).
    let quarter = WallBody {
        arc_angle: 90.0,
        ..layered(
            "wall-b",
            [4.0, 0.0],
            [8.0, 4.0],
            &[(0.08, 300), (0.12, 700)],
        )
    };
    let (a, b) = corner(
        &layered("wall-a", [0.0, 0.0], [4.0, 0.0], &[(0.1, 100), (0.1, 900)]),
        WallEnd::End,
        &quarter,
        WallEnd::Start,
    );
    assert_draws_like_the_cut_areas(&a);
    assert_draws_like_the_cut_areas(&b);

    // An inclined wall, cut where it leans to.
    assert_draws_like_the_cut_areas(&WallBody {
        inclination: 10.0,
        ..layered("wall-a", [0.0, 0.0], [4.0, 0.0], &[(0.1, 100), (0.2, 500)])
    });

    // A window through two layers (#331), and one in the quarter arc on its chord.
    let window = |ends| WallOpening {
        entity_id: "window-001".to_string(),
        ends,
        bottom: 0.5,
        top: 2.0,
        exterior_side: None,
        reveal: Default::default(),
        outline: None,
        pocket: None,
    };
    assert_draws_like_the_cut_areas(&WallBody {
        openings: vec![window([[1.0, 0.0], [2.2, 0.0]])],
        ..layered("wall-a", [0.0, 0.0], [4.0, 0.0], &[(0.1, 100), (0.2, 500)])
    });
    let on_the_arc = |angle: f64| [8.0 - 4.0 * angle.cos(), 4.0 * angle.sin()];
    assert_draws_like_the_cut_areas(&WallBody {
        openings: vec![window([on_the_arc(0.5), on_the_arc(0.8)])],
        ..quarter.clone()
    });
}

#[test]
fn a_splayed_reveal_bends_in_contour_and_a_rebate_shows_its_step_on_the_boundary() {
    // #343: three layers of 0.1, 0.15 and 0.05 m round the axis (faces at 0.15, 0.05, -0.1,
    // -0.15), the window outside on the left with its reveal splayed by 45° on both sides of
    // the middle of the wall (the axis) and a rebate of 0.04 m in the outer layer.
    let wall = WallBody {
        openings: vec![WallOpening {
            entity_id: "window-001".to_string(),
            ends: [[1.4, 0.0], [2.6, 0.0]],
            bottom: 0.9,
            top: 2.1,
            exterior_side: Some(WallSide::Left),
            reveal: Reveal {
                exterior_angle: 45.0,
                interior_angle: 45.0,
                rebate_depth: 0.04,
                ..Reveal::default()
            },
            outline: None,
            pocket: None,
        }],
        ..layered(
            "wall-a",
            [0.0, 0.0],
            [4.0, 0.0],
            &[(0.1, 100), (0.15, 500), (0.05, 100)],
        )
    };

    assert_draws_like_the_cut_areas(&wall);
    let lines = plan_lines(&wall, 1.0);
    let has_contour = |points: &[[f64; 2]]| {
        lines.iter().any(|line| {
            line.kind == PlanLineKind::Contour
                && line.points.len() == points.len()
                && line
                    .points
                    .iter()
                    .zip(points)
                    .all(|(p, q)| (p[0] - q[0]).abs() < 1e-9 && (p[1] - q[1]).abs() < 1e-9)
        })
    };
    // The reveal of the middle layer bends at the axis, where the hole is 1.4 to 2.6.
    assert!(
        has_contour(&[[1.3, -0.1], [1.4, 0.0], [1.35, 0.05]]),
        "{lines:#?}"
    );
    // The outer layer stands 0.04 m into the hole: contour along the boundary up to it.
    assert!(has_contour(&[[1.35, 0.05], [1.39, 0.05]]), "{lines:#?}");
}

#[test]
fn the_strip_of_a_wrapped_layer_on_a_splayed_reveal_is_contour() {
    // #302: the layers of the test above, the reveal splayed by 45° from the middle of the
    // frame (y = 0 to -0.06, bend at -0.03); the outer layer (0.15 to 0.05) wraps round into
    // the reveal, on the middle layer from y = 0.05 to the frame at y = 0, 0.1 m thick.
    let wall = WallBody {
        openings: vec![WallOpening {
            entity_id: "window-001".to_string(),
            ends: [[1.4, 0.0], [2.6, 0.0]],
            bottom: 0.9,
            top: 2.1,
            exterior_side: Some(WallSide::Left),
            reveal: Reveal {
                exterior_angle: 45.0,
                interior_angle: 45.0,
                wrap_layer: Some(0),
                frame: Some([0.0, -0.06]),
                ..Reveal::default()
            },
            outline: None,
            pocket: None,
        }],
        ..layered(
            "wall-a",
            [0.0, 0.0],
            [4.0, 0.0],
            &[(0.1, 100), (0.15, 500), (0.05, 100)],
        )
    };

    assert_draws_like_the_cut_areas(&wall);
    let lines = plan_lines(&wall, 1.0);
    let has_contour = |points: &[[f64; 2]]| {
        lines.iter().any(|line| {
            line.kind == PlanLineKind::Contour
                && line.points.len() == points.len()
                && line
                    .points
                    .iter()
                    .zip(points)
                    .all(|(p, q)| (p[0] - q[0]).abs() < 1e-9 && (p[1] - q[1]).abs() < 1e-9)
        })
    };
    assert!(
        has_contour(&[
            [1.37, 0.0],
            [1.47, 0.0],
            [1.42, 0.05],
            [1.32, 0.05],
            [1.37, 0.0]
        ]),
        "{lines:#?}"
    );
    assert!(
        has_contour(&[
            [2.53, 0.0],
            [2.63, 0.0],
            [2.68, 0.05],
            [2.58, 0.05],
            [2.53, 0.0]
        ]),
        "{lines:#?}"
    );
}

#[test]
fn a_window_the_plane_passes_through_ends_the_layers_at_its_reveals_in_contour() {
    // #331: a wall of one layer with a window from 1.4 to 2.6 shows contour along its faces
    // up to the window and across the wall at both reveals.
    let wall = WallBody {
        openings: vec![WallOpening {
            entity_id: "window-001".to_string(),
            ends: [[1.4, 0.0], [2.6, 0.0]],
            bottom: 0.9,
            top: 2.1,
            exterior_side: None,
            reveal: Default::default(),
            outline: None,
            pocket: None,
        }],
        ..layered("wall-a", [0.0, 0.0], [4.0, 0.0], &[(0.24, 100)])
    };

    let lines = plan_lines(&wall, 1.0);

    let across_at = |along: f64| {
        lines.iter().any(|line| {
            line.kind == PlanLineKind::Contour
                && line.points.len() == 2
                && line
                    .points
                    .iter()
                    .all(|point| (point[0] - along).abs() < 1e-9)
        })
    };
    assert!(across_at(1.4), "{lines:?}");
    assert!(across_at(2.6), "{lines:?}");
    assert!(
        lines
            .iter()
            .flat_map(|line| &line.points)
            .all(|point| point[0] <= 1.4 + 1e-9 || point[0] >= 2.6 - 1e-9),
        "no line within the window: {lines:?}"
    );
}
