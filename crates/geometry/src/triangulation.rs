//! The triangles of a polygon of the floor plan (#662): its cut areas, slabs with cut-outs and
//! outlines, as the UI fills them.
//!
//! It clips ears: a corner whose triangle lies in the polygon goes off as a triangle, until
//! nothing is left. Which corner is one is decided exactly (the sign of every area is the true
//! one, also where rounding would hide it), so the rings the floor plan has need no special
//! care: a ring may touch itself, run back on its own edge, as it does on the bridge to a hole,
//! and pass a point twice. For every ring that does not cross itself there is an ear or a corner
//! without area until the end, so the triangles have the area of the polygon and do not overlap.

/// How deep an edge may reach into a triangle, in metres, once no other corner is an ear: a ring
/// whose points were rounded crosses itself by less. Below what the geometry tells apart.
const ROUNDING: f64 = 1e-7;

type Point = [f64; 2];

/// The triangles of the closed polygon `ring`, its corners in either direction, without
/// repeating the first: three indices into `ring` each, counter-clockwise. Its corners are the
/// only vertices. Nothing for a ring without an area or with a point that is no number.
///
/// The ring may touch itself, but not cross itself; of one that does the triangles are some, but
/// there is always an answer. The time grows with the square of the number of corners.
pub fn triangulated(ring: &[[f64; 2]]) -> Vec<u32> {
    if ring.len() < 3 || !ring.iter().flatten().all(|value| value.is_finite()) {
        return Vec::new();
    }
    let mut rest = Rest::of(ring);
    let mut triangles = Vec::with_capacity(3 * (ring.len() - 2));
    let mut corner = 0;
    // How many corners in a row were none to take off.
    let mut passed = 0;
    let mut allowed = Allowed::Ears;
    while rest.count >= 3 {
        let [before, after] = rest.neighbours(corner);
        let taken = match rest.shape(corner) {
            Shape::Spike => true,
            Shape::Straight => allowed != Allowed::Ears,
            Shape::Hollow => false,
            Shape::Convex => {
                let ear = match allowed {
                    Allowed::Ears | Allowed::Straight => !rest.is_blocked(corner, crosses),
                    Allowed::Rounded => !rest.is_blocked(corner, crosses_deeply),
                    Allowed::Anything => true,
                };
                if ear {
                    triangles.extend([before, corner, after].map(|index| index as u32));
                }
                ear
            }
        };
        if taken {
            rest.take_off(corner);
            passed = 0;
            allowed = Allowed::Ears;
            // Past the next corner: ears one beside the other would make thin triangles.
            corner = rest.neighbours(after)[1];
            continue;
        }
        corner = after;
        passed += 1;
        if passed == rest.count {
            passed = 0;
            allowed = match allowed {
                Allowed::Ears => Allowed::Straight,
                Allowed::Straight => Allowed::Rounded,
                Allowed::Rounded => Allowed::Anything,
                // Only hollow corners: what is left was covered twice.
                Allowed::Anything => break,
            };
        }
    }
    triangles
}

/// Which corners may go off besides spikes, each including those before it.
#[derive(Clone, Copy, PartialEq)]
enum Allowed {
    Ears,
    /// Corners on a straight edge. They wait, because as long as there are ears each may become
    /// a corner of a triangle, and then no triangle has it in the middle of a side.
    Straight,
    /// Ears that an edge reaches into by no more than [`ROUNDING`].
    Rounded,
    /// Every convex corner, for a ring that crosses itself.
    Anything,
}

/// What the ring does at a corner.
enum Shape {
    /// It turns left: the triangle of the corner is on the side of the polygon.
    Convex,
    /// It turns right.
    Hollow,
    /// It runs straight on.
    Straight,
    /// It stays on the point or runs back on its own edge: a corner without area.
    Spike,
}

/// The polygon that is left, as a ring of corners that runs counter-clockwise.
struct Rest<'a> {
    points: &'a [Point],
    before: Vec<usize>,
    after: Vec<usize>,
    /// One of its corners.
    any: usize,
    count: usize,
}

