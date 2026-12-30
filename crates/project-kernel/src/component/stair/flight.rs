//! A flight whose steps wind round the turns of its Walking Line (gewendelter Lauf, #611): one
//! run of treads without a landing. The steps are what lies between two risers; a riser is a
//! straight line across the flight, and where it crosses a side, the handrail or a stringer tells
//! [`StairFlight::edge`]. Body, plan and quantities read them from here.
//!
//! **Going.** The risers lie one going apart along the Walking Line as drawn, round its turns too.
//!
//! **Winders.** Before and after a turn the risers fan out: on the inner side they lie closer
//! together, on the outer one further apart. The fan reaches just so far back along both pieces
//! that every winder keeps [`LEAST_NARROW_GOING`] along the inner side; it divides the inner side
//! as evenly as the Walking Line, so that the turn lies in its middle. Where the fans of two
//! turns to the same side would overlap, they are one, e.g. at a U-shaped stair. A stair whose
//! Walking Line is its inner side has its whole going there; its fan reaches so far that in the
//! middle of the stair no winder is deeper than two goings.
//!
//! The flight round the column of a spiral stair is one too; how its risers lie stands in
//! `spiral.rs`.

use super::layout::{Line, StairLayoutError, ring};
use super::parts::NO_LENGTH;
use super::spiral::{Round, StairColumn};
use crate::numerical_interpretation::round_coordinate;
use crate::plane::{Point, TOLERANCE, add, cross, distance, dot, scale, sub};
use crate::polygon::{Vertex, crosses_itself, signed_area};

/// The going a winder keeps along the inner side of the stair (metres): enough for the foot on
/// the narrow side.
pub(super) const LEAST_NARROW_GOING: f64 = 0.1;

/// How far a place on a riser may lie from where it is looked for (metres).
const NEAR: f64 = 1e-6;

/// A flight of wound steps from the Antritt to the Austritt.
#[derive(Debug, Clone, PartialEq)]
pub struct StairFlight {
    line: Bent,
    edge_distances: [f64; 2],
    risers: Vec<RiserLine>,
    steps: Vec<WoundStep>,
}

/// A step of a [`StairFlight`]: its tread without the nosing.
#[derive(Debug, Clone, PartialEq)]
pub struct WoundStep {
    number: u32,
    elevation: f64,
    outline: Vec<Point>,
}

/// A line along the flight beside its Walking Line, e.g. one of its sides.
#[derive(Debug, Clone, PartialEq)]
pub struct FlightEdge {
    line: Bent,
    /// How far along the line each riser crosses it, from the Antritt to the Austritt.
    crossings: Vec<f64>,
}

/// A line of straight pieces.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Bent {
    pub points: Vec<Point>,
    /// The direction of each piece, of length 1, also of one without a length.
    pub directions: Vec<Point>,
    /// The tangent of half the angle of each turn between two pieces, positive to the left.
    pub turns: Vec<f64>,
    /// How far along the line each point lies.
    pub places: Vec<f64>,
    /// The circle its points lie on round the column of a spiral stair.
    pub round: Option<Round>,
}

/// A riser in plan: a point of the Walking Line and the direction across the flight to the left.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct RiserLine {
    pub point: Point,
    pub across: Point,
    /// The first and the last piece it can lie on.
    pub pieces: [usize; 2],
    pub fan: Option<InFan>,
}

/// Where in its fan a riser lies: the ends of the fan on the Walking Line and its share from the
/// one to the other.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct InFan {
    ends: [Point; 2],
    share: f64,
}

/// A fan of winders: its turns, and how far it reaches beyond the first and the last of them,
/// along the inner side and along the Walking Line.
struct Fan {
    turns: [usize; 2],
    inner: f64,
    reach: [f64; 2],
}

