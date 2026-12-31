//! The footprint of a wall and its L corners (ADR 0006): how the end of a wall is cut where
//! it meets the end of its partner wall.
//!
//! In the corner the bands of both walls' layers, extended, cross each other in cells: one
//! layer of each wall. The cells are handed out from the inner corner outwards. A layer
//! reaches a cell if it owns the whole cell before it in its own band (or the cell lies on
//! the face it comes from). If both layers reach a cell, the one of higher intersection
//! priority gets it; between layers of the same priority the mitre decides, the line
//! through the inner corner (where the inner faces meet) and the outer corner (where the
//! outer faces meet). If only one reaches it, that one gets it. So a layer of higher
//! priority runs through to the outer face of the other wall, the lower one ends at it, and
//! both walls together fill the corner without gap or overlap. Before the priorities the
//! Schichtart decides (#179): a core layer gets a cell against a finish, so a finish never
//! runs into or through a core.
//!
//! At a T joint the end of a wall meets the body of another, the through wall: its layers
//! cross the through wall's layers from its near face outwards, the same cells without a
//! mitre. A layer of the butting wall reaches a cell while the through wall's layer there
//! has a lower priority (or is a finish against its core), so it ends at the near face or at
//! the first layer of the same or higher priority; the through wall's layers it crosses are
//! cut away there ([`Notch`]). Where two walls butt into the through wall at the same place
//! from both sides (an X of two T joints) and their layers would overlap in it, the two
//! layers are cut against each other like the cells of an L corner, with the middle of the
//! through wall in place of the mitre ([`Limit`], #209); the through wall is cut away there
//! once.
//!
//! An arc wall continues its faces as circles: which side is inside and which layer comes
//! first follow from the tangent at its end, the corners of the cut are the crossings of
//! the faces, lines and circles alike, and a layer ending on a face of an arc wall ends on
//! an arc.

use std::cmp::Ordering;
use std::f64::consts::{PI, TAU};

// The tolerance of plan math also is the largest distance between the two end points of a
// corner, the smallest sine of the angle between the two walls, and the distance (metres)
// within which points count as the same.
use project_kernel::plane::{
    Circle, Line, TOLERANCE, add, circle_crossings, distance, dot, line_circle_crossings,
    line_crossing, scale, sub,
};

use crate::{LayerKind, Profile, Segment, WallBody, WallEnd, WallTee};

/// Distance (metres) within which two corners of a path count as one; below the smallest
/// segment an engine builds.
const SAME_POINT: f64 = 1e-7;

/// A face of a wall, or the mitre, continued without end: a line or a circle in plan.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Curve {
    Line {
        point: [f64; 2],
        direction: [f64; 2],
    },
    Circle {
        centre: [f64; 2],
        radius: f64,
    },
}

impl Curve {
    /// The line through `from` and `to`.
    fn through(from: [f64; 2], to: [f64; 2]) -> Option<Self> {
        let length = distance(from, to);
        (length > TOLERANCE).then(|| Self::Line {
            point: from,
            direction: scale(sub(to, from), 1.0 / length),
        })
    }

    /// Where the curve crosses `other`, the crossing nearest `near` if there are two.
    pub(crate) fn meet(self, other: Self, near: [f64; 2]) -> Option<[f64; 2]> {
        let nearest = |[a, b]: [[f64; 2]; 2]| {
            if distance(a, near) <= distance(b, near) {
                a
            } else {
                b
            }
        };
        match (self, other) {
            (
                Self::Line {
                    point: p,
                    direction: d,
                },
                Self::Line {
                    point: q,
                    direction: e,
                },
            ) => line_crossing(
                Line {
                    point: p,
                    direction: d,
                },
                Line {
                    point: q,
                    direction: e,
                },
            ),
            (Self::Line { point, direction }, Self::Circle { centre, radius })
            | (Self::Circle { centre, radius }, Self::Line { point, direction }) => {
                line_circle_crossings(Line { point, direction }, Circle { centre, radius })
                    .map(nearest)
            }
            (
                Self::Circle {
                    centre: c,
                    radius: r,
                },
                Self::Circle {
                    centre: k,
                    radius: s,
                },
            ) => circle_crossings(
                Circle {
                    centre: c,
                    radius: r,
                },
                Circle {
                    centre: k,
                    radius: s,
                },
            )
            .map(nearest),
        }
    }

    /// The point halfway between `from` and `to` on a circle, the shorter way round; `None`
    /// on a line, which needs none.
    fn between(self, from: [f64; 2], to: [f64; 2]) -> Option<[f64; 2]> {
        let Self::Circle { centre, radius } = self else {
            return None;
        };
        let angle = |[x, y]: [f64; 2]| (y - centre[1]).atan2(x - centre[0]);
        let start = angle(from);
        let turn = (angle(to) - start + PI).rem_euclid(TAU) - PI;
        let middle = start + turn / 2.0;
        Some([
            centre[0] + radius * middle.cos(),
            centre[1] + radius * middle.sin(),
        ])
    }
}

/// The axis of a wall in plan, straight or on an arc, with the positions along and across
/// it.
#[derive(Debug, Clone)]
pub(crate) struct Body {
    start: [f64; 2],
    end: [f64; 2],
    length: f64,
    /// The unit vector along a straight axis.
    direction: [f64; 2],
    arc: Option<BodyArc>,
}

/// The arc of an arc wall's axis.
#[derive(Debug, Clone)]
struct BodyArc {
    axis: project_kernel::AxisArc,
    centre: [f64; 2],
    radius: f64,
    start_angle: f64,
    /// 1 if the arc runs counter-clockwise, -1 if clockwise.
    turn: f64,
}

