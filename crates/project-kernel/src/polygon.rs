//! 2D polygons in plan (#303, #304), e.g. the outline of a slab: a closed ring of corners, the
//! last one joined back to the first, each with the bulge of the piece to the next corner
//! (0 straight, else a circular arc). Its area, how far it reaches, whether it crosses itself
//! and where two of its pieces meet, decided by the one tolerance of plan math
//! ([`TOLERANCE`]). The UI and the mock of the backend decide by the same rules
//! (`app/src/plan/Polygon.ts`); change both together. How two rings lie to each other
//! ([`relation`]), their [`union`] and their [`difference`] (#307, #308) build on [`Piece`] and
//! [`crossings`]: each ring is cut where the other one meets it, and its pieces are kept
//! by where they lie. Arcs are cut exactly: a part of an arc keeps its circle, its bulge the
//! tangent of a quarter of its part of the angle. A ring or one of its pieces offset
//! ([`offset`], [`offset_edge`], #311) moves straight pieces in parallel and arcs round their
//! centres, and finds its corners anew where the moved lines and circles cross.

use std::cmp::Ordering;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

use crate::numerical_interpretation::round_coordinate;
use crate::plane::{
    Circle, Line, Point, TOLERANCE, add, circle_crossings, cross, distance, dot,
    line_circle_crossings, line_crossing, line_shares, scale, sub,
};

/// A corner of a ring and the bulge of the piece from it to the next corner: the tangent of a
/// quarter of the arc's central angle, positive counter-clockwise (as in DXF), 0 straight. A
/// bulge of 1 is a half circle; a circle is a ring of two corners with bulge 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vertex {
    pub point: Point,
    pub bulge: f64,
}

/// The circular arc of a piece: its circle, the angle of its start seen from the centre and
/// the signed angle it sweeps, positive counter-clockwise (radians).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Arc {
    pub centre: Point,
    pub radius: f64,
    pub start_angle: f64,
    pub sweep: f64,
}

impl Arc {
    /// The arc from `from` to `to` with `bulge`; `None` for a bulge of 0, ends closer than
    /// [`TOLERANCE`] or a number that is not finite.
    pub fn of(from: Point, to: Point, bulge: f64) -> Option<Self> {
        let chord = distance(from, to);
        if bulge == 0.0 || !bulge.is_finite() || !(chord > TOLERANCE && chord.is_finite()) {
            return None;
        }
        let along = sub(to, from);
        let left = [-along[1], along[0]];
        // The centre lies left of the chord by half of it times (1 - b²) / 2b, the cotangent
        // of half the sweep.
        let middle = scale(add(from, to), 0.5);
        let centre = add(middle, scale(left, (1.0 - bulge * bulge) / (4.0 * bulge)));
        Some(Self {
            centre,
            radius: chord * (1.0 + bulge * bulge) / (4.0 * bulge.abs()),
            start_angle: (from[1] - centre[1]).atan2(from[0] - centre[0]),
            sweep: 4.0 * bulge.atan(),
        })
    }

    pub fn circle(&self) -> Circle {
        Circle {
            centre: self.centre,
            radius: self.radius,
        }
    }

    /// The point of the circle at `angle` seen from the centre.
    pub fn point_at(&self, angle: f64) -> Point {
        add(
            self.centre,
            [self.radius * angle.cos(), self.radius * angle.sin()],
        )
    }

    /// Whether `point`, a point of the arc's circle, lies on the arc, its ends included,
    /// within [`TOLERANCE`] along it.
    pub fn contains(&self, point: Point) -> bool {
        let turned = self.turned_to(point);
        let tolerance = TOLERANCE / self.radius;
        turned <= self.sweep.abs() + tolerance || turned >= TAU - tolerance
    }

    /// How far `point`, a point of the arc's circle, lies along the arc from its start: the
    /// angle turned in the arc's direction, from 0 up to a full turn.
    fn turned_to(&self, point: Point) -> f64 {
        let angle = (point[1] - self.centre[1]).atan2(point[0] - self.centre[0]);
        ((angle - self.start_angle) * self.sweep.signum()).rem_euclid(TAU)
    }

    /// The part of the arc between the angles `from` and `to` turned along it from its start.
    fn part(&self, from: f64, to: f64) -> Self {
        Self {
            start_angle: self.start_angle + from * self.sweep.signum(),
            sweep: (to - from) * self.sweep.signum(),
            ..*self
        }
    }

    /// The direction the arc runs in at the angle `angle` (not of unit length).
    fn tangent_at(&self, angle: f64) -> Point {
        let radial = [angle.cos(), angle.sin()];
        scale([-radial[1], radial[0]], self.sweep.signum())
    }
}

/// The middle of the piece from `from` to `to` with `bulge`: of its arc, or of the straight
/// piece; the geometry builds an arc through it.
pub fn arc_middle(from: Point, to: Point, bulge: f64) -> Point {
    let along = sub(to, from);
    // The arc lies right of the chord for a positive bulge, as far as half the chord times
    // the bulge.
    add(
        scale(add(from, to), 0.5),
        scale([along[1], -along[0]], bulge / 2.0),
    )
}

/// One piece of a ring, from one corner to the next.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Piece {
    Line { from: Point, to: Point },
    Arc { from: Point, to: Point, arc: Arc },
}

impl Piece {
    /// The piece from `from` to `to` with `bulge`: an arc, or straight for a bulge of 0 or
    /// ends that are one point.
    pub fn of(from: Point, to: Point, bulge: f64) -> Self {
        match Arc::of(from, to, bulge) {
            Some(arc) => Self::Arc { from, to, arc },
            None => Self::Line { from, to },
        }
    }

    pub fn from(&self) -> Point {
        match *self {
            Self::Line { from, .. } | Self::Arc { from, .. } => from,
        }
    }

    pub fn to(&self) -> Point {
        match *self {
            Self::Line { to, .. } | Self::Arc { to, .. } => to,
        }
    }

    /// Whether `point`, a point of the piece's line or circle, lies on the piece, its ends
    /// included, within [`TOLERANCE`].
    pub fn contains(&self, point: Point) -> bool {
        match *self {
            Self::Line { from, to } => {
                let along = sub(to, from);
                let length = along[0].hypot(along[1]);
                let share = dot(sub(point, from), along) / (length * length);
                let tolerance = TOLERANCE / length;
                share >= -tolerance && share <= 1.0 + tolerance
            }
            Self::Arc { arc, .. } => arc.contains(point),
        }
    }

