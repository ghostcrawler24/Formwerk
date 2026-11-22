//! Checks of every operation of a solid before OpenCascade sees it (ADR 0002, ADR 0006).
//! An extrusion fails with the first defect in this order: coordinates out of range,
//! vector not upwards, degenerate segments, open profile, profile touching itself, names
//! not one per segment. A union or difference is as valid as its operands. A trim fails
//! with the first defect of the solid it trims, then of its plane: coordinates out of
//! range, normal without length, nothing of the solid behind the plane. A placed solid fails
//! with the first defect of its placement, coordinates out of range or axes that are no unit
//! vectors at right angles, then of the solid it places.
//!
//! Self-intersection is exact for lines and arcs: two segments that do not meet at a
//! corner must stay [`OpenCascadeEngine::MIN_DIMENSION`] apart, and two that meet at a
//! corner must not meet anywhere else nor run back into each other there.

use std::f64::consts::TAU;

use geometry::{Placement, Plane, Profile, Segment, Solid, SolidDefect, circle_through};
use glam::{DVec2, DVec3};

use crate::OpenCascadeEngine;

const MIN: f64 = OpenCascadeEngine::MIN_DIMENSION;
const MAX: f64 = OpenCascadeEngine::MAX_EXTENT;
/// Smallest angle between two segments at a corner (radians): below it they run back
/// into each other.
const MIN_ANGLE: f64 = 1e-9;

pub(crate) fn check_solid(solid: &Solid) -> Result<(), SolidDefect> {
    match solid {
        Solid::Extrude {
            profile,
            vector,
            names,
        } => {
            check_extrusion(profile, *vector)?;
            if names.edges.len() != profile.segments.len() {
                return Err(SolidDefect::Unnamed);
            }
            Ok(())
        }
        Solid::Union(first, second) | Solid::Difference(first, second) => {
            check_solid(first)?;
            check_solid(second)
        }
        Solid::Trim { solid, plane, .. } => {
            check_solid(solid)?;
            check_trim(solid, plane)
        }
        Solid::Placed { solid, placement } => {
            check_placement(placement)?;
            check_solid(solid)
        }
    }
}

/// Largest deviation of the length of an axis of a placement from 1, and of the cosine of
/// the angle between its axes from 0.
const AXIS_TOLERANCE: f64 = 1e-9;

fn check_placement(placement: &Placement) -> Result<(), SolidDefect> {
    let in_range = |value: f64| value.is_finite() && value.abs() <= MAX;
    let coordinates = placement
        .origin
        .into_iter()
        .chain(placement.x_axis)
        .chain(placement.y_axis);
    if !coordinates.into_iter().all(in_range) {
        return Err(SolidDefect::OutOfRange);
    }
    let [x_axis, y_axis] = [placement.x_axis, placement.y_axis].map(DVec3::from);
    let unit = |axis: DVec3| (axis.length() - 1.0).abs() <= AXIS_TOLERANCE;
    if !unit(x_axis) || !unit(y_axis) || x_axis.dot(y_axis).abs() > AXIS_TOLERANCE {
        return Err(SolidDefect::Skewed);
    }
    Ok(())
}

fn check_trim(solid: &Solid, plane: &Plane) -> Result<(), SolidDefect> {
    let in_range = |value: f64| value.is_finite() && value.abs() <= MAX;
    if !plane.point.into_iter().chain(plane.normal).all(in_range) {
        return Err(SolidDefect::OutOfRange);
    }
    let normal = DVec3::from(plane.normal)
        .try_normalize()
        .ok_or(SolidDefect::ZeroNormal)?;
    // How far the solid reaches behind the plane.
    let behind = reach(solid, -normal) + DVec3::from(plane.point).dot(normal);
    if behind < MIN {
        return Err(SolidDefect::TrimmedAway);
    }
    Ok(())
}

