//! 2D polygons in plan (#303), e.g. the outline of a slab: a closed ring of corners, the last
//! one joined back to the first, of straight pieces. Its area and whether it crosses itself,
//! decided by the one tolerance of plan math ([`TOLERANCE`]). The UI and the mock of the
//! backend decide by the same rules (`app/src/plan/Polygon.ts`); change both together.
//! Pieces with arcs (bulges) and the Boolean operations come later (#304, #307, #308).

use crate::plane::{Point, TOLERANCE, cross, distance, dot, sub};

/// The area the ring `corners` encloses, in square metres: positive if it runs
/// counter-clockwise seen from above, negative if clockwise; 0 for fewer than three corners.
pub fn signed_area(corners: &[Point]) -> f64 {
    let count = corners.len();
    if count < 3 {
        return 0.0;
    }
    (0..count)
        .map(|index| cross(corners[index], corners[(index + 1) % count]))
        .sum::<f64>()
        / 2.0
}

/// Whether the ring `corners` encloses an area at all: it has three corners that do not lie
/// on one line. A ring that does not cross itself ([`crosses_itself`]) and encloses an area
/// has a [`signed_area`] other than 0.
pub fn encloses_area(corners: &[Point]) -> bool {
    let Some(&first) = corners.first() else {
        return false;
    };
    let Some(&farthest) = corners
        .iter()
        .max_by(|a, b| distance(first, **a).total_cmp(&distance(first, **b)))
    else {
        return false;
    };
    let length = distance(first, farthest);
    if length <= TOLERANCE {
        return false;
    }
    let direction = sub(farthest, first);
    corners
        .iter()
        .any(|&corner| (cross(direction, sub(corner, first)) / length).abs() > TOLERANCE)
}

/// Whether the ring `corners` crosses or touches itself: two pieces that are not neighbours
/// meet, two neighbours overlap beyond their common corner, or a piece has no length. A
/// ring of fewer than three corners never does.
pub fn crosses_itself(corners: &[Point]) -> bool {
    let count = corners.len();
    if count < 3 {
        return false;
    }
    let piece = |index: usize| [corners[index], corners[(index + 1) % count]];
    if (0..count).any(|index| {
        let [from, to] = piece(index);
        distance(from, to) <= TOLERANCE
    }) {
        return true;
    }
    for first in 0..count {
        for second in first + 1..count {
            let neighbours = second == first + 1 || (first == 0 && second == count - 1);
            let [a, b] = piece(first);
            let [c, d] = piece(second);
            if neighbours {
                // The corner they share is no crossing; going back along the other is.
                let (shared, before, after) = if second == first + 1 {
                    (b, a, d)
                } else {
                    (a, b, c)
                };
                if folds_back(shared, before, after) {
                    return true;
                }
            } else if pieces_meet([a, b], [c, d]) {
                return true;
            }
        }
    }
    false
}

/// Whether the pieces from `shared` to `before` and from `shared` to `after` lie on one line
/// in the same direction, so that one runs back along the other.
fn folds_back(shared: Point, before: Point, after: Point) -> bool {
    let [back, on] = [sub(before, shared), sub(after, shared)];
    let lengths = back[0].hypot(back[1]) * on[0].hypot(on[1]);
    cross(back, on).abs() <= TOLERANCE * lengths && dot(back, on) > 0.0
}

/// Whether the straight pieces `[a, b]` and `[c, d]` have a point in common, their ends
/// included, within [`TOLERANCE`].
fn pieces_meet([a, b]: [Point; 2], [c, d]: [Point; 2]) -> bool {
    let side = |from: Point, to: Point, point: Point| {
        let direction = sub(to, from);
        cross(direction, sub(point, from)) / direction[0].hypot(direction[1])
    };
    let [c_side, d_side] = [side(a, b, c), side(a, b, d)];
    let [a_side, b_side] = [side(c, d, a), side(c, d, b)];
    let apart = |one: f64, other: f64| {
        (one > TOLERANCE && other > TOLERANCE) || (one < -TOLERANCE && other < -TOLERANCE)
    };
    if apart(c_side, d_side) || apart(a_side, b_side) {
        return false;
    }
    let collinear = [c_side, d_side, a_side, b_side]
        .iter()
        .all(|side| side.abs() <= TOLERANCE);
    if !collinear {
        return true;
    }
    // On one line: they meet where their extents along it overlap.
    let direction = sub(b, a);
    let along = |point: Point| dot(sub(point, a), direction) / dot(direction, direction);
    let length = direction[0].hypot(direction[1]);
    let tolerance = TOLERANCE / length;
    let [low, high] = {
        let [one, other] = [along(c), along(d)];
        [one.min(other), one.max(other)]
    };
    high >= -tolerance && low <= 1.0 + tolerance
}