impl Body {
    pub(crate) fn of(wall: &WallBody) -> Self {
        let start = [wall.axis_start[0], wall.axis_start[1]];
        let end = [wall.axis_end[0], wall.axis_end[1]];
        let chord = distance(start, end);
        let direction = if chord > 0.0 {
            scale(sub(end, start), 1.0 / chord)
        } else {
            [0.0, 0.0]
        };
        match project_kernel::AxisArc::new(start, end, wall.arc_angle) {
            Some(arc) => {
                let centre = arc.centre();
                Self {
                    start,
                    end,
                    length: arc.length(),
                    direction,
                    arc: Some(BodyArc {
                        axis: arc,
                        centre,
                        radius: arc.radius(),
                        start_angle: (start[1] - centre[1]).atan2(start[0] - centre[0]),
                        // Bulging to the left runs clockwise.
                        turn: -wall.arc_angle.signum(),
                    }),
                }
            }
            None => Self {
                start,
                end,
                length: chord,
                direction,
                arc: None,
            },
        }
    }

    /// The face `across` metres beside the axis towards its left, continued.
    pub(crate) fn face(&self, across: f64) -> Curve {
        match &self.arc {
            Some(arc) => Curve::Circle {
                centre: arc.centre,
                radius: arc.radius - arc.turn * across,
            },
            None => Curve::Line {
                point: add(self.start, scale(self.left(), across)),
                direction: self.direction,
            },
        }
    }

    /// The unit vector to the left of the chord from the start to the end point.
    pub(crate) fn left(&self) -> [f64; 2] {
        [-self.direction[1], self.direction[0]]
    }

    /// The point `along` metres along the axis from its start and `across` beside it.
    pub(crate) fn point(&self, along: f64, across: f64) -> [f64; 2] {
        match &self.arc {
            Some(arc) => arc.axis.point(along, across),
            // The end point itself at the end, so that a square end lies exactly on it.
            None if along == self.length => add(self.end, scale(self.left(), across)),
            None => add(
                add(self.start, scale(self.direction, along)),
                scale(self.left(), across),
            ),
        }
    }

    /// How far along the axis `point` lies; on an arc between half the missing circle
    /// before the start and half of it after the end.
    pub(crate) fn along(&self, point: [f64; 2]) -> f64 {
        match &self.arc {
            Some(arc) => {
                let angle = (point[1] - arc.centre[1]).atan2(point[0] - arc.centre[0]);
                let circle = TAU * arc.radius;
                let along = (arc.turn * (angle - arc.start_angle)).rem_euclid(TAU) * arc.radius;
                if along > self.length + (circle - self.length) / 2.0 {
                    along - circle
                } else {
                    along
                }
            }
            None => dot(sub(point, self.start), self.direction),
        }
    }

    /// How far beside the axis `point` lies, towards its left.
    fn across(&self, point: [f64; 2]) -> f64 {
        match &self.arc {
            Some(arc) => (arc.radius - distance(point, arc.centre)) * arc.turn,
            None => dot(sub(point, self.start), self.left()),
        }
    }

    /// The point on the face `across` halfway along between `from` and `to` on it, for an
    /// arc wall; `None` for a straight one.
    pub(crate) fn face_between(
        &self,
        across: f64,
        from: [f64; 2],
        to: [f64; 2],
    ) -> Option<[f64; 2]> {
        self.arc.as_ref()?;
        Some(self.point((self.along(from) + self.along(to)) / 2.0, across))
    }

    /// Distance along the axis of the end `end`.
    fn along_at(&self, end: WallEnd) -> f64 {
        match end {
            WallEnd::Start => 0.0,
            WallEnd::End => self.length,
        }
    }

    /// The unit vector to the left of the axis at its end `end`.
    fn left_at(&self, end: WallEnd) -> [f64; 2] {
        self.left_along(self.along_at(end))
    }

    /// The unit vector to the left of the axis `along` metres from its start.
    fn left_along(&self, along: f64) -> [f64; 2] {
        match &self.arc {
            Some(arc) => arc.axis.left_at(along),
            None => self.left(),
        }
    }

    /// The unit vector pointing out of the wall along the axis at its end `end`.
    fn outward_at(&self, end: WallEnd) -> [f64; 2] {
        let left = self.left_at(end);
        let forward = [left[1], -left[0]];
        match end {
            WallEnd::Start => scale(forward, -1.0),
            WallEnd::End => forward,
        }
    }
}

/// How one end of a strip of a wall is cut: square, against the partner of its L corner
/// or the through wall of its T joint, or along a face of a wall butting into it.
#[derive(Debug, Clone)]
pub(crate) enum EndCut {
    /// Straight across the axis, `along` metres from its start.
    Square { along: f64 },
    /// Against the partner of an L corner or the through wall of a T joint.
    Joint(CornerCut),
    /// Along `curve`, a face of a butting wall or a reveal, which crosses the axis about
    /// `along` metres from its start; left of where it bends, along the curve of `bend`
    /// (a splayed reveal, #343).
    Notch {
        curve: Curve,
        along: f64,
        bend: Option<Bend>,
    },
}

/// Where the side of a [`Notch`] bends (#343): left of `across` beside the axis it runs along
/// `curve`, e.g. the reveal of a window splayed on either side of the middle of the wall.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Bend {
    pub(crate) across: f64,
    pub(crate) curve: Curve,
}

