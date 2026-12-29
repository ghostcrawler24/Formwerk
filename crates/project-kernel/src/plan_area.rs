//! Lage im Grundriss (#520): where the body of a component lies in plan ([`PlanPart`], from
//! its module, [`crate::ComponentModule::plan_parts`]) and whether it lies in an area of the
//! plan ([`PlanArea`]), wholly or at least touching it, as the selection rectangle of the app
//! tells „vollständig enthalten“ from „berührt“. The edge belongs to the area and to the body.
//! Arcs are taken exactly (`polygon.rs`). How walls are cut at their joints is no part of it:
//! a wall reaches from the start to the end of its axis.

use serde_json::Value;

use crate::derived_outputs::BoundingBox;
use crate::plane::{Point, TOLERANCE, distance};
use crate::polygon::{
    Vertex, crosses_itself, encloses_area, holds, lies_within, outer_points, relation,
};

/// One part of the body of a component seen from above: a ring and the holes in it.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanPart {
    outline: Vec<Vertex>,
    cutouts: Vec<Vec<Vertex>>,
}

impl PlanPart {
    /// The part within the ring `outline`, without the rings `cutouts` inside it.
    pub(crate) fn new(outline: Vec<Vertex>, cutouts: Vec<Vec<Vertex>>) -> Self {
        Self { outline, cutouts }
    }

    /// The rectangle of `bounding_box` in plan.
    pub(crate) fn of_box(BoundingBox { min, max }: &BoundingBox) -> Self {
        Self::new(rectangle([min[0], min[1]], [max[0], max[1]]), Vec::new())
    }
}

/// An area of the plan, a ring of straight pieces that does not cross itself.
pub(crate) struct PlanArea {
    ring: Vec<Vertex>,
    bounds: [Point; 2],
}

/// Why a value is no [`PlanArea`].
pub(crate) enum NoArea {
    /// It is no list of at least two points `[x, y]`.
    NoPoints,
    /// It encloses nothing: a line or a point.
    Empty,
    CrossesItself,
}

impl PlanArea {
    /// The area `value`, a list of points `[x, y]` in metres: two opposite corners of a
    /// rectangle, or the corners of a polygon, whose first may come again as its last.
    pub(crate) fn read(value: &Value) -> Result<Self, NoArea> {
        let mut points = value
            .as_array()
            .and_then(|points| points.iter().map(read_point).collect::<Option<Vec<_>>>())
            .filter(|points| points.len() >= 2)
            .ok_or(NoArea::NoPoints)?;
        if points.len() > 3 && distance(points[0], points[points.len() - 1]) <= TOLERANCE {
            points.pop();
        }
        let ring = match points.as_slice() {
            [a, b] => rectangle(
                [a[0].min(b[0]), a[1].min(b[1])],
                [a[0].max(b[0]), a[1].max(b[1])],
            ),
            points => points.iter().map(|&point| corner(point)).collect(),
        };
        if !encloses_area(&ring) {
            return Err(NoArea::Empty);
        }
        if crosses_itself(&ring) {
            return Err(NoArea::CrossesItself);
        }
        let bounds = bounds(&ring);
        Ok(Self { ring, bounds })
    }

    /// Whether every one of `parts`, at least one, lies wholly in the area.
    pub(crate) fn contains(&self, parts: &[PlanPart]) -> bool {
        !parts.is_empty()
            && parts.iter().all(|part| {
                let [min, max] = bounds(&part.outline);
                let in_bounds = (0..2).all(|axis| {
                    min[axis] >= self.bounds[0][axis] - TOLERANCE
                        && max[axis] <= self.bounds[1][axis] + TOLERANCE
                });
                in_bounds && lies_within(&part.outline, &self.ring)
            })
    }

    /// Whether one of `parts` overlaps the area or meets its edge.
    pub(crate) fn touches(&self, parts: &[PlanPart]) -> bool {
        parts.iter().any(|part| self.touches_part(part))
    }

    fn touches_part(&self, PlanPart { outline, cutouts }: &PlanPart) -> bool {
        let [min, max] = bounds(outline);
        let apart = (0..2).any(|axis| {
            min[axis] > self.bounds[1][axis] + TOLERANCE
                || max[axis] < self.bounds[0][axis] - TOLERANCE
        });
        if apart {
            return false;
        }
        let lies = relation(outline, &self.ring);
        if lies.touches || lies.inside {
            return true;
        }
        // The edges stay apart: the area lies in the outline, maybe wholly in a hole, or
        // beside it.
        let within = self.ring[0].point;
        holds(outline, within)
            && !cutouts
                .iter()
                .any(|hole| holds(hole, within) && !relation(hole, &self.ring).touches)
    }
}

/// `value` as a point `[x, y]`.
fn read_point(value: &Value) -> Option<Point> {
    let [x, y] = value.as_array()?.as_slice() else {
        return None;
    };
    Some([x.as_f64()?, y.as_f64()?])
}

/// A corner with a straight piece to the next.
fn corner(point: Point) -> Vertex {
    Vertex { point, bulge: 0.0 }
}

/// The rectangle from its lowest to its highest corner.
fn rectangle([left, bottom]: Point, [right, top]: Point) -> Vec<Vertex> {
    [[left, bottom], [right, bottom], [right, top], [left, top]]
        .map(corner)
        .to_vec()
}

/// Smallest and largest x and y of `ring`, its arcs included.
fn bounds(ring: &[Vertex]) -> [Point; 2] {
    outer_points(ring).into_iter().fold(
        [[f64::INFINITY; 2], [f64::NEG_INFINITY; 2]],
        |[min, max], [x, y]| {
            [
                [min[0].min(x), min[1].min(y)],
                [max[0].max(x), max[1].max(y)],
            ]
        },
    )
}
