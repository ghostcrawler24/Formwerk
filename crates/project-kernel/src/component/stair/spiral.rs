//! The spiral stair (Spindeltreppe, #611): how its Walking Line, a circle round the column
//! (Säule), becomes a flight (`flight.rs`), and what of it cannot be built.
//!
//! **Placement.** Its Walking Line as drawn has two points, the Antritt and the centre
//! (*Mitte*); their distance is the radius of the Walking Line. Seen upwards the stair turns
//! left or right by its angle ([`StairSpiral`]). What the width leaves between the centre and
//! the inner side is the radius of the column.
//!
//! **Facets.** The circle is a line of straight pieces, [`CORNERS`] a turn, with a corner at the
//! Antritt. The column has the same corners, so that the steps lie flat against it at every
//! turn. All its lines beside each other have their corners on the same rays from the centre.
//!
//! **Going.** The risers point to the centre and have the same angle between them; the going is
//! the length of the arc between two of them on the Walking Line.

use std::f64::consts::{PI, TAU};

use super::flight::{Bent, RiserLine, StairFlight, left_of};
use super::layout::{Line, StairForm, StairLayoutError, StairShape};
use crate::numerical_interpretation::round_coordinate;
use crate::plane::{Point, TOLERANCE, add, distance, scale, sub};

/// The corners of a full turn.
const CORNERS: u32 = 24;

/// The least radius of the column (metres), that of a slim steel tube.
const LEAST_COLUMN: f64 = 0.05;

/// The least going of a step at the column (metres): less is no step any more, but a mistake.
const LEAST_AT_COLUMN: f64 = 0.005;

/// How a spiral stair turns (`parameters.spiral`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StairSpiral {
    pub turn: SpiralTurn,
    /// The angle from the first to the last riser in degrees; with a going of its own the stair
    /// ends where its steps end.
    pub angle: f64,
}

/// The way a spiral stair turns, seen upwards (`parameters.spiral.turn`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpiralTurn {
    /// Its column stands on the left.
    Left,
    /// Its column stands on the right.
    Right,
}

impl SpiralTurn {
    /// The value of `parameters.spiral.turn`.
    pub const fn record_text(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
        }
    }

    /// 1 to the left, -1 to the right.
    fn sign(self) -> f64 {
        match self {
            Self::Left => 1.0,
            Self::Right => -1.0,
        }
    }

    /// Of the distances to the left and to the right of the Walking Line the one to the column.
    fn inner([left, right]: [f64; 2], turn: Self) -> f64 {
        match turn {
            Self::Left => left,
            Self::Right => right,
        }
    }
}

/// The circle of a Walking Line round the column.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Round {
    antritt: Point,
    centre: Point,
    radius: f64,
    turn: SpiralTurn,
}

/// The column (Säule) of a spiral stair, from its base to its top.
#[derive(Debug, Clone, PartialEq)]
pub struct StairColumn {
    /// Its corners in plan, a ring counter-clockwise.
    pub outline: Vec<Point>,
    /// The distance of its corners from the centre (metres).
    pub radius: f64,
}

impl Round {
    /// The Walking Line of the spiral stair `shape` as one piece as long as its arc.
    pub fn line(shape: &StairShape, spiral: StairSpiral) -> Result<Line, StairLayoutError> {
        let &[antritt, centre] = shape.walking_line.as_slice() else {
            return Err(StairLayoutError::SpiralPoints(shape.walking_line.len()));
        };
        let radius = distance(antritt, centre);
        if radius <= TOLERANCE {
            return Err(StairLayoutError::SamePoint(2));
        }
        if !(spiral.angle > 0.0 && spiral.angle.is_finite()) {
            return Err(StairLayoutError::NotPositive("parameters.spiral.angle"));
        }
        let edge_distances = shape.walking_line_side.edge_distances(shape.width);
        let needed = SpiralTurn::inner(edge_distances, spiral.turn) + LEAST_COLUMN;
        if radius < needed - TOLERANCE {
            return Err(StairLayoutError::SpiralRadius(
                (needed * 1_000.0).ceil() / 1_000.0,
            ));
        }
        Ok(Line {
            points: vec![antritt, centre],
            numbers: vec![1, 2],
            directions: vec![scale(sub(centre, antritt), 1.0 / radius)],
            lengths: vec![radius * spiral.angle.to_radians()],
            turns: Vec::new(),
            setbacks: Vec::new(),
            edge_distances,
            wound: true,
            round: Some(Self {
                antritt,
                centre,
                radius,
                turn: spiral.turn,
            }),
        })
    }