/// Who gets a cell of the corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Owner {
    /// The layer of this wall, the whole cell.
    Own,
    /// The layer of the partner, the whole cell.
    Partner,
    /// Split on the mitre: this wall's layer gets the part on its side.
    Mitre,
}

/// The partner of an L corner, or the through wall of a T joint, as the end sees it.
#[derive(Debug, Clone)]
pub(crate) struct CornerCut {
    /// The end point of the axis, its distance along the axis and the unit vector out of the
    /// wall there.
    origin: [f64; 2],
    end_along: f64,
    outward: [f64; 2],
    /// The faces of this wall's layers across the axis, from its left face to its right one.
    faces: Vec<f64>,
    /// The faces of the partner's layers in the order the end meets them going outwards:
    /// the partner's inner face first, its outer face last.
    boundaries: Vec<Curve>,
    /// The partner's layers (by their index from its left face) in the same order.
    partner_layers: Vec<usize>,
    /// The mitre of an L corner; none at a T joint.
    mitre: Option<Curve>,
    /// Per layer of this wall (by its index from the left face), who gets each cell of its
    /// band, in the order of the partner's layers between `boundaries`.
    owners: Vec<Vec<Owner>>,
    /// Where a wall butting into the through wall from the other side takes the overlap of
    /// the two in it (an X of two T joints, #209); none at an L corner.
    limits: Vec<Limit>,
}

/// Where the end of a wall at a T joint ends before its layer reaches, because a layer of a
/// wall butting into the through wall from the other side ranks as high or higher: on
/// `curve`, a face of the through wall, between `right` and `left` across the axis.
#[derive(Debug, Clone)]
struct Limit {
    right: f64,
    left: f64,
    curve: Curve,
}

/// One corner of a path along the end of a band: the point and, if the path reaches it on
/// an arc, a point of that arc in between.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PathPoint {
    pub(crate) point: [f64; 2],
    pub(crate) through: Option<[f64; 2]>,
}

impl EndCut {
    /// The cut of the end `end` of `wall`, against the partner of its L corner or the
    /// through wall of its T joint at that end if it has exactly one joint there that it can
    /// be cut against; square otherwise.
    pub(crate) fn of(wall: &WallBody, body: &Body, end: WallEnd) -> Self {
        let corners: Vec<_> = wall
            .corners
            .iter()
            .filter(|corner| corner.end == end)
            .collect();
        let throughs: Vec<_> = wall
            .tees
            .iter()
            .filter_map(|tee| match tee {
                WallTee::Butts { end: own, through } if *own == end => Some(through),
                _ => None,
            })
            .collect();
        let cut = match (corners.as_slice(), throughs.as_slice()) {
            ([corner], []) => corner_cut(wall, body, end, &corner.partner, corner.partner_end),
            ([], [through]) => tee_cut(wall, body, end, through),
            _ => None,
        };
        match cut {
            Some(cut) => Self::Joint(cut),
            None => Self::Square {
                along: body.along_at(end),
            },
        }
    }

    /// Distance along the axis where the cut lies, near the axis.
    pub(crate) fn along(&self) -> f64 {
        match self {
            Self::Square { along } | Self::Notch { along, .. } => *along,
            Self::Joint(cut) => cut.end_along,
        }
    }

    /// The end of the band between `right` and `left` across the axis (`right < left`), as
    /// a path from the right to the left: the ends of the layers in it, or with `mitre` the
    /// end of the whole wall on the mitre (at a T joint on the near face). A square end is
    /// the line across the axis.
    pub(crate) fn path(&self, body: &Body, right: f64, left: f64, mitre: bool) -> Vec<PathPoint> {
        let cut = match self {
            Self::Square { .. } => None,
            Self::Joint(cut) => cut.path(body, right, left, mitre),
            Self::Notch {
                curve,
                along,
                bend: None,
            } => {
                let point =
                    |across: f64| body.face(across).meet(*curve, body.point(*along, across));
                point(right).zip(point(left)).map(|(right, left)| {
                    vec![
                        PathPoint {
                            point: right,
                            through: None,
                        },
                        PathPoint {
                            point: left,
                            through: curve.between(right, left),
                        },
                    ]
                })
            }
            Self::Notch {
                curve,
                along,
                bend: Some(bend),
            } => {
                // The sides of a reveal are lines, so the path needs no point between.
                let point = |across: f64, curve: Curve| {
                    let point = body.face(across).meet(curve, body.point(*along, across))?;
                    Some(PathPoint {
                        point,
                        through: None,
                    })
                };
                let curve_at = |across: f64| {
                    if across > bend.across {
                        bend.curve
                    } else {
                        *curve
                    }
                };
                let mut points = vec![point(right, curve_at(right))];
                if right < bend.across && bend.across < left {
                    points.push(point(bend.across, *curve));
                }
                points.push(point(left, curve_at(left)));
                points.into_iter().collect()
            }
        };
        cut.unwrap_or_else(|| {
            let along = self.along();
            [right, left]
                .map(|across| PathPoint {
                    point: body.point(along, across),
                    through: None,
                })
                .to_vec()
        })
    }
}

/// Where a layer of a wall is cut away because the layers of a wall butting into it at a
/// T joint pass through it: between the two faces `sides` of those layers, which cross the
/// middle of the layer `alongs` metres along the axis from its start, the smaller first. A
/// window or door cuts a notch between its reveals, which may bend (`bends`, #343).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Notch {
    /// Index of the layer, from the left face.
    pub(crate) layer: usize,
    sides: [Curve; 2],
    alongs: [f64; 2],
    bends: [Option<Bend>; 2],
}