    /// Whether the piece lies along `other`: on its line or circle within `tolerance` metres,
    /// with its middle on `other`, e.g. a part of `other` (#313: a piece keeps what the piece
    /// of a ring it lies along carries).
    pub fn lies_along(&self, other: &Self, tolerance: f64) -> bool {
        match (*self, *other) {
            (
                Self::Line { from, to },
                Self::Line {
                    from: start,
                    to: end,
                },
            ) => {
                let along = sub(end, start);
                let length = distance(start, end);
                let off_line = |point: Point| (cross(along, sub(point, start)) / length).abs();
                off_line(from) <= tolerance
                    && off_line(to) <= tolerance
                    && other.contains(self.middle())
            }
            (Self::Arc { arc, .. }, Self::Arc { arc: circle, .. }) => {
                distance(arc.centre, circle.centre) <= tolerance
                    && (arc.radius - circle.radius).abs() <= tolerance
                    && other.contains(self.middle())
            }
            _ => false,
        }
    }

    /// Whether `point` lies on the piece, within [`TOLERANCE`] of it: on its line or circle
    /// and between its ends.
    pub fn runs_through(&self, point: Point) -> bool {
        let on_it = match *self {
            Self::Line { from, to } => distance_from_line(from, to, point) <= TOLERANCE,
            Self::Arc { arc, .. } => (distance(point, arc.centre) - arc.radius).abs() <= TOLERANCE,
        };
        on_it && self.contains(point)
    }

    /// The length of the piece (#318).
    pub fn length(&self) -> f64 {
        match *self {
            Self::Line { from, to } => distance(from, to),
            Self::Arc { arc, .. } => arc.radius * arc.sweep.abs(),
        }
    }

    /// The point along the piece where a linear function of the plan has its mean: the middle
    /// of a straight piece, the centroid of an arc (#318).
    pub fn mean_point(&self) -> Point {
        match *self {
            Self::Line { from, to } => scale(add(from, to), 0.5),
            Self::Arc { arc, .. } => {
                let half = arc.sweep.abs() / 2.0;
                let reach = arc.radius * half.sin() / half;
                let middle = arc.start_angle + arc.sweep / 2.0;
                add(arc.centre, [reach * middle.cos(), reach * middle.sin()])
            }
        }
    }

    /// The direction the piece leaves its start in (not of unit length).
    pub fn leaving(&self) -> Point {
        match *self {
            Self::Line { from, to } => sub(to, from),
            Self::Arc { arc, .. } => arc.tangent_at(arc.start_angle),
        }
    }

    /// The direction the piece arrives at its end in (not of unit length).
    pub fn arriving(&self) -> Point {
        match *self {
            Self::Line { from, to } => sub(to, from),
            Self::Arc { arc, .. } => arc.tangent_at(arc.start_angle + arc.sweep),
        }
    }

    /// How much the piece bends to the left: 0 straight, else one over the radius, negative
    /// for an arc turning clockwise.
    fn curvature(&self) -> f64 {
        match *self {
            Self::Line { .. } => 0.0,
            Self::Arc { arc, .. } => arc.sweep.signum() / arc.radius,
        }
    }

    /// The bulge of the piece, as a ring stores it: rounded to 12 places, so that a half
    /// circle is 1 again after its angle went through the tangent.
    fn bulge(&self) -> f64 {
        match *self {
            Self::Line { .. } => 0.0,
            Self::Arc { arc, .. } => ((arc.sweep / 4.0).tan() * 1e12).round() / 1e12,
        }
    }

    /// The point halfway along the piece.
    pub(crate) fn middle(&self) -> Point {
        match *self {
            Self::Line { from, to } => scale(add(from, to), 0.5),
            Self::Arc { arc, .. } => arc.point_at(arc.start_angle + arc.sweep / 2.0),
        }
    }

    /// The piece run the other way round.
    fn reversed(&self) -> Self {
        match *self {
            Self::Line { from, to } => Self::Line { from: to, to: from },
            Self::Arc { from, to, arc } => Self::Arc {
                from: to,
                to: from,
                arc: Arc {
                    start_angle: arc.start_angle + arc.sweep,
                    sweep: -arc.sweep,
                    ..arc
                },
            },
        }
    }

    /// The piece cut at those of `points`, points of it, that lie farther than [`TOLERANCE`]
    /// from its ends and from each other, in its order. A part of an arc keeps its circle.
    fn cut_at(&self, points: impl IntoIterator<Item = Point>) -> Vec<Self> {
        match *self {
            Self::Line { from, to } => {
                let along = sub(to, from);
                let length = along[0].hypot(along[1]);
                let mut distances: Vec<f64> = points
                    .into_iter()
                    .map(|point| dot(sub(point, from), along) / length)
                    .filter(|&distance| distance > TOLERANCE && distance < length - TOLERANCE)
                    .collect();
                distances.sort_by(f64::total_cmp);
                distances.dedup_by(|a, b| (*a - *b).abs() <= TOLERANCE);
                let mut corners = vec![from];
                corners.extend(
                    distances
                        .iter()
                        .map(|distance| add(from, scale(along, distance / length))),
                );
                corners.push(to);
                corners
                    .windows(2)
                    .map(|ends| Self::Line {
                        from: ends[0],
                        to: ends[1],
                    })
                    .collect()
            }
            Self::Arc { from, to, arc } => {
                let turn = arc.sweep.abs();
                let tolerance = TOLERANCE / arc.radius;
                let mut cuts: Vec<(f64, Point)> = points
                    .into_iter()
                    .map(|point| (arc.turned_to(point), point))
                    .filter(|&(turned, _)| turned > tolerance && turned < turn - tolerance)
                    .collect();
                cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
                cuts.dedup_by(|a, b| (a.0 - b.0).abs() <= tolerance);
                let mut ends = vec![(0.0, from)];
                ends.extend(cuts);
                ends.push((turn, to));
                ends.windows(2)
                    .map(|ends| Self::Arc {
                        from: ends[0].1,
                        to: ends[1].1,
                        arc: arc.part(ends[0].0, ends[1].0),
                    })
                    .collect()
            }
        }
    }

