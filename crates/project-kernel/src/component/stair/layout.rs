//! Aufteilung der Lauflinie (#603): the one place that splits the Walking Line of a stair into
//! runs (Läufe), landings (Podeste) and steps (Stufen), from which validation, Kennwerte,
//! quantities, bodies, plan and AI all read. Nothing of it is stored.
//!
//! **Heights.** The stair rises from `base` to `top` in risers of the same height. The last
//! riser leads onto the upper floor, so a stair of `n` risers and `k` landings has `n - 1 - k`
//! treads: every landing stands where a tread would.
//!
//! **Landings.** Where the Walking Line turns, a landing takes the corner. It reaches so far
//! back along both pieces that it is as long as [`StairShape::landing_length`] along its outer
//! edge, at least as far as its inner corner. The length of the landings is no length of a run.
//!
//! **Treads.** Every tread has the same going. The treads go one by one to the run with the most
//! room for one more, and the going is the largest that fits all runs; the first run begins at
//! the Antritt, the last one ends at the Austritt, and what a run has left over lengthens the
//! landing beside it. A run between two landings has at least two treads (three risers, DIN
//! 18065); where there is no room for them, both landings are one, e.g. the half landing of a
//! U-shaped stair.
//!
//! With a going of its own ([`StairShape::going`]) the last run ends where its treads end, before
//! or after the drawn end of the Walking Line.
//!
//! **Winders.** With [`StairForm::Winder`] the turns get winders instead of landings (#611): the
//! whole stair is one flight of `n - 1` treads round its turns (`flight.rs`), and the length of a
//! run is that of the Walking Line. Without a turn it is the same straight run as any other.
//!
//! **Spiral.** With [`StairForm::Spiral`] the Walking Line has two points, the Antritt and the
//! centre; the stair is one flight round its column (`spiral.rs`).

use std::fmt;

use super::flight::{LEAST_NARROW_GOING, StairFlight};
use super::spiral::{Round, StairSpiral, of_form};
use crate::numerical_interpretation::round_coordinate;
use crate::plane::{Point, TOLERANCE, add, cross, distance, dot, scale, sub};

/// More risers than any stair has: beyond it the values are a mistake, e.g. a riser of 1 mm.
const MAX_RISERS: u32 = 500;

/// Up to this sine of the angle between them two pieces of the Walking Line are one, so that a
/// point on a straight line, also one rounded after a rotation, makes no landing.
const STRAIGHT: f64 = 1e-6;

/// Treads a run between two landings has at least.
const MIDDLE_TREADS: u32 = 2;

/// The form of a stair (`parameters.form`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StairForm {
    /// Straight runs with a landing at every turn of the Walking Line.
    Landing,
    /// Winders (gewendelte Stufen) at every turn of the Walking Line.
    Winder,
    /// A spiral stair (Spindeltreppe) round a column.
    Spiral(StairSpiral),
}

impl StairForm {
    /// The value of `parameters.form`.
    pub const fn record_text(self) -> &'static str {
        match self {
            Self::Landing => "landing",
            Self::Winder => "winder",
            Self::Spiral(_) => "spiral",
        }
    }
}

/// Where the Walking Line lies in its run, seen upwards (`parameters.walkingLineSide`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WalkingLineSide {
    /// In the middle of the run.
    Center,
    /// It is the left edge; the stair lies on its right.
    Left,
    /// It is the right edge; the stair lies on its left.
    Right,
}

impl WalkingLineSide {
    /// The value of `parameters.walkingLineSide`.
    pub const fn record_text(self) -> &'static str {
        match self {
            Self::Center => "center",
            Self::Left => "left",
            Self::Right => "right",
        }
    }

    /// How far a stair of `width` reaches to the left and to the right of its Walking Line.
    pub(super) fn edge_distances(self, width: f64) -> [f64; 2] {
        match self {
            Self::Center => [width / 2.0; 2],
            Self::Left => [0.0, width],
            Self::Right => [width, 0.0],
        }
    }
}

/// What the number of risers follows from (`parameters.riserMode`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StairRise {
    /// Zielsteigung: the least number of risers none of which is higher than this (metres).
    TargetRiser(f64),
    /// Schrittmaßregel: the number of risers with which two risers and one going come closest to
    /// this length (metres).
    StepRule(f64),
}