impl Notch {
    /// The cut of the piece of the layer that ends at the notch.
    pub(crate) fn before(&self) -> EndCut {
        EndCut::Notch {
            curve: self.sides[0],
            along: self.alongs[0],
            bend: self.bends[0],
        }
    }

    /// The cut of the piece of the layer that starts at the notch.
    pub(crate) fn after(&self) -> EndCut {
        EndCut::Notch {
            curve: self.sides[1],
            along: self.alongs[1],
            bend: self.bends[1],
        }
    }

    /// The faces of the butting layers the notch lies between, and where they bend.
    pub(crate) fn sides(&self) -> ([Curve; 2], [Option<Bend>; 2]) {
        (self.sides, self.bends)
    }
}

/// The notches of the layers of `wall` (with the axis `body`) where the walls butting into
/// it at T joints pass through them, by layer and then along the axis.
pub(crate) fn notches(wall: &WallBody, body: &Body) -> Vec<Notch> {
    let faces = layer_faces(wall);
    let mut notches = Vec::new();
    for tee in &wall.tees {
        let WallTee::Receives {
            partner,
            partner_end,
        } = tee
        else {
            continue;
        };
        let partner_body = Body::of(partner);
        let Some(cut) = reach_cut(partner, &partner_body, *partner_end, wall) else {
            continue;
        };
        let origin_along = body.along(cut.origin);
        for (column, &layer) in cut.partner_layers.iter().enumerate() {
            let middle = (faces[layer] + faces[layer + 1]) / 2.0;
            let along_of = |side: Curve| {
                let point = body
                    .face(middle)
                    .meet(side, body.point(origin_along, middle))?;
                Some(body.along(point))
            };
            // The runs of neighbouring butting layers that pass through the layer.
            let mut run: Option<(usize, usize)> = None;
            for own in 0..=cut.owners.len() {
                let passes = cut
                    .owners
                    .get(own)
                    .is_some_and(|owners| owners[column] == Owner::Own);
                if passes {
                    run = Some(run.map_or((own, own), |(first, _)| (first, own)));
                    continue;
                }
                let Some((first, last)) = run.take() else {
                    continue;
                };
                let sides = [
                    partner_body.face(cut.faces[first]),
                    partner_body.face(cut.faces[last + 1]),
                ];
                let (Some(a), Some(b)) = (along_of(sides[0]), along_of(sides[1])) else {
                    continue;
                };
                notches.push(if a <= b {
                    Notch {
                        layer,
                        sides,
                        alongs: [a, b],
                        bends: [None; 2],
                    }
                } else {
                    Notch {
                        layer,
                        sides: [sides[1], sides[0]],
                        alongs: [b, a],
                        bends: [None; 2],
                    }
                });
            }
        }
    }
    merged_notches(notches)
}

/// The notches the openings `openings` of `wall` (with the axis `body`) cut through each of
/// its layers in the floor plan (#331): between the reveals of each opening, which on a
/// straight axis and with a straight reveal run square to its chord through its two ends. A
/// splayed reveal gives way towards the faces and bends at the middle of the wall, a rebate
/// and the wrapped layer narrow the notch of their layer (#343, like the hole in 3D,
/// [`crate::WallOpening::plan_sides`]); an arched or round opening is as wide as its outline
/// at the cut plane `height` metres above the axis (#439).
pub(crate) fn opening_notches(
    wall: &WallBody,
    body: &Body,
    openings: &[&crate::WallOpening],
    height: f64,
) -> Vec<Notch> {
    let faces = layer_faces(wall);
    let mut notches = Vec::new();
    for opening in openings {
        for layer in 0..wall.layer_thicknesses.len() {
            let Some(reveals) = opening.plan_sides(wall, body, layer, height) else {
                continue;
            };
            let middle = (faces[layer] + faces[layer + 1]) / 2.0;
            let along_of = |side: &RevealSide| {
                let curve = match side.bend {
                    Some(bend) if middle > bend.across => bend.curve,
                    _ => side.curve,
                };
                let met = body.face(middle).meet(curve, side.near)?;
                Some(body.along(met))
            };
            let (Some(a), Some(b)) = (along_of(&reveals[0]), along_of(&reveals[1])) else {
                continue;
            };
            notches.push(Notch {
                layer,
                sides: reveals.map(|side| side.curve),
                alongs: [a, b],
                bends: reveals.map(|side| side.bend),
            });
        }
    }
    notches
}

/// A reveal of a window or door in a layer of its wall in plan (#343): the line it runs
/// along from the right face of the layer, where it bends, and a point near it on the axis.
#[derive(Debug, Clone, Copy)]
pub(crate) struct RevealSide {
    pub(crate) curve: Curve,
    pub(crate) bend: Option<Bend>,
    pub(crate) near: [f64; 2],
}

/// The line through `from` and `to`, for the sides of a reveal (#343); `None` if they lie on
/// one point.
pub(crate) fn line_through(from: [f64; 2], to: [f64; 2]) -> Option<Curve> {
    Curve::through(from, to)
}

/// The line through `point` square to the chord between `ends`, the side of a straight reveal;
/// `None` for a chord without length.
pub(crate) fn square_to_chord(point: [f64; 2], [from, to]: [[f64; 2]; 2]) -> Option<Curve> {
    let Some(Curve::Line { direction, .. }) = Curve::through(from, to) else {
        return None;
    };
    Some(Curve::Line {
        point,
        direction: [-direction[1], direction[0]],
    })
}