/// How far the solid reaches in `direction` (a unit vector): the largest dot product of
/// one of its points with it, or an upper bound of it. Exact for extrusions, unions and placed
/// solids; a difference counts as its first solid and a trim as the solid it trims. Expects a solid
/// that passed [`check_solid`].
pub(crate) fn reach(solid: &Solid, direction: DVec3) -> f64 {
    match solid {
        Solid::Extrude {
            profile, vector, ..
        } => {
            let across = direction.truncate();
            let corners = profile
                .edges()
                .filter_map(|(from, segment)| Curve::new(from, segment))
                .flat_map(|curve| [Some(curve.from()), curve.farthest_along(across)])
                .flatten();
            let in_plane = corners
                .map(|corner| corner.dot(across))
                .fold(f64::NEG_INFINITY, f64::max);
            in_plane + profile.z * direction.z + DVec3::from(*vector).dot(direction).max(0.0)
        }
        Solid::Union(first, second) => reach(first, direction).max(reach(second, direction)),
        Solid::Difference(kept, _) => reach(kept, direction),
        Solid::Trim { solid, .. } => reach(solid, direction),
        Solid::Placed { solid, placement } => {
            let local = DVec3::from(placement.local_vector(direction.to_array()));
            reach(solid, local) + DVec3::from(placement.origin).dot(direction)
        }
    }
}

fn check_extrusion(profile: &Profile, vector: [f64; 3]) -> Result<(), SolidDefect> {
    let in_range = |value: f64| value.is_finite() && value.abs() <= MAX;
    let points =
        std::iter::once(profile.start).chain(profile.segments.iter().flat_map(|segment| {
            match *segment {
                Segment::Line { end } => vec![end],
                Segment::Arc { through, end } => vec![through, end],
            }
        }));
    let mut coordinates = points.flatten().chain([profile.z]).chain(vector);
    if !coordinates.all(in_range) {
        return Err(SolidDefect::OutOfRange);
    }
    if vector[2] < MIN {
        return Err(SolidDefect::NotUpward);
    }
    let curves = profile
        .edges()
        .map(|(from, segment)| Curve::new(from, segment))
        .collect::<Option<Vec<_>>>()
        .ok_or(SolidDefect::Degenerate)?;
    if curves.is_empty() {
        return Err(SolidDefect::Degenerate);
    }
    if !profile.is_closed() {
        return Err(SolidDefect::NotClosed);
    }
    if touches_itself(&curves) {
        return Err(SolidDefect::SelfIntersecting);
    }
    Ok(())
}

/// A segment of a profile with its geometry worked out.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Curve {
    Line {
        from: DVec2,
        to: DVec2,
    },
    Arc {
        from: DVec2,
        to: DVec2,
        centre: DVec2,
        radius: f64,
        /// Angle where the arc starts, seen from the centre.
        start_angle: f64,
        /// Signed angle the arc sweeps, positive counter-clockwise.
        sweep: f64,
    },
}

impl Curve {
    /// The segment's geometry, or `None` if it is degenerate: shorter than [`MIN`], or an
    /// arc whose middle point lies closer than [`MIN`] to its chord or whose radius is
    /// beyond [`MAX`].
    pub(crate) fn new(from: [f64; 2], segment: Segment) -> Option<Self> {
        let from = DVec2::from(from);
        let to = DVec2::from(segment.end());
        if from.distance(to) < MIN {
            return None;
        }
        match segment {
            Segment::Line { .. } => Some(Self::Line { from, to }),
            Segment::Arc { through, .. } => {
                let through = DVec2::from(through);
                let chord = to - from;
                let height = chord.perp_dot(through - from).abs() / chord.length();
                if height < MIN || through.distance(from) < MIN || through.distance(to) < MIN {
                    return None;
                }
                let (centre, radius) = circle_through(from.into(), through.into(), to.into())?;
                if radius > MAX {
                    return None;
                }
                let centre = DVec2::from(centre);
                let angle = |point: DVec2| (point - centre).y.atan2((point - centre).x);
                let start_angle = angle(from);
                let counter_clockwise = |point: DVec2| (angle(point) - start_angle).rem_euclid(TAU);
                let to_end = counter_clockwise(to);
                let sweep = if counter_clockwise(through) < to_end {
                    to_end
                } else {
                    to_end - TAU
                };
                Some(Self::Arc {
                    from,
                    to,
                    centre,
                    radius,
                    start_angle,
                    sweep,
                })
            }
        }
    }

