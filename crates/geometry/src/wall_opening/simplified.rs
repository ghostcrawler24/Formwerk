//! The opening in the simplified floor plan (#589): its outline as the wall is drawn round it,
//! and where a line across it, the glass of a window, ends at its reveals. The outline runs
//! along the reveals as the hole cuts them ([`Hole`]: splayed and bent, with the rebate and
//! the wrapped layer), and straight along the outermost faces the floor plan shows of the wall.

use crate::corner::{self, Body};
use crate::{PlanLine, PlanLineKind, WallBody};

use super::{Hole, WallOpening};

/// Lengths closer than this count as equal (metres).
const TOLERANCE: f64 = 1e-9;

/// The opening of a window or door in its wall, or one leg of a corner window, whose outline
/// the simplified floor plan shows.
#[derive(Debug, Clone, Copy)]
pub struct OpeningInWall<'a> {
    pub opening: &'a WallOpening,
    pub wall: &'a WallBody,
}

impl OpeningInWall<'_> {
    /// The outline of the opening with the cut plane at the height `cut_z` (absolute z), seen
    /// from above (`View`), closed; with `core_only` across the core of the wall only
    /// ([`WallBody::plan_cut_shown`]). `None` for an opening above the plane and for one
    /// without width.
    pub(crate) fn outline(&self, cut_z: f64, core_only: bool) -> Option<PlanLine> {
        let hole = PlanHole::of(self, cut_z, core_only)?;
        let mut points = hole.reveal(0);
        points.extend(hole.reveal(1).into_iter().rev());
        closed(points)
    }

    /// The outline of a corner window (#440) round the corner: this opening is its own leg,
    /// `leg` the second one in the partner wall, each with the end at the corner, 0 or 1. It
    /// runs from the reveal of one leg along the faces of its wall to where they cross those of
    /// the other wall, the exterior ones and the interior ones, and on to the reveal of the
    /// other leg.
    pub(crate) fn corner_outline(
        &self,
        at: usize,
        leg: &OpeningInWall<'_>,
        leg_at: usize,
        cut_z: f64,
        core_only: bool,
    ) -> Option<PlanLine> {
        let own = PlanHole::of(self, cut_z, core_only)?;
        let other = PlanHole::of(leg, cut_z, core_only)?;
        let mut points = own.reveal_from_inside(1 - at.min(1));
        let [own_faces, other_faces] = [&own, &other].map(PlanHole::faces_from_inside);
        let crossing = |face: usize| {
            let near = other.at_corner(leg_at.min(1), other_faces[face]);
            own.body
                .face(own_faces[face])
                .meet(other.body.face(other_faces[face]), near)
        };
        points.extend(crossing(1));
        points.extend(
            other
                .reveal_from_inside(1 - leg_at.min(1))
                .into_iter()
                .rev(),
        );
        points.extend(crossing(0));
        closed(points)
    }

    /// The ends of the line that runs `across` the axis along the chord of the opening from
    /// reveal to reveal at the cut plane, the one nearer the start first; `None` where
    /// [`Self::outline`] is.
    pub(crate) fn line_at(&self, across: f64, cut_z: f64) -> Option<[[f64; 2]; 2]> {
        let hole = PlanHole::of(self, cut_z, false)?;
        let layer = hole.layers().find(|&layer| {
            let [right, left] = hole.layer_faces(layer);
            right <= across && across <= left
        });
        // Beside the wall the opening is as wide as its rough opening.
        let from = match layer {
            Some(layer) => hole.inset(layer, across),
            None => hole.rough_inset(0.0),
        } - hole.hole.splay(across);
        Some([from, hole.hole.width - from].map(|along| hole.hole.point(along, across)))
    }
}

/// The hole of an opening at the cut plane, with the layers the floor plan shows of its wall.
struct PlanHole {
    hole: Hole,
    body: Body,
    /// The first and the last layer shown, from the left face.
    shown: [usize; 2],
    /// How far the wall leans across the axis at the plane.
    lean: f64,
    /// The height above the axis of the wall at which the opening is seen: that of the plane,
    /// or where it is widest if it lies below the plane.
    height: f64,
}

impl PlanHole {
    fn of(placed: &OpeningInWall<'_>, cut_z: f64, core_only: bool) -> Option<Self> {
        let OpeningInWall { opening, wall } = *placed;
        let plane = cut_z - wall.axis_start[2];
        if plane < opening.bottom {
            return None;
        }
        let height = if opening.is_cut_at(plane) {
            plane
        } else {
            match opening.outline {
                Some(outline) if outline.kind() == project_kernel::OutlineKind::Circle => {
                    (opening.bottom + opening.top) / 2.0
                }
                _ => opening.bottom,
            }
        };
        let body = Body::of(wall);
        let hole = Hole::of(opening, wall, &body, 0.0)?;
        let shown = |layer: &usize| wall.shows_layer(*layer, core_only);
        let layers = 0..wall.layer_thicknesses.len();
        let first = layers.clone().find(shown)?;
        let last = layers.rev().find(shown)?;
        Some(Self {
            hole,
            body,
            shown: [first, last],
            lean: wall.lean_per_height() * height,
            height,
        })
    }

    /// The layers from the first to the last one shown.
    fn layers(&self) -> std::ops::RangeInclusive<usize> {
        self.shown[0]..=self.shown[1]
    }

    /// The right and the left face of the layer `layer` across the axis at the plane.
    fn layer_faces(&self, layer: usize) -> [f64; 2] {
        [layer + 1, layer].map(|face| self.hole.faces[face] + self.lean)
    }