/// `notches` by layer and then along the axis, those that overlap in a layer as one.
pub(crate) fn merged_notches(mut notches: Vec<Notch>) -> Vec<Notch> {
    notches.sort_by(|a, b| {
        a.layer
            .cmp(&b.layer)
            .then(a.alongs[0].total_cmp(&b.alongs[0]))
    });
    // Walls butting into the layer at the same place from both sides cut it away once
    // (#209), and so do an opening and a wall butting into it there (#331).
    let mut merged: Vec<Notch> = Vec::new();
    for notch in notches {
        match merged.last_mut() {
            Some(last) if last.layer == notch.layer && notch.alongs[0] <= last.alongs[1] => {
                if notch.alongs[1] > last.alongs[1] {
                    last.sides[1] = notch.sides[1];
                    last.alongs[1] = notch.alongs[1];
                    last.bends[1] = notch.bends[1];
                }
            }
            _ => merged.push(notch),
        }
    }
    merged
}

impl CornerCut {
    /// How far out of the wall the face `across` crosses `curve` near the end.
    fn crossing(&self, body: &Body, across: f64, curve: Curve) -> Option<([f64; 2], f64)> {
        let near = body.point(self.end_along, across);
        let point = body.face(across).meet(curve, near)?;
        Some((point, dot(sub(point, self.origin), self.outward)))
    }

    /// The curve at which this wall ends at `across`: where its layer reaches
    /// ([`reach_curve`](Self::reach_curve)), or a [`Limit`] there that lies nearer.
    fn end_curve(&self, body: &Body, across: f64) -> Option<Curve> {
        let reach = self.reach_curve(body, across)?;
        let mut end = (reach, self.crossing(body, across, reach)?.1);
        for limit in &self.limits {
            if across < limit.right || across > limit.left {
                continue;
            }
            let (_, s) = self.crossing(body, across, limit.curve)?;
            if s < end.1 {
                end = (limit.curve, s);
            }
        }
        Some(end.0)
    }

    /// The curve up to which this wall's layer reaches at `across`: the face of the first
    /// cell of the partner it does not get, the mitre in the first cell split on it where
    /// the mitre lies, or the partner's outer face.
    fn reach_curve(&self, body: &Body, across: f64) -> Option<Curve> {
        let owners = self
            .faces
            .windows(2)
            .position(|faces| across <= faces[0] && across >= faces[1])
            .and_then(|layer| self.owners.get(layer))?;
        let mitre = match self.mitre {
            Some(mitre) => Some(self.crossing(body, across, mitre)?.1),
            None => None,
        };
        for (cell, owner) in owners.iter().enumerate() {
            let near = self.boundaries[cell];
            let (_, near_s) = self.crossing(body, across, near)?;
            match owner {
                Owner::Own => {}
                Owner::Partner => return Some(near),
                Owner::Mitre => {
                    let (curve, mitre) = self.mitre.zip(mitre)?;
                    if mitre <= near_s {
                        return Some(near);
                    }
                    let (_, far_s) = self.crossing(body, across, self.boundaries[cell + 1])?;
                    if mitre < far_s {
                        return Some(curve);
                    }
                }
            }
        }
        self.boundaries.last().copied()
    }

    fn path(&self, body: &Body, right: f64, left: f64, mitre: bool) -> Option<Vec<PathPoint>> {
        let mut breaks = vec![right, left];
        breaks.extend(self.faces.iter().copied());
        for limit in &self.limits {
            breaks.extend([limit.right, limit.left]);
        }
        if let Some(mitre_curve) = self.mitre {
            for &boundary in &self.boundaries {
                if let Some(point) = mitre_curve.meet(boundary, self.origin) {
                    breaks.push(body.across(point));
                }
            }
        }
        breaks.retain(|&t| t >= right && t <= left);
        breaks.sort_by(f64::total_cmp);
        breaks.dedup_by(|t, previous| *t - *previous < SAME_POINT);
        if let Some(last) = breaks.last_mut() {
            *last = left;
        }

        let mut path: Vec<PathPoint> = Vec::new();
        // The curve the path follows and where it joined it.
        let mut following: Option<(Curve, [f64; 2])> = None;
        for pair in breaks.windows(2) {
            let [from, to] = [pair[0], pair[1]];
            let curve = if mitre {
                self.mitre.unwrap_or(*self.boundaries.first()?)
            } else {
                self.end_curve(body, (from + to) / 2.0)?
            };
            let (end, _) = self.crossing(body, to, curve)?;
            if let Some((joined, at)) = following.filter(|(joined, _)| *joined == curve) {
                let last = path.last_mut()?;
                *last = PathPoint {
                    point: end,
                    through: joined.between(at, end),
                };
                continue;
            }
            let (start, _) = self.crossing(body, from, curve)?;
            match path.last() {
                None => path.push(PathPoint {
                    point: start,
                    through: None,
                }),
                Some(last) if distance(last.point, start) >= SAME_POINT => {
                    let through = body.face(from).between(last.point, start);
                    path.push(PathPoint {
                        point: start,
                        through,
                    });
                }
                Some(_) => {}
            }
            path.push(PathPoint {
                point: end,
                through: curve.between(start, end),
            });
            following = Some((curve, start));
        }
        Some(path)
    }
}

/// The strip between `right` and `left` across the axis of `body` with the ends `start`
/// and `end`, counter-clockwise seen from above: from the right of the start along the
/// right face to the end, along the end to the left face, back along it and along the
/// start to where it began. The faces of an arc wall are arcs, each through its middle.
pub(crate) fn strip(
    body: &Body,
    start: &EndCut,
    end: &EndCut,
    z: f64,
    right: f64,
    left: f64,
    mitre: bool,
) -> Profile {
    sided_strip(body, start, end, z, right, left, mitre).0
}