    /// The piece `self` and then `next`, which starts where it ends, as one piece if `next`
    /// goes on along the same line or circle the same way: straight pieces, or arcs together
    /// no more than half a circle (a circle stays two half arcs).
    fn joined(&self, next: &Self) -> Option<Self> {
        match (*self, *next) {
            (Self::Line { from, to }, Self::Line { to: end, .. }) => {
                let (a, b) = (sub(to, from), sub(end, to));
                (cross(a, b).abs() <= TOLERANCE * a[0].hypot(a[1]) * b[0].hypot(b[1])
                    && dot(a, b) > 0.0)
                    .then_some(Self::Line { from, to: end })
            }
            (Self::Arc { from, arc, .. }, Self::Arc { to, arc: other, .. }) => {
                let sweep = arc.sweep + other.sweep;
                (on_one_circle(&arc, &other)
                    && arc.sweep.signum() == other.sweep.signum()
                    && sweep.abs() <= PI + TOLERANCE)
                    .then_some(Self::Arc {
                        from,
                        to,
                        arc: Arc { sweep, ..arc },
                    })
            }
            _ => None,
        }
    }
}

/// The pieces of the ring `vertices`, from each corner to the next, the last back to the
/// first.
pub fn ring_pieces(vertices: &[Vertex]) -> Vec<Piece> {
    let count = vertices.len();
    (0..count)
        .map(|index| {
            let vertex = vertices[index];
            Piece::of(
                vertex.point,
                vertices[(index + 1) % count].point,
                vertex.bulge,
            )
        })
        .collect()
}

/// For each piece of `ring`, a part of the ring `outline` (e.g. a slope area, #315), the index
/// of the piece of `outline` it lies on: the one its middle runs through. `None` for a piece
/// inside `outline`, e.g. along a slope divider. A part takes the values of that piece of the
/// outline, its edge name, edge angle and lean (#313, #315).
pub fn pieces_along(ring: &[Vertex], outline: &[Vertex]) -> Vec<Option<usize>> {
    let outline = ring_pieces(outline);
    ring_pieces(ring)
        .iter()
        .map(|piece| {
            let middle = piece.middle();
            outline.iter().position(|other| other.runs_through(middle))
        })
        .collect()
}

/// The points the pieces `a` and `b` have in common: where they cross or touch, within
/// [`TOLERANCE`]; of pieces on one line or one circle, the ends of each that lie on the other.
/// A point may come twice, e.g. where a line touches a circle.
pub fn crossings(a: &Piece, b: &Piece) -> Vec<Point> {
    let candidates: Vec<Point> = match (*a, *b) {
        (
            Piece::Line { from, to },
            Piece::Line {
                from: other,
                to: other_to,
            },
        ) => match line_shares(Line::through(from, to), Line::through(other, other_to)) {
            Some([share, _]) => vec![Line::through(from, to).at(share)],
            None if distance_from_line(from, to, other) <= TOLERANCE
                && distance_from_line(from, to, other_to) <= TOLERANCE =>
            {
                ends_on_each_other(a, b)
            }
            None => Vec::new(),
        },
        (Piece::Line { from, to }, Piece::Arc { arc, .. })
        | (Piece::Arc { arc, .. }, Piece::Line { from, to }) => {
            line_circle_crossings(Line::through(from, to), arc.circle())
                .map_or_else(Vec::new, Vec::from)
        }
        (Piece::Arc { arc, .. }, Piece::Arc { arc: other, .. }) => {
            if on_one_circle(&arc, &other) {
                ends_on_each_other(a, b)
            } else {
                circle_crossings(arc.circle(), other.circle()).map_or_else(Vec::new, Vec::from)
            }
        }
    };
    candidates
        .into_iter()
        .filter(|&point| a.contains(point) && b.contains(point))
        .collect()
}

/// The ends of `a` that lie on `b` and those of `b` that lie on `a`, for pieces on one line or
/// one circle.
fn ends_on_each_other(a: &Piece, b: &Piece) -> Vec<Point> {
    [a.from(), a.to(), b.from(), b.to()].to_vec()
}

/// Distance of `point` from the line through `from` and `to`.
fn distance_from_line(from: Point, to: Point, point: Point) -> f64 {
    let along = sub(to, from);
    (cross(along, sub(point, from)) / along[0].hypot(along[1])).abs()
}

/// Whether the arcs `a` and `b` lie on one circle, within [`TOLERANCE`].
fn on_one_circle(a: &Arc, b: &Arc) -> bool {
    distance(a.centre, b.centre) <= TOLERANCE && (a.radius - b.radius).abs() <= TOLERANCE
}

/// The area the ring `vertices` encloses, in square metres, its arcs counted exactly:
/// positive if it runs counter-clockwise seen from above, negative if clockwise; 0 for fewer
/// than two corners.
pub fn signed_area(vertices: &[Vertex]) -> f64 {
    if vertices.len() < 2 {
        return 0.0;
    }
    ring_pieces(vertices)
        .iter()
        .map(|piece| {
            let chord = cross(piece.from(), piece.to()) / 2.0;
            match piece {
                Piece::Line { .. } => chord,
                Piece::Arc { arc, .. } => {
                    chord + arc.radius * arc.radius / 2.0 * (arc.sweep - arc.sweep.sin())
                }
            }
        })
        .sum()
}

/// The area and the first moments of the ring `vertices` as `[area, ∫x, ∫y]` (#318): the area
/// signed as [`signed_area`], the moments of the area by x and y about the origin, so that
/// the integral of a function `a + b·x + c·y` over the ring is `a·area + b·∫x + c·∫y`. A ring
/// turned round counts negative, which lets a hole cancel; arcs are counted exactly (the
/// triangle from the origin to each chord and the circular segment of each arc).
pub fn moments(vertices: &[Vertex]) -> [f64; 3] {
    let mut total = [0.0; 3];
    if vertices.len() < 2 {
        return total;
    }
    for piece in ring_pieces(vertices) {
        let (from, to) = (piece.from(), piece.to());
        let triangle = cross(from, to) / 2.0;
        total[0] += triangle;
        total[1] += triangle * (from[0] + to[0]) / 3.0;
        total[2] += triangle * (from[1] + to[1]) / 3.0;
        if let Piece::Arc { arc, .. } = piece {
            let angle = arc.sweep.abs();
            let segment = arc.radius * arc.radius / 2.0 * (arc.sweep - arc.sweep.sin());
            let reach = if angle - angle.sin() < 1e-12 {
                arc.radius
            } else {
                4.0 * arc.radius * (angle / 2.0).sin().powi(3) / (3.0 * (angle - angle.sin()))
            };
            let middle = arc.start_angle + arc.sweep / 2.0;
            total[0] += segment;
            total[1] += segment * (arc.centre[0] + reach * middle.cos());
            total[2] += segment * (arc.centre[1] + reach * middle.sin());
        }
    }
    total
}