    fn from(&self) -> DVec2 {
        match *self {
            Self::Line { from, .. } | Self::Arc { from, .. } => from,
        }
    }

    fn to(&self) -> DVec2 {
        match *self {
            Self::Line { to, .. } | Self::Arc { to, .. } => to,
        }
    }

    /// The point halfway along the curve.
    fn middle(&self) -> DVec2 {
        match *self {
            Self::Line { from, to } => (from + to) / 2.0,
            Self::Arc {
                centre,
                radius,
                start_angle,
                sweep,
                ..
            } => {
                let angle = start_angle + sweep / 2.0;
                centre + DVec2::new(angle.cos(), angle.sin()) * radius
            }
        }
    }

    /// The point of an arc that lies farthest along `direction`, if it is no end of the
    /// arc; `None` for a line or a direction without length.
    fn farthest_along(&self, direction: DVec2) -> Option<DVec2> {
        let Self::Arc { centre, radius, .. } = *self else {
            return None;
        };
        let direction = direction.try_normalize()?;
        let angle = direction.y.atan2(direction.x);
        self.covers_angle(angle)
            .then(|| centre + direction * radius)
    }

    /// Unit direction of travel at `point` on the curve.
    pub(crate) fn direction_at(&self, point: DVec2) -> DVec2 {
        match *self {
            Self::Line { from, to } => (to - from).normalize(),
            Self::Arc { centre, sweep, .. } => (point - centre).perp().normalize() * sweep.signum(),
        }
    }

    /// Whether the point on the arc's circle at `angle` lies on the arc; always for a
    /// line.
    fn covers_angle(&self, angle: f64) -> bool {
        match *self {
            Self::Line { .. } => true,
            Self::Arc {
                start_angle, sweep, ..
            } => {
                let (low, width) = if sweep >= 0.0 {
                    (start_angle, sweep)
                } else {
                    (start_angle + sweep, -sweep)
                };
                (angle - low).rem_euclid(TAU) <= width
            }
        }
    }

    /// Whether `point`, known to lie on the curve's line or circle, lies on the curve.
    fn covers(&self, point: DVec2) -> bool {
        match *self {
            Self::Line { from, to } => {
                let along = (point - from).dot(to - from) / (to - from).length_squared();
                (0.0..=1.0).contains(&along)
            }
            Self::Arc { centre, .. } => {
                let offset = point - centre;
                self.covers_angle(offset.y.atan2(offset.x))
            }
        }
    }

    /// Distance of `point` from the curve.
    pub(crate) fn distance_to(&self, point: DVec2) -> f64 {
        match *self {
            Self::Line { from, to } => {
                let along =
                    ((point - from).dot(to - from) / (to - from).length_squared()).clamp(0.0, 1.0);
                point.distance(from + (to - from) * along)
            }
            Self::Arc {
                from,
                to,
                centre,
                radius,
                ..
            } => {
                let offset = point - centre;
                if offset != DVec2::ZERO && self.covers_angle(offset.y.atan2(offset.x)) {
                    (offset.length() - radius).abs()
                } else {
                    point.distance(from).min(point.distance(to))
                }
            }
        }
    }
}

