//! „Decke aus Wänden“ (#317, Zauberstab): a click into an area that walls of a Storey enclose
//! makes a slab of it, along the inner faces of the walls round it, their outer faces or
//! their axes; with a slab as target, a cut-out of that slab instead (e.g. a shaft of four
//! walls). Only the outline is stored, as if drawn; nothing ties the slab to the walls.
//!
//! The walls are seen in plan after the Verschneidung: each wall's footprint, its long faces
//! between its ends, and at an end connected to exactly one end of another wall (L corner)
//! both faces run on to where they meet the faces of the partner, as the corner of the
//! geometry is mitred. At a T joint the footprints overlap; their union is what the walls
//! cover. The areas they leave free inside are the holes of that union: the inner faces are
//! the hole round the point, the outer faces the outer boundary of the walls round that hole.
//! The axes make their own areas, the smallest ring of axes round the point. An arc wall is a
//! piece with the bulge of its arc. The UI and the mock decide by the same rules
//! (`app/src/plan/SlabFromWalls.ts`); change both together.

use std::f64::consts::PI;

use crate::axis_arc::AxisArc;
use crate::component::slab::outline::OutlinePoint;
use crate::connection::{WallConnections, WallEnd};
use crate::derivation::{WallParameters, derive_wall_parameters, faces_across_axis};
use crate::numerical_interpretation::round_coordinate;
use crate::object_parameters::ParameterSetting;
use crate::plane::{
    Circle, Line, Point, TOLERANCE, add, circle_crossings, cross, distance, line_circle_crossings,
    line_crossing, scale, sub,
};
use crate::polygon::{Piece, Vertex, encloses_point, enclosure, reversed, signed_area, union_all};
use crate::slab_creation::create_slab;
use crate::slab_cutout::{NewSlabCutout, create_slab_cutout};
use crate::{ChangedRecord, NewSlab, ProjectKernelError, ProjectSnapshot};

/// Which edges of the walls the outline follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WallEdge {
    /// The faces of the walls towards the area (Innenkanten).
    Inside,
    /// The faces of the walls away from it, round all walls that enclose it (Außenkanten).
    Outside,
    /// The axes of the walls, their reference lines (Achsen).
    Axis,
}

/// Input of „Decke aus Wänden“, in metres.
#[derive(Debug, Clone, PartialEq)]
pub struct SlabFromWalls {
    /// ID of the Storey whose walls count; the new slab stands on it.
    pub base_storey: String,
    /// The point clicked in plan, `[x, y]`, inside the area.
    pub point: Point,
    /// Which edges of the walls the outline follows.
    pub edge: WallEdge,
    /// The slab the area becomes a cut-out of, as with „Aussparung anlegen“; `None` for a new
    /// slab.
    pub slab_id: Option<String>,
    /// The parameters of a new slab, as with „Decke anlegen“ ([`NewSlab::parameters`]).
    pub parameters: Vec<ParameterSetting>,
}

/// „Decke aus Wänden“: the records of „Decke anlegen“ with the outline of the area round
/// [`SlabFromWalls::point`], or with a slab as target those of „Aussparung anlegen“ with it as
/// the ring. The outline runs counter-clockwise from its corner at the bottom left (the
/// lowest, of those the one farthest left), rounded to 1e-9 m.
///
/// A point that is not finite, one that lies in a wall (for inner or outer faces) and one
/// round which the walls of the Storey enclose no area are a
/// [`ProjectKernelError::InvalidChange`]; the outline or ring then is checked as drawn.
pub(crate) fn create_slab_from_walls(
    snapshot: &ProjectSnapshot,
    wand: &SlabFromWalls,
) -> Result<(Vec<String>, Vec<ChangedRecord>), ProjectKernelError> {
    let ring = enclosed_area(snapshot, wand)?;
    match &wand.slab_id {
        Some(slab_id) => create_slab_cutout(
            snapshot,
            &NewSlabCutout {
                slab_id: slab_id.clone(),
                ring,
            },
        )
        .map(|records| (Vec::new(), records)),
        None => create_slab(
            snapshot,
            &NewSlab {
                base_storey: wand.base_storey.clone(),
                outline: ring,
                parameters: wand.parameters.clone(),
            },
        ),
    }
}

/// Whether the axes of the walls on the Storey `base_storey` enclose each of `points` in an
/// area, as „Decke aus Wänden“ along the axes finds one (#449: the exterior side of a wall).
pub(crate) fn enclosed_by_axes<const N: usize>(
    snapshot: &ProjectSnapshot,
    base_storey: &str,
    points: [Point; N],
) -> [bool; N] {
    let axes: Vec<Piece> = derive_wall_parameters(snapshot)
        .iter()
        .filter(|wall| wall.base_storey() == base_storey)
        .filter_map(PlanWall::of)
        .map(|wall| wall.axis_piece())
        .collect();
    points.map(|point| enclosure(&axes, point).is_some())
}

