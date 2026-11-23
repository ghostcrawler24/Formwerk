//! Bogen und Kreis in der Wandebene (#439): the outline of an arched or round window
//! (`project_kernel::ShapeOutline`) as a profile upright in its wall, and the prisms the hole,
//! the frame and the glass of such a window are built from. A profile in the plane of the wall
//! lies along the chord of the opening from its first end and up in absolute z; it extrudes
//! across the wall as a [`Solid::Placed`].

use project_kernel::{OutlineKind, ShapeOutline};

use crate::{FaceNames, Placement, Profile, Segment, Solid};

/// Lengths shorter than this are left out of a profile (metres): the sides below the
/// springline of an arch that springs at its bottom.
const SHORTEST_SIDE: f64 = 1e-6;

/// The side of a [`ShapeOutline`] a segment of its profile runs along: its bottom, its side at
/// the end of the chord, its curved or straight top and its side at the start of the chord. A
/// circle has a lower half (`Bottom`) and an upper one (`Top`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OutlineSide {
    Bottom,
    End,
    Top,
    Start,
}

/// The outline as a closed profile in its own plane (x along, y up), counter-clockwise, at
/// the height 0, and the side each of its segments runs along: the bottom, the side at the
/// end up to the springline, the arc down to the springline at the start and the side there;
/// a circle as its lower and its upper half from its left to its right and back.
pub(crate) fn profile(outline: &ShapeOutline) -> (Profile, Vec<OutlineSide>) {
    let [a0, a1] = outline.along();
    let [u0, u1] = outline.up();
    let middle = (a0 + a1) / 2.0;
    let mut segments = Vec::new();
    let mut sides = Vec::new();
    let mut add = |segment: Segment, side: OutlineSide| {
        segments.push(segment);
        sides.push(side);
    };
    let start = match (outline.kind(), outline.circle()) {
        (OutlineKind::Circle, Some(([centre_along, centre_up], radius))) => {
            add(
                Segment::Arc {
                    through: [centre_along, centre_up - radius],
                    end: [centre_along + radius, centre_up],
                },
                OutlineSide::Bottom,
            );
            add(
                Segment::Arc {
                    through: [centre_along, centre_up + radius],
                    end: [centre_along - radius, centre_up],
                },
                OutlineSide::Top,
            );
            [centre_along - radius, centre_up]
        }
        (OutlineKind::Arch { spring }, Some(_)) => {
            add(Segment::Line { end: [a1, u0] }, OutlineSide::Bottom);
            let jambs = spring - u0 >= SHORTEST_SIDE;
            if jambs {
                add(Segment::Line { end: [a1, spring] }, OutlineSide::End);
            }
            add(
                Segment::Arc {
                    through: [middle, u1],
                    end: [a0, spring],
                },
                OutlineSide::Top,
            );
            if jambs {
                add(Segment::Line { end: [a0, u0] }, OutlineSide::Start);
            }
            [a0, u0]
        }
        _ => {
            add(Segment::Line { end: [a1, u0] }, OutlineSide::Bottom);
            add(Segment::Line { end: [a1, u1] }, OutlineSide::End);
            add(Segment::Line { end: [a0, u1] }, OutlineSide::Top);
            add(Segment::Line { end: [a0, u0] }, OutlineSide::Start);
            [a0, u0]
        }
    };
    (
        Profile {
            z: 0.0,
            start,
            segments,
        },
        sides,
    )
}

/// The part of the rectangle round an arch that lies above its arc, wider by `margin` on
/// either side and higher by it: from the springline at the start beyond the side, along the
/// arc, beyond the side at the end and back above the crown. `None` for an outline without an
/// arch. What a part inside the frame of an arched window loses to the arch.
pub(crate) fn above_arch(outline: &ShapeOutline, margin: f64) -> Option<Profile> {
    let OutlineKind::Arch { spring } = outline.kind() else {
        return None;
    };
    let [a0, a1] = outline.along();
    let [_, u1] = outline.up();
    Some(Profile {
        z: 0.0,
        start: [a0 - margin, spring],
        segments: vec![
            Segment::Line { end: [a0, spring] },
            Segment::Arc {
                through: [(a0 + a1) / 2.0, u1],
                end: [a1, spring],
            },
            Segment::Line {
                end: [a1 + margin, spring],
            },
            Segment::Line {
                end: [a1 + margin, u1 + margin],
            },
            Segment::Line {
                end: [a0 - margin, u1 + margin],
            },
            Segment::Line {
                end: [a0 - margin, spring],
            },
        ],
    })
}

/// `profile`, in the plane of a wall along the chord from `from` in the unit direction
/// `direction` and up in absolute z, extruded across the chord from `across[0]` to
/// `across[1]` (towards its left, like across the axis of the wall). Its faces are named after
/// `names`: the bottom on the side of `across[1]`, the top on that of `across[0]`.
pub(crate) fn upright(
    from: [f64; 2],
    direction: [f64; 2],
    profile: Profile,
    [near, far]: [f64; 2],
    names: FaceNames,
) -> Solid {
    // Its z axis, along × up, points to the right of the chord: against across.
    Solid::Placed {
        solid: Box::new(Solid::Extrude {
            profile: Profile { z: -far, ..profile },
            vector: [0.0, 0.0, far - near],
            names,
        }),
        placement: Placement {
            origin: [from[0], from[1], 0.0],
            x_axis: [direction[0], direction[1], 0.0],
            y_axis: [0.0, 0.0, 1.0],
        },
    }
}

/// The face names of a prism over `profile` whose faces all carry `name`.
pub(crate) fn named_alike(profile: &Profile, name: &str) -> FaceNames {
    FaceNames {
        edges: vec![name.to_string(); profile.segments.len()],
        bottom: name.to_string(),
        top: name.to_string(),
    }
}
