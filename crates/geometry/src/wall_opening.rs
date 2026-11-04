//! The hole of a window or door in its wall (#331, ADR 0006): one extrusion of the rough
//! opening (Rohbaumaß) through the whole wall, cut out of every layer by
//! [`Solid::Difference`], with straight reveals (gerade Laibung). In an arc wall the opening
//! stays flat and sits on the chord between its ends on the arc. In the floor plan the same
//! opening is a notch through every layer where the cut plane passes through it.

use project_kernel::{OpeningParameters, WallSide};

use crate::corner::Body;
use crate::{FaceNames, Profile, Segment, Solid, WallBody};

/// How far the hole reaches beyond the faces of the wall, and below its bottom or above its
/// top where the opening reaches them (metres), so that no face of the hole lies on a face
/// of the wall.
const BEYOND: f64 = 0.1;

/// A window or door in a [`WallBody`], from the Project Kernel's typed opening parameters:
/// where its hole lies in the wall.
#[derive(Debug, Clone, PartialEq)]
pub struct WallOpening {
    /// ID of the window's or door's 3D Object.
    pub entity_id: String,
    /// The two ends of the opening on the axis of the wall in plan, the one nearer the start
    /// first; the reveals at its sides run through them square to their chord.
    pub ends: [[f64; 2]; 2],
    /// Height of the bottom of the opening above the axis of the wall (metres).
    pub bottom: f64,
    /// Height of the top of the opening above the axis of the wall (metres).
    pub top: f64,
    /// The side of the wall that faces outside, from which the reveals are named left and
    /// right; `None` (a door) names them as from the left face.
    pub exterior_side: Option<WallSide>,
}

impl From<&OpeningParameters> for WallOpening {
    fn from(opening: &OpeningParameters) -> Self {
        Self {
            entity_id: opening.entity_id().to_string(),
            ends: opening.ends(),
            bottom: opening.bottom(),
            top: opening.top(),
            exterior_side: opening.exterior_side(),
        }
    }
}

impl WallOpening {
    /// Whether the cut plane `height` metres above the axis of the wall passes through the
    /// opening: from its bottom up to below its top.
    pub(crate) fn is_cut_at(&self, height: f64) -> bool {
        self.bottom <= height && height < self.top
    }

    /// The area of the opening in the floor plan of `wall` (#332), which a click hits: the
    /// rectangle between its ends along their chord, from the right face of the wall to its
    /// left one, counter-clockwise from the right of the end nearer the start. In an arc wall
    /// it lies on the chord like the hole.
    pub fn plan_outline(&self, wall: &WallBody) -> Vec<[f64; 2]> {
        let [from, to] = self.ends;
        let chord = [to[0] - from[0], to[1] - from[1]];
        let length = chord[0].hypot(chord[1]);
        if length == 0.0 {
            return Vec::new();
        }
        let left = [-chord[1] / length, chord[0] / length];
        let side = |point: [f64; 2], across: f64| {
            [point[0] + left[0] * across, point[1] + left[1] * across]
        };
        let [right_face, left_face] = wall.faces_across_axis();
        vec![
            side(from, right_face),
            side(to, right_face),
            side(to, left_face),
            side(from, left_face),
        ]
    }

    /// The hole of the opening in `wall`, whose axis lies at the height `z`: the rectangle of
    /// its width along the chord between its ends, across the whole wall and beyond it,
    /// extruded from its bottom to its top, or beyond the bottom and the top of the wall where
    /// it reaches them. Its faces name the reveals of the wall (ADR 0007): `reveal-left` and
    /// `reveal-right` at its sides, seen from outside, `reveal-bottom` and `reveal-top`; the
    /// two faces beyond the wall are `opening` and never part of it.
    pub(crate) fn hole(&self, wall: &WallBody, body: &Body, z: f64) -> Option<Solid> {
        let [from, to] = self.ends;
        let chord = [to[0] - from[0], to[1] - from[1]];
        let length = chord[0].hypot(chord[1]);
        if length == 0.0 {
            return None;
        }
        let left = [-chord[1] / length, chord[0] / length];
        // On an arc the wall lies farther from the chord in its middle, by its sagitta.
        let middle = body.point((body.along(from) + body.along(to)) / 2.0, 0.0);
        let sagitta =
            ((from[0] + to[0]) / 2.0 - middle[0]).hypot((from[1] + to[1]) / 2.0 - middle[1]);
        let [right_face, left_face] = wall.faces_across_axis();
        let lean = wall.inclination.to_radians().tan().abs() * wall.height;
        let reach = right_face.abs().max(left_face.abs()) + sagitta + lean + BEYOND;
        let side = |point: [f64; 2], across: f64| {
            [point[0] + left[0] * across, point[1] + left[1] * across]
        };
        let bottom = if self.bottom <= 0.0 {
            self.bottom.min(0.0) - BEYOND
        } else {
            self.bottom
        };
        let top = if self.top >= wall.height {
            self.top.max(wall.height) + BEYOND
        } else {
            self.top
        };
        // Seen from outside on the left face the end of the axis lies to the left, on the
        // right face its start.
        let [at_from, at_to] = match self.exterior_side.unwrap_or(WallSide::Left) {
            WallSide::Left => ["reveal-right", "reveal-left"],
            WallSide::Right => ["reveal-left", "reveal-right"],
        };
        Some(Solid::Extrude {
            profile: Profile {
                z: z + bottom,
                start: side(from, -reach),
                segments: vec![
                    Segment::Line {
                        end: side(to, -reach),
                    },
                    Segment::Line {
                        end: side(to, reach),
                    },
                    Segment::Line {
                        end: side(from, reach),
                    },
                    Segment::Line {
                        end: side(from, -reach),
                    },
                ],
            },
            vector: [0.0, 0.0, top - bottom],
            names: FaceNames {
                edges: ["opening", at_to, "opening", at_from]
                    .map(str::to_string)
                    .to_vec(),
                bottom: "reveal-bottom".to_string(),
                top: "reveal-top".to_string(),
            },
        })
    }
}