/// What decides the layout of a stair, lengths in metres.
#[derive(Debug, Clone, PartialEq)]
pub struct StairShape {
    pub form: StairForm,
    /// The Walking Line in plan from the Antritt up to the Austritt; of a spiral stair the
    /// Antritt and the centre.
    pub walking_line: Vec<Point>,
    pub walking_line_side: WalkingLineSide,
    /// The width of the runs and landings.
    pub width: f64,
    /// The heights above the project zero at which the stair begins and ends.
    pub base: f64,
    pub top: f64,
    /// The length of a landing along its outer edge; without one the width, or as much more as
    /// a sharp turn needs.
    pub landing_length: Option<f64>,
    pub rise: StairRise,
    /// The number of risers instead of the one [`StairShape::rise`] gives.
    pub riser_count: Option<u32>,
    /// The going instead of the one the length of the runs gives.
    pub going: Option<f64>,
}

/// Why a [`StairShape`] has no layout; as text the end of a message after the stair.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StairLayoutError {
    /// Fewer than two points, or a coordinate that is not finite.
    WalkingLine,
    /// The point with this number (from 1) lies on the one before.
    SamePoint(usize),
    /// The Walking Line runs back on itself at the point with this number.
    Reversal(usize),
    /// The top does not lie above the base: the total height in metres.
    Height(f64),
    /// A width, a riser, a step rule or a going that is not greater than zero.
    NotPositive(&'static str),
    /// The landings are shorter than the sharpest turn needs, in metres.
    LandingTooShort(f64),
    /// The piece of the Walking Line that begins at the point with this number has no room for
    /// the landings at its ends.
    PieceTooShort(usize),
    /// Fewer risers than the stair needs with its landings.
    TooFewRisers(u32),
    /// More risers than [`MAX_RISERS`].
    TooManyRisers,
    /// The going leaves no riser in the step rule.
    GoingBeyondStepRule,
    /// The landings leave no length for a tread.
    NoRoomForTreads,
    /// The going, which is no more than winders keep along the inner side of the stair.
    WinderGoing(f64),
    /// The piece of the Walking Line that begins at the point `point` has no room for the winders
    /// at its ends, which need `needed` metres.
    WinderRoom { point: usize, needed: f64 },
    /// The Walking Line winds back beside itself: a winder has no room.
    WindersCross,
    /// The Walking Line of a spiral stair has this many points instead of two.
    SpiralPoints(usize),
    /// The Walking Line of a spiral stair is shorter than its width and its column need, in
    /// metres.
    SpiralRadius(f64),
    /// A step of a spiral stair takes half a turn or more: the risers it needs at least.
    SpiralSteps(u32),
    /// The going of its own of a spiral stair takes half a turn or more, this many metres.
    SpiralGoing(f64),
    /// A spiral stair turns by less than its steps need, in degrees.
    SpiralAngle(f64),
}

impl fmt::Display for StairLayoutError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WalkingLine => write!(
                formatter,
                "placement.walkingLine must have at least two points [x, y]"
            ),
            Self::SamePoint(number) => write!(
                formatter,
                "placement.walkingLine point {number} must not lie on the point before it"
            ),
            Self::Reversal(number) => write!(
                formatter,
                "placement.walkingLine must not run back on itself at point {number}"
            ),
            Self::Height(height) => write!(
                formatter,
                "must end above its beginning, but its total height is {height} m"
            ),
            Self::NotPositive(what) => write!(formatter, "{what} must be greater than zero"),
            Self::LandingTooShort(needed) => write!(
                formatter,
                "parameters.landing.length must be at least {needed} m for the turns of its Walking Line"
            ),
            Self::PieceTooShort(number) => write!(
                formatter,
                "placement.walkingLine is too short after point {number} for the landings of its width"
            ),
            Self::TooFewRisers(needed) => write!(
                formatter,
                "parameters.riserCountOverride must be at least {needed} with its landings"
            ),
            Self::TooManyRisers => write!(formatter, "must have at most {MAX_RISERS} risers"),
            Self::GoingBeyondStepRule => write!(
                formatter,
                "parameters.goingOverride must be less than parameters.stepRule, which is two risers and one going"
            ),
            Self::NoRoomForTreads => write!(
                formatter,
                "placement.walkingLine has no length left for a tread beside its landings"
            ),
            Self::WinderGoing(going) => write!(
                formatter,
                "must have a going of more than {LEAST_NARROW_GOING} m, which its winders keep on their narrow side, but has {going} m"
            ),
            Self::WinderRoom { point, needed } => write!(
                formatter,
                "placement.walkingLine must be at least {needed} m long after point {point} for the winders at its turns"
            ),
            Self::WindersCross => write!(
                formatter,
                "placement.walkingLine turns so sharply that its winders have no room"
            ),
            Self::SpiralPoints(points) => write!(
                formatter,
                "placement.walkingLine of a spiral stair must have exactly two points, the Antritt and the centre, but has {points}: remove its turns first"
            ),
            Self::SpiralRadius(needed) => write!(
                formatter,
                "placement.walkingLine must be at least {needed} m long from the Antritt to the centre, for the width of the spiral stair and its column"
            ),
            Self::SpiralSteps(needed) => write!(
                formatter,
                "must have at least {needed} risers to turn that far: every step of a spiral stair takes less than half a turn"
            ),
            Self::SpiralGoing(limit) => write!(
                formatter,
                "parameters.goingOverride must be less than half a turn of the spiral stair, {limit} m"
            ),
            Self::SpiralAngle(needed) => write!(
                formatter,
                "must turn by at least {needed} degrees, so that its steps have a going at the column"
            ),
        }
    }
}

