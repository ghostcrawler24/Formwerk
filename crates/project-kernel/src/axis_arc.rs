//! The arc of a wall's axis (`placement.arcAngle`): the wall runs on a circular arc between
//! the two points of its axis, which stays exactly two points. The angle is the arc's
//! central angle in degrees, signed: positive bulges to the left of the axis, seen from its
//! start to its end point, negative to the right; 0 is straight.
//!
//! Bounding box, quantities, the fit of openings and „Bezugsseite umschalten“ use this
//! geometry, and the crate `geometry` builds the wall's solids and plan cut from it, so that
//! mesh, plan and kernel agree.

use std::f64::consts::PI;

use crate::plane::{Circle, Line, TOLERANCE, line_circle_crossings};
use crate::polygon::Vertex;

/// The circular arc of a wall's axis in plan, in project coordinates (metres).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AxisArc {
    centre: [f64; 2],
    radius: f64,
    /// Angle of the start point, seen from the centre (radians).
    start_angle: f64,
    /// Signed angle the arc sweeps from start to end, positive counter-clockwise (radians).
    sweep: f64,
}

impl AxisArc {
    /// The arc from `start` to `end` with the central angle `arc_angle` (degrees, positive
    /// bulging to the left); `None` for a straight axis (an angle of 0), an angle that is
    /// not finite or whose magnitude is 360 or more, and an axis of length zero.
    pub fn new(start: [f64; 2], end: [f64; 2], arc_angle: f64) -> Option<Self> {
        if arc_angle == 0.0 || !arc_angle.is_finite() || arc_angle.abs() >= 360.0 {
            return None;
        }
        let chord = [end[0] - start[0], end[1] - start[1]];
        let length = chord[0].hypot(chord[1]);
        if length == 0.0 || !length.is_finite() {
            return None;
        }
        let half = arc_angle.to_radians() / 2.0;
        // The unit vector to the left of the chord; the centre lies on the other side of
        // the chord than the arc for less than a half circle.
        let left = [-chord[1] / length, chord[0] / length];
        let middle = [(start[0] + end[0]) / 2.0, (start[1] + end[1]) / 2.0];
        let behind = length / 2.0 * half.cos() / half.sin();
        let centre = [middle[0] - left[0] * behind, middle[1] - left[1] * behind];
        let radius = length / 2.0 / half.sin().abs();
        Some(Self {
            centre,
            radius,
            start_angle: (start[1] - centre[1]).atan2(start[0] - centre[0]),
            // Bulging to the left runs clockwise.
            sweep: -arc_angle.to_radians(),
        })
    }

    /// The arc angle (degrees, as [`AxisArc::new`] takes it) of the arc from `start` to
    /// `end` that runs through `point`: 360° less twice the angle at `point` between `start`
    /// and `end` (inscribed angle), positive if `point` lies to the left of the chord. 0 for
    /// a point on the line through `start` and `end`, through which no arc runs, and for an
    /// axis of length zero; nearly 0 for a point near the chord between the ends, nearly
    /// ±360° for one far away.
    pub fn angle_through(start: [f64; 2], end: [f64; 2], point: [f64; 2]) -> f64 {
        let chord = [end[0] - start[0], end[1] - start[1]];
        let to_point = [point[0] - start[0], point[1] - start[1]];
        let side = chord[0] * to_point[1] - chord[1] * to_point[0];
        if side == 0.0 || !side.is_finite() {
            return 0.0;
        }
        let [a, b] = [start, end].map(|p| [p[0] - point[0], p[1] - point[1]]);
        let inscribed = (a[0] * b[1] - a[1] * b[0])
            .abs()
            .atan2(a[0] * b[0] + a[1] * b[1]);
        (360.0 - 2.0 * inscribed.to_degrees()).copysign(side)
    }

    pub fn centre(&self) -> [f64; 2] {
        self.centre
    }

    pub fn radius(&self) -> f64 {
        self.radius
    }

    /// Length of the arc (metres).
    pub fn length(&self) -> f64 {
        self.radius * self.sweep.abs()
    }

    /// The radius of the arc `across` metres beside it, towards its left (as
    /// `ReferenceSide::faces_across_axis` measures): larger on the outside of the bend.
    pub fn radius_across(&self, across: f64) -> f64 {
        self.radius - self.sweep.signum() * across
    }

    /// The point `along` metres along the arc from its start and `across` metres beside
    /// it towards its left.
    pub fn point(&self, along: f64, across: f64) -> [f64; 2] {
        let angle = self.angle_at(along);
        let radius = self.radius_across(across);
        [
            self.centre[0] + radius * angle.cos(),
            self.centre[1] + radius * angle.sin(),
        ]
    }