impl StairFlight {
    /// The flight of `treads` treads with the going `going` along `line`, whose steps have the
    /// heights `elevation` gives by their number.
    pub(super) fn winders(
        line: &Line,
        treads: u32,
        going: f64,
        elevation: impl Fn(u32) -> f64,
    ) -> Result<Self, StairLayoutError> {
        if going <= LEAST_NARROW_GOING + TOLERANCE {
            return Err(StairLayoutError::WinderGoing(round_coordinate(going)));
        }
        let mut points = line.points.clone();
        let last = points.len() - 1;
        let before: f64 = line.lengths[..last - 1].iter().sum();
        // With a going of its own the flight ends where its treads end.
        points[last] = add(
            points[last - 1],
            scale(
                line.directions[last - 1],
                going * f64::from(treads) - before,
            ),
        );
        let walking = Bent::new(points, line.directions.clone(), line.turns.clone());
        let fans = fans(&walking, line.edge_distances, going)
            .map_err(|(piece, needed)| line.winder_room(piece, needed))?;
        let risers = (0..=treads)
            .map(|riser| {
                let along = going * f64::from(riser);
                riser_line(&walking, line.edge_distances, &fans, along)
            })
            .collect();
        let least = LEAST_NARROW_GOING - NEAR;
        Self::new(walking, line.edge_distances, risers, least, elevation)
    }

    /// The flight along `line` with `risers`; an error where they leave a step less than the
    /// going `least` along a side or no room.
    pub(super) fn new(
        line: Bent,
        edge_distances: [f64; 2],
        risers: Vec<RiserLine>,
        least: f64,
        elevation: impl Fn(u32) -> f64,
    ) -> Result<Self, StairLayoutError> {
        let mut flight = Self {
            line,
            edge_distances,
            risers,
            steps: Vec::new(),
        };
        let [left, right] = edge_distances;
        let sides = [flight.crossed(-right), flight.crossed(left)];
        let [Some(right), Some(left)] = sides else {
            return Err(StairLayoutError::WindersCross);
        };
        // Where the line winds back beside itself, a riser can miss the place its fan has for it.
        let keeps = |side: &FlightEdge| (0..side.steps()).all(|step| side.going(step) >= least);
        if !keeps(&right) || !keeps(&left) {
            return Err(StairLayoutError::WindersCross);
        }
        flight.steps = (0..right.steps())
            .zip(1_u32..)
            .map(|(step, number)| WoundStep {
                number,
                elevation: elevation(number),
                outline: ring(
                    right
                        .step(step)
                        .into_iter()
                        .chain(left.step(step).into_iter().rev()),
                ),
            })
            .collect();
        if flight
            .steps
            .iter()
            .any(|step| crosses_itself(&vertices(&step.outline)))
        {
            return Err(StairLayoutError::WindersCross);
        }
        Ok(flight)
    }

    /// Its steps from the bottom to the top.
    pub fn steps(&self) -> &[WoundStep] {
        &self.steps
    }

    /// Its Walking Line as built, from the first riser over the turns to the last one.
    pub fn walking_line(&self) -> Vec<Point> {
        let edge = self.edge(0.0);
        edge.between(edge.crossings[0], edge.crossings[edge.steps()])
    }

    /// The direction upwards at the Austritt, of length 1.
    pub fn end_direction(&self) -> Point {
        let [x, y] = self.risers[self.risers.len() - 1].across;
        [y, -x]
    }

    /// The column in the middle of a spiral stair; `None` of any other one.
    pub fn column(&self) -> Option<StairColumn> {
        let round = self.line.round.as_ref()?;
        Some(round.column(self.edge_distances))
    }

    /// The circle of the Walking Line of a spiral stair.
    pub(super) fn round(&self) -> Option<&Round> {
        self.line.round.as_ref()
    }

    /// Which of the sides `sides`, left and right, can have a stringer: not the one at the
    /// column, which carries the steps there.
    pub(super) fn with_stringer(&self, [left, right]: [bool; 2]) -> [bool; 2] {
        match &self.line.round {
            Some(round) => [left && !round.is_left(), right && round.is_left()],
            None => [left, right],
        }
    }

