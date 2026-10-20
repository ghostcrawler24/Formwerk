//! Neutral wall code of `geometry` (ADR 0006), through its public interface: a straight
//! wall becomes one extrusion per layer, each its strip of the footprint straight up by the
//! wall's height, on the side of the axis its Reference Side gives.

use geometry::{GeometryError, Profile, ReferenceSide, Solid, StraightWall};

fn wall(reference_side: ReferenceSide) -> StraightWall {
    StraightWall {
        entity_id: "wall-001".to_string(),
        axis_start: [0.0, 0.0, 0.5],
        axis_end: [4.0, 0.0, 0.5],
        arc_angle: 0.0,
        layer_thicknesses: vec![0.24],
        layer_materials: vec![None],
        height: 2.8,
        reference_side,
    }
}

/// A solid of a straight wall along x from 0 to 4: its footprint from `right` to `left`
/// across the axis, extruded by 2.8 from z = 0.5.
fn strip(right: f64, left: f64) -> Solid {
    Solid::Extrude {
        profile: Profile::polygon(0.5, &[[0.0, right], [4.0, right], [4.0, left], [0.0, left]]),
        vector: [0.0, 0.0, 2.8],
    }
}

#[test]
fn a_wall_of_one_layer_is_its_footprint_extruded_straight_up_by_its_height() {
    for (reference_side, [right_face, left_face]) in [
        (ReferenceSide::Center, [-0.12, 0.12]),
        // The axis is the left edge: the wall lies right of it, here below y = 0.
        (ReferenceSide::Left, [-0.24, 0.0]),
        (ReferenceSide::Right, [0.0, 0.24]),
    ] {
        let solids = wall(reference_side).layer_solids();

        assert_eq!(
            solids,
            Ok(vec![strip(right_face, left_face)]),
            "{reference_side:?}"
        );
    }
}

#[test]
fn the_layers_of_a_wall_lie_next_to_each_other_without_gap_from_its_left_face_to_its_right() {
    let wall = StraightWall {
        layer_thicknesses: vec![0.25, 0.5, 0.125],
        ..wall(ReferenceSide::Left)
    };

    let solids = wall.layer_solids();

    // The axis is the left face at y = 0; the 0.875 m wall lies right of it, below y = 0.
    assert_eq!(wall.thickness(), 0.875);
    assert_eq!(
        solids,
        Ok(vec![
            strip(-0.25, 0.0),
            strip(-0.75, -0.25),
            strip(-0.875, -0.75),
        ])
    );
}

#[test]
fn a_wall_with_an_inclined_axis_has_no_solid() {
    let wall = StraightWall {
        axis_end: [4.0, 0.0, 0.6],
        arc_angle: 0.0,
        ..wall(ReferenceSide::Center)
    };

    assert_eq!(
        wall.layer_solids(),
        Err(GeometryError::InclinedWallAxis {
            entity_id: "wall-001".to_string()
        })
    );
}