impl<'a> Rest<'a> {
    fn of(points: &'a [Point]) -> Self {
        let count = points.len();
        let up: Vec<usize> = (1..count).chain([0]).collect();
        let down: Vec<usize> = std::iter::once(count - 1).chain(0..count - 1).collect();
        // From the first point, so that a polygon far from the origin loses nothing.
        let [x, y] = points[0];
        let doubled_area: f64 = points
            .windows(2)
            .map(|edge| {
                let [a, b] = [edge[0], edge[1]].map(|point| [point[0] - x, point[1] - y]);
                a[0] * b[1] - b[0] * a[1]
            })
            .sum();
        let (before, after) = if doubled_area < 0.0 {
            (up, down)
        } else {
            (down, up)
        };
        Self {
            points,
            before,
            after,
            any: 0,
            count,
        }
    }

    /// The corners before and after `corner`.
    fn neighbours(&self, corner: usize) -> [usize; 2] {
        [self.before[corner], self.after[corner]]
    }

    fn take_off(&mut self, corner: usize) {
        let [before, after] = self.neighbours(corner);
        self.after[before] = after;
        self.before[after] = before;
        self.any = after;
        self.count -= 1;
    }

    /// The triangle that would go off with `corner`.
    fn triangle(&self, corner: usize) -> [Point; 3] {
        let [before, after] = self.neighbours(corner);
        [before, corner, after].map(|index| self.points[index])
    }

    fn shape(&self, corner: usize) -> Shape {
        let [a, b, c] = self.triangle(corner);
        let side = side(a, b, c);
        if side > 0.0 {
            Shape::Convex
        } else if side < 0.0 {
            Shape::Hollow
        } else if (0..2).all(|axis| !between(a[axis], b[axis], c[axis])) {
            Shape::Spike
        } else {
            Shape::Straight
        }
    }

    /// Whether the triangle of `corner` is not all in the polygon: an edge of the ring reaches into
    /// it, as `reaches` says, or the ring runs back on both sides of it, as where the bridge to
    /// a hole passes along another one, and it lies outside.
    fn is_blocked(&self, corner: usize, reaches: fn(&[Point; 3], Point, Point) -> bool) -> bool {
        let triangle = self.triangle(corner);
        let [low, high] = [f64::min, f64::max].map(|end: fn(f64, f64) -> f64| {
            [0, 1].map(|axis| end(end(triangle[0][axis], triangle[1][axis]), triangle[2][axis]))
        });
        let [last, first] = self.neighbours(corner);
        let mut from = first;
        let mut passes_again = false;
        while from != last {
            let to = self.after[from];
            let (a, b) = (self.points[from], self.points[to]);
            let beside = (0..2).any(|axis| {
                (a[axis] <= low[axis] && b[axis] <= low[axis])
                    || (a[axis] >= high[axis] && b[axis] >= high[axis])
            });
            if !beside && reaches(&triangle, a, b) {
                return true;
            }
            passes_again |= a == triangle[1];
            from = to;
        }
        passes_again && !self.holds(&triangle)
    }

    /// Whether the middle of `triangle` lies in the polygon: whether the ring runs round it.
    fn holds(&self, triangle: &[Point; 3]) -> bool {
        let [a, b, c] = *triangle;
        let middle = [0, 1].map(|axis| a[axis] + ((b[axis] - a[axis]) + (c[axis] - a[axis])) / 3.0);
        // So thin that no number lies in it.
        if (0..3).any(|index| side(triangle[index], triangle[(index + 1) % 3], middle) <= 0.0) {
            return false;
        }
        let mut turns = 0;
        let mut from = self.any;
        for _ in 0..self.count {
            let to = self.after[from];
            let (a, b) = (self.points[from], self.points[to]);
            if a[1] <= middle[1] && b[1] > middle[1] && side(a, b, middle) > 0.0 {
                turns += 1;
            } else if a[1] > middle[1] && b[1] <= middle[1] && side(a, b, middle) < 0.0 {
                turns -= 1;
            }
            from = to;
        }
        turns > 0
    }
}