/// Whether the strip between `right` and `left` across the axis of `body` from `start` to
/// `end` has a length: its end lies farther along the axis than its start on one of its two
/// faces and not nearer on the other. A notch can leave a layer none where the layer ends
/// at an L corner, e.g. where a wall butts into it flush with the face of the corner
/// partner (#191).
pub(crate) fn has_length(body: &Body, start: &EndCut, end: &EndCut, right: f64, left: f64) -> bool {
    let alongs = |cut: &EndCut| {
        let path = cut.path(body, right, left, false);
        [path[0].point, path[path.len() - 1].point].map(|point| body.along(point))
    };
    let [start_right, start_left] = alongs(start);
    let [end_right, end_left] = alongs(end);
    let lengths = [end_right - start_right, end_left - start_left];
    lengths.iter().any(|&length| length >= SAME_POINT)
        && lengths.iter().all(|&length| length > -SAME_POINT)
}

/// Which side of a [`strip`] a segment of its outline runs along.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StripSide {
    /// The face `right` across the axis.
    Right,
    /// The cut at the end of the strip.
    End,
    /// The face `left` across the axis.
    Left,
    /// The cut at the start of the strip.
    Start,
}

/// The [`strip`] and the side each of its segments runs along, in their order.
pub(crate) fn sided_strip(
    body: &Body,
    start: &EndCut,
    end: &EndCut,
    z: f64,
    right: f64,
    left: f64,
    mitre: bool,
) -> (Profile, Vec<StripSide>) {
    let start_path = start.path(body, right, left, mitre);
    let end_path = end.path(body, right, left, mitre);
    let first = start_path[0].point;
    let mut segments: Vec<Segment> = Vec::new();
    let go = |to: [f64; 2], through: Option<[f64; 2]>, segments: &mut Vec<Segment>| {
        segments.push(match through {
            Some(through) => Segment::Arc { through, end: to },
            None => Segment::Line { end: to },
        });
    };
    let end_right = end_path[0].point;
    go(
        end_right,
        body.face_between(right, first, end_right),
        &mut segments,
    );
    for point in &end_path[1..] {
        go(point.point, point.through, &mut segments);
    }
    let end_left = end_path[end_path.len() - 1].point;
    let start_left = start_path[start_path.len() - 1].point;
    go(
        start_left,
        body.face_between(left, end_left, start_left),
        &mut segments,
    );
    for pair in start_path.windows(2).rev() {
        go(pair[0].point, pair[1].through, &mut segments);
    }
    let sides = std::iter::once(StripSide::Right)
        .chain(std::iter::repeat_n(StripSide::End, end_path.len() - 1))
        .chain(std::iter::once(StripSide::Left))
        .chain(std::iter::repeat_n(StripSide::Start, start_path.len() - 1));
    // A face without length is left out, e.g. that of a layer between a wall butting into it
    // flush with the face of a corner partner and the mitre that starts there (#191). The
    // ends stay, so a strip without width remains degenerate.
    let mut from = first;
    let (mut segments, sides): (Vec<Segment>, Vec<StripSide>) = segments
        .into_iter()
        .zip(sides)
        .filter(|(segment, side)| {
            let face = matches!(side, StripSide::Right | StripSide::Left);
            let keep = !face || distance(from, segment.end()) >= SAME_POINT;
            if keep {
                from = segment.end();
            }
            keep
        })
        .unzip();
    if let Some(Segment::Line { end } | Segment::Arc { end, .. }) = segments.last_mut() {
        *end = first;
    }
    let profile = Profile {
        z,
        start: first,
        segments,
    };
    (profile, sides)
}

/// The faces of `wall`'s layers across its axis, from its left face to its right one.
fn layer_faces(wall: &WallBody) -> Vec<f64> {
    let [_, left_face] = wall.faces_across_axis();
    std::iter::once(left_face)
        .chain(
            wall.layer_thicknesses
                .iter()
                .scan(left_face, |face, thickness| {
                    *face -= thickness;
                    Some(*face)
                }),
        )
        .collect()
}

