//! 2D math in plan, shared by the kernel and the geometry (crate `geometry`): a point, the
//! basic operations on it and where lines and circles cross, all decided by the one
//! tolerance [`TOLERANCE`]. Coordinates are metres in plan, x and y.

/// A point or a vector in plan, `[x, y]`.
pub type Point = [f64; 2];

/// The one tolerance of plan math. At or below this sine of the angle between them two
/// lines count as parallel and do not cross, and a line or a circle that misses a circle by
/// no more than this (squared, see [`line_circle_crossings`]) touches it. As a distance in
/// metres, a point this close to a line or a point lies on it (`CONNECTION_TOLERANCE` in
/// `validation.rs`, `COLLINEAR_TOLERANCE` in `wall_curve.rs` and `wall_split.rs`). The UI
/// and the mock of the backend decide by the same rule (`PLANE_TOLERANCE` in
/// `app/src/plan/Plane.ts`), e.g. greying „Schnittpunkt“ out; change both together.
pub const TOLERANCE: f64 = 1e-9;

pub fn add(a: Point, b: Point) -> Point {
    [a[0] + b[0], a[1] + b[1]]
}

pub fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}

pub fn scale(a: Point, factor: f64) -> Point {
    [a[0] * factor, a[1] * factor]
}

pub fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

/// The z component of the cross product: positive if `b` turns to the left of `a`.
pub fn cross(a: Point, b: Point) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

pub fn distance(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// The infinite straight line through `point` in the direction `direction`, of any length.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    pub point: Point,
    pub direction: Point,
}

impl Line {
    /// The line through `from` and `to`, its direction from `from` to `to`.
    pub fn through(from: Point, to: Point) -> Self {
        Self {
            point: from,
            direction: sub(to, from),
        }
    }

    /// The point `share` directions from `point`.
    pub fn at(&self, share: f64) -> Point {
        add(self.point, scale(self.direction, share))
    }
}

/// The line through the two points, e.g. the axis of a wall from its start to its end.
impl From<[Point; 2]> for Line {
    fn from([from, to]: [Point; 2]) -> Self {
        Self::through(from, to)
    }
}

/// Where the lines `a` and `b` cross, as shares of their directions from their points
/// ([`Line::at`]): `[on a, on b]`. `None` if they are parallel by [`TOLERANCE`], one has no
/// direction, or a number is not finite.
pub fn line_shares(a: Line, b: Line) -> Option<[f64; 2]> {
    let denominator = cross(a.direction, b.direction);
    let lengths = a.direction[0].hypot(a.direction[1]) * b.direction[0].hypot(b.direction[1]);
    if denominator.is_nan() || lengths.is_nan() || denominator.abs() <= TOLERANCE * lengths {
        return None;
    }
    let offset = sub(b.point, a.point);
    let shares = [
        cross(offset, b.direction) / denominator,
        cross(offset, a.direction) / denominator,
    ];
    shares
        .iter()
        .all(|share| share.is_finite())
        .then_some(shares)
}

/// Where the lines `a` and `b` cross; `None` as for [`line_shares`].
pub fn line_crossing(a: Line, b: Line) -> Option<Point> {
    line_shares(a, b).map(|[share, _]| a.at(share))
}

/// A circle in plan.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Circle {
    pub centre: Point,
    pub radius: f64,
}

/// Where the line `line` crosses the circle `circle`, in the direction of the line. A line
/// that touches the circle, or misses it by no more than [`TOLERANCE`] in the half chord
/// squared, meets it at one point, which comes twice. `None` for a line beside the circle,
/// without direction, or a number that is not finite.
pub fn line_circle_crossings(line: Line, circle: Circle) -> Option<[Point; 2]> {
    let length = line.direction[0].hypot(line.direction[1]);
    if !(length > 0.0 && length.is_finite()) {
        return None;
    }
    let unit = scale(line.direction, 1.0 / length);
    let to_centre = sub(circle.centre, line.point);
    let foot = dot(to_centre, unit);
    let beside = cross(unit, to_centre);
    let half_chord_squared = circle.radius * circle.radius - beside * beside;
    if half_chord_squared.is_nan() || half_chord_squared < -TOLERANCE {
        return None;
    }
    let half_chord = half_chord_squared.max(0.0).sqrt();
    Some([foot - half_chord, foot + half_chord].map(|at| add(line.point, scale(unit, at))))
}

/// Where the circles `a` and `b` cross: first the crossing to the left of the way from the
/// centre of `a` to that of `b`. Circles that touch, or miss each other by no more than
/// [`TOLERANCE`] in the height squared over that way, meet at one point, which comes
/// twice. `None` for circles apart or one inside the other, centres closer than
/// [`TOLERANCE`], or a number that is not finite.
pub fn circle_crossings(a: Circle, b: Circle) -> Option<[Point; 2]> {
    let gap = distance(a.centre, b.centre);
    if !(gap >= TOLERANCE && gap.is_finite()) {
        return None;
    }
    let along = (a.radius * a.radius - b.radius * b.radius + gap * gap) / (2.0 * gap);
    let height_squared = a.radius * a.radius - along * along;
    if height_squared.is_nan() || height_squared < -TOLERANCE {
        return None;
    }
    let height = height_squared.max(0.0).sqrt();
    let unit = scale(sub(b.centre, a.centre), 1.0 / gap);
    let foot = add(a.centre, scale(unit, along));
    let left = [-unit[1], unit[0]];
    Some([
        add(foot, scale(left, height)),
        add(foot, scale(left, -height)),
    ])
}