/// A stair split into runs, landings and steps; see the documentation of the module.
#[derive(Debug, Clone, PartialEq)]
pub struct StairLayout {
    base: f64,
    top: f64,
    riser_count: u32,
    going: f64,
    edge_distances: [f64; 2],
    runs: Vec<StairRun>,
    landings: Vec<StairLanding>,
    flight: Option<StairFlight>,
}

/// A straight run (Lauf): its risers one going apart, a step between each two.
#[derive(Debug, Clone, PartialEq)]
pub struct StairRun {
    first_riser: u32,
    risers: u32,
    start: Point,
    end: Point,
    direction: Point,
    steps: Vec<StairStep>,
}

/// A step (Stufe) of a run: its tread without the nosing.
#[derive(Debug, Clone, PartialEq)]
pub struct StairStep {
    number: u32,
    elevation: f64,
    outline: [Point; 4],
}

/// A landing (Podest) at one or more turns of the Walking Line.
#[derive(Debug, Clone, PartialEq)]
pub struct StairLanding {
    number: u32,
    elevation: f64,
    path: Vec<Point>,
    /// The direction of each piece of the path, of length 1, also of one without a length.
    directions: Vec<Point>,
    outline: Vec<Point>,
    sides: [Vec<Point>; 2],
}

impl StairLayout {
    /// Splits the stair `shape`; an error where it cannot be built.
    pub fn of(shape: &StairShape) -> Result<Self, StairLayoutError> {
        let line = Line::of(shape)?;
        let height = round_coordinate(shape.top - shape.base);
        if height.is_nan() || height <= 0.0 {
            return Err(StairLayoutError::Height(height));
        }
        let (riser_count, arrangement) = riser_count(&line, shape, height)?;
        line.lay_out(shape, riser_count, &arrangement)
    }

    /// The height above the project zero of the floor the stair begins on.
    pub fn base(&self) -> f64 {
        self.base
    }

    /// The height above the project zero of the floor the last riser leads onto.
    pub fn top(&self) -> f64 {
        self.top
    }

    /// The total height (Gesamthöhe), from [`Self::base`] to [`Self::top`].
    pub fn height(&self) -> f64 {
        round_coordinate(self.top - self.base)
    }

    /// The number of risers (Steigungen), the one onto the upper floor among them.
    pub fn riser_count(&self) -> u32 {
        self.riser_count
    }

    /// The height of each riser (Steigungshöhe), rounded to 1e-9 m.
    pub fn riser_height(&self) -> f64 {
        round_coordinate((self.top - self.base) / f64::from(self.riser_count))
    }

    /// The going (Auftritt) of each tread: from riser to riser, without the nosing.
    pub fn going(&self) -> f64 {
        round_coordinate(self.going)
    }

    /// The length of all runs together (Lauflänge), without the landings; of a wound flight that
    /// along its Walking Line.
    pub fn run_length(&self) -> f64 {
        let treads = self.riser_count as usize - 1 - self.landings.len();
        round_coordinate(self.going * treads as f64)
    }

    /// How far the stair reaches to the left and to the right of its Walking Line, seen upwards.
    pub fn edge_distances(&self) -> [f64; 2] {
        self.edge_distances
    }

    /// The runs from the bottom to the top, one more than [`Self::landings`]: landing `i` lies
    /// between run `i` and run `i + 1`. None for a wound stair, which has a [`Self::flight`].
    pub fn runs(&self) -> &[StairRun] {
        &self.runs
    }

