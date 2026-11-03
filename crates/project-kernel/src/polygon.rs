//! 2D polygons in plan (#303, #304), e.g. the outline of a slab: a closed ring of corners, the
//! last one joined back to the first, each with the bulge of the piece to the next corner
//! (0 straight, else a circular arc). Its area, how far it reaches, whether it crosses itself
//! and where two of its pieces meet, decided by the one tolerance of plan math
//! ([`TOLERANCE`]). The UI and the mock of the backend decide by the same rules
//! (`app/src/plan/Polygon.ts`); change both together. How two rings lie to each other
//! ([`relation`]), their [`union`] and their [`difference`] (#307) build on [`Piece`] and
//! [`crossings`]: each ring is cut where the other one meets it, and its pieces are kept
//! by where they lie. They work on straight rings; a ring with an arc is [`HasArcs`] until
//! #308 cuts arcs as well.

use std::f64::consts::{FRAC_PI_2, TAU};

use crate::plane::{
    Circle, Line, Point, TOLERANCE, add, circle_crossings, cross, distance, dot,
    line_circle_crossings, line_shares, scale, sub,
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
        let angle = (point[1] - self.centre[1]).atan2(point[0] - self.centre[0]);
        let turned = ((angle - self.start_angle) * self.sweep.signum()).rem_euclid(TAU);
        let tolerance = TOLERANCE / self.radius;
        turned <= self.sweep.abs() + tolerance || turned >= TAU - tolerance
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

    /// The direction the piece leaves its start in (not of unit length).
    fn leaving(&self) -> Point {
        match *self {
            Self::Line { from, to } => sub(to, from),
            Self::Arc { arc, .. } => arc.tangent_at(arc.start_angle),
        }
    }

    /// The direction the piece arrives at its end in (not of unit length).
    fn arriving(&self) -> Point {
        match *self {
            Self::Line { from, to } => sub(to, from),
            Self::Arc { arc, .. } => arc.tangent_at(arc.start_angle + arc.sweep),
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

/// A ring has an arc: [`relation`], [`union`] and [`difference`] work on straight rings
/// until #308 cuts arcs as well.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HasArcs;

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
pub fn relation(a: &[Vertex], b: &[Vertex]) -> Result<Relation, HasArcs> {
    let (a, b) = (straight(a)?, straight(b)?);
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
    Ok(relation)
}

/// The area inside either of the rings `a` and `b`, as rings counter-clockwise around it
/// and clockwise around the holes in it, each without a corner on a straight line. One ring
/// for two rings that overlap or share a stretch of their boundaries; two for rings apart
/// or touching in a point. A ring touches itself where the area does.
pub fn union(a: &[Vertex], b: &[Vertex]) -> Result<Vec<Vec<Vertex>>, HasArcs> {
    let (a, b) = (
        counter_clockwise(straight(a)?),
        counter_clockwise(straight(b)?),
    );
    let mut kept = kept_pieces(&a, &b, |side| matches!(side, Side::Outside | Side::Along));
    kept.extend(kept_pieces(&b, &a, |side| side == Side::Outside));
    Ok(rings(kept))
}

/// The area inside the ring `a` and outside the ring `b`, as rings as with [`union`]: none
/// if `b` covers `a`, one with an indentation where `b` reaches over its boundary, two
/// where `b` cuts it in two, and `a` with `b` turned round as a hole where `b` lies inside
/// it apart from its boundary.
pub fn difference(a: &[Vertex], b: &[Vertex]) -> Result<Vec<Vec<Vertex>>, HasArcs> {
    let (a, b) = (
        counter_clockwise(straight(a)?),
        counter_clockwise(straight(b)?),
    );
    let mut kept = kept_pieces(&a, &b, |side| matches!(side, Side::Outside | Side::Against));
    kept.extend(
        kept_pieces(&b, &a, |side| side == Side::Inside)
            .into_iter()
            .map(|piece| Piece::Line {
                from: piece.to(),
                to: piece.from(),
            }),
    );
    Ok(rings(kept))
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

/// `vertices` if every piece is straight.
fn straight(vertices: &[Vertex]) -> Result<&[Vertex], HasArcs> {
    if vertices.iter().any(|vertex| vertex.bulge != 0.0) {
        Err(HasArcs)
    } else {
        Ok(vertices)
    }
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

/// The pieces of the straight ring `ring`, each cut at the points where the boundary of the
/// straight ring `other` meets it, in their order.
fn cut(ring: &[Vertex], other: &[Vertex]) -> Vec<Piece> {
    let others = ring_pieces(other);
    ring_pieces(ring)
        .into_iter()
        .flat_map(|piece| {
            let Piece::Line { from, to } = piece else {
                unreachable!("a ring with an arc is refused before it is cut (#308)");
            };
            let along = sub(to, from);
            let length = along[0].hypot(along[1]);
            let mut distances: Vec<f64> = others
                .iter()
                .flat_map(|other| crossings(&piece, other))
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
                .map(|ends| Piece::Line {
                    from: ends[0],
                    to: ends[1],
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Where the straight piece `piece`, cut where the boundary of `other` meets it, lies to the
/// straight ring `other`: decided by its middle.
fn side(piece: &Piece, other: &[Vertex]) -> Side {
    let middle = scale(add(piece.from(), piece.to()), 0.5);
    for boundary in ring_pieces(other) {
        let (from, to) = (boundary.from(), boundary.to());
        if distance_from_line(from, to, middle) <= TOLERANCE && boundary.contains(middle) {
            return if dot(sub(piece.to(), piece.from()), sub(to, from)) > 0.0 {
                Side::Along
            } else {
                Side::Against
            };
        }
    }
    if encloses(other, middle) {
        Side::Inside
    } else {
        Side::Outside
    }
}

/// Whether the straight ring `vertices` encloses `point`, a point not on its boundary: a
/// ray from it crosses the ring an odd number of times.
fn encloses(vertices: &[Vertex], point: Point) -> bool {
    let mut inside = false;
    for piece in ring_pieces(vertices) {
        let (a, b) = (piece.from(), piece.to());
        if (a[1] > point[1]) != (b[1] > point[1]) {
            let x = a[0] + (point[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1]);
            if x > point[0] {
                inside = !inside;
            }
        }
    }
    inside
}

/// The closed rings the straight pieces `pieces` make, each piece followed by one that
/// starts where it ends. Where several do, the one that turns farthest to the left, so that
/// each ring goes round one piece of the area on its left. Every ring starts with the first
/// of its pieces in `pieces` and loses the corners on a straight line.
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
            let turn = |next: &Piece| {
                let (before, after) = (sub(last.to(), last.from()), sub(next.to(), next.from()));
                cross(before, after).atan2(dot(before, after))
            };
            let next = (0..pieces.len())
                .filter(|&index| {
                    !used[index] && distance(pieces[index].from(), last.to()) <= TOLERANCE
                })
                .max_by(|&a, &b| turn(&pieces[a]).total_cmp(&turn(&pieces[b])));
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

/// The corners of the closed chain of straight pieces `ring`, without those where a piece
/// goes straight on from the one before.
fn without_straight_corners(ring: &[Piece]) -> Vec<Vertex> {
    let count = ring.len();
    (0..count)
        .filter(|&index| {
            let (before, after) = (&ring[(index + count - 1) % count], &ring[index]);
            let (a, b) = (
                sub(before.to(), before.from()),
                sub(after.to(), after.from()),
            );
            cross(a, b).abs() > TOLERANCE * a[0].hypot(a[1]) * b[0].hypot(b[1]) || dot(a, b) < 0.0
        })
        .map(|index| Vertex {
            point: ring[index].from(),
            bulge: 0.0,
        })
        .collect()
}