/// Points where two curves meet, ignoring whether they overlap along a stretch (lines
/// on one line, arcs on one circle); [`touches_itself`] covers overlaps separately.
fn crossings(first: &Curve, second: &Curve) -> Vec<DVec2> {
    let candidates = match (*first, *second) {
        (Curve::Line { from: a, to: b }, Curve::Line { from: c, to: d }) => {
            let denominator = (b - a).perp_dot(d - c);
            if denominator == 0.0 {
                Vec::new()
            } else {
                let along = (c - a).perp_dot(d - c) / denominator;
                vec![a + (b - a) * along]
            }
        }
        (Curve::Line { from, to }, Curve::Arc { centre, radius, .. })
        | (Curve::Arc { centre, radius, .. }, Curve::Line { from, to }) => {
            line_circle(from, to, centre, radius)
        }
        (
            Curve::Arc {
                centre: c1,
                radius: r1,
                ..
            },
            Curve::Arc {
                centre: c2,
                radius: r2,
                ..
            },
        ) => circle_circle(c1, r1, c2, r2),
    };
    candidates
        .into_iter()
        .filter(|&point| first.covers(point) && second.covers(point))
        .collect()
}

/// Points where the line through `from` and `to` meets the circle.
fn line_circle(from: DVec2, to: DVec2, centre: DVec2, radius: f64) -> Vec<DVec2> {
    let direction = (to - from).normalize();
    let foot = from + direction * (centre - from).dot(direction);
    let distance = foot.distance(centre);
    if distance > radius {
        return Vec::new();
    }
    let half_chord = (radius * radius - distance * distance).sqrt();
    vec![foot - direction * half_chord, foot + direction * half_chord]
}

/// Points where two circles meet; none for concentric circles.
fn circle_circle(c1: DVec2, r1: f64, c2: DVec2, r2: f64) -> Vec<DVec2> {
    let distance = c1.distance(c2);
    if distance == 0.0 || distance > r1 + r2 || distance < (r1 - r2).abs() {
        return Vec::new();
    }
    let towards = (c2 - c1) / distance;
    let along = (distance * distance + r1 * r1 - r2 * r2) / (2.0 * distance);
    let half_chord = (r1 * r1 - along * along).max(0.0).sqrt();
    let middle = c1 + towards * along;
    vec![
        middle + towards.perp() * half_chord,
        middle - towards.perp() * half_chord,
    ]
}

/// Smallest distance between two curves: zero where they meet, else the least of the
/// distances at the critical points (end points against the other curve, and the points
/// where the connecting line is normal to both curves).
fn distance(first: &Curve, second: &Curve) -> f64 {
    if !crossings(first, second).is_empty() || overlap(first, second) {
        return 0.0;
    }
    let ends = [
        first.distance_to(second.from()),
        first.distance_to(second.to()),
        second.distance_to(first.from()),
        second.distance_to(first.to()),
    ];
    normal_pairs(first, second)
        .into_iter()
        .filter(|&(on_first, on_second)| first.covers(on_first) && second.covers(on_second))
        .map(|(on_first, on_second)| on_first.distance(on_second))
        .chain(ends)
        .fold(f64::INFINITY, f64::min)
}

/// Pairs of points on the line or circle of each curve (first, second) whose connecting
/// line is normal to both. Concentric arcs have none: their end points decide.
fn normal_pairs(first: &Curve, second: &Curve) -> Vec<(DVec2, DVec2)> {
    match (*first, *second) {
        (Curve::Line { .. }, Curve::Line { .. }) => Vec::new(),
        (Curve::Line { from, to }, Curve::Arc { centre, radius, .. }) => {
            let direction = (to - from).normalize();
            let foot = from + direction * (centre - from).dot(direction);
            let normal = direction.perp();
            [normal, -normal]
                .into_iter()
                .map(|side| (foot, centre + side * radius))
                .collect()
        }
        (Curve::Arc { .. }, Curve::Line { .. }) => normal_pairs(second, first)
            .into_iter()
            .map(|(on_line, on_arc)| (on_arc, on_line))
            .collect(),
        (
            Curve::Arc {
                centre: c1,
                radius: r1,
                ..
            },
            Curve::Arc {
                centre: c2,
                radius: r2,
                ..
            },
        ) => {
            if c1.distance(c2) < MIN {
                return Vec::new();
            }
            let towards = (c2 - c1).normalize();
            let mut pairs = Vec::new();
            for first_side in [towards, -towards] {
                for second_side in [towards, -towards] {
                    pairs.push((c1 + first_side * r1, c2 + second_side * r2));
                }
            }
            pairs
        }
    }
}