    /// The landings from the bottom to the top.
    pub fn landings(&self) -> &[StairLanding] {
        &self.landings
    }

    /// The one flight of a stair with winders or of a spiral stair, instead of runs and
    /// landings.
    pub fn flight(&self) -> Option<&StairFlight> {
        self.flight.as_ref()
    }

    /// The steps of all runs from the bottom to the top; those of a wound stair has its
    /// [`Self::flight`].
    pub fn steps(&self) -> impl Iterator<Item = &StairStep> {
        self.runs.iter().flat_map(|run| &run.steps)
    }

    /// The Walking Line as it is built: from the first riser over the turns to the last one,
    /// which with a going of its own is not the drawn end.
    pub fn walking_line(&self) -> Vec<Point> {
        if let Some(flight) = &self.flight {
            return flight.walking_line();
        }
        let first = self.runs.first().map(|run| run.start);
        let turns = self.landings.iter().flat_map(|landing| {
            let turns = landing.path.len().saturating_sub(2);
            landing.path.iter().skip(1).take(turns).copied()
        });
        let last = self.runs.last().map(|run| run.end);
        first.into_iter().chain(turns).chain(last).collect()
    }
}

impl StairRun {
    /// The number of its first riser, counted from 1 at the Antritt.
    pub fn first_riser(&self) -> u32 {
        self.first_riser
    }

    /// The number of its risers, one more than its steps: the last one leads onto the landing
    /// after it or onto the upper floor.
    pub fn risers(&self) -> u32 {
        self.risers
    }

    /// The point of the Walking Line at its first riser.
    pub fn start(&self) -> Point {
        self.start
    }

    /// The point of the Walking Line at its last riser; [`Self::start`] for a run of one riser.
    pub fn end(&self) -> Point {
        self.end
    }

    /// The direction upwards in plan, of length 1.
    pub fn direction(&self) -> Point {
        self.direction
    }

    /// Its length in plan, from its first to its last riser.
    pub fn length(&self) -> f64 {
        round_coordinate(distance(self.start, self.end))
    }

    pub fn steps(&self) -> &[StairStep] {
        &self.steps
    }

    /// Its outline in plan without the nosing, counterclockwise from the right end of its first
    /// riser; `None` for a run of one riser, which has no steps.
    pub fn outline(&self) -> Option<[Point; 4]> {
        let [right, _, _, left] = *self.steps.first()?.outline();
        let [_, far_right, far_left, _] = *self.steps.last()?.outline();
        Some([right, far_right, far_left, left])
    }
}

impl StairStep {
    /// The number of the riser that leads onto it, counted from 1 at the Antritt: the number of
    /// the step in plan.
    pub fn number(&self) -> u32 {
        self.number
    }

    /// The height of the top of its tread above the project zero.
    pub fn elevation(&self) -> f64 {
        self.elevation
    }

    /// Its tread in plan, counter-clockwise: the lower right corner seen upwards, the upper
    /// right, the upper left, the lower left. The first and the last lie on its riser.
    pub fn outline(&self) -> &[Point; 4] {
        &self.outline
    }
}

impl StairLanding {
    /// The number of the riser that leads onto it, like [`StairStep::number`].
    pub fn number(&self) -> u32 {
        self.number
    }

    /// The height of its top above the project zero.
    pub fn elevation(&self) -> f64 {
        self.elevation
    }

    /// The Walking Line on it: where it begins, its turns, where it ends.
    pub fn path(&self) -> &[Point] {
        &self.path
    }

    /// Its outline in plan, a ring counter-clockwise without doubled corners.
    pub fn outline(&self) -> &[Point] {
        &self.outline
    }

    /// Its right and its left side, seen upwards, each with one point beside every point of
    /// [`Self::path`]; at the inner corner of a turn they can be the same.
    pub fn sides(&self) -> &[Vec<Point>; 2] {
        &self.sides
    }

    /// The line `offset` to the left of [`Self::path`], with as many points: from the line of
    /// the last riser before it round the turns to that of the first one after it. Within the
    /// width of the stair a piece may have no length, but never runs back.
    pub fn beside(&self, offset: f64) -> Vec<Point> {
        let last = self.directions.len() - 1;
        self.path
            .iter()
            .enumerate()
            .map(|(index, &point)| {
                let before = self.directions[index.saturating_sub(1)];
                let after = self.directions[index.min(last)];
                // The tangent of half the angle of the turn, as in `Line`.
                let turn = cross(before, after) / (1.0 + dot(before, after));
                let left = [-before[1], before[0]];
                let aside = sub(left, scale(before, turn));
                add(point, scale(aside, offset)).map(round_coordinate)
            })
            .collect()
    }