/// The length of the ring `vertices` along its pieces, arcs by their length (#318).
pub fn perimeter(vertices: &[Vertex]) -> f64 {
    ring_pieces(vertices).iter().map(Piece::length).sum()
}

/// Whether the ring `vertices` encloses an area at all: it has an arc, or three corners that
/// do not lie on one line. A ring that does not cross itself ([`crosses_itself`]) and
/// encloses an area has a [`signed_area`] other than 0.
pub fn encloses_area(vertices: &[Vertex]) -> bool {
    if vertices.len() >= 2
        && ring_pieces(vertices)
            .iter()
            .any(|piece| matches!(piece, Piece::Arc { .. }))
    {
        return true;
    }
    let Some(&first) = vertices.first().map(|vertex| &vertex.point) else {
        return false;
    };
    let Some(farthest) = vertices
        .iter()
        .map(|vertex| vertex.point)
        .max_by(|a, b| distance(first, *a).total_cmp(&distance(first, *b)))
    else {
        return false;
    };
    let length = distance(first, farthest);
    if length <= TOLERANCE {
        return false;
    }
    let direction = sub(farthest, first);
    vertices
        .iter()
        .any(|vertex| (cross(direction, sub(vertex.point, first)) / length).abs() > TOLERANCE)
}

/// The corners of the ring `vertices` and the points of its arcs farthest out along x and y:
/// the ring's extent in plan is theirs.
pub fn outer_points(vertices: &[Vertex]) -> Vec<Point> {
    let mut points: Vec<Point> = vertices.iter().map(|vertex| vertex.point).collect();
    for piece in ring_pieces(vertices) {
        if let Piece::Arc { arc, .. } = piece {
            points.extend(
                (0..4)
                    .map(|quarter| arc.point_at(f64::from(quarter) * FRAC_PI_2))
                    .filter(|&point| arc.contains(point)),
            );
        }
    }
    points
}

/// Whether the ring `vertices` crosses or touches itself: two pieces that are not neighbours
/// meet, two neighbours meet beyond their common corner, a piece leaves a corner the way the
/// piece before arrived (runs back along it, or touches it there), or a piece has no length.
/// A ring of fewer than two corners never does.
pub fn crosses_itself(vertices: &[Vertex]) -> bool {
    let count = vertices.len();
    if count < 2 {
        return false;
    }
    let pieces = ring_pieces(vertices);
    if pieces
        .iter()
        .any(|piece| distance(piece.from(), piece.to()) <= TOLERANCE)
    {
        return true;
    }
    if (0..count).any(|index| folds_back(&pieces[(index + count - 1) % count], &pieces[index])) {
        return true;
    }
    for first in 0..count {
        for second in first + 1..count {
            let (a, b) = (&pieces[first], &pieces[second]);
            // The corners the two pieces share: both of a ring of two.
            let shared: Vec<Point> = [
                (second == first + 1).then_some(b.from()),
                (first == 0 && second == count - 1).then_some(a.from()),
            ]
            .into_iter()
            .flatten()
            .collect();
            let meet = if shared.is_empty() {
                !crossings(a, b).is_empty()
            } else {
                meet_beyond(a, b, &shared)
            };
            if meet {
                return true;
            }
        }
    }
    false
}

/// Whether `next` leaves the corner where `before` ends in the direction `before` came from:
/// it runs back along it, or both leave the corner with the same tangent.
fn folds_back(before: &Piece, next: &Piece) -> bool {
    let back = scale(before.arriving(), -1.0);
    let on = next.leaving();
    let lengths = back[0].hypot(back[1]) * on[0].hypot(on[1]);
    cross(back, on).abs() <= TOLERANCE * lengths && dot(back, on) > 0.0
}

/// Whether the neighbours `a` and `b`, which share the corners `shared` (one, or both of a
/// ring of two), meet anywhere else. Worked out from their first common corner rather than
/// by crossing them anew, so that a piece that goes on from its neighbour without a kink (a
/// tangent) does not meet it twice close to the corner.
fn meet_beyond(a: &Piece, b: &Piece, shared: &[Point]) -> bool {
    let corner = shared[0];
    let candidates: Vec<Point> = match (*a, *b) {
        (Piece::Line { .. }, Piece::Line { .. }) => Vec::new(),
        (Piece::Line { from, to }, Piece::Arc { arc, .. })
        | (Piece::Arc { arc, .. }, Piece::Line { from, to }) => {
            // The line through the corner leaves the circle again at its second crossing.
            let away = if distance(from, corner) <= distance(to, corner) {
                sub(to, from)
            } else {
                sub(from, to)
            };
            let unit = scale(away, 1.0 / away[0].hypot(away[1]));
            let along = -2.0 * dot(sub(corner, arc.centre), unit);
            vec![add(corner, scale(unit, along))]
        }
        (Piece::Arc { arc, .. }, Piece::Arc { arc: other, .. }) => {
            if on_one_circle(&arc, &other) {
                ends_on_each_other(a, b)
            } else {
                // Two circles through the corner cross again at its mirror image across the
                // line through their centres.
                let axis = sub(other.centre, arc.centre);
                let offset = sub(corner, arc.centre);
                let foot = add(arc.centre, scale(axis, dot(offset, axis) / dot(axis, axis)));
                vec![sub(scale(foot, 2.0), corner)]
            }
        }
    };
    candidates.into_iter().any(|point| {
        shared
            .iter()
            .all(|&corner| distance(point, corner) > TOLERANCE)
            && a.contains(point)
            && b.contains(point)
    })
}

/// The ring `vertices` run the other way round, from the same first corner: every piece
/// between the same corners, its bulge turned round.
pub fn reversed(vertices: &[Vertex]) -> Vec<Vertex> {
    let count = vertices.len();
    (0..count)
        .map(|index| Vertex {
            point: vertices[(count - index) % count].point,
            bulge: -vertices[(2 * count - index - 1) % count].bulge,
        })
        .collect()
}

/// The ring `vertices` with all its pieces offset by `distance` metres (#311), away from the
/// area it encloses for a positive distance, into it for a negative one: see
/// [`offset_edge`]. `None` where an arc would shrink to its centre or vanish.
pub fn offset(vertices: &[Vertex], distance: f64) -> Option<Vec<Vertex>> {
    offset_pieces(vertices, |_| distance).map(|(ring, _)| ring)
}