    /// The outermost faces shown, the interior one first, then the exterior one.
    fn faces_from_inside(&self) -> [f64; 2] {
        let right = self.layer_faces(self.shown[1])[0];
        let left = self.layer_faces(self.shown[0])[1];
        if self.hole.outward > 0.0 {
            [right, left]
        } else {
            [left, right]
        }
    }

    /// How far a side of the opening lies in from its end with a rebate `rebate`: 0 more for a
    /// rectangle, for an arched or round one (#439) up to its outline at the plane. Where the
    /// rebate leaves nothing open, both sides meet in the middle.
    fn rough_inset(&self, rebate: f64) -> f64 {
        match self.hole.outline {
            Some(outline) => outline
                .inset([rebate, 0.0, rebate, rebate])
                .span_at(self.height)
                .map_or(self.hole.width / 2.0, |[from, _]| from),
            None => rebate,
        }
    }

    /// How far the sides stand into the opening in the layer `layer` at `across`: by its rebate
    /// and by the wrapped layer, in the layer itself beside the rebate, in its strip up to the
    /// frame in front of the reveals of the other layers (#343).
    fn inset(&self, layer: usize, across: f64) -> f64 {
        let own = self.rough_inset(self.hole.inset(layer));
        let Some((wrap, strip)) = self.wrap() else {
            return own;
        };
        let thickness = self.hole.faces[wrap] - self.hole.faces[wrap + 1];
        if wrap == layer {
            own + thickness
        } else if strip[0] < across && across < strip[1] {
            own.max(thickness)
        } else {
            own
        }
    }

    /// The wrapped layer and from where to where across its strip runs; `None` without one.
    fn wrap(&self) -> Option<(usize, [f64; 2])> {
        let layer = self.hole.reveal.wrap_layer?;
        let [far, end] = self.hole.wrap_span(layer)?;
        Some((layer, [far.min(end), far.max(end)]))
    }

    /// The corners of the reveal at the end `side` (0 nearer the start, 1 the other one), from
    /// the right face shown to the left one.
    fn reveal(&self, side: usize) -> Vec<[f64; 2]> {
        let at = |inset: f64, across: f64| {
            let from = inset - self.hole.splay(across);
            let along = if side == 0 {
                from
            } else {
                self.hole.width - from
            };
            self.hole.point(along, across)
        };
        let mut points: Vec<[f64; 2]> = Vec::new();
        for layer in self.layers().rev() {
            let [right, left] = self.layer_faces(layer);
            // Where the reveal bends, or the strip of a wrapped layer begins or ends.
            let mut breaks = vec![right, left];
            breaks.push(self.hole.bend_at);
            breaks.extend(self.wrap().into_iter().flat_map(|(_, strip)| strip));
            breaks.retain(|&across| right <= across && across <= left);
            breaks.sort_by(f64::total_cmp);
            for pair in breaks.windows(2) {
                let [low, high] = [pair[0], pair[1]];
                if high - low < TOLERANCE {
                    continue;
                }
                let inset = self.inset(layer, (low + high) / 2.0);
                let ends = [at(inset, low), at(inset, high)];
                // On the faces of an arc wall the reveal ends where it crosses them, like the
                // hole in the plan of the wall.
                let line = corner::line_through(ends[0], ends[1]);
                for (across, point) in [low, high].into_iter().zip(ends) {
                    points.push(
                        line.and_then(|line| self.body.face(across).meet(line, point))
                            .unwrap_or(point),
                    );
                }
            }
        }
        without_needless_corners(points)
    }

    /// [`Self::reveal`] from the interior face shown to the exterior one.
    fn reveal_from_inside(&self, side: usize) -> Vec<[f64; 2]> {
        let mut points = self.reveal(side);
        if self.hole.outward < 0.0 {
            points.reverse();
        }
        points
    }

    /// The point at the end `side` of the opening at `across`.
    fn at_corner(&self, side: usize, across: f64) -> [f64; 2] {
        self.hole
            .point(if side == 0 { 0.0 } else { self.hole.width }, across)
    }
}

/// `points` as a closed line seen from above; `None` for fewer than three.
fn closed(mut points: Vec<[f64; 2]>) -> Option<PlanLine> {
    if points.len() < 3 {
        return None;
    }
    points.push(points[0]);
    Some(PlanLine {
        kind: PlanLineKind::View,
        points,
    })
}

/// `points` without those that repeat the one before or lie straight between their neighbours,
/// e.g. at the face between two layers whose reveals lie in one line.
fn without_needless_corners(points: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    let mut kept: Vec<[f64; 2]> = Vec::new();
    for point in points {
        let repeats = |last: &[f64; 2]| (point[0] - last[0]).hypot(point[1] - last[1]) < TOLERANCE;
        if kept.last().is_some_and(repeats) {
            continue;
        }
        if let [.., before, last] = kept[..] {
            let [a, b] = [
                [last[0] - before[0], last[1] - before[1]],
                [point[0] - last[0], point[1] - last[1]],
            ];
            // The distance of `last` from the line on, for pieces that go on forwards.
            let off = (a[0] * b[1] - a[1] * b[0]).abs() / a[0].hypot(a[1]);
            if off < TOLERANCE && a[0] * b[0] + a[1] * b[1] > 0.0 {
                kept.pop();
            }
        }
        kept.push(point);
    }
    kept
}