    /// The part of its outline up to `left` and `right` of the Walking Line, a ring like
    /// [`Self::outline`].
    pub fn outline_between(&self, [left, right]: [f64; 2]) -> Vec<Point> {
        ring(
            self.beside(-right)
                .into_iter()
                .chain(self.beside(left).into_iter().rev()),
        )
    }
}

/// The Walking Line of a stair as its straight pieces and the turns between them.
pub(super) struct Line {
    pub points: Vec<Point>,
    /// The number each point has as drawn, from 1.
    pub numbers: Vec<usize>,
    pub directions: Vec<Point>,
    pub lengths: Vec<f64>,
    /// The tangent of half the angle of each turn, positive to the left.
    pub turns: Vec<f64>,
    /// How far each landing reaches back from its turn along both pieces.
    pub setbacks: Vec<f64>,
    pub edge_distances: [f64; 2],
    /// Whether the stair is one flight, its turns with winders instead of landings.
    pub wound: bool,
    /// The circle of a spiral stair, whose arc is the one piece of the line.
    pub round: Option<Round>,
}

/// How the treads of a stair with a certain number of risers lie.
struct Arrangement {
    /// The first and the last turn of each landing.
    landings: Vec<[usize; 2]>,
    /// The treads of each run.
    treads: Vec<u32>,
    going: f64,
}

/// The number of risers of the stair `shape` on `line`, `height` high, and how its treads lie.
fn riser_count(
    line: &Line,
    shape: &StairShape,
    height: f64,
) -> Result<(u32, Arrangement), StairLayoutError> {
    let positive = |value: f64, what: &'static str| {
        (value > 0.0 && value.is_finite())
            .then_some(value)
            .ok_or(StairLayoutError::NotPositive(what))
    };
    let going = shape
        .going
        .map(|going| positive(going, "parameters.goingOverride"))
        .transpose()?;
    if let Some(count) = shape.riser_count {
        if count > MAX_RISERS {
            return Err(StairLayoutError::TooManyRisers);
        }
        return Ok((count, line.arrange(count, going)?));
    }
    // At least `count` risers, more only where the landings need them.
    let at_least = |count: f64| {
        if count > f64::from(MAX_RISERS) {
            return Err(StairLayoutError::TooManyRisers);
        }
        let count = (count as u32).max(2);
        match line.arrange(count, going) {
            Err(StairLayoutError::TooFewRisers(needed)) => {
                Ok((needed, line.arrange(needed, going)?))
            }
            arrangement => Ok((count, arrangement?)),
        }
    };
    let rule = match shape.rise {
        StairRise::TargetRiser(target) => {
            let target = positive(target, "parameters.targetRiser")?;
            return at_least((height / target - TOLERANCE).ceil());
        }
        StairRise::StepRule(rule) => positive(rule, "parameters.stepRule")?,
    };
    if let Some(going) = going {
        let riser = (rule - going) / 2.0;
        if riser <= TOLERANCE {
            return Err(StairLayoutError::GoingBeyondStepRule);
        }
        return at_least((height / riser).round());
    }
    // Two risers and one going get shorter with every riser; those of the last longer and the
    // first shorter one than the rule are the closest. Of two alike the flatter stair.
    let first = (2.0 * height / rule).floor() + 1.0;
    if first > f64::from(MAX_RISERS) {
        return Err(StairLayoutError::TooManyRisers);
    }
    let mut closest: Option<(f64, u32, Arrangement)> = None;
    for count in (first as u32).max(2)..=MAX_RISERS {
        let arrangement = match line.arrange(count, None) {
            Err(StairLayoutError::TooFewRisers(_)) => continue,
            arrangement => arrangement?,
        };
        let step = 2.0 * height / f64::from(count) + arrangement.going;
        let difference = (step - rule).abs();
        if closest
            .as_ref()
            .is_none_or(|(least, ..)| difference <= least + TOLERANCE)
        {
            closest = Some((difference, count, arrangement));
        }
        if step <= rule {
            break;
        }
    }
    closest
        .map(|(_, count, arrangement)| (count, arrangement))
        .ok_or(StairLayoutError::TooManyRisers)
}

