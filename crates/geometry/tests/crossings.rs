//! An X of two T joints in the neutral wall code of `geometry` (#209): two walls butt into
//! a through wall at the same place from both sides. Where their layers would overlap in
//! the through wall they are cut against each other like the cells of an L corner: the
//! Schichtart before the priority, the higher one gets the overlap, and between layers of
//! the same rank the middle between the two near faces divides it. The through wall is cut
//! away there once.

use geometry::{CutArea, LayerKind, PlanCut, Solid, WallBody, WallEnd, WallTee};
use project_kernel::{derive_wall_parameters, load_project};
use serde_json::json;

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// A wall on z = 0 from `start` to `end`, 3 m high, with the layers `(thickness, priority)`
/// from its left face to its right one, each of the Building Material `<id>-material-<index>`,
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

/// `wall` with the Schichtart `kinds` of its layers, from its left face to its right one.
fn with_kinds(wall: WallBody, kinds: &[LayerKind]) -> WallBody {
    WallBody {
        layer_kinds: kinds.to_vec(),
        ..wall
    }
}

/// `through` and the walls `butting`, each butting with its end `End` into the body of
/// `through`, as each of them sees its joints, like [`WallBody::joined`]: the through wall
/// a butting wall sees knows all walls butting into it.
fn connect(through: &WallBody, butting: &[&WallBody]) -> (WallBody, Vec<WallBody>) {
    let mut joined_through = through.clone();
    joined_through.tees = butting
        .iter()
        .map(|wall| WallTee::Receives {
            partner: (*wall).clone(),
            partner_end: WallEnd::End,
        })
        .collect();
    let joined_butting = butting
        .iter()
        .map(|wall| {
            let mut joined = (*wall).clone();
            joined.tees.push(WallTee::Butts {
                end: WallEnd::End,
                through: joined_through.clone(),
            });
            joined
        })
        .collect();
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

/// Area of a polygon.
fn polygon_area(polygon: &[[f64; 2]]) -> f64 {
    (0..polygon.len())
        .map(|corner| {
            let [x1, y1] = polygon[corner];
            let [x2, y2] = polygon[(corner + 1) % polygon.len()];
            x1 * y2 - x2 * y1
        })
        .sum::<f64>()
        .abs()
        / 2.0
}

/// The area of all cut areas of `walls` together.
fn total_cut_area(walls: &[&WallBody]) -> f64 {
    walls
        .iter()
        .flat_map(|wall| cut_areas(wall))
        .map(|area| polygon_area(&area.polygon))
        .sum()
}

#[test]
fn layers_of_the_same_priority_meet_in_the_middle_of_the_through_wall() {
    // The through wall along x, 0.2 thick around its axis (priority 100); the two butting
    // walls (0.2, priority 900) would each reach through it to its far face, one from
    // (3, 3) and one from (3, -3).
    let through = wall("wall-a", [0.0, 0.0], [6.0, 0.0], &[(0.2, 100)]);
    let above = wall("wall-b", [3.0, 3.0], [3.0, 0.0], &[(0.2, 900)]);
    let below = wall("wall-c", [3.0, -3.0], [3.0, 0.0], &[(0.2, 900)]);

    let (through, butting) = connect(&through, &[&above, &below]);
    let [above, below] = butting.as_slice() else {
        unreachable!()
    };

    assert_polygons(
        &cut_polygons(above),
        &[&[[2.9, 3.0], [2.9, 0.0], [3.1, 0.0], [3.1, 3.0]]],
    );
    assert_polygons(
        &cut_polygons(below),
        &[&[[3.1, -3.0], [3.1, 0.0], [2.9, 0.0], [2.9, -3.0]]],
    );
    // Cut away once, between the faces of the butting walls.
    assert_polygons(
        &cut_polygons(&through),
        &[
            &[[0.0, -0.1], [2.9, -0.1], [2.9, 0.1], [0.0, 0.1]],
            &[[3.1, -0.1], [6.0, -0.1], [6.0, 0.1], [3.1, 0.1]],
        ],
    );
    let walls = 0.2 * 6.0 + 2.0 * 0.2 * (3.0 - 0.1);
    let total = total_cut_area(&[&through, above, below]);
    assert!((total - walls).abs() < 1e-9, "{total} should be {walls}");
}

#[test]
fn walls_of_a_project_joined_to_an_x_meet_in_the_middle() {
    // `wall-a` of plaster (0.2, priority 200) along x; `wall-b` from (3, 3) and `wall-c`
    // from (3, -3), both masonry (0.2, priority 800), end on its body at (3, 0).
    let fixture = ProjectFixture::empty_project();
    for (path, text) in [
        (
            "cad/building-materials.json",
            include_str!("../../../fixtures/valid-multilayer-joints/cad/building-materials.json"),
        ),
        (
            "cad/hatch-patterns.json",
            include_str!("../../../fixtures/valid-multilayer-joints/cad/hatch-patterns.json"),
        ),
        (
            "cad/surfaces.json",
            include_str!("../../../fixtures/valid-multilayer-joints/cad/surfaces.json"),
        ),
        (
            "cad/pen-sets.json",
            include_str!("../../../fixtures/valid-multilayer-joints/cad/pen-sets.json"),
        ),
    ] {
        fixture.write(path, text);
    }
    let write_wall = |id: &str, axis: [[f64; 3]; 2], material: &str, connections| {
        let record = json!({
            "id": id,
            "recordSchemaVersion": 1,
            "type": "wall",
            "role": "block",
            "layerRef": "layer-001",
            "references": { "baseStorey": "storey-ground", "connections": connections },
            "placement": { "coordinateFrame": "project", "axis": axis },
            "parameters": { "height": 2.8, "thickness": 0.2, "materialRef": material }
        });
        fixture.write(&format!("objects/{id}/object.json"), record.to_string());
    };
    write_wall(
        "wall-a",
        [[0.0, 0.0, 0.0], [6.0, 0.0, 0.0]],
        "material-white-plaster",
        json!({ "body": [
            { "wallRef": "wall-b", "end": "end" },
            { "wallRef": "wall-c", "end": "end" }
        ] }),
    );
    for (id, start_y) in [("wall-b", 3.0), ("wall-c", -3.0)] {
        write_wall(
            id,
            [[3.0, start_y, 0.0], [3.0, 0.0, 0.0]],
            "material-masonry",
            json!({ "end": [{ "wallRef": "wall-a", "end": "body" }] }),
        );
    }
    let walls = derive_wall_parameters(&load_project(fixture.path()).unwrap());
    let joined = |id: &str| {
        let wall = walls
            .iter()
            .find(|wall| wall.entity_id() == id)
            .expect("the wall should have typed parameters");
        WallBody::joined(wall, &walls)
    };

    assert_polygons(
        &cut_polygons(&joined("wall-b")),
        &[&[[2.9, 3.0], [2.9, 0.0], [3.1, 0.0], [3.1, 3.0]]],
    );
    assert_polygons(
        &cut_polygons(&joined("wall-c")),
        &[&[[3.1, -3.0], [3.1, 0.0], [2.9, 0.0], [2.9, -3.0]]],
    );
    assert_polygons(
        &cut_polygons(&joined("wall-a")),
        &[
            &[[0.0, -0.1], [2.9, -0.1], [2.9, 0.1], [0.0, 0.1]],
            &[[3.1, -0.1], [6.0, -0.1], [6.0, 0.1], [3.1, 0.1]],
        ],
    );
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
fn the_layer_of_higher_priority_gets_the_overlap() {
    // The wall from above is narrower (0.1, priority 900) than the one from below (0.2,
    // priority 800); both would reach through the through wall (0.2, priority 100).
    let through = wall("wall-a", [0.0, 0.0], [6.0, 0.0], &[(0.2, 100)]);
    let above = wall("wall-b", [3.0, 3.0], [3.0, 0.0], &[(0.1, 900)]);
    let below = wall("wall-c", [3.0, -3.0], [3.0, 0.0], &[(0.2, 800)]);

    let (through, butting) = connect(&through, &[&above, &below]);
    let [above, below] = butting.as_slice() else {
        unreachable!()
    };

    // The wall from above reaches to the far face; the one from below ends at its near face
    // where the other passes and reaches through beside it.
    assert_polygons(
        &cut_polygons(above),
        &[&[[2.95, 3.0], [2.95, -0.1], [3.05, -0.1], [3.05, 3.0]]],
    );
    assert_polygons(
        &cut_polygons(below),
        &[&[
            [3.1, -3.0],
            [3.1, 0.1],
            [3.05, 0.1],
            [3.05, -0.1],
            [2.95, -0.1],
            [2.95, 0.1],
            [2.9, 0.1],
            [2.9, -3.0],
        ]],
    );
    // Cut away once, as wide as the wider wall.
    assert_polygons(
        &cut_polygons(&through),
        &[
            &[[0.0, -0.1], [2.9, -0.1], [2.9, 0.1], [0.0, 0.1]],
            &[[3.1, -0.1], [6.0, -0.1], [6.0, 0.1], [3.1, 0.1]],
        ],
    );
    let walls = 0.2 * 6.0 + 0.1 * (3.0 - 0.1) + 0.2 * (3.0 - 0.1);
    let total = total_cut_area(&[&through, above, below]);
    assert!((total - walls).abs() < 1e-9, "{total} should be {walls}");

    // In 3D one solid per layer, together as large as the cut areas.
    let solids: Vec<f64> = [&through, above, below]
        .iter()
        .flat_map(|wall| layer_areas(wall))
        .collect();
    assert_eq!(solids.len(), 3);
    let total_solids: f64 = solids.iter().sum();
    assert!((total_solids - walls).abs() < 1e-9, "{solids:?}");
}

#[test]
fn a_core_gets_the_overlap_against_a_finish_of_higher_priority() {
    // From above a finish (priority 900), from below a core (priority 300); both would
    // reach through the through wall (0.2, another layer of priority 100).
    let through = with_kinds(
        wall("wall-a", [0.0, 0.0], [6.0, 0.0], &[(0.2, 100)]),
        &[LayerKind::Other],
    );
    let above = with_kinds(
        wall("wall-b", [3.0, 3.0], [3.0, 0.0], &[(0.2, 900)]),
        &[LayerKind::Finish],
    );
    let below = with_kinds(
        wall("wall-c", [3.0, -3.0], [3.0, 0.0], &[(0.2, 300)]),
        &[LayerKind::Core],
    );

    let (through, butting) = connect(&through, &[&above, &below]);
    let [above, below] = butting.as_slice() else {
        unreachable!()
    };

    assert_polygons(
        &cut_polygons(above),
        &[&[[2.9, 3.0], [2.9, 0.1], [3.1, 0.1], [3.1, 3.0]]],
    );
    assert_polygons(
        &cut_polygons(below),
        &[&[[3.1, -3.0], [3.1, 0.1], [2.9, 0.1], [2.9, -3.0]]],
    );
    let walls = 0.2 * 6.0 + 2.0 * 0.2 * (3.0 - 0.1);
    let total = total_cut_area(&[&through, above, below]);
    assert!((total - walls).abs() < 1e-9, "{total} should be {walls}");
}