    /// The line `offset` to the left of its Walking Line, inside its width.
    pub fn edge(&self, offset: f64) -> FlightEdge {
        self.crossed(offset)
            .expect("every riser crosses the whole flight")
    }

    /// [`Self::edge`]; `None` where a riser does not cross it.
    fn crossed(&self, offset: f64) -> Option<FlightEdge> {
        let line = self.line.beside(offset);
        if let Some(round) = &self.line.round {
            // Every riser points to the centre.
            let share = round.share(offset);
            let place = |riser: &RiserLine| self.line.place_beside(riser.pieces[0], riser.point);
            let crossings = self.risers.iter().map(|riser| place(riser) * share);
            return Some(FlightEdge {
                crossings: crossings.collect(),
                line,
            });
        }
        let crossings = self
            .risers
            .iter()
            .map(|riser| riser.crossing(&line, offset))
            .collect::<Option<_>>()?;
        Some(FlightEdge { line, crossings })
    }

    /// The least going its steps have along either side.
    pub(super) fn least_going(&self) -> f64 {
        let [left, right] = self.edge_distances;
        [self.edge(-right), self.edge(left)]
            .iter()
            .flat_map(|side| (0..side.steps()).map(|step| side.going(step)))
            .fold(f64::INFINITY, f64::min)
    }

    /// The tangent of half the angle of its sharpest turn.
    pub(super) fn sharpest_turn(&self) -> f64 {
        self.line
            .turns
            .iter()
            .fold(0.0, |most, turn| most.max(turn.abs()))
    }

    /// The area of its treads up to `left` and `right` of its Walking Line, without the nosings.
    pub(super) fn area_between(&self, [left, right]: [f64; 2]) -> f64 {
        let sides = [self.edge(-right), self.edge(left)];
        (0..self.steps.len())
            .map(|step| {
                let [right, left] = [0, 1].map(|side| sides[side].step(step));
                let corners = right.into_iter().chain(left.into_iter().rev());
                signed_area(&vertices(&corners.collect::<Vec<_>>()))
            })
            .sum()
    }

    /// The front edge of the nosing of its first step and of every other one, `nosing` before
    /// their risers: the right and the left end.
    pub(super) fn noses(&self, nosing: f64) -> Vec<[Point; 2]> {
        let [left, right] = self.edge_distances;
        let sides = [self.edge(-right), self.edge(left)];
        (0..self.steps.len())
            .map(|step| {
                [0, 1].map(|side| {
                    let side: &FlightEdge = &sides[side];
                    side.point(side.before(step, nosing))
                })
            })
            .collect()
    }
}

impl WoundStep {
    /// The number of the riser that leads onto it, counted from 1 at the Antritt.
    pub fn number(&self) -> u32 {
        self.number
    }

    /// The height of the top of its tread above the project zero.
    pub fn elevation(&self) -> f64 {
        self.elevation
    }

    /// Its tread in plan, a ring counter-clockwise from its lower right corner seen upwards.
    pub fn outline(&self) -> &[Point] {
        &self.outline
    }
}

impl FlightEdge {
    /// The number of steps it runs along.
    pub fn steps(&self) -> usize {
        self.crossings.len() - 1
    }

    /// Where the riser `riser` crosses it, counted from 0 at the Antritt.
    pub fn riser(&self, riser: usize) -> Point {
        self.point(self.crossings[riser])
    }

    /// How long it is on the step `step`, counted from 0.
    pub fn going(&self, step: usize) -> f64 {
        self.crossings[step + 1] - self.crossings[step]
    }

    /// Its part on the step `step`, as a side of the area of the step.
    pub fn step(&self, step: usize) -> Vec<Point> {
        self.side(self.crossings[step], self.crossings[step + 1])
            .into_iter()
            .map(|place| self.point(place))
            .collect()
    }