impl Line {
    fn of(shape: &StairShape) -> Result<Self, StairLayoutError> {
        let drawn = &shape.walking_line;
        if drawn.len() < 2 || drawn.iter().flatten().any(|number| !number.is_finite()) {
            return Err(StairLayoutError::WalkingLine);
        }
        if !(shape.width > 0.0 && shape.width.is_finite()) {
            return Err(StairLayoutError::NotPositive("parameters.width"));
        }
        if shape
            .landing_length
            .is_some_and(|length| !(length > 0.0 && length.is_finite()))
        {
            return Err(StairLayoutError::NotPositive("parameters.landing.length"));
        }
        if let Some(spiral) = of_form(shape.form) {
            return Round::line(shape, spiral);
        }
        let mut points = vec![drawn[0]];
        let mut numbers = vec![1];
        let mut directions = Vec::<Point>::new();
        let mut turns = Vec::new();
        for (index, &point) in drawn.iter().enumerate().skip(1) {
            let from = drawn[index - 1];
            let length = distance(from, point);
            if length <= TOLERANCE {
                return Err(StairLayoutError::SamePoint(index + 1));
            }
            let direction = scale(sub(point, from), 1.0 / length);
            if let Some(&before) = directions.last() {
                let (sine, cosine) = (cross(before, direction), dot(before, direction));
                if sine.abs() <= STRAIGHT {
                    if cosine < 0.0 {
                        return Err(StairLayoutError::Reversal(index));
                    }
                    // The piece goes on: its end moves here.
                    let last = points.len() - 1;
                    points[last] = point;
                    numbers[last] = index + 1;
                    let start = points[last - 1];
                    let whole = sub(point, start);
                    *directions.last_mut().expect("a piece goes on") =
                        scale(whole, 1.0 / distance(point, start));
                    continue;
                }
                turns.push(sine / (1.0 + cosine));
            }
            directions.push(direction);
            points.push(point);
            numbers.push(index + 1);
        }
        let wound = shape.form == StairForm::Winder && !turns.is_empty();
        let edge_distances = shape.walking_line_side.edge_distances(shape.width);
        let sharpest = turns
            .iter()
            .fold(0.0, |most: f64, turn: &f64| most.max(turn.abs()));
        let needed = shape.width * sharpest;
        if !wound
            && shape
                .landing_length
                .is_some_and(|length| length < needed - TOLERANCE)
        {
            return Err(StairLayoutError::LandingTooShort(
                (needed * 1_000.0).ceil() / 1_000.0,
            ));
        }
        let [left, right] = edge_distances;
        let setbacks = turns
            .iter()
            .map(|turn| {
                let inner = (left * turn).max(-right * turn);
                let outer = (right * turn).max(-left * turn);
                (shape.landing_length.unwrap_or(shape.width) - outer).max(inner)
            })
            .collect();
        let line = Self {
            lengths: points
                .windows(2)
                .map(|ends| distance(ends[0], ends[1]))
                .collect(),
            points,
            numbers,
            directions,
            turns,
            setbacks,
            edge_distances,
            wound,
            round: None,
        };
        // Between two turns both edges of the stair run on in the direction of the piece.
        for (index, pair) in line.turns.windows(2).enumerate() {
            let turned = pair[0] + pair[1];
            let length = line.lengths[index + 1];
            if length - left * turned < -TOLERANCE || length + right * turned < -TOLERANCE {
                return Err(if wound {
                    line.winder_room(index + 1, (left * turned).max(-right * turned))
                } else {
                    line.piece_too_short(index + 1)
                });
            }
        }
        if wound {
            // What the winders need stands in `flight.rs`.
            return Ok(line);
        }
        for end in [0, line.lengths.len() - 1] {
            let beside = if end == 0 {
                line.setbacks.first()
            } else {
                line.setbacks.last()
            };
            if line.lengths[end] - beside.copied().unwrap_or(0.0) < -TOLERANCE {
                return Err(line.piece_too_short(end));
            }
        }
        Ok(line)
    }

    /// The piece `piece` is too short; named by the number of its first point as drawn.
    fn piece_too_short(&self, piece: usize) -> StairLayoutError {
        StairLayoutError::PieceTooShort(self.numbers[piece])
    }

    /// The piece `piece` is shorter than the `needed` metres of the winders at its ends.
    pub fn winder_room(&self, piece: usize, needed: f64) -> StairLayoutError {
        StairLayoutError::WinderRoom {
            point: self.numbers[piece],
            needed: (needed * 1_000.0).ceil() / 1_000.0,
        }
    }