/// The cut of the end `end` of `wall` (with the axis `body`) against the end `partner_end`
/// of `partner`; `None` if the two ends do not meet, the walls run parallel there, one of
/// them has an inclined axis, leans or has no layer, or their faces do not cross.
fn corner_cut(
    wall: &WallBody,
    body: &Body,
    end: WallEnd,
    partner: &WallBody,
    partner_end: WallEnd,
) -> Option<CornerCut> {
    // Inclined walls overlap at their corners in M3.
    if leans(wall) || leans(partner) {
        return None;
    }
    let partner_body = Body::of(partner);
    let origin = body.point(body.along_at(end), 0.0);
    let partner_origin = partner_body.point(partner_body.along_at(partner_end), 0.0);
    if distance(origin, partner_origin) > TOLERANCE {
        return None;
    }
    let outward = body.outward_at(end);
    let partner_outward = partner_body.outward_at(partner_end);
    // How far a step outwards from this end moves across the partner, and the other way.
    let across_partner = dot(outward, partner_body.left_at(partner_end));
    let across_wall = dot(partner_outward, body.left_at(end));
    if across_partner.abs() < TOLERANCE || across_wall.abs() < TOLERANCE {
        return None;
    }
    let mut boundaries: Vec<Curve> = layer_faces(partner)
        .into_iter()
        .map(|across| partner_body.face(across))
        .collect();
    let mut partner_layers: Vec<usize> = (0..partner.layer_thicknesses.len()).collect();
    // Going outwards the distance across the partner grows with a positive
    // `across_partner`, so its right face (the smallest) comes first.
    if across_partner > 0.0 {
        boundaries.reverse();
        partner_layers.reverse();
    }
    // The partner meets this wall's right face first if it moves to its left going out.
    let faces = layer_faces(wall);
    let mut own_layers: Vec<usize> = (0..wall.layer_thicknesses.len()).collect();
    if across_wall > 0.0 {
        own_layers.reverse();
    }
    let (&first_layer, &last_layer) = (own_layers.first()?, own_layers.last()?);
    let (inner, outer) = if across_wall > 0.0 {
        (faces[first_layer + 1], faces[last_layer])
    } else {
        (faces[first_layer], faces[last_layer + 1])
    };
    let (first, last) = (*boundaries.first()?, *boundaries.last()?);
    if partner_layers.is_empty() {
        return None;
    }
    let inner_corner = body.face(inner).meet(first, origin)?;
    let outer_corner = body.face(outer).meet(last, origin)?;
    let mitre = Curve::through(inner_corner, outer_corner)?;

    let mut cut = CornerCut {
        origin,
        end_along: body.along_at(end),
        outward,
        faces,
        boundaries,
        partner_layers: partner_layers.clone(),
        mitre: Some(mitre),
        owners: Vec::new(),
        limits: Vec::new(),
    };
    // The cells from the inner corner outwards: rows along this wall's layers, columns
    // along the partner's.
    let mut owners = vec![vec![Owner::Mitre; partner_layers.len()]; own_layers.len()];
    for (row, &layer) in own_layers.iter().enumerate() {
        for (column, &partner_layer) in partner_layers.iter().enumerate() {
            let own_reaches = column == 0 || owners[layer][column - 1] == Owner::Own;
            let partner_reaches = row == 0 || owners[own_layers[row - 1]][column] == Owner::Partner;
            let precedence = precedence(wall, layer, partner, partner_layer);
            owners[layer][column] = if own_reaches != partner_reaches {
                if own_reaches {
                    Owner::Own
                } else {
                    Owner::Partner
                }
            } else if precedence.is_ne() {
                if precedence.is_gt() {
                    Owner::Own
                } else {
                    Owner::Partner
                }
            } else {
                // Which side of the mitre the cell's corners lie on.
                let mut sides = Vec::new();
                for across in [cut.faces[layer], cut.faces[layer + 1]] {
                    let (_, mitre_s) = cut.crossing(body, across, mitre)?;
                    for boundary in [cut.boundaries[column], cut.boundaries[column + 1]] {
                        let (_, s) = cut.crossing(body, across, boundary)?;
                        sides.push(s - mitre_s);
                    }
                }
                if sides.iter().all(|&side| side <= TOLERANCE) {
                    Owner::Own
                } else if sides.iter().all(|&side| side >= -TOLERANCE) {
                    Owner::Partner
                } else {
                    Owner::Mitre
                }
            };
        }
    }
    cut.owners = owners;
    Some(cut)
}

/// How the layer `layer` of `wall` ranks against the layer `other_layer` of `other` in a
/// cell: a core layer wins against a finish whatever their priorities (#179), otherwise the
/// higher intersection priority wins; `Equal` for the same priority.
fn precedence(wall: &WallBody, layer: usize, other: &WallBody, other_layer: usize) -> Ordering {
    layer_precedence(
        (wall.layer_kind(layer), wall.layer_priority(layer)),
        (
            other.layer_kind(other_layer),
            other.layer_priority(other_layer),
        ),
    )
}

/// How a layer of the Schichtart and intersection priority `layer` ranks against one of
/// `other`: a core layer wins against a finish whatever their priorities (#179), otherwise
/// the higher priority wins; `Equal` for the same priority. Also where a wall meets a slab
/// (#316).
pub(crate) fn layer_precedence(layer: (LayerKind, u32), other: (LayerKind, u32)) -> Ordering {
    match (layer.0, other.0) {
        (LayerKind::Core, LayerKind::Finish) => Ordering::Greater,
        (LayerKind::Finish, LayerKind::Core) => Ordering::Less,
        _ => layer.1.cmp(&other.1),
    }
}

/// Whether `wall` has an inclined axis or leans; such walls overlap at their joints in M3.
fn leans(wall: &WallBody) -> bool {
    wall.axis_start[2] != wall.axis_end[2] || wall.inclination != 0.0
}

/// The cut of the end `end` of `wall` (with the axis `body`) against the body of `through`
/// at a T joint: each layer of the wall reaches through the layers of `through` from its
/// near face while it ranks above theirs ([`precedence`]); where a layer of a wall butting
/// into `through` from the other side reaches as far, the two are cut against each other
/// ([`crossing_limits`], #209). `None` if the end does not lie on the axis of `through`
/// strictly between its ends, the walls run parallel there, one of them has an inclined
/// axis, leans or has no layer.
fn tee_cut(wall: &WallBody, body: &Body, end: WallEnd, through: &WallBody) -> Option<CornerCut> {
    let mut cut = reach_cut(wall, body, end, through)?;
    cut.limits = crossing_limits(wall, body, &cut, through);
    Some(cut)
}