    /// The places from `from` over its corners to `to` as a side of the area beside it: without a
    /// corner at which it runs back along itself. There, where two parts of a U-shaped stair
    /// touch, the area lies on both sides of it.
    pub(super) fn side(&self, from: f64, to: f64) -> Vec<f64> {
        let places: Vec<f64> = std::iter::once(from)
            .chain(self.corners(from, to))
            .chain([to])
            .collect();
        let last = places.len() - 1;
        (0..=last)
            .filter(|&index| {
                if index == 0 || index == last {
                    return true;
                }
                let [before, at, after] =
                    [index - 1, index, index + 1].map(|index| self.point(places[index]));
                let [arriving, leaving] = [sub(at, before), sub(after, at)];
                let turned = cross(arriving, leaving).abs();
                dot(arriving, leaving) >= 0.0
                    || turned > NEAR * distance(before, at) * distance(at, after)
            })
            .map(|index| places[index])
            .collect()
    }

    /// The place on the step `step`, counted from 0, at the share `share` of its length there: how
    /// far along the line it lies.
    pub fn place(&self, step: usize, share: f64) -> f64 {
        self.crossings[step] * (1.0 - share) + self.crossings[step + 1] * share
    }

    /// The place of each riser along it.
    pub(super) fn crossings(&self) -> &[f64] {
        &self.crossings
    }

    /// The place `length` behind the riser `riser`, at most half of the step there: on the
    /// narrow side of a winder what stands behind its riser gets thinner.
    pub(super) fn behind(&self, riser: usize, length: f64) -> f64 {
        self.crossings[riser] + length.min(self.going(riser) / 2.0)
    }

    /// The place `length` before the riser `riser`, at most half of the step there.
    pub(super) fn before(&self, riser: usize, length: f64) -> f64 {
        self.crossings[riser] - length.min(self.going(riser.saturating_sub(1)) / 2.0)
    }

    /// The point at the place `along`; before the first and after the last point it goes on
    /// straight.
    pub fn point(&self, along: f64) -> Point {
        self.line.at(along).map(round_coordinate)
    }

    /// The line from the place `from` to the place `to`.
    pub fn between(&self, from: f64, to: f64) -> Vec<Point> {
        std::iter::once(from)
            .chain(self.corners(from, to))
            .chain([to])
            .map(|along| self.point(along))
            .collect()
    }

    /// The places of its corners strictly between `from` and `to`, each once.
    pub(super) fn corners(&self, from: f64, to: f64) -> Vec<f64> {
        let mut corners: Vec<f64> = Vec::new();
        for (corner, _) in self.turns() {
            let new = corners.last().is_none_or(|last| corner - last > NO_LENGTH);
            if new && corner - from > NO_LENGTH && to - corner > NO_LENGTH {
                corners.push(corner);
            }
        }
        corners
    }

    /// Its turns: the place and the tangent of half the angle of each, positive to the left.
    pub(super) fn turns(&self) -> impl Iterator<Item = (f64, f64)> + '_ {
        let turns = self.line.turns.iter().copied();
        self.line.places.iter().copied().skip(1).zip(turns)
    }

    /// Its straight pieces: the point, the direction and the place each begins at.
    pub(super) fn pieces(&self) -> impl Iterator<Item = (Point, Point, f64)> + '_ {
        let ends = self.line.points.iter().zip(&self.line.directions);
        ends.zip(&self.line.places)
            .map(|((&point, &direction), &place)| (point, direction, place))
    }

    /// The height at the place `along` of a line that has the height `heights` at each riser and
    /// rises evenly between two of them.
    pub(super) fn height(&self, along: f64, heights: impl Fn(usize) -> f64) -> f64 {
        let step = self
            .crossings
            .iter()
            .skip(1)
            .take(self.steps() - 1)
            .take_while(|&&riser| riser <= along)
            .count();
        let share = (along - self.crossings[step]) / self.going(step);
        heights(step) + (heights(step + 1) - heights(step)) * share
    }
}