    /// The piece the run `run` lies on, and how far from its beginning and its end the landings
    /// `landings` leave room for it.
    fn room(&self, landings: &[[usize; 2]], run: usize) -> (usize, f64, f64) {
        let before = run.checked_sub(1).map(|landing| landings[landing][1]);
        let after = landings.get(run).map(|landing| landing[0]);
        let setback = |turn: Option<usize>| turn.map_or(0.0, |turn| self.setbacks[turn]);
        (
            before.map_or(0, |turn| turn + 1),
            setback(before),
            setback(after),
        )
    }

    /// How the treads of `risers` risers lie, with the going `going` or the largest that fits.
    fn arrange(&self, risers: u32, going: Option<f64>) -> Result<Arrangement, StairLayoutError> {
        if self.wound {
            let treads = risers.checked_sub(1).filter(|&treads| treads > 0);
            let treads = treads.ok_or(StairLayoutError::TooFewRisers(2))?;
            let given = going;
            let going =
                given.unwrap_or_else(|| self.lengths.iter().sum::<f64>() / f64::from(treads));
            if let Some(round) = &self.round {
                round.check(self.edge_distances, treads, going, given.is_some())?;
            }
            return Ok(Arrangement {
                landings: Vec::new(),
                treads: vec![treads],
                going,
            });
        }
        let mut landings: Vec<[usize; 2]> = (0..self.turns.len()).map(|turn| [turn; 2]).collect();
        loop {
            let rooms: Vec<f64> = (0..=landings.len())
                .map(|run| {
                    let (piece, before, after) = self.room(&landings, run);
                    (self.lengths[piece] - before - after).max(0.0)
                })
                .collect();
            let needed = landings.len() as u32 + 2;
            // Of the runs between two landings that `holds` the one with the least room.
            let shortest = |holds: &dyn Fn(usize) -> bool| {
                (1..landings.len())
                    .filter(|&run| holds(run))
                    .min_by(|&a, &b| rooms[a].total_cmp(&rooms[b]))
            };
            let one_landing = if risers < needed {
                Some(shortest(&|_| true).ok_or(StairLayoutError::TooFewRisers(needed))?)
            } else {
                let treads = distribute(risers - 1 - landings.len() as u32, &rooms, going);
                match shortest(&|run| treads[run] < MIDDLE_TREADS) {
                    Some(run) => Some(run),
                    None => {
                        let going = going.unwrap_or_else(|| {
                            std::iter::zip(&rooms, &treads)
                                .filter(|(_, treads)| **treads > 0)
                                .map(|(room, &treads)| room / f64::from(treads))
                                .fold(f64::INFINITY, f64::min)
                        });
                        if going <= TOLERANCE {
                            return Err(StairLayoutError::NoRoomForTreads);
                        }
                        return Ok(Arrangement {
                            landings,
                            treads,
                            going,
                        });
                    }
                }
            };
            if let Some(run) = one_landing {
                let last = landings.remove(run)[1];
                landings[run - 1][1] = last;
            }
        }
    }

