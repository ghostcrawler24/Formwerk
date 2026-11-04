//! T joints of the neutral wall code of `geometry` (ADR 0006), through its public
//! interface: a wall whose end is connected to the body of another wall ends at the near
//! face of that wall. Its layers of higher intersection priority than the layer they meet
//! reach into the other wall up to its first layer of the same or higher priority, and the
//! layers they cross are cut away there. A core layer wins against a finish whatever their
//! priorities (#179).

use geometry::{CutArea, LayerKind, PlanCut, Solid, WallBody, WallCorner, WallEnd, WallTee};

/// A wall on z = 0 from `start` to `end`, 3 m high, with the layers `(thickness, priority)`
/// from its left face to its right one, each of the Building Material `material-<index>`,
/// and its axis in the middle.
fn wall(entity_id: &str, start: [f64; 2], end: [f64; 2], layers: &[(f64, u32)]) -> WallBody {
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

/// `through` and `butting` with the T joint of the end `end` of `butting` at the body of
/// `through`, as each of them sees it.
fn connect(through: &WallBody, butting: &WallBody, end: WallEnd) -> (WallBody, WallBody) {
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

/// The cut areas of `wall` at the height 1.
fn cut_areas(wall: &WallBody) -> Vec<CutArea> {
    match wall.plan_cut(1.0) {
        Ok(PlanCut::Cut(areas)) => areas,
        other => panic!("the plane should cut {}: {other:?}", wall.entity_id),
    }
}

fn cut_polygons(wall: &WallBody) -> Vec<Vec<[f64; 2]>> {
    cut_areas(wall)
        .into_iter()
        .map(|area| area.polygon)
        .collect()
}

#[track_caller]
fn assert_polygons(actual: &[Vec<[f64; 2]>], expected: &[&[[f64; 2]]]) {
    let close = actual.len() == expected.len()
        && actual.iter().zip(expected).all(|(a, e)| {
            a.len() == e.len()
                && a.iter()
                    .zip(e.iter())
                    .all(|(a, e)| (a[0] - e[0]).abs() < 1e-9 && (a[1] - e[1]).abs() < 1e-9)
        });
    assert!(close, "polygons\n  {actual:?}\nshould be\n  {expected:?}");
}

/// Total footprint area of each layer solid of `wall`, its pieces added up.
fn layer_areas(wall: &WallBody) -> Vec<f64> {
    fn area(solid: &Solid) -> f64 {
        match solid {
            Solid::Extrude { profile, .. } => profile.area(),
            Solid::Union(first, second) => area(first) + area(second),
            other => panic!("a layer should be extrusions: {other:?}"),
        }
    }
    wall.layer_solids()
        .expect("the wall should have solids")
        .iter()
        .map(area)
        .collect()
}

#[test]
fn a_butting_wall_ends_at_the_near_face_of_the_through_wall() {
    // The through wall along x, 0.2 thick around its axis; the butting wall comes down
    // from (3, 3) and ends on the axis of the through wall.
    let through = wall("wall-a", [0.0, 0.0], [6.0, 0.0], &[(0.2, 500)]);
    let butting = wall("wall-b", [3.0, 3.0], [3.0, 0.0], &[(0.2, 500)]);

    let (through, butting) = connect(&through, &butting, WallEnd::End);

    assert_polygons(
        &cut_polygons(&butting),
        &[&[[2.9, 3.0], [2.9, 0.1], [3.1, 0.1], [3.1, 3.0]]],
    );
    assert_polygons(
        &cut_polygons(&through),
        &[&[[0.0, -0.1], [6.0, -0.1], [6.0, 0.1], [0.0, 0.1]]],
    );
}

#[test]
fn a_layer_of_higher_priority_reaches_into_the_through_wall_up_to_its_first_layer_of_the_same_priority()
 {
    // The through wall: plaster (0.05, priority 100) on its left face (+y), core (0.2,
    // priority 500); its faces at y = 0.125, 0.075 and -0.125. The butting wall from its
    // start at (3, 3): plaster, core, plaster.
    let through = wall("wall-a", [0.0, 0.0], [6.0, 0.0], &[(0.05, 100), (0.2, 500)]);
    let butting = wall(
        "wall-b",
        [3.0, 0.0],
        [3.0, 3.0],
        &[(0.02, 100), (0.16, 500), (0.02, 100)],
    );

    let (through, butting) = connect(&through, &butting, WallEnd::Start);

    // Running up +y, the butting wall's left face lies at x = 2.9. Its plaster ends at the
    // through wall's face; its core reaches through the plaster up to the core.
    assert_polygons(
        &cut_polygons(&butting),
        &[
            &[[2.92, 0.125], [2.92, 3.0], [2.9, 3.0], [2.9, 0.125]],
            &[[3.08, 0.075], [3.08, 3.0], [2.92, 3.0], [2.92, 0.075]],
            &[[3.1, 0.125], [3.1, 3.0], [3.08, 3.0], [3.08, 0.125]],
        ],
    );
    // The through wall's plaster is cut away where the core passes, in two pieces.
    assert_polygons(
        &cut_polygons(&through),
        &[
            &[[0.0, 0.075], [2.92, 0.075], [2.92, 0.125], [0.0, 0.125]],
            &[[3.08, 0.075], [6.0, 0.075], [6.0, 0.125], [3.08, 0.125]],
            &[[0.0, -0.125], [6.0, -0.125], [6.0, 0.075], [0.0, 0.075]],
        ],
    );
    let plaster_pieces: Vec<Vec<usize>> = cut_areas(&through)
        .into_iter()
        .map(|area| area.layers)
        .collect();
    assert_eq!(plaster_pieces, vec![vec![0], vec![0], vec![1]]);

    // One solid per layer; the plaster's pieces together.
    let areas = layer_areas(&through);
    assert_eq!(areas.len(), 2);
    assert!((areas[0] - 0.05 * (6.0 - 0.16)).abs() < 1e-9, "{areas:?}");
    assert!((areas[1] - 0.2 * 6.0).abs() < 1e-9, "{areas:?}");
}

#[test]
fn a_layer_of_higher_priority_than_every_layer_of_the_through_wall_reaches_through_it() {
    let through = wall("wall-a", [0.0, 0.0], [6.0, 0.0], &[(0.2, 100)]);
    let butting = wall("wall-b", [2.0, -3.0], [2.0, 0.0], &[(0.2, 900)]);

    let (through, butting) = connect(&through, &butting, WallEnd::End);

    // Coming from -y, the butting wall reaches to the far face y = 0.1.
    assert_polygons(
        &cut_polygons(&butting),
        &[&[[2.1, -3.0], [2.1, 0.1], [1.9, 0.1], [1.9, -3.0]]],
    );
    assert_polygons(
        &cut_polygons(&through),
        &[
            &[[0.0, -0.1], [1.9, -0.1], [1.9, 0.1], [0.0, 0.1]],
            &[[2.1, -0.1], [6.0, -0.1], [6.0, 0.1], [2.1, 0.1]],
        ],
    );
}

#[test]
fn an_oblique_butting_wall_ends_on_the_near_face() {
    // At 45 degrees from (2, 2) down to (4, 0) on the axis of the through wall.
    let through = wall("wall-a", [0.0, 0.0], [6.0, 0.0], &[(0.2, 500)]);
    let butting = wall(
        "wall-b",
        [2.0, 2.0],
        [4.0, 0.0],
        &[(0.2 * 2f64.sqrt(), 500)],
    );

    let (_, butting) = connect(&through, &butting, WallEnd::End);

    // Its faces lie 0.1·√2 beside the axis, through (1.9, 1.9) and (2.1, 2.1); they meet
    // the near face y = 0.1.
    assert_polygons(
        &cut_polygons(&butting),
        &[&[[1.9, 1.9], [3.7, 0.1], [4.1, 0.1], [2.1, 2.1]]],
    );
}

/// `wall` with the Schichtart `kinds` of its layers, from its left face to its right one.
fn with_kinds(wall: WallBody, kinds: &[LayerKind]) -> WallBody {
    WallBody {
        layer_kinds: kinds.to_vec(),
        ..wall
    }
}

/// The through wall along x with plaster (0.05, priority 900) on its left face (+y) and a
/// layer (0.2, priority 500) of the kind `through_kind`, its faces at y = 0.125, 0.075 and
/// -0.125; the butting wall from (3, 3) down to its axis with plaster (0.02, priority 950),
/// a layer (0.16, priority 300) of the kind `middle_kind` and plaster again.
fn tee_of_plasters_of_high_priority(
    through_kind: LayerKind,
    middle_kind: LayerKind,
) -> (WallBody, WallBody) {
    let through = with_kinds(
        wall("wall-a", [0.0, 0.0], [6.0, 0.0], &[(0.05, 900), (0.2, 500)]),
        &[LayerKind::Finish, through_kind],
    );
    let butting = with_kinds(
        wall(
            "wall-b",
            [3.0, 3.0],
            [3.0, 0.0],
            &[(0.02, 950), (0.16, 300), (0.02, 950)],
        ),
        &[LayerKind::Finish, middle_kind, LayerKind::Finish],
    );
    connect(&through, &butting, WallEnd::End)
}

#[test]
fn a_finish_of_higher_priority_ends_at_the_core_and_a_core_passes_a_finish() {
    let (through, butting) = tee_of_plasters_of_high_priority(LayerKind::Core, LayerKind::Core);

    // Running down -y, the butting wall's left face lies at x = 3.1. Its plasters reach
    // through the plaster of lower priority but not into the core; its core of lower
    // priority than that plaster passes it anyway and ends at the other core.
    assert_polygons(
        &cut_polygons(&butting),
        &[
            &[[3.08, 3.0], [3.08, 0.075], [3.1, 0.075], [3.1, 3.0]],
            &[[2.92, 3.0], [2.92, 0.075], [3.08, 0.075], [3.08, 3.0]],
            &[[2.9, 3.0], [2.9, 0.075], [2.92, 0.075], [2.92, 3.0]],
        ],
    );
    // The through wall's plaster is cut away where the butting wall passes; its core stays.
    assert_polygons(
        &cut_polygons(&through),
        &[
            &[[0.0, 0.075], [2.9, 0.075], [2.9, 0.125], [0.0, 0.125]],
            &[[3.1, 0.075], [6.0, 0.075], [6.0, 0.125], [3.1, 0.125]],
            &[[0.0, -0.125], [6.0, -0.125], [6.0, 0.075], [0.0, 0.075]],
        ],
    );
}

#[test]
fn a_finish_reaches_through_other_layers_of_lower_priority_as_before() {
    let (_, butting) = tee_of_plasters_of_high_priority(LayerKind::Other, LayerKind::Other);

    // The plasters reach through both layers to the far face; the middle layer of lower
    // priority than the plaster ends at the near face.
    assert_polygons(
        &cut_polygons(&butting),
        &[
            &[[3.08, 3.0], [3.08, -0.125], [3.1, -0.125], [3.1, 3.0]],
            &[[2.92, 3.0], [2.92, 0.125], [3.08, 0.125], [3.08, 3.0]],
            &[[2.9, 3.0], [2.9, -0.125], [2.92, -0.125], [2.92, 3.0]],
        ],
    );
}

/// A multi-layer wall along x to its L corner at (4, 0) with `partner`, which runs up from
/// there, and a wall of one layer (0.24, core of priority 300) butting into it from above,
/// its axis at x = `butting_x`: the two of them as each sees its joints. The multi-layer
/// wall has plaster (0.02, finish, priority 100) on its left face (+y), inside the corner,
/// and a core (0.2, priority 500); its faces lie at y = 0.11, 0.09 and -0.11.
fn tee_beside_a_corner(partner: &WallBody, butting_x: f64) -> (WallBody, WallBody) {
    let through = with_kinds(
        wall("wall-a", [0.0, 0.0], [4.0, 0.0], &[(0.02, 100), (0.2, 500)]),
        &[LayerKind::Finish, LayerKind::Core],
    );
    let butting = with_kinds(
        wall("wall-c", [butting_x, 3.0], [butting_x, 0.0], &[(0.24, 300)]),
        &[LayerKind::Core],
    );
    let (mut through, butting) = connect(&through, &butting, WallEnd::End);
    through.corners.push(WallCorner {
        end: WallEnd::End,
        partner: partner.clone(),
        partner_end: WallEnd::Start,
    });
    (through, butting)
}

#[test]
fn a_wall_butting_flush_with_the_inner_face_of_the_corner_partner_leaves_no_empty_piece() {
    // The partner is concrete (0.24, core of priority 900) around its axis x = 4, its inner
    // face at x = 3.88; the butting wall lies flush against it, its faces at x = 3.64 and
    // 3.88 (#191).
    let partner = with_kinds(
        wall("wall-b", [4.0, 0.0], [4.0, 3.0], &[(0.24, 900)]),
        &[LayerKind::Core],
    );
    let (through, butting) = tee_beside_a_corner(&partner, 3.76);

    // The plaster ends at the partner's inner face, and the butting wall passes it up to the
    // core right there: the plaster keeps its piece left of the butting wall and none of no
    // length right of it; the core runs to the partner.
    assert_polygons(
        &cut_polygons(&through),
        &[
            &[[0.0, 0.09], [3.64, 0.09], [3.64, 0.11], [0.0, 0.11]],
            &[[0.0, -0.11], [3.88, -0.11], [3.88, 0.09], [0.0, 0.09]],
        ],
    );
    assert_polygons(
        &cut_polygons(&butting),
        &[&[[3.64, 3.0], [3.64, 0.09], [3.88, 0.09], [3.88, 3.0]]],
    );
    let plaster_area = layer_areas(&through)[0];
    assert!((plaster_area - 0.02 * 3.64).abs() < 1e-9, "{plaster_area}");
}

#[test]
fn the_piece_of_a_layer_between_a_flush_butting_wall_and_the_mitre_is_a_triangle() {
    // The partner has the layers of the through wall (plaster inside the corner), around its
    // axis x = 4: the plasters meet on the mitre from (3.89, 0.11) to (3.91, 0.09). The
    // butting wall lies flush against the partner's inner face x = 3.89 (#191).
    let partner = with_kinds(
        wall("wall-b", [4.0, 0.0], [4.0, 3.0], &[(0.02, 100), (0.2, 500)]),
        &[LayerKind::Finish, LayerKind::Core],
    );
    let (through, _) = tee_beside_a_corner(&partner, 3.77);

    // Right of the butting wall the plaster keeps the triangle up to the mitre, without a
    // side of no length on its left face.
    let plaster: Vec<Vec<[f64; 2]>> = cut_areas(&through)
        .into_iter()
        .filter(|area| area.layers == [0])
        .map(|area| area.polygon)
        .collect();
    assert_polygons(
        &plaster,
        &[
            &[[0.0, 0.09], [3.65, 0.09], [3.65, 0.11], [0.0, 0.11]],
            &[[3.89, 0.09], [3.91, 0.09], [3.89, 0.11]],
        ],
    );
}