impl Bent {
    fn new(points: Vec<Point>, directions: Vec<Point>, turns: Vec<f64>) -> Self {
        let mut places = vec![0.0];
        for (ends, &direction) in points.windows(2).zip(&directions) {
            let length = dot(sub(ends[1], ends[0]), direction).max(0.0);
            places.push(places[places.len() - 1] + length);
        }
        Self {
            points,
            directions,
            turns,
            places,
            round: None,
        }
    }

    /// The line `offset` to its left, its corners on the mitres of the turns.
    fn beside(&self, offset: f64) -> Self {
        if let Some(round) = &self.round {
            let share = round.share(offset);
            let points = self.points.iter().map(|&point| round.beside(point, share));
            return Self {
                points: points.collect(),
                places: self.places.iter().map(|place| place * share).collect(),
                ..self.clone()
            };
        }
        let last = self.directions.len() - 1;
        let points = self
            .points
            .iter()
            .enumerate()
            .map(|(index, &point)| {
                let before = self.directions[index.saturating_sub(1).min(last)];
                let turn = index
                    .checked_sub(1)
                    .and_then(|turn| self.turns.get(turn))
                    .copied()
                    .unwrap_or(0.0);
                let aside = sub(left_of(before), scale(before, turn));
                add(point, scale(aside, offset))
            })
            .collect();
        Self::new(points, self.directions.clone(), self.turns.clone())
    }

    /// The piece the place `along` lies on, the first or last one beyond its ends.
    fn piece(&self, along: f64) -> usize {
        self.places[1..self.directions.len()]
            .iter()
            .take_while(|&&place| place <= along)
            .count()
    }

    fn at(&self, along: f64) -> Point {
        let piece = self.piece(along);
        let rest = along - self.places[piece];
        add(self.points[piece], scale(self.directions[piece], rest))
    }

    /// The place on the piece `piece` beside `point`.
    fn place_beside(&self, piece: usize, point: Point) -> f64 {
        self.places[piece] + dot(sub(point, self.points[piece]), self.directions[piece])
    }
}

impl RiserLine {
    /// Where it crosses `line`, which lies `offset` to the left of the Walking Line: the first
    /// time from there. `None` where it does not.
    fn crossing(&self, line: &Bent, offset: f64) -> Option<f64> {
        let [first, last] = self.pieces;
        let Some(fan) = &self.fan else {
            return Some(line.place_beside(first, self.point));
        };
        // The places it can cross, each with how far away to the left.
        let mut found: Vec<(f64, f64)> = Vec::new();
        for piece in first..=last {
            let (from, direction) = (line.points[piece], line.directions[piece]);
            let sine = cross(direction, self.across);
            if sine.abs() <= NEAR {
                continue;
            }
            let to_riser = sub(self.point, from);
            let along = cross(to_riser, self.across) / sine;
            let length = line.places[piece + 1] - line.places[piece];
            if along >= -NEAR && along <= length + NEAR {
                let away = cross(to_riser, direction) / sine;
                found.push((line.places[piece] + along.clamp(0.0, length), away));
            }
        }
        for corner in first + 1..=last {
            let to_corner = sub(line.points[corner], self.point);
            if cross(self.across, to_corner).abs() <= NEAR {
                found.push((line.places[corner], dot(to_corner, self.across)));
            }
        }
        found.retain(|&(_, away)| away * offset.signum() >= -NEAR);
        let nearest = found.iter().map(|(_, away)| away.abs()).reduce(f64::min)?;
        // Two flights side by side share their inner side: of two places at the same point the
        // one where the fan divides the line.
        let [begin, end] = [
            line.place_beside(first, fan.ends[0]),
            line.place_beside(last, fan.ends[1]),
        ];
        let expected = begin + (end - begin) * fan.share;
        found
            .into_iter()
            .filter(|(_, away)| away.abs() <= nearest + NEAR)
            .map(|(place, _)| place)
            .min_by(|a, b| (a - expected).abs().total_cmp(&(b - expected).abs()))
    }
}

/// How far the stair reaches from the Walking Line to the inner side of the turn `turn`.
fn inner_distance([left, right]: [f64; 2], turn: f64) -> f64 {
    if turn > 0.0 { left } else { right }
}