/// The ring `vertices` with its piece `edge` (from corner `edge` to the next) offset by
/// `distance` metres (#311), away from the area the ring encloses for a positive distance:
/// a straight piece in parallel, an arc concentrically. Each corner of an offset piece goes
/// to where the line or circle of its neighbour crosses it now, the crossing nearest to the
/// ends of both, so that the neighbour stays on its line or circle; where they do not cross,
/// or the neighbour went on from the piece without a kink (along the same line, or onto an
/// arc at its tangent), a straight piece joins the end of the one to the start of the other. Corner `i` of the result is corner `i`
/// of `vertices` but for those joining pieces, each right before the corner it leads to, so
/// that what a corner carries can go along with it. Coordinates are rounded to 1e-9 m and
/// bulges to 12 places. `None` without that piece, or where an arc would shrink to its
/// centre or vanish.
pub fn offset_edge(vertices: &[Vertex], edge: usize, distance: f64) -> Option<Vec<Vertex>> {
    if edge >= vertices.len() {
        return None;
    }
    offset_pieces(vertices, |index| if index == edge { distance } else { 0.0 })
        .map(|(ring, _)| ring)
}

/// The ring `vertices` with each piece `i` offset by `distances[i]` metres (0 beyond the end
/// of the list), away from the area it encloses for a positive distance, as with
/// [`offset_edge`] (#313: the outline of a slab where its edges lean), and for each corner of
/// the result the corner of `vertices` it is: `Some(i)` for corner `i`, `None` for the start
/// of a straight piece joining two that no longer meet. `None` where an arc would shrink to
/// its centre or vanish.
pub fn offset_each(
    vertices: &[Vertex],
    distances: &[f64],
) -> Option<(Vec<Vertex>, Vec<Option<usize>>)> {
    offset_pieces(vertices, |index| {
        distances.get(index).copied().unwrap_or(0.0)
    })
}

/// The ring `vertices` with each piece `i` offset by `shift(i)` metres away from the area it
/// encloses, see [`offset_edge`], and the corner of `vertices` each corner of it is (see
/// [`offset_each`]).
fn offset_pieces(
    vertices: &[Vertex],
    shift: impl Fn(usize) -> f64,
) -> Option<(Vec<Vertex>, Vec<Option<usize>>)> {
    let count = vertices.len();
    // Away from the area is to the right of a ring running counter-clockwise.
    let outwards = if signed_area(vertices) < 0.0 {
        1.0
    } else {
        -1.0
    };
    let shifts: Vec<f64> = (0..count).map(|index| shift(index) * outwards).collect();
    let originals = ring_pieces(vertices);
    let pieces: Vec<Piece> = originals
        .iter()
        .zip(&shifts)
        .map(|(piece, &left)| shifted(piece, left))
        .collect::<Option<_>>()?;
    // The corners each piece starts at: one, or the end of the piece before and the start of
    // this one with a straight piece between them.
    let corners: Vec<Vec<Point>> = (0..count)
        .map(|index| {
            let before = (index + count - 1) % count;
            if shifts[before] == 0.0 && shifts[index] == 0.0 {
                vec![vertices[index].point]
            } else {
                let tangent = goes_on(&originals[before], &originals[index]);
                corner(&pieces[before], &pieces[index], tangent)
            }
        })
        .collect();
    let mut ring = Vec::new();
    let mut origins = Vec::new();
    for (index, piece) in pieces.iter().enumerate() {
        let starts = &corners[index];
        if let [end_before, _] = starts[..] {
            ring.push(Vertex {
                point: end_before.map(round_coordinate),
                bulge: 0.0,
            });
            origins.push(None);
        }
        let from = starts[starts.len() - 1];
        let to = corners[(index + 1) % count][0];
        let bulge = match piece {
            Piece::Line { .. } => 0.0,
            Piece::Arc { .. } if (from, to) == (piece.from(), piece.to()) => vertices[index].bulge,
            Piece::Arc { arc, .. } => sweep_between(arc, from, to)?,
        };
        ring.push(Vertex {
            point: from.map(round_coordinate),
            bulge,
        });
        origins.push(Some(index));
    }
    Some((ring, origins))
}

/// `piece` moved `left` metres to its left: a straight piece in parallel, an arc on the circle
/// round the same centre, from its ends moved across it. `None` where an arc would reach its
/// centre.
fn shifted(piece: &Piece, left: f64) -> Option<Piece> {
    if left == 0.0 {
        return Some(*piece);
    }
    match *piece {
        Piece::Line { from, to } => {
            let along = sub(to, from);
            let across = scale([-along[1], along[0]], left / along[0].hypot(along[1]));
            Some(Piece::Line {
                from: add(from, across),
                to: add(to, across),
            })
        }
        Piece::Arc { arc, .. } => {
            // Left of an arc running counter-clockwise is towards its centre.
            let radius = arc.radius - left * arc.sweep.signum();
            if radius <= TOLERANCE {
                return None;
            }
            let arc = Arc { radius, ..arc };
            Some(Piece::Arc {
                from: arc.point_at(arc.start_angle),
                to: arc.point_at(arc.start_angle + arc.sweep),
                arc,
            })
        }
    }
}

/// Whether `next` leaves the corner where `before` ends in the direction `before` arrived in,
/// without a kink.
fn goes_on(before: &Piece, next: &Piece) -> bool {
    let (arriving, leaving) = (before.arriving(), next.leaving());
    let lengths = arriving[0].hypot(arriving[1]) * leaving[0].hypot(leaving[1]);
    cross(arriving, leaving).abs() <= TOLERANCE * lengths && dot(arriving, leaving) > 0.0
}

/// The corner between the moved pieces `before` and `after`: the end of `before` if `after`
/// starts there, else where their lines or circles cross, nearest to both; without a
/// crossing, or for pieces that went on from each other without a kink (`tangent`), both
/// ends, to be joined by a straight piece.
fn corner(before: &Piece, after: &Piece, tangent: bool) -> Vec<Point> {
    let (end, start) = (before.to(), after.from());
    if distance(end, start) <= TOLERANCE {
        return vec![end];
    }
    if tangent {
        return vec![end, start];
    }
    let candidates: Vec<Point> = match (*before, *after) {
        (
            Piece::Line { from, to },
            Piece::Line {
                from: other,
                to: other_to,
            },
        ) => line_crossing(Line::through(from, to), Line::through(other, other_to))
            .into_iter()
            .collect(),
        (Piece::Line { from, to }, Piece::Arc { arc, .. })
        | (Piece::Arc { arc, .. }, Piece::Line { from, to }) => {
            line_circle_crossings(Line::through(from, to), arc.circle())
                .map_or_else(Vec::new, Vec::from)
        }
        (Piece::Arc { arc, .. }, Piece::Arc { arc: other, .. }) => {
            circle_crossings(arc.circle(), other.circle()).map_or_else(Vec::new, Vec::from)
        }
    };
    let near = scale(add(end, start), 0.5);
    candidates
        .into_iter()
        .min_by(|a, b| distance(*a, near).total_cmp(&distance(*b, near)))
        .map_or_else(|| vec![end, start], |point| vec![point])
}