/// Whether two curves run along each other for a stretch: lines on one line with an
/// overlap longer than [`MIN`], or arcs on one circle that share more than an end point.
fn overlap(first: &Curve, second: &Curve) -> bool {
    match (*first, *second) {
        (Curve::Line { from: a, to: b }, Curve::Line { from: c, to: d }) => {
            let direction = (b - a).normalize();
            let off_line = |point: DVec2| direction.perp_dot(point - a).abs();
            if off_line(c) >= MIN || off_line(d) >= MIN {
                return false;
            }
            let along = |point: DVec2| (point - a).dot(direction);
            let (low, high) = (along(c).min(along(d)), along(c).max(along(d)));
            high.min(along(b)) - low.max(0.0) > MIN
        }
        (
            Curve::Arc {
                centre: c1,
                radius: r1,
                ..
            },
            Curve::Arc {
                centre: c2,
                radius: r2,
                ..
            },
        ) if c1.distance(c2) < MIN && (r1 - r2).abs() < MIN => {
            let strictly_on = |curve: &Curve, point: DVec2| {
                curve.distance_to(point) < MIN && !is_end(curve, point)
            };
            [first.from(), first.to(), first.middle()]
                .into_iter()
                .any(|point| strictly_on(second, point))
                || [second.from(), second.to(), second.middle()]
                    .into_iter()
                    .any(|point| strictly_on(first, point))
        }
        _ => false,
    }
}

fn is_end(curve: &Curve, point: DVec2) -> bool {
    curve.from().distance(point) < MIN || curve.to().distance(point) < MIN
}

/// Whether the closed chain of curves crosses or touches itself.
fn touches_itself(curves: &[Curve]) -> bool {
    let count = curves.len();
    for first in 0..count {
        for second in first + 1..count {
            let (a, b) = (&curves[first], &curves[second]);
            // Corners the two curves share: the end of one is the start of the other.
            let mut corners = Vec::new();
            if second == first + 1 {
                corners.push(a.to());
            }
            if first == 0 && second == count - 1 {
                corners.push(a.from());
            }
            if corners.is_empty() {
                if distance(a, b) < MIN {
                    return true;
                }
                continue;
            }
            if overlap(a, b) {
                return true;
            }
            let away_from_corners =
                |point: &DVec2| corners.iter().all(|corner| corner.distance(*point) >= MIN);
            if crossings(a, b).iter().any(away_from_corners) {
                return true;
            }
            // An end that is no shared corner must not lie on the other curve.
            let end_on_other = [(a, b), (b, a)].into_iter().any(|(own, other)| {
                [own.from(), own.to()]
                    .iter()
                    .filter(|point| away_from_corners(point))
                    .any(|&point| other.distance_to(point) < MIN)
            });
            if end_on_other {
                return true;
            }
            // At a corner the curves must not run back into each other.
            for corner in &corners {
                let (arriving, leaving) = if a.to().distance(*corner) < MIN {
                    (a, b)
                } else {
                    (b, a)
                };
                let incoming = arriving.direction_at(*corner);
                let outgoing = leaving.direction_at(*corner);
                if incoming.perp_dot(outgoing).abs() < MIN_ANGLE.sin()
                    && incoming.dot(outgoing) < 0.0
                {
                    return true;
                }
            }
        }
    }
    false
}