/// The fans of winders of a flight along `line` with the going `going`. An error names the piece
/// that is too short and the length it needs.
fn fans(line: &Bent, edges: [f64; 2], going: f64) -> Result<Vec<Fan>, (usize, f64)> {
    let share = LEAST_NARROW_GOING / (going - LEAST_NARROW_GOING);
    let half = (edges[0] + edges[1]) / 2.0;
    let mut fans: Vec<Fan> = Vec::new();
    for (index, &turn) in line.turns.iter().enumerate() {
        let inner = inner_distance(edges, turn);
        // From the inner corner to the end of the fan.
        let mut fan = Fan {
            turns: [index; 2],
            inner: (inner * share).max(half - 2.0 * inner) * turn.abs(),
            reach: [0.0; 2],
        };
        let setback =
            |turn: usize| inner_distance(edges, line.turns[turn]) * line.turns[turn].abs();
        while let Some(before) = fans.last() {
            let [from, to] = [before.turns[1], fan.turns[0]];
            let length = line.places[to + 1] - line.places[from + 1];
            let needed = before.inner + setback(from) + setback(to) + fan.inner;
            if length >= needed - TOLERANCE {
                break;
            }
            if line.turns[from] * line.turns[to] < 0.0 {
                return Err((from + 1, needed));
            }
            let between = length - setback(from) - setback(to);
            fan.inner += before.inner - between / 2.0;
            fan.turns[0] = before.turns[0];
            fans.pop();
        }
        fan.reach = fan.turns.map(|turn| fan.inner + setback(turn));
        fans.push(fan);
    }
    let last = line.directions.len() - 1;
    let ends = [
        (0, fans.first().map_or(0.0, |fan| fan.reach[0])),
        (last, fans.last().map_or(0.0, |fan| fan.reach[1])),
    ];
    for (piece, needed) in ends {
        let length = dot(
            sub(line.points[piece + 1], line.points[piece]),
            line.directions[piece],
        );
        if length < needed - TOLERANCE {
            return Err((piece, needed));
        }
    }
    Ok(fans)
}

/// The riser at the place `along` of the Walking Line `line`.
fn riser_line(line: &Bent, edges: [f64; 2], fans: &[Fan], along: f64) -> RiserLine {
    let point = line.at(along);
    for fan in fans {
        let [first, last] = fan.turns;
        let [begin, end] = [
            line.places[first + 1] - fan.reach[0],
            line.places[last + 1] + fan.reach[1],
        ];
        if along <= begin + NEAR || along >= end - NEAR {
            continue;
        }
        let pieces = [first, last + 1];
        let share = (along - begin) / (end - begin);
        let ends = [begin, end].map(|place| line.at(place));
        // Through the inner side; where that is the Walking Line itself, through the outer one.
        let turn = line.turns[first];
        let inner = inner_distance(edges, turn);
        let offset = if inner > NEAR {
            inner * turn.signum()
        } else {
            -(edges[0] + edges[1]) * turn.signum()
        };
        let side = line.beside(offset);
        let [from, to] = [
            side.place_beside(pieces[0], ends[0]),
            side.place_beside(pieces[1], ends[1]),
        ];
        let through = side.at(from + (to - from) * share);
        let across = scale(
            sub(through, point),
            offset.signum() / distance(through, point),
        );
        return RiserLine {
            point,
            across,
            pieces,
            fan: Some(InFan { ends, share }),
        };
    }
    let piece = line.piece(along);
    RiserLine {
        point,
        across: left_of(line.directions[piece]),
        pieces: [piece; 2],
        fan: None,
    }
}

fn vertices(ring: &[Point]) -> Vec<Vertex> {
    ring.iter()
        .map(|&point| Vertex { point, bulge: 0.0 })
        .collect()
}

/// The direction to the left of `direction`.
pub(super) fn left_of([x, y]: Point) -> Point {
    [-y, x]
}