/// The [`Limit`]s of the end of `wall` (with the axis `body` and the cut `cut`) at its T
/// joint with `through` against the walls butting into `through` from the other side (an X
/// of two T joints, #209), like the cells of an L corner: where a layer of each reaches so
/// far into `through` that the two overlap, the one that ranks higher ([`precedence`]) gets
/// the overlap and the other ends where it begins; between layers of the same rank the
/// middle between the two near faces of `through` divides it, or the end of the overlap
/// nearer to it if the middle lies outside. Each limit spans the part of the layer's band
/// that the other layer covers, where the two cross the middle of `through`.
fn crossing_limits(
    wall: &WallBody,
    body: &Body,
    cut: &CornerCut,
    through: &WallBody,
) -> Vec<Limit> {
    let through_body = Body::of(through);
    let through_faces = layer_faces(through);
    let middle = (through_faces[0] + through_faces[through_faces.len() - 1]) / 2.0;
    let direction = reach_direction(cut, &through_body);
    let own_reaches = reaches(cut, &through_faces, direction);
    let mut limits = Vec::new();
    for tee in &through.tees {
        let WallTee::Receives {
            partner,
            partner_end,
        } = tee
        else {
            continue;
        };
        if partner.entity_id == wall.entity_id {
            continue;
        }
        let partner_body = Body::of(partner);
        let Some(other) = reach_cut(partner, &partner_body, *partner_end, through) else {
            continue;
        };
        let other_direction = reach_direction(&other, &through_body);
        if other_direction == direction {
            continue;
        }
        let other_reaches = reaches(&other, &through_faces, other_direction);
        // Where a face of the other wall lies across this one, at the middle of `through`.
        let across = |face: f64| {
            let point = partner_body
                .face(face)
                .meet(through_body.face(middle), other.origin)?;
            Some(body.across(point))
        };
        for (layer, &own_reach) in own_reaches.iter().enumerate() {
            for (other_layer, &other_reach) in other_reaches.iter().enumerate() {
                if direction * (own_reach - other_reach) <= TOLERANCE {
                    continue;
                }
                let end = match precedence(wall, layer, partner, other_layer) {
                    Ordering::Greater => continue,
                    Ordering::Less => other_reach,
                    Ordering::Equal => {
                        middle.clamp(own_reach.min(other_reach), own_reach.max(other_reach))
                    }
                };
                let (Some(a), Some(b)) = (
                    across(other.faces[other_layer]),
                    across(other.faces[other_layer + 1]),
                ) else {
                    continue;
                };
                let right = a.min(b).max(cut.faces[layer + 1]);
                let left = a.max(b).min(cut.faces[layer]);
                if left - right >= SAME_POINT {
                    limits.push(Limit {
                        right,
                        left,
                        curve: through_body.face(end),
                    });
                }
            }
        }
    }
    limits
}

/// 1 if the end of `cut` goes outwards across `through_body` towards its left, -1 if
/// towards its right.
fn reach_direction(cut: &CornerCut, through_body: &Body) -> f64 {
    let along = through_body.along(cut.origin);
    dot(cut.outward, through_body.left_along(along)).signum()
}

/// How far across the through wall, with the faces `through_faces` of its layers from its
/// left face to its right one, each layer of the wall of `cut` reaches, going outwards in
/// `direction` ([`reach_direction`]).
fn reaches(cut: &CornerCut, through_faces: &[f64], direction: f64) -> Vec<f64> {
    let mut near_to_far = through_faces.to_vec();
    if direction > 0.0 {
        near_to_far.reverse();
    }
    cut.owners
        .iter()
        .map(|owners| {
            let passed = owners
                .iter()
                .take_while(|owner| **owner == Owner::Own)
                .count();
            near_to_far[passed]
        })
        .collect()
}

/// The cut of [`tee_cut`] without the walls butting into `through` from the other side.
fn reach_cut(wall: &WallBody, body: &Body, end: WallEnd, through: &WallBody) -> Option<CornerCut> {
    if leans(wall) || leans(through) {
        return None;
    }
    let through_body = Body::of(through);
    let origin = body.point(body.along_at(end), 0.0);
    let along = through_body.along(origin);
    if through_body.across(origin).abs() > TOLERANCE
        || along <= TOLERANCE
        || along >= through_body.length - TOLERANCE
    {
        return None;
    }
    let outward = body.outward_at(end);
    let across_through = dot(outward, through_body.left_along(along));
    if across_through.abs() < TOLERANCE {
        return None;
    }
    let mut boundaries: Vec<Curve> = layer_faces(through)
        .into_iter()
        .map(|across| through_body.face(across))
        .collect();
    let mut through_layers: Vec<usize> = (0..through.layer_thicknesses.len()).collect();
    // Going outwards the distance across `through` grows with a positive `across_through`,
    // so its right face (the smallest) is the near one.
    if across_through > 0.0 {
        boundaries.reverse();
        through_layers.reverse();
    }
    if wall.layer_thicknesses.is_empty() || through_layers.is_empty() {
        return None;
    }
    let owners = (0..wall.layer_thicknesses.len())
        .map(|layer| {
            let mut reaches = true;
            through_layers
                .iter()
                .map(|&through_layer| {
                    reaches &= precedence(wall, layer, through, through_layer).is_gt();
                    if reaches { Owner::Own } else { Owner::Partner }
                })
                .collect()
        })
        .collect();
    Some(CornerCut {
        origin,
        end_along: body.along_at(end),
        outward,
        faces: layer_faces(wall),
        boundaries,
        partner_layers: through_layers,
        mitre: None,
        owners,
        limits: Vec::new(),
    })
}