/// The bulge of the part of the circle of `arc` from `from` to `to`, points of it, that runs
/// its way and sweeps nearest to its sweep, rounded to 12 places; `None` where that part
/// would run the other way or round the whole circle (the arc vanished).
fn sweep_between(arc: &Arc, from: Point, to: Point) -> Option<f64> {
    let angle = |point: Point| (point[1] - arc.centre[1]).atan2(point[0] - arc.centre[0]);
    let change = angle(to) - angle(from) - arc.sweep;
    let sweep = arc.sweep + (change - TAU * (change / TAU).round());
    (sweep * arc.sweep > 0.0 && sweep.abs() < TAU - TOLERANCE)
        .then(|| ((sweep / 4.0).tan() * 1e12).round() / 1e12)
}

/// How the ring `a` lies to the ring `b`, see [`relation`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Relation {
    /// Part of the boundary of `a` lies inside `b`.
    pub inside: bool,
    /// Part of the boundary of `a` lies outside `b`.
    pub outside: bool,
    /// The boundaries of `a` and `b` have a point in common, within [`TOLERANCE`].
    pub touches: bool,
}

/// How the ring `a` lies to the ring `b`, both rings that do not cross themselves: whether
/// parts of its boundary lie inside or outside `b` and whether the two boundaries touch. A
/// ring that lies within `b` and touches it is [`Relation::inside`] and
/// [`Relation::touches`]; one that encloses `b` is [`Relation::outside`] only, like one
/// apart from it, so that `relation(b, a)` tells the two apart.
pub fn relation(a: &[Vertex], b: &[Vertex]) -> Relation {
    let others = ring_pieces(b);
    let mut relation = Relation {
        touches: ring_pieces(a).iter().any(|piece| {
            others
                .iter()
                .any(|other| !crossings(piece, other).is_empty())
        }),
        ..Relation::default()
    };
    for piece in cut(a, b) {
        match side(&piece, b) {
            Side::Inside => relation.inside = true,
            Side::Outside => relation.outside = true,
            Side::Along | Side::Against => {}
        }
    }
    relation
}

/// The area inside either of the rings `a` and `b`, as rings counter-clockwise around it
/// and clockwise around the holes in it, each without a corner where a piece goes on along
/// the same line or circle, its arcs cut exactly. One ring
/// for two rings that overlap or share a stretch of their boundaries; two for rings apart
/// or touching in a point. A ring touches itself where the area does.
pub fn union(a: &[Vertex], b: &[Vertex]) -> Vec<Vec<Vertex>> {
    let (a, b) = (counter_clockwise(a), counter_clockwise(b));
    let mut kept = kept_pieces(&a, &b, |side| matches!(side, Side::Outside | Side::Along));
    kept.extend(kept_pieces(&b, &a, |side| side == Side::Outside));
    rings(kept)
}

/// The area inside the ring `a` and outside the ring `b`, as rings as with [`union`]: none
/// if `b` covers `a`, one with an indentation where `b` reaches over its boundary, two
/// where `b` cuts it in two, and `a` with `b` turned round as a hole where `b` lies inside
/// it apart from its boundary.
pub fn difference(a: &[Vertex], b: &[Vertex]) -> Vec<Vec<Vertex>> {
    let (a, b) = (counter_clockwise(a), counter_clockwise(b));
    let mut kept = kept_pieces(&a, &b, |side| matches!(side, Side::Outside | Side::Against));
    kept.extend(
        kept_pieces(&b, &a, |side| side == Side::Inside)
            .iter()
            .map(Piece::reversed),
    );
    rings(kept)
}

/// Whether the ring `vertices`, which does not cross itself, encloses `point` or has it on its
/// boundary, within [`TOLERANCE`].
pub fn holds(vertices: &[Vertex], point: Point) -> bool {
    ring_pieces(vertices)
        .iter()
        .any(|piece| piece.runs_through(point))
        || encloses(vertices, point)
}

/// Whether the ring `a` lies wholly in the ring `b`, both rings that do not cross themselves,
/// as [`holds`] takes a point: along the boundary of `b` counts as in it, also where an arc
/// only touches it (#520).
pub(crate) fn lies_within(a: &[Vertex], b: &[Vertex]) -> bool {
    cut(a, b).iter().all(|piece| holds(b, piece.middle()))
}

/// Whether the straight line from `from` to `to` lies inside the ring `vertices`, which does
/// not cross itself: no part of it outside the ring or along its boundary; its ends and the
/// points where it touches the boundary may lie on it (#315).
pub fn line_inside(vertices: &[Vertex], from: Point, to: Point) -> bool {
    let line = Piece::Line { from, to };
    line.cut_at(
        ring_pieces(vertices)
            .iter()
            .flat_map(|piece| crossings(&line, piece)),
    )
    .iter()
    .all(|part| side(part, vertices) == Side::Inside)
}

/// The areas the ring `vertices`, which does not cross itself, is divided into by the
/// straight `lines` (#315), each inside it from a point of its boundary or of another line to
/// another such point: rings counter-clockwise, each without a corner where a piece goes on
/// along the same line or circle, as with [`union`]; the ring itself, counter-clockwise,
/// without lines. The boundary and the lines are cut where they meet, each line taken both
/// ways, and every area is the ring that turns farthest to the left at each corner. A line
/// that ends in the open makes no area of its own but a spike into the one around it.
pub fn split(vertices: &[Vertex], lines: &[[Point; 2]]) -> Vec<Vec<Vertex>> {
    let boundary = ring_pieces(&counter_clockwise(vertices));
    let lines: Vec<Piece> = lines
        .iter()
        .map(|&[from, to]| Piece::Line { from, to })
        .collect();
    let mut pieces: Vec<Piece> = boundary
        .iter()
        .flat_map(|piece| piece.cut_at(lines.iter().flat_map(|line| crossings(piece, line))))
        .collect();
    for (index, line) in lines.iter().enumerate() {
        let others = boundary.iter().chain(
            lines
                .iter()
                .enumerate()
                .filter(|&(other, _)| other != index)
                .map(|(_, other)| other),
        );
        for part in line.cut_at(others.flat_map(|other| crossings(line, other))) {
            pieces.extend([part, part.reversed()]);
        }
    }
    rings(pieces)
}