    /// The stair `shape` with `riser_count` risers, whose treads lie as `arrangement` says.
    fn lay_out(
        &self,
        shape: &StairShape,
        riser_count: u32,
        arrangement: &Arrangement,
    ) -> Result<StairLayout, StairLayoutError> {
        let Arrangement {
            landings: turns,
            treads,
            going,
        } = arrangement;
        let [left, right] = self.edge_distances;
        let elevation = |riser: u32| {
            let share = f64::from(riser) / f64::from(riser_count);
            round_coordinate(shape.base + (shape.top - shape.base) * share)
        };
        if self.wound {
            let treads = treads.iter().sum();
            let flight = match &self.round {
                Some(round) => round.flight(self.edge_distances, treads, *going, elevation)?,
                None => StairFlight::winders(self, treads, *going, elevation)?,
            };
            return Ok(StairLayout {
                base: shape.base,
                top: shape.top,
                riser_count,
                going: *going,
                edge_distances: self.edge_distances,
                runs: Vec::new(),
                landings: Vec::new(),
                flight: Some(flight),
            });
        }
        // Where each run begins and ends along its piece.
        let extents: Vec<(usize, f64, f64)> = treads
            .iter()
            .enumerate()
            .map(|(run, &treads)| {
                let (piece, before, _) = self.room(turns, run);
                let length = going * f64::from(treads);
                let ends_at_the_end = run == turns.len() && shape.going.is_none();
                let start = if ends_at_the_end {
                    self.lengths[piece] - length
                } else {
                    before
                };
                (piece, start, start + length)
            })
            .collect();
        let mut runs = Vec::new();
        let mut landings = Vec::new();
        let mut first_riser = 1;
        for (run, &(piece, start, end)) in extents.iter().enumerate() {
            let risers = treads[run] + 1;
            let steps = (0..treads[run])
                .map(|step| {
                    let along = [step, step + 1].map(|risers| start + going * f64::from(risers));
                    StairStep {
                        number: first_riser + step,
                        elevation: elevation(first_riser + step),
                        outline: [
                            self.beside(piece, along[0], -right),
                            self.beside(piece, along[1], -right),
                            self.beside(piece, along[1], left),
                            self.beside(piece, along[0], left),
                        ],
                    }
                })
                .collect();
            runs.push(StairRun {
                first_riser,
                risers,
                start: self.beside(piece, start, 0.0),
                end: self.beside(piece, end, 0.0),
                direction: self.directions[piece],
                steps,
            });
            if let (Some(&[from, to]), Some(&(next, next_start, _))) =
                (turns.get(run), extents.get(run + 1))
            {
                let number = first_riser + risers - 1;
                let edge = |offset: f64| {
                    std::iter::once(self.beside(piece, end, offset))
                        .chain((from..=to).map(move |turn| self.corner(turn, offset)))
                        .chain([self.beside(next, next_start, offset)])
                        .collect::<Vec<_>>()
                };
                landings.push(StairLanding {
                    number,
                    elevation: elevation(number),
                    path: edge(0.0),
                    directions: self.directions[from..=to + 1].to_vec(),
                    outline: ring(edge(-right).into_iter().chain(edge(left).into_iter().rev())),
                    sides: [edge(-right), edge(left)],
                });
            }
            first_riser += risers;
        }
        Ok(StairLayout {
            base: shape.base,
            top: shape.top,
            riser_count,
            going: *going,
            edge_distances: self.edge_distances,
            runs,
            landings,
            flight: None,
        })
    }

    /// The point `along` from the beginning of the piece `piece`, `offset` to its left.
    fn beside(&self, piece: usize, along: f64, offset: f64) -> Point {
        let direction = self.directions[piece];
        let left = [-direction[1], direction[0]];
        let on_line = add(self.points[piece], scale(direction, along));
        add(on_line, scale(left, offset)).map(round_coordinate)
    }

    /// Where the lines `offset` to the left of the two pieces at the turn `turn` cross.
    fn corner(&self, turn: usize, offset: f64) -> Point {
        self.beside(turn, self.lengths[turn] - offset * self.turns[turn], offset)
    }
}

/// `treads` treads on runs with `rooms`, one after the other to the run where it is deepest, of
/// two alike to the longer one, then to the lower one; with the going `going` no more on a run
/// than fit, except on the last one, which has no end.
fn distribute(treads: u32, rooms: &[f64], going: Option<f64>) -> Vec<u32> {
    let last = rooms.len() - 1;
    let mut on_runs = vec![0_u32; rooms.len()];
    for _ in 0..treads {
        let depth = |run: usize| rooms[run] / f64::from(on_runs[run] + 1);
        let fits =
            |run: usize| run == last || going.is_none_or(|going| depth(run) >= going - TOLERANCE);
        let better = |run: usize, than: usize| {
            let deeper = depth(run) - depth(than);
            deeper > TOLERANCE
                || (deeper.abs() <= TOLERANCE && rooms[run] > rooms[than] + TOLERANCE)
        };
        let deepest = (0..rooms.len())
            .filter(|&run| fits(run))
            .reduce(|best, run| if better(run, best) { run } else { best })
            .unwrap_or(last);
        on_runs[deepest] += 1;
    }
    on_runs
}

/// `points` as a ring without a corner on the one before it.
pub(super) fn ring(points: impl Iterator<Item = Point>) -> Vec<Point> {
    let mut ring = Vec::<Point>::new();
    for point in points {
        if ring
            .last()
            .is_none_or(|&last| distance(last, point) > TOLERANCE)
        {
            ring.push(point);
        }
    }
    while ring.len() > 1 && distance(ring[0], ring[ring.len() - 1]) <= TOLERANCE {
        ring.pop();
    }
    ring
}
