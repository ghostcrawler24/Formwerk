//! Inclined walls in the neutral wall code of `geometry` (ADR 0006), through its public
//! interface: a wall leaning across its axis is each layer's strip of the footprint
//! extruded along the leaning vector, its top edge horizontal and its height measured
//! vertically; its plan cut is its footprint moved by the lean up to the cut plane.

use geometry::{CutArea, PlanCut, Profile, Solid, WallBody};

/// The inclination (degrees) whose tangent is 0.25: the top moves 0.25 m across per metre
/// of height.
fn quarter_lean() -> f64 {
    0.25_f64.atan().to_degrees()
}

/// A wall along x from 0 to 4 on z = 0.5, 2.8 high, its axis its left face (the layers lie
/// below y = 0, to its right): plaster 0.25, concrete 0.5.
fn wall(inclination: f64) -> WallBody {
    WallBody {
        openings: Vec::new(),
        entity_id: "wall-001".to_string(),
        axis_start: [0.0, 0.0, 0.5],
        axis_end: [4.0, 0.0, 0.5],
        arc_angle: 0.0,
        layer_thicknesses: vec![0.25, 0.5],
        layer_materials: vec![
            Some("material-plaster".to_string()),
            Some("material-concrete".to_string()),
        ],
        height: 2.8,
        reference_offset: 0.0,
        inclination,
        layer_priorities: Vec::new(),
        corners: Vec::new(),
        tees: Vec::new(),
        layer_kinds: Vec::new(),
    }
}

fn strip(right: f64, left: f64) -> Vec<[f64; 2]> {
    vec![[0.0, right], [4.0, right], [4.0, left], [0.0, left]]
}

fn assert_close(actual: &[f64], expected: &[f64], what: &str) {
    assert_eq!(actual.len(), expected.len(), "{what}");
    for (a, e) in actual.iter().zip(expected) {
        assert!(
            (a - e).abs() < 1e-9,
            "{what}: {actual:?} is not {expected:?}"
        );
    }
}

fn assert_polygon(actual: &[[f64; 2]], expected: &[[f64; 2]], what: &str) {
    assert_close(&actual.concat(), &expected.concat(), what);
}

#[test]
fn an_inclined_wall_extrudes_each_layer_along_the_leaning_vector_with_its_height_vertical() {
    let solids = wall(quarter_lean())
        .layer_solids()
        .expect("an inclined wall has solids");

    // Positive inclination tilts the top to the right of the axis, here towards -y:
    // 2.8 m high, 0.25 m across per metre.
    let expected = [strip(-0.25, 0.0), strip(-0.75, -0.25)];
    assert_eq!(solids.len(), 2);
    for (solid, footprint) in solids.iter().zip(&expected) {
        let Solid::Extrude {
            profile, vector, ..
        } = solid
        else {
            panic!("a layer is an extrusion: {solid:?}");
        };
        assert_eq!(profile, &Profile::polygon(0.5, footprint));
        assert_close(vector, &[0.0, -0.7, 2.8], "leaning vector");
    }
}

#[test]
fn a_negative_inclination_tilts_the_top_to_the_left() {
    let solids = wall(-quarter_lean())
        .layer_solids()
        .expect("an inclined wall has solids");

    let Solid::Extrude { vector, .. } = &solids[0] else {
        panic!("a layer is an extrusion");
    };
    assert_close(vector, &[0.0, 0.7, 2.8], "leaning vector");
}

#[test]
fn the_plan_cut_of_an_inclined_wall_is_its_footprint_moved_by_the_lean_up_to_the_plane() {
    // The plane lies 1.2 m above the bottom: the cut is 0.3 m right of the footprint.
    let Ok(PlanCut::Cut(areas)) = wall(quarter_lean()).plan_cut(1.7) else {
        panic!("the plane cuts the wall");
    };

    let expected = [
        (vec![0], "material-plaster", strip(-0.55, -0.3)),
        (vec![1], "material-concrete", strip(-1.05, -0.55)),
    ];
    assert_eq!(areas.len(), 2);
    for (
        CutArea {
            layers,
            material,
            polygon,
        },
        (e_layers, e_material, e_polygon),
    ) in areas.iter().zip(&expected)
    {
        assert_eq!(layers, e_layers);
        assert_eq!(material.as_deref(), Some(*e_material));
        assert_polygon(polygon, e_polygon, e_material);
    }
}

#[test]
fn an_inclined_wall_below_the_plane_shows_the_outline_of_its_bottom_and_top_seen_from_above() {
    let Ok(PlanCut::Below(outline)) = wall(quarter_lean()).plan_cut(10.0) else {
        panic!("the wall lies below the plane");
    };

    // Bottom from -0.75 to 0, top 0.7 m further right: from -1.45 to -0.7.
    assert_polygon(&outline, &strip(-1.45, 0.0), "outline");
}