/// Where a piece of one ring lies to another ring: inside or outside it, or on its boundary,
/// running the same way as it ([`Side::Along`]) or the other way ([`Side::Against`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Inside,
    Outside,
    Along,
    Against,
}

/// `vertices` running counter-clockwise, from the same first corner.
fn counter_clockwise(vertices: &[Vertex]) -> Vec<Vertex> {
    if signed_area(vertices) < 0.0 {
        reversed(vertices)
    } else {
        vertices.to_vec()
    }
}

/// The pieces of `ring` cut where `other` meets it, those whose [`Side`] to `other` `keep`
/// accepts.
fn kept_pieces(ring: &[Vertex], other: &[Vertex], keep: impl Fn(Side) -> bool) -> Vec<Piece> {
    cut(ring, other)
        .into_iter()
        .filter(|piece| keep(side(piece, other)))
        .collect()
}

/// The pieces of the ring `ring`, each cut at the points where the boundary of the ring
/// `other` meets it, in their order.
fn cut(ring: &[Vertex], other: &[Vertex]) -> Vec<Piece> {
    let others = ring_pieces(other);
    ring_pieces(ring)
        .into_iter()
        .flat_map(|piece| piece.cut_at(others.iter().flat_map(|other| crossings(&piece, other))))
        .collect()
}

/// Where the piece `piece`, cut where the boundary of `other` meets it, lies to the ring
/// `other`: decided by its middle. It lies on the boundary where its middle lies on a piece of
/// `other` on the same line or circle.
fn side(piece: &Piece, other: &[Vertex]) -> Side {
    let middle = piece.middle();
    for boundary in ring_pieces(other) {
        let same_way = match (*piece, boundary) {
            (
                Piece::Line { from, to },
                Piece::Line {
                    from: start,
                    to: end,
                },
            ) => (distance_from_line(start, end, middle) <= TOLERANCE)
                .then(|| dot(sub(to, from), sub(end, start)) > 0.0),
            (Piece::Arc { arc, .. }, Piece::Arc { arc: other, .. }) => {
                on_one_circle(&arc, &other).then(|| arc.sweep.signum() == other.sweep.signum())
            }
            _ => None,
        };
        if let Some(same_way) = same_way
            && boundary.contains(middle)
        {
            return if same_way { Side::Along } else { Side::Against };
        }
    }
    if encloses(other, middle) {
        Side::Inside
    } else {
        Side::Outside
    }
}

/// Whether the ring `vertices` encloses `point`, a point not on its boundary: the ring winds
/// round it, the angles under which `point` sees its pieces adding up to a full turn.
fn encloses(vertices: &[Vertex], point: Point) -> bool {
    let winding: f64 = ring_pieces(vertices)
        .iter()
        .map(|piece| seen_under(piece, point))
        .sum();
    winding.abs() > PI
}

/// The signed angle under which `point`, a point not on `piece`, sees it, positive where the
/// piece runs counter-clockwise round it. An arc is seen under the angle of its chord, and a
/// full turn more where `point` lies between the two; half a turn from a point on its chord.
fn seen_under(piece: &Piece, point: Point) -> f64 {
    let (a, b) = (sub(piece.from(), point), sub(piece.to(), point));
    let chord = cross(a, b).atan2(dot(a, b));
    let Piece::Arc { arc, .. } = *piece else {
        return chord;
    };
    let along = sub(b, a);
    if cross(a, b).abs() <= TOLERANCE * along[0].hypot(along[1]) && dot(a, b) < 0.0 {
        PI * arc.sweep.signum()
    } else if distance(point, arc.centre) < arc.radius
        // An arc with a positive bulge lies right of its chord.
        && cross(along, scale(a, -1.0)) * arc.sweep < 0.0
    {
        chord + TAU * arc.sweep.signum()
    } else {
        chord
    }
}

/// The closed rings the pieces `pieces` make, each piece followed by one that starts where it
/// ends. Where several do, the one that turns farthest to the left, so that each ring goes
/// round one piece of the area on its left: by the direction it leaves in; in the same
/// direction, the one that bends farther to the left; one that leaves back the way the piece
/// before came lies on the side it bends to, and one that runs back along it on the same line
/// or circle (a slope divider taken both ways, #315) is the last choice. Every ring starts
/// with the first of its pieces in `pieces` and loses the corners where a piece goes on along
/// the same line or circle.
fn rings(pieces: Vec<Piece>) -> Vec<Vec<Vertex>> {
    let mut used = vec![false; pieces.len()];
    let mut rings = Vec::new();
    for first in 0..pieces.len() {
        if used[first] {
            continue;
        }
        used[first] = true;
        let mut ring = vec![pieces[first]];
        loop {
            let last = ring[ring.len() - 1];
            if distance(last.to(), ring[0].from()) <= TOLERANCE {
                rings.push(without_straight_corners(&ring));
                break;
            }
            let next = (0..pieces.len())
                .filter(|&index| {
                    !used[index] && distance(pieces[index].from(), last.to()) <= TOLERANCE
                })
                .max_by(|&a, &b| farther_left(&last, &pieces[a], &pieces[b]));
            // A chain that does not close, which pieces cut from two rings do not make.
            let Some(next) = next else {
                break;
            };
            used[next] = true;
            ring.push(pieces[next]);
        }
    }
    rings
}

/// How `a` and `b`, two pieces that start where `last` ends, turn from it, the one that turns
/// farther to the left greater ([`rings`]): by the direction they leave in; in the same
/// direction, the one that bends farther to the left; one that leaves back the way `last` came
/// lies on the side it bends to, and one that runs back along it on the same line or circle (a
/// slope divider taken both ways, #315) is the last choice.
fn farther_left(last: &Piece, a: &Piece, b: &Piece) -> Ordering {
    let turn = |next: &Piece| {
        let (before, after) = (last.arriving(), next.leaving());
        let angle = cross(before, after).atan2(dot(before, after));
        if PI - angle.abs() > TOLERANCE {
            angle
        } else if next.curvature() >= -last.curvature() {
            // Back along `last`, bending to the left of it run backwards or running along it:
            // to the right of the way `last` came.
            -PI
        } else {
            PI
        }
    };
    let (first, second) = (turn(a), turn(b));
    if (first - second).abs() <= TOLERANCE {
        a.curvature().total_cmp(&b.curvature())
    } else {
        first.total_cmp(&second)
    }
}

