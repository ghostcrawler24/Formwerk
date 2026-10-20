//! Neutral wall code of `geometry` (ADR 0006), through its public interface: a straight
//! wall becomes an extrusion of its footprint straight up by its height, on the side of
//! the axis its Reference Side gives.

use geometry::{GeometryError, Profile, ReferenceSide, Solid, StraightWall};

fn wall(reference_side: ReferenceSide) -> StraightWall {
    StraightWall {
        entity_id: "wall-001".to_string(),
        axis_start: [0.0, 0.0, 0.5],
        axis_end: [4.0, 0.0, 0.5],
        thickness: 0.24,
        height: 2.8,
        reference_side,
    }
}

#[test]
fn a_straight_wall_is_its_footprint_extruded_straight_up_by_its_height() {
    for (reference_side, [right_face, left_face]) in [
        (ReferenceSide::Center, [-0.12, 0.12]),
        // The axis is the left edge: the wall lies right of it, here below y = 0.
        (ReferenceSide::Left, [-0.24, 0.0]),
        (ReferenceSide::Right, [0.0, 0.24]),
    ] {
        let solid = wall(reference_side).solid();

        assert_eq!(
            solid,
            Ok(Solid::Extrude {
                profile: Profile::polygon(
                    0.5,
                    &[
                        [0.0, right_face],
                        [4.0, right_face],
                        [4.0, left_face],
                        [0.0, left_face],
                    ],
                ),
                vector: [0.0, 0.0, 2.8],
            }),
            "{reference_side:?}"
        );
    }
}

#[test]
fn a_wall_with_an_inclined_axis_has_no_solid() {
    let wall = StraightWall {
        axis_end: [4.0, 0.0, 0.6],
        ..wall(ReferenceSide::Center)
    };

    assert_eq!(
        wall.solid(),
        Err(GeometryError::InclinedWallAxis {
            entity_id: "wall-001".to_string()
        })
    );
}