/// Whether `b` lies between `a` and `c`, not on one of them.
fn between(a: f64, b: f64, c: f64) -> bool {
    (a < b && b < c) || (a > b && b > c)
}

/// Whether the segment `from` `to` has a point inside the counter-clockwise `triangle`, not only
/// on its sides. Exact: both are convex, so if not, the line of one of the four segments parts
/// them.
fn crosses(triangle: &[Point; 3], from: Point, to: Point) -> bool {
    if from == to {
        return (0..3).all(|index| side(triangle[index], triangle[(index + 1) % 3], from) > 0.0);
    }
    let outside = (0..3).any(|index| {
        let (a, b) = (triangle[index], triangle[(index + 1) % 3]);
        side(a, b, from) <= 0.0 && side(a, b, to) <= 0.0
    });
    if outside {
        return false;
    }
    let sides = triangle.map(|corner| side(from, to, corner));
    sides.iter().any(|side| *side > 0.0) && sides.iter().any(|side| *side < 0.0)
}

/// [`crosses`], if the segment reaches in by more than [`ROUNDING`].
fn crosses_deeply(triangle: &[Point; 3], from: Point, to: Point) -> bool {
    // The part of the segment deep enough behind every side, as shares of its length.
    let (mut start, mut end) = (0.0_f64, 1.0_f64);
    for index in 0..3 {
        let (a, b) = (triangle[index], triangle[(index + 1) % 3]);
        let length = (b[0] - a[0]).hypot(b[1] - a[1]);
        let [first, last] = [from, to].map(|point| side(a, b, point) / length - ROUNDING);
        if first <= 0.0 && last <= 0.0 {
            return false;
        }
        if first < 0.0 {
            start = start.max(first / (first - last));
        } else if last < 0.0 {
            end = end.min(first / (first - last));
        }
    }
    start < end
}

/// On which side of the line from `a` to `b` the point `c` lies: more than 0 on the left, less
/// on the right, 0 on it. The sign is exact, the value about twice the area of the triangle.
fn side(a: Point, b: Point, c: Point) -> f64 {
    let left = (a[0] - c[0]) * (b[1] - c[1]);
    let right = (a[1] - c[1]) * (b[0] - c[0]);
    let value = left - right;
    // The most rounding can have added (Shewchuk, "Adaptive Precision Floating-Point Arithmetic
    // and Fast Robust Geometric Predicates", 1997): (3 + 16ε)ε with ε = 2⁻⁵³.
    const ERROR: f64 = 3.330_669_073_875_472e-16;
    if value.abs() > ERROR * (left.abs() + right.abs()) {
        value
    } else {
        exact_side(a, b, c)
    }
}

/// [`side`] without rounding: the six products of its formula, each as a sum of two numbers,
/// added up to a sum of numbers that do not overlap. The largest of them that is not 0 has the
/// sign of the whole.
fn exact_side(a: Point, b: Point, c: Point) -> f64 {
    let products = [
        (a[0], b[1]),
        (-a[0], c[1]),
        (-c[0], b[1]),
        (-a[1], b[0]),
        (a[1], c[0]),
        (c[1], b[0]),
    ];
    // From the smallest to the largest.
    let mut sum = [0.0; 12];
    let mut length = 0;
    for (left, right) in products {
        let product = left * right;
        for part in [left.mul_add(right, -product), product] {
            let mut carry = part;
            for place in &mut sum[..length] {
                let total = carry + *place;
                let of_place = total - carry;
                *place = (carry - (total - of_place)) + (*place - of_place);
                carry = total;
            }
            sum[length] = carry;
            length += 1;
        }
    }
    let largest = sum.iter().rev().find(|part| **part != 0.0);
    largest.copied().unwrap_or(0.0)
}
