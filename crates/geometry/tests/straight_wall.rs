//! Neutral wall code of `geometry` (ADR 0006), through its public interface: a straight
//! wall becomes one extrusion per layer, each its strip of the footprint straight up by the
//! wall's height, its left face as far from the axis as its reference line lies.

use geometry::{FaceNames, GeometryError, Profile, Solid, WallBody};

/// A wall of 0.24 along x from 0 to 4 whose axis lies `reference_offset` from its left face.
fn wall(reference_offset: f64) -> WallBody {
    WallBody {
        openings: Vec::new(),
        entity_id: "wall-001".to_string(),
        axis_start: [0.0, 0.0, 0.5],
        axis_end: [4.0, 0.0, 0.5],
        arc_angle: 0.0,
        layer_thicknesses: vec![0.24],
        layer_materials: vec![None],
        layer_priorities: Vec::new(),
        height: 2.8,
        reference_offset,
        corners: Vec::new(),
        tees: Vec::new(),
        layer_kinds: Vec::new(),
        inclination: 0.0,
    }
}

/// A solid of a straight wall along x from 0 to 4: its footprint from `right` to `left`
/// across the axis, extruded by 2.8 from z = 0.5, its right and left face named `faces`.
fn strip(right: f64, left: f64, faces: [&str; 2]) -> Solid {
    Solid::Extrude {
        profile: Profile::polygon(0.5, &[[0.0, right], [4.0, right], [4.0, left], [0.0, left]]),
        vector: [0.0, 0.0, 2.8],
        names: FaceNames {
            edges: [faces[0], "end", faces[1], "start"]
                .map(String::from)
                .to_vec(),
            bottom: "bottom".to_string(),
            top: "top".to_string(),
        },
    }
}

/// The names of the right and the left face of the layers of a wall with three layers.
const FIRST: [&str; 2] = ["boundary-1", "left"];
const MIDDLE: [&str; 2] = ["boundary-2", "boundary-1"];
const LAST: [&str; 2] = ["right", "boundary-2"];

#[test]
fn a_wall_of_one_layer_is_its_footprint_extruded_straight_up_by_its_height() {
    for (reference_offset, [right_face, left_face]) in [
        // In the middle.
        (0.12, [-0.12, 0.12]),
        // The axis is the left edge: the wall lies right of it, here below y = 0.
        (0.0, [-0.24, 0.0]),
        // The axis is the right edge.
        (0.24, [0.0, 0.24]),
        // Anywhere in between, e.g. a free reference line.
        (0.09, [-0.15, 0.09]),
    ] {
        let solids = wall(reference_offset).layer_solids();

        assert_eq!(
            solids,
            Ok(vec![strip(right_face, left_face, ["right", "left"])]),
            "{reference_offset}"
        );
    }
}

#[test]
fn the_layers_of_a_wall_lie_next_to_each_other_without_gap_from_its_left_face_to_its_right() {
    let wall = WallBody {
        layer_thicknesses: vec![0.25, 0.5, 0.125],
        ..wall(0.0)
    };

    let solids = wall.layer_solids();

    // The axis is the left face at y = 0; the 0.875 m wall lies right of it, below y = 0.
    assert_eq!(wall.thickness(), 0.875);
    assert_eq!(
        solids,
        Ok(vec![
            strip(-0.25, 0.0, FIRST),
            strip(-0.75, -0.25, MIDDLE),
            strip(-0.875, -0.75, LAST),
        ])
    );
}

#[test]
fn a_reference_line_on_a_layer_boundary_puts_the_layers_left_of_it_to_the_left_of_the_axis() {
    // The boundary between the first and the second layer, 0.25 from the left face.
    let wall = WallBody {
        layer_thicknesses: vec![0.25, 0.5, 0.125],
        ..wall(0.25)
    };

    assert_eq!(wall.faces_across_axis(), [-0.625, 0.25]);
    assert_eq!(
        wall.layer_solids(),
        Ok(vec![
            strip(0.0, 0.25, FIRST),
            strip(-0.5, 0.0, MIDDLE),
            strip(-0.625, -0.5, LAST),
        ])
    );
}

#[test]
fn a_wall_with_an_inclined_axis_has_no_solid() {
    let wall = WallBody {
        axis_end: [4.0, 0.0, 0.6],
        arc_angle: 0.0,
        ..wall(0.12)
    };

    assert_eq!(
        wall.layer_solids(),
        Err(GeometryError::InclinedWallAxis {
            entity_id: "wall-001".to_string()
        })
    );
}