/// The outline of the area round the point of `wand`, see [`create_slab_from_walls`].
fn enclosed_area(
    snapshot: &ProjectSnapshot,
    wand: &SlabFromWalls,
) -> Result<Vec<OutlinePoint>, ProjectKernelError> {
    let [x, y] = wand.point;
    if !(x.is_finite() && y.is_finite()) {
        return Err(ProjectKernelError::invalid_change(format!(
            "the point of the magic wand must be finite, not ({x}, {y})"
        )));
    }
    let walls: Vec<WallParameters> = derive_wall_parameters(snapshot)
        .into_iter()
        .filter(|wall| wall.base_storey() == wand.base_storey)
        .collect();
    let plans: Vec<PlanWall> = walls.iter().filter_map(PlanWall::of).collect();
    let none = || {
        ProjectKernelError::invalid_change(format!(
            "the walls of {} enclose no area round the point ({x}, {y})",
            wand.base_storey
        ))
    };
    let area = match wand.edge {
        WallEdge::Axis => {
            let axes: Vec<Piece> = plans.iter().map(PlanWall::axis_piece).collect();
            enclosure(&axes, wand.point).ok_or_else(none)?
        }
        WallEdge::Inside | WallEdge::Outside => {
            let footprints: Vec<Vec<Vertex>> = plans
                .iter()
                .filter_map(|wall| wall.footprint(&plans))
                .collect();
            if footprints
                .iter()
                .any(|footprint| encloses_point(footprint, wand.point))
            {
                return Err(ProjectKernelError::invalid_change(format!(
                    "the point ({x}, {y}) lies in a wall"
                )));
            }
            let union = union_all(&footprints);
            // The smallest of the rings round the point that run each way: a hole between the
            // walls, and the outer boundary of the walls round it.
            let smallest = |hole: bool| {
                union
                    .iter()
                    .filter(|ring| (signed_area(ring) < 0.0) == hole)
                    .filter(|ring| encloses_point(ring, wand.point))
                    .min_by(|a, b| signed_area(a).abs().total_cmp(&signed_area(b).abs()))
            };
            let hole = smallest(true).ok_or_else(none)?;
            if wand.edge == WallEdge::Inside {
                hole.clone()
            } else {
                smallest(false).ok_or_else(none)?.clone()
            }
        }
    };
    Ok(from_bottom_left(&area))
}

/// The ring `vertices` counter-clockwise from its corner at the bottom left, rounded to 1e-9 m.
fn from_bottom_left(vertices: &[Vertex]) -> Vec<OutlinePoint> {
    let ring = if signed_area(vertices) < 0.0 {
        reversed(vertices)
    } else {
        vertices.to_vec()
    };
    let rounded: Vec<OutlinePoint> = ring
        .iter()
        .map(|vertex| OutlinePoint {
            point: vertex.point.map(round_coordinate),
            // Without a negative zero, which a ring turned round has.
            bulge: vertex.bulge + 0.0,
            edge_angle: None,
        })
        .collect();
    let first = (0..rounded.len())
        .min_by(|&a, &b| {
            let ([ax, ay], [bx, by]) = (rounded[a].point, rounded[b].point);
            ay.total_cmp(&by).then(ax.total_cmp(&bx))
        })
        .unwrap_or(0);
    rounded[first..]
        .iter()
        .chain(&rounded[..first])
        .copied()
        .collect()
}

/// A wall in plan, as the magic wand sees it.
struct PlanWall {
    id: String,
    axis: [Point; 2],
    /// The arc of the axis, `None` for a straight wall.
    arc: Option<AxisArc>,
    /// Signed angle the axis sweeps from start to end, positive counter-clockwise (radians);
    /// 0 for a straight wall.
    sweep: f64,
    /// Distances of the right and the left long face from the axis, towards its left.
    faces: [f64; 2],
    thickness: f64,
    connections: WallConnections,
}

/// A long face of a wall continued without end: the line or the circle it lies on.
#[derive(Debug, Clone, Copy)]
enum Face {
    Line(Line),
    Circle(Circle),
}

impl PlanWall {
    /// The plan of `wall`; `None` for an axis of length zero in plan or an arc face without
    /// radius.
    fn of(wall: &WallParameters) -> Option<Self> {
        let [start, end] = wall.axis();
        let axis = [[start[0], start[1]], [end[0], end[1]]];
        if distance(axis[0], axis[1]) <= TOLERANCE {
            return None;
        }
        let arc = AxisArc::new(axis[0], axis[1], wall.arc_angle());
        let faces = faces_across_axis(wall.thickness(), wall.reference_offset());
        if let Some(arc) = arc
            && faces
                .iter()
                .any(|&across| arc.radius_across(across) <= TOLERANCE)
        {
            return None;
        }
        Some(Self {
            id: wall.entity_id().to_string(),
            axis,
            arc,
            sweep: if arc.is_some() {
                -wall.arc_angle().to_radians()
            } else {
                0.0
            },
            faces,
            thickness: wall.thickness(),
            connections: wall.connections().clone(),
        })
    }

    /// The axis as a piece from its start to its end, an arc with its bulge.
    fn axis_piece(&self) -> Piece {
        Piece::of(self.axis[0], self.axis[1], (self.sweep / 4.0).tan())
    }