/// The corners of the closed chain of pieces `ring`, each with the bulge of its piece, without
/// those where a piece goes on from the one before along the same line or circle
/// ([`Piece::joined`]). It starts with the first corner it keeps.
fn without_straight_corners(ring: &[Piece]) -> Vec<Vertex> {
    let mut joined: Vec<Piece> = Vec::new();
    for piece in ring {
        match joined.last().and_then(|last| last.joined(piece)) {
            Some(both) => *joined.last_mut().expect("a piece to join") = both,
            None => joined.push(*piece),
        }
    }
    if joined.len() > 2
        && let Some(both) = joined[joined.len() - 1].joined(&joined[0])
    {
        joined.remove(0);
        *joined.last_mut().expect("more than two pieces") = both;
    }
    joined
        .iter()
        .map(|piece| Vertex {
            point: piece.from(),
            bulge: piece.bulge(),
        })
        .collect()
}

/// The area inside any of the rings `all`, as rings as with [`union`]: counter-clockwise
/// around each piece of it and clockwise around the holes in it (#317), e.g. the footprints
/// of walls and the rooms between them. Each ring is cut where any other meets it; a stretch
/// of boundary that several rings share running the same way counts once, one they share
/// running opposite ways (two areas side by side) not at all.
pub fn union_all(all: &[Vec<Vertex>]) -> Vec<Vec<Vertex>> {
    let counted: Vec<Vec<Vertex>> = all.iter().map(|ring| counter_clockwise(ring)).collect();
    let pieces: Vec<Vec<Piece>> = counted.iter().map(|ring| ring_pieces(ring)).collect();
    let mut kept = Vec::new();
    for (index, own) in pieces.iter().enumerate() {
        for piece in own {
            let points = pieces
                .iter()
                .enumerate()
                .filter(|&(other, _)| other != index)
                .flat_map(|(_, others)| others.iter().flat_map(|other| crossings(piece, other)));
            for part in piece.cut_at(points) {
                let outside = counted.iter().enumerate().all(|(other, ring)| {
                    other == index
                        || match side(&part, ring) {
                            Side::Outside => true,
                            // Kept by the first of the rings that share it.
                            Side::Along => other > index,
                            Side::Inside | Side::Against => false,
                        }
                });
                if outside {
                    kept.push(part);
                }
            }
        }
    }
    rings(kept)
}

/// Whether the ring `vertices` encloses `point`, a point not on its boundary, whichever way
/// it runs.
pub fn encloses_point(vertices: &[Vertex], point: Point) -> bool {
    encloses(vertices, point)
}

/// The smallest area round `point` that the pieces `pieces` enclose, e.g. the axes of walls
/// (#317): as a ring counter-clockwise, each corner where pieces meet or cross. Pieces with
/// an end that no other piece meets lead nowhere and do not count, nor does a piece twice.
/// `None` if they enclose no area round `point`.
pub fn enclosure(pieces: &[Piece], point: Point) -> Option<Vec<Vertex>> {
    let mut cut: Vec<Piece> = Vec::new();
    for (index, piece) in pieces.iter().enumerate() {
        let points = pieces
            .iter()
            .enumerate()
            .filter(|&(other, _)| other != index)
            .flat_map(|(_, other)| crossings(piece, other));
        for part in piece.cut_at(points) {
            if !cut.iter().any(|other| same_piece(other, &part)) {
                cut.push(part);
            }
        }
    }
    // Without the pieces with a loose end, until none is left.
    loop {
        let meeting = |end: Point| {
            cut.iter()
                .map(|piece| {
                    usize::from(distance(piece.from(), end) <= TOLERANCE)
                        + usize::from(distance(piece.to(), end) <= TOLERANCE)
                })
                .sum::<usize>()
        };
        let loose: Vec<bool> = cut
            .iter()
            .map(|piece| meeting(piece.from()) < 2 || meeting(piece.to()) < 2)
            .collect();
        if !loose.contains(&true) {
            break;
        }
        let mut flags = loose.into_iter();
        cut.retain(|_| !flags.next().unwrap_or(false));
    }
    // Each piece both ways, the way back next to it; every area between them lies to the left
    // of the ring that goes round it turning farthest to the left at each corner, never back
    // along the piece it came by.
    let directed: Vec<Piece> = cut
        .iter()
        .flat_map(|piece| [*piece, piece.reversed()])
        .collect();
    let mut used = vec![false; directed.len()];
    let mut smallest: Option<(f64, Vec<Vertex>)> = None;
    for first in 0..directed.len() {
        if used[first] {
            continue;
        }
        let mut ring = vec![first];
        let closed = loop {
            let last = ring[ring.len() - 1];
            used[last] = true;
            let from = &directed[last];
            let next = (0..directed.len())
                .filter(|&index| {
                    index != (last ^ 1) && distance(directed[index].from(), from.to()) <= TOLERANCE
                })
                .max_by(|&a, &b| farther_left(from, &directed[a], &directed[b]));
            match next {
                Some(next) if next == first => break true,
                Some(next) if !used[next] && ring.len() < directed.len() => ring.push(next),
                _ => break false,
            }
        };
        if !closed {
            continue;
        }
        let pieces: Vec<Piece> = ring.iter().map(|&index| directed[index]).collect();
        let vertices = without_straight_corners(&pieces);
        let area = signed_area(&vertices);
        if area > 0.0
            && encloses(&vertices, point)
            && smallest.as_ref().is_none_or(|(least, _)| area < *least)
        {
            smallest = Some((area, vertices));
        }
    }
    smallest.map(|(_, vertices)| vertices)
}

/// Whether `a` and `b` are one piece, either way round: the same ends and the same middle.
fn same_piece(a: &Piece, b: &Piece) -> bool {
    let ends = (distance(a.from(), b.from()) <= TOLERANCE && distance(a.to(), b.to()) <= TOLERANCE)
        || (distance(a.from(), b.to()) <= TOLERANCE && distance(a.to(), b.from()) <= TOLERANCE);
    ends && distance(a.middle(), b.middle()) <= TOLERANCE
}