    /// The unit vector to the left of the arc `along` metres from its start: away from the
    /// centre where it bends to the right, towards it where it bends to the left.
    pub fn left_at(&self, along: f64) -> [f64; 2] {
        let angle = self.angle_at(along);
        let outwards = -self.sweep.signum();
        [outwards * angle.cos(), outwards * angle.sin()]
    }

    /// Smallest and largest x and y of the arc `across` metres beside it: its end points
    /// and every point where it runs parallel to x or y.
    pub fn bounds(&self, across: f64) -> ([f64; 2], [f64; 2]) {
        self.bounds_between(0.0, self.length(), across)
    }

    /// Like [`AxisArc::bounds`], for the piece of the arc from `from` to `to` metres along
    /// it (`from` ≤ `to`).
    pub fn bounds_between(&self, from: f64, to: f64, across: f64) -> ([f64; 2], [f64; 2]) {
        let radius = self.radius_across(across);
        let mut points = vec![self.point(from, across), self.point(to, across)];
        let [first, last] = [self.angle_at(from), self.angle_at(to)];
        let (low, high) = (first.min(last), first.max(last));
        let mut quarter = (low / (PI / 2.0)).ceil() * (PI / 2.0);
        while quarter < high {
            points.push([
                self.centre[0] + radius * quarter.cos(),
                self.centre[1] + radius * quarter.sin(),
            ]);
            quarter += PI / 2.0;
        }
        let mut min = [f64::INFINITY; 2];
        let mut max = [f64::NEG_INFINITY; 2];
        for point in points {
            for axis in 0..2 {
                min[axis] = min[axis].min(point[axis]);
                max[axis] = max[axis].max(point[axis]);
            }
        }
        (min, max)
    }

    /// The outline in plan of what runs along the arc from `from` to `to` metres (`from` <
    /// `to`) between the faces `right` and `left` across it: a ring sector, or one that comes
    /// to a point at the centre where a face would lie beyond it (#520).
    pub(crate) fn sector(&self, [from, to]: [f64; 2], [right, left]: [f64; 2]) -> Vec<Vertex> {
        let bulge = (self.sweep * (to - from) / self.length() / 4.0).tan();
        let corner = |along: f64, across: f64, bulge: f64| Vertex {
            point: self.point(along, across),
            bulge,
        };
        let (inner, outer) = if self.radius_across(right) < self.radius_across(left) {
            (right, left)
        } else {
            (left, right)
        };
        let mut ring = vec![corner(from, outer, bulge), corner(to, outer, 0.0)];
        if self.radius_across(inner) > TOLERANCE {
            ring.extend([corner(to, inner, -bulge), corner(from, inner, 0.0)]);
        } else {
            ring.push(Vertex {
                point: self.centre,
                bulge: 0.0,
            });
        }
        ring
    }

    /// Area of the ring sector between `right` and `left` across the arc (metres, as
    /// `ReferenceSide::faces_across_axis` gives them), in square metres.
    pub fn area_between(&self, right: f64, left: f64) -> f64 {
        let [a, b] = [self.radius_across(right), self.radius_across(left)];
        (a * a - b * b).abs() / 2.0 * self.sweep.abs()
    }

    /// Where `point` lies seen from the arc: how far along it from its start, going round
    /// the whole circle in the arc's direction (0 up to its circumference), and how far
    /// beside it towards its left, as [`AxisArc::point`] takes them.
    pub fn locate(&self, point: [f64; 2]) -> (f64, f64) {
        let offset = [point[0] - self.centre[0], point[1] - self.centre[1]];
        let angle = offset[1].atan2(offset[0]);
        let turned = (self.sweep.signum() * (angle - self.start_angle)).rem_euclid(2.0 * PI);
        let across = (self.radius - offset[0].hypot(offset[1])) * self.sweep.signum();
        (turned * self.radius, across)
    }

    /// Where the infinite line `line` (with a direction) crosses the arc: how far along the
    /// arc from its start (as [`AxisArc::point`] takes it), strictly between 0 and its
    /// length, in increasing order; none for a line beside the circle or touching it.
    pub fn line_crossings(&self, line: Line) -> Vec<f64> {
        let circle = Circle {
            centre: self.centre,
            radius: self.radius,
        };
        let Some(crossings) = line_circle_crossings(line, circle) else {
            return Vec::new();
        };
        // A line that touches the circle crosses it nowhere.
        if crossings[0] == crossings[1] {
            return Vec::new();
        }
        let mut alongs = crossings
            .into_iter()
            .map(|point| self.locate(point).0)
            .filter(|along| *along > 0.0 && *along < self.length())
            .collect::<Vec<_>>();
        alongs.sort_by(f64::total_cmp);
        alongs
    }

    fn angle_at(&self, along: f64) -> f64 {
        self.start_angle + self.sweep.signum() * along / self.radius
    }
}