    /// The unit vector to the left of the axis at `end`.
    fn left_at(&self, end: WallEnd) -> Point {
        match self.arc {
            Some(arc) => arc.left_at(self.along(end)),
            None => {
                let along = sub(self.axis[1], self.axis[0]);
                scale(
                    [-along[1], along[0]],
                    1.0 / distance(self.axis[0], self.axis[1]),
                )
            }
        }
    }

    /// How far `end` lies along the axis from its start.
    fn along(&self, end: WallEnd) -> f64 {
        match (end, self.arc) {
            (WallEnd::Start, _) => 0.0,
            (WallEnd::End, Some(arc)) => arc.length(),
            (WallEnd::End, None) => distance(self.axis[0], self.axis[1]),
        }
    }

    /// The corner of the face `across` from the axis at `end`, without a corner join.
    fn corner(&self, end: WallEnd, across: f64) -> Point {
        match self.arc {
            Some(arc) => arc.point(self.along(end), across),
            None => add(self.axis[end.index()], scale(self.left_at(end), across)),
        }
    }

    /// The face `across` from the axis.
    fn face(&self, across: f64) -> Face {
        match self.arc {
            Some(arc) => Face::Circle(Circle {
                centre: arc.centre(),
                radius: arc.radius_across(across),
            }),
            None => Face::Line(Line {
                point: add(self.axis[0], scale(self.left_at(WallEnd::Start), across)),
                direction: sub(self.axis[1], self.axis[0]),
            }),
        }
    }

    /// The corners of its right and its left face at `end`: where they meet the faces of the
    /// one wall whose end `end` is connected to, an L corner of `walls`; else at the end of
    /// the axis. Faces that run on in one direction (a straight joint) meet where they end.
    fn corners(&self, end: WallEnd, walls: &[PlanWall]) -> [Point; 2] {
        let plain = self.faces.map(|across| self.corner(end, across));
        let [partner] = self.connections.at(end) else {
            return plain;
        };
        let Some(other) = walls.iter().find(|wall| wall.id == partner.wall_id) else {
            return plain;
        };
        if cross(self.left_at(end), other.left_at(partner.end)).abs() <= TOLERANCE {
            return plain;
        }
        // Running on from one wall into the other keeps left and right; meeting end to end or
        // start to start swaps them.
        let same = end != partner.end;
        let reach = 10.0 * (self.thickness + other.thickness);
        [0, 1].map(|side| {
            let other_side = if same { side } else { 1 - side };
            let near = plain[side];
            meeting(
                self.face(self.faces[side]),
                other.face(other.faces[other_side]),
            )
            .into_iter()
            .filter(|&point| distance(point, near) <= reach)
            .min_by(|&a, &b| distance(a, near).total_cmp(&distance(b, near)))
            .unwrap_or(near)
        })
    }

    /// The footprint of the wall with its L corners joined (see [`Self::corners`]): on the
    /// right face from its start to its end, across the end, back on the left face and across
    /// the start. `None` if the faces of an arc wall do not run the way of its axis.
    fn footprint(&self, walls: &[PlanWall]) -> Option<Vec<Vertex>> {
        let [right_start, left_start] = self.corners(WallEnd::Start, walls);
        let [right_end, left_end] = self.corners(WallEnd::End, walls);
        let right = self.bulge(right_start, right_end)?;
        let left = self.bulge(left_start, left_end)?;
        Some(vec![
            Vertex {
                point: right_start,
                bulge: right,
            },
            Vertex {
                point: right_end,
                bulge: 0.0,
            },
            Vertex {
                point: left_end,
                bulge: -left,
            },
            Vertex {
                point: left_start,
                bulge: 0.0,
            },
        ])
    }

    /// The bulge of the face from `from` to `to`, two of its points: 0 for a straight wall,
    /// else that of the arc on its circle the way the axis turns.
    fn bulge(&self, from: Point, to: Point) -> Option<f64> {
        let Some(arc) = self.arc else {
            return Some(0.0);
        };
        let centre = arc.centre();
        let angle = |point: Point| (point[1] - centre[1]).atan2(point[0] - centre[0]);
        let mut sweep = angle(to) - angle(from);
        // The sweep nearest the axis', which a corner join changes a little.
        while sweep - self.sweep > PI {
            sweep -= 2.0 * PI;
        }
        while self.sweep - sweep > PI {
            sweep += 2.0 * PI;
        }
        (sweep * self.sweep > 0.0).then(|| (sweep / 4.0).tan())
    }
}

/// Where the faces `a` and `b` meet.
fn meeting(a: Face, b: Face) -> Vec<Point> {
    match (a, b) {
        (Face::Line(a), Face::Line(b)) => line_crossing(a, b).into_iter().collect(),
        (Face::Line(line), Face::Circle(circle)) | (Face::Circle(circle), Face::Line(line)) => {
            line_circle_crossings(line, circle).map_or_else(Vec::new, Vec::from)
        }
        (Face::Circle(a), Face::Circle(b)) => {
            circle_crossings(a, b).map_or_else(Vec::new, Vec::from)
        }
    }
}