    /// Whether `treads` treads with the going `going`, which can be the `given` one, can be steps
    /// round the column at all.
    pub fn check(
        &self,
        edges: [f64; 2],
        treads: u32,
        going: f64,
        given: bool,
    ) -> Result<(), StairLayoutError> {
        let whole = going * f64::from(treads) / self.radius;
        if going / self.radius >= PI - TOLERANCE {
            if given {
                return Err(StairLayoutError::SpiralGoing(
                    (PI * self.radius * 1_000.0).floor() / 1_000.0,
                ));
            }
            // Risers one more than treads, and one more tread than half turns.
            return Err(StairLayoutError::SpiralSteps(
                (whole / PI + TOLERANCE) as u32 + 2,
            ));
        }
        let least = LEAST_AT_COLUMN * f64::from(treads) / self.column_radius(edges);
        if whole < least - TOLERANCE {
            return Err(StairLayoutError::SpiralAngle(
                (least.to_degrees() * 10.0).ceil() / 10.0,
            ));
        }
        Ok(())
    }

    fn column_radius(&self, edges: [f64; 2]) -> f64 {
        self.radius - SpiralTurn::inner(edges, self.turn)
    }

    /// The column of the stair that reaches `edges` to either side of its Walking Line.
    pub fn column(&self, edges: [f64; 2]) -> StairColumn {
        let radius = self.column_radius(edges);
        let arm = scale(sub(self.antritt, self.centre), radius / self.radius);
        StairColumn {
            outline: (0..CORNERS)
                .map(|corner| {
                    let angle = TAU * f64::from(corner) / f64::from(CORNERS);
                    add(self.centre, turned(arm, angle)).map(round_coordinate)
                })
                .collect(),
            radius,
        }
    }

    /// Whether the column stands on the left.
    pub fn is_left(&self) -> bool {
        self.turn == SpiralTurn::Left
    }

    /// The angle between two risers `going` apart, in radians.
    pub fn angle(&self, going: f64) -> f64 {
        going / self.radius
    }

    /// How long the line `offset` to the left of the Walking Line is, as a share of it.
    pub fn share(&self, offset: f64) -> f64 {
        1.0 - offset * self.turn.sign() / self.radius
    }

    /// `point` of the Walking Line on the line that is `share` of it.
    pub fn beside(&self, point: Point, share: f64) -> Point {
        add(self.centre, scale(sub(point, self.centre), share))
    }

    /// The Walking Line of `treads` treads with the going `going` as straight pieces, one before
    /// the Antritt for the nosing there, and its risers.
    fn bent(&self, treads: u32, going: f64) -> (Bent, Vec<RiserLine>) {
        let corner = TAU / f64::from(CORNERS);
        let sign = self.turn.sign();
        let step = self.angle(going);
        let whole = step * f64::from(treads);
        let pieces = ((whole / corner - 1e-6).ceil() as u32).max(1);
        let arm = sub(self.antritt, self.centre);
        let points: Vec<Point> = (0..=pieces + 1)
            .map(|index| {
                let angle = sign * corner * (f64::from(index) - 1.0);
                add(self.centre, turned(arm, angle))
            })
            .collect();
        let chord = 2.0 * self.radius * (corner / 2.0).sin();
        let directions: Vec<Point> = points
            .windows(2)
            .map(|ends| scale(sub(ends[1], ends[0]), 1.0 / chord))
            .collect();
        let risers = (0..=treads)
            .map(|riser| {
                let angle = step * f64::from(riser);
                let piece = ((angle / corner + 1e-9) as u32).min(pieces - 1);
                // The ray at this angle crosses the piece.
                let beyond = angle - corner * f64::from(piece) - corner / 2.0;
                let along = self.radius * (corner / 2.0).cos() * beyond.tan() + chord / 2.0;
                let piece = piece as usize + 1;
                let point = add(points[piece], scale(directions[piece], along));
                let inwards = sub(self.centre, point);
                RiserLine {
                    point,
                    across: scale(inwards, sign / distance(self.centre, point)),
                    pieces: [piece; 2],
                    fan: None,
                }
            })
            .collect();
        let line = Bent {
            turns: vec![sign * (corner / 2.0).tan(); directions.len() - 1],
            places: (0..points.len())
                .map(|index| chord * (index as f64 - 1.0))
                .collect(),
            points,
            directions,
            round: Some(self.clone()),
        };
        (line, risers)
    }

    /// The flight of `treads` treads with the going `going` round the column.
    pub fn flight(
        &self,
        edges: [f64; 2],
        treads: u32,
        going: f64,
        elevation: impl Fn(u32) -> f64,
    ) -> Result<StairFlight, StairLayoutError> {
        let (line, risers) = self.bent(treads, going);
        StairFlight::new(line, edges, risers, 0.0, elevation)
    }
}

/// `vector` turned by `angle` to the left, in radians.
fn turned(vector: Point, angle: f64) -> Point {
    add(
        scale(vector, angle.cos()),
        scale(left_of(vector), angle.sin()),
    )
}

/// The spiral of `form`, `None` of any other form.
pub(super) fn of_form(form: StairForm) -> Option<StairSpiral> {
    match form {
        StairForm::Spiral(spiral) => Some(spiral),
        StairForm::Landing | StairForm::Winder => None,
    }
}
