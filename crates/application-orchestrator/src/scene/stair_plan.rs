//! What the floor plan draws of a stair (#606), from the one layout of the Project Kernel
//! ([`StairLayout`]): its sides and risers, the break line (Bruchlinie) where it reaches the cut
//! plane, the Walking Line with its dot and its arrow, the axis of its handrail (#608) and the
//! numbers of its steps.
//!
//! The stair is a band of straight [`Piece`]s from the Antritt to the Austritt, one per run and
//! one per piece of the Walking Line on a landing. Its height grows evenly from riser to riser,
//! over a landing too, so there is one place where it reaches the cut plane; all lines before the
//! break line are solid, those beyond it dashed.
//!
//! A stair with winders or round a column (#611) has steps of different shapes instead of pieces.
//! Its lines are those the kernel gives along its flight ([`FlightEdge`]), its break line lies on
//! the step that reaches the cut plane.

use project_kernel::{FlightEdge, PlanDisplay, StairFlight, StairLayout, StairParameters};

use super::slab::arrow_head;

type Point = [f64; 2];
type Polyline = Vec<Point>;

/// Two points closer than this (metres) are one, two heights are the same.
const SAME: f64 = 1e-9;

/// How far the break line reaches along the stair before and beyond its place (metres).
const BREAK_REACH: f64 = 0.1;

/// The break line from the right side (0) to the left one (1): how far each corner lies along
/// the stair from its place, in [`BREAK_REACH`]. A slanted line with a jag in the middle.
const BREAK_CORNERS: [[f64; 2]; 6] = [
    [0.0, -1.0],
    [0.42, -0.16],
    [0.46, 1.0],
    [0.54, -1.0],
    [0.58, 0.16],
    [1.0, 1.0],
];

/// Radius of the dot at the Antritt (metres) and the corners it is drawn with.
const DOT_RADIUS: f64 = 0.05;
const DOT_CORNERS: u32 = 16;

/// The largest height of the numbers (metres): 2 mm on paper at 1:100.
const NUMBER_HEIGHT: f64 = 0.2;
/// Width of a digit and the gap to the next one, for a height of 1.
const DIGIT_WIDTH: f64 = 0.6;
const DIGIT_GAP: f64 = 0.25;

/// The digits 0 to 9, each drawn in one stroke, [`DIGIT_WIDTH`] wide and 1 high.
const DIGITS: [&[Point]; 10] = [
    &[
        [0.0, 0.2],
        [0.0, 0.8],
        [0.15, 1.0],
        [0.45, 1.0],
        [0.6, 0.8],
        [0.6, 0.2],
        [0.45, 0.0],
        [0.15, 0.0],
        [0.0, 0.2],
    ],
    &[[0.1, 0.8], [0.35, 1.0], [0.35, 0.0]],
    &[
        [0.0, 0.8],
        [0.15, 1.0],
        [0.45, 1.0],
        [0.6, 0.8],
        [0.6, 0.6],
        [0.0, 0.0],
        [0.6, 0.0],
    ],
    &[
        [0.0, 1.0],
        [0.6, 1.0],
        [0.3, 0.6],
        [0.45, 0.6],
        [0.6, 0.45],
        [0.6, 0.15],
        [0.45, 0.0],
        [0.15, 0.0],
        [0.0, 0.15],
    ],
    &[[0.45, 0.0], [0.45, 1.0], [0.0, 0.3], [0.6, 0.3]],
    &[
        [0.6, 1.0],
        [0.05, 1.0],
        [0.0, 0.55],
        [0.4, 0.6],
        [0.6, 0.45],
        [0.6, 0.15],
        [0.45, 0.0],
        [0.15, 0.0],
        [0.0, 0.1],
    ],
    &[
        [0.5, 1.0],
        [0.2, 0.8],
        [0.0, 0.4],
        [0.0, 0.15],
        [0.15, 0.0],
        [0.45, 0.0],
        [0.6, 0.15],
        [0.6, 0.4],
        [0.45, 0.55],
        [0.15, 0.55],
        [0.0, 0.4],
    ],
    &[[0.0, 1.0], [0.6, 1.0], [0.2, 0.0]],
    &[
        [0.15, 0.55],
        [0.0, 0.7],
        [0.0, 0.85],
        [0.15, 1.0],
        [0.45, 1.0],
        [0.6, 0.85],
        [0.6, 0.7],
        [0.45, 0.55],
        [0.15, 0.55],
        [0.0, 0.4],
        [0.0, 0.15],
        [0.15, 0.0],
        [0.45, 0.0],
        [0.6, 0.15],
        [0.6, 0.4],
        [0.45, 0.55],
    ],
    &[
        [0.1, 0.0],
        [0.4, 0.2],
        [0.6, 0.6],
        [0.6, 0.85],
        [0.45, 1.0],
        [0.15, 1.0],
        [0.0, 0.85],
        [0.0, 0.6],
        [0.15, 0.45],
        [0.45, 0.45],
        [0.6, 0.6],
    ],
];

/// The lines of a stair in the floor plan, each a polyline.
#[derive(Debug, Default)]
pub(super) struct StairPlan {
    /// Sides, risers and handrail up to the break line.
    pub(super) visible: Vec<Polyline>,
    /// The Walking Line up to the break line and the head of its arrow at the Austritt.
    pub(super) walking_line: Vec<Polyline>,
    /// Sides, risers, handrail and Walking Line beyond the break line.
    pub(super) hidden: Vec<Polyline>,
    /// The break line; `None` of a stair the cut plane does not cut.
    pub(super) break_line: Option<Polyline>,
    /// The dot at the Antritt, a closed polygon without its first corner again.
    pub(super) dot: Polyline,
    /// The digits of the numbers of the steps and landings, if the stair shows them.
    pub(super) numbers: Vec<Polyline>,
}

impl StairPlan {
    /// The lines of `stair` with the cut plane at the height `cut_z`, as detailed as `display`
    /// says (#589): simplified without the axis of its handrail and without its numbers.
    pub(super) fn of(stair: &StairParameters, cut_z: f64, display: PlanDisplay) -> Self {
        let layout = stair.layout();
        let detailed = display == PlanDisplay::Detailed;
        let handrails = if detailed {
            stair.handrail_axes()
        } else {
            Vec::new()
        };
        let numbers = detailed && stair.plan_numbers();
        if let Some(flight) = layout.flight() {
            return Self::of_flight(stair, flight, cut_z, handrails, numbers);
        }
        let band = Band::of(layout);
        let (Some(first), Some(last)) = (band.pieces.first(), band.pieces.last()) else {
            return Self::default();
        };
        let [left, right] = layout.edge_distances();
        // Where the Walking Line lies across the band.
        let middle = right / (left + right);
        let cut = band.cut(layout, cut_z);

        let mut plan = Self::default();
        for across in [0.0, 1.0] {
            let side = band.along(across);
            cut.split(&band, &side, &mut plan.visible, &mut plan.hidden);
        }
        for &(piece, ends) in &band.risers {
            cut.split(&band, &[(piece, ends)], &mut plan.visible, &mut plan.hidden);
        }
        for axis in handrails {
            let rail = band.along((right + axis) / (left + right));
            cut.split(&band, &rail, &mut plan.visible, &mut plan.hidden);
        }
        cut.split(
            &band,
            &band.along(middle),
            &mut plan.walking_line,
            &mut plan.hidden,
        );
        if let Some(run) = layout.runs().last() {
            let tip = last.point(1.0, middle);
            plan.walking_line.push(arrow_head(tip, run.direction()));
        }
        if let Cut::At(piece, line) = &cut {
            let piece = &band.pieces[*piece];
            plan.break_line = Some(line.iter().map(|&corner| piece.placed(corner)).collect());
        }
        plan.dot = dot_at(first.point(0.0, middle));
        if numbers {
            plan.numbers = band.numbers(layout, stair.width(), middle);
        }
        plan
    }

    /// The lines of `stair` with the wound flight `flight`, with the axes `axes` of its handrail
    /// and `numbers` or without.
    fn of_flight(
        stair: &StairParameters,
        flight: &StairFlight,
        cut_z: f64,
        axes: Vec<f64>,
        numbers: bool,
    ) -> Self {
        let layout = stair.layout();
        let [left, right] = layout.edge_distances();
        let steps = flight.steps();
        // The step on which it reaches the cut plane, and how far along it.
        let cut = if layout.top() <= cut_z + SAME {
            None
        } else {
            let below = steps
                .iter()
                .take_while(|step| step.elevation() <= cut_z + SAME)
                .count();
            Some(below.checked_sub(1).map_or((0, 0.0), |step| {
                let from = steps[step].elevation();
                let to = steps
                    .get(below)
                    .map_or(layout.top(), |step| step.elevation());
                (step, ((cut_z - from) / (to - from)).clamp(0.0, 1.0))
            }))
        };
        let is_below = layout.base() >= cut_z - SAME;
        // Where the break line crosses the line `edge` at `offset`.
        let break_at = |edge: &FlightEdge, offset: f64| match cut {
            None => edge.place(steps.len() - 1, 1.0),
            Some(_) if is_below => edge.place(0, 0.0),
            Some((step, share)) => {
                let place = edge.place(step, share)
                    + BREAK_REACH * break_reach((offset + right) / (left + right));
                place.clamp(edge.place(step, 0.0), edge.place(step, 1.0))
            }
        };

        let mut plan = Self::default();
        let split = |offset: f64, visible: &mut Vec<Polyline>, hidden: &mut Vec<Polyline>| {
            let edge = flight.edge(offset);
            let at = break_at(&edge, offset);
            let [begin, end] = [edge.place(0, 0.0), edge.place(steps.len() - 1, 1.0)];
            if at - begin > SAME {
                visible.push(edge.between(begin, at));
            }
            if end - at > SAME {
                hidden.push(edge.between(at, end));
            }
        };
        for &offset in [-right, left].iter().chain(&axes) {
            split(offset, &mut plan.visible, &mut plan.hidden);
        }
        let sides = [flight.edge(-right), flight.edge(left)];
        for riser in 0..=steps.len() {
            let line = sides.iter().map(|side| side.riser(riser)).collect();
            let is_visible = match cut {
                None => true,
                Some((step, _)) => !is_below && riser <= step,
            };
            if is_visible {
                plan.visible.push(line);
            } else {
                plan.hidden.push(line);
            }
        }
        // The column of a spiral stair stands from the base to the top.
        if let Some(column) = flight.column() {
            let first = column.outline.first().copied();
            let ring = column.outline.into_iter().chain(first).collect();
            if is_below {
                plan.hidden.push(ring);
            } else {
                plan.visible.push(ring);
            }
        }
        split(0.0, &mut plan.walking_line, &mut plan.hidden);
        let line = flight.walking_line();
        if let [antritt, .., austritt] = line[..] {
            plan.dot = dot_at(antritt);
            plan.walking_line
                .push(arrow_head(austritt, flight.end_direction()));
        }
        if cut.is_some() && !is_below {
            // With a corner at every line it crosses, so that it ends there where it is drawn.
            let mut offsets: Vec<f64> = BREAK_CORNERS
                .iter()
                .map(|[across, _]| across * (left + right) - right)
                .chain(axes)
                .chain([0.0])
                .collect();
            offsets.sort_by(f64::total_cmp);
            offsets.dedup_by(|a, b| (*a - *b).abs() <= SAME);
            let corners = offsets.into_iter().map(|offset| {
                let edge = flight.edge(offset);
                edge.point(break_at(&edge, offset))
            });
            plan.break_line = Some(corners.collect());
        }
        if numbers {
            let (across, room) = beside_walking_line(stair.width(), right / (left + right));
            let edge = flight.edge(across * (left + right) - right);
            let going = (0..steps.len())
                .map(|step| edge.going(step))
                .fold(layout.going(), f64::min);
            let longest = steps.last().map_or(1, |step| step.number());
            let height = number_height(going, room, longest);
            plan.numbers = steps
                .iter()
                .enumerate()
                .flat_map(|(index, step)| {
                    digits(step.number(), edge.point(edge.place(index, 0.5)), height)
                })
                .collect();
        }
        plan
    }
}

/// How far the break line lies at `across` from its place, in [`BREAK_REACH`].
fn break_reach(across: f64) -> f64 {
    BREAK_CORNERS
        .windows(2)
        .find(|corners| across <= corners[1][0])
        .map_or(1.0, |corners| {
            let [[from, before], [to, after]] = [corners[0], corners[1]];
            before + (after - before) * (across - from) / (to - from)
        })
}

/// The dot round the Antritt `antritt`.
fn dot_at(antritt: Point) -> Polyline {
    (0..DOT_CORNERS)
        .map(|corner| {
            let angle = std::f64::consts::TAU * f64::from(corner) / f64::from(DOT_CORNERS);
            [
                antritt[0] + DOT_RADIUS * angle.cos(),
                antritt[1] + DOT_RADIUS * angle.sin(),
            ]
        })
        .collect()
}

/// Where the numbers of a stair `width` wide lie across it, and how much room they have there;
/// its Walking Line lies at `middle`. Beside a line in the middle that is the right half.
fn beside_walking_line(width: f64, middle: f64) -> (f64, f64) {
    if middle <= SAME || middle >= 1.0 - SAME {
        (0.5, width)
    } else {
        (middle / 2.0, middle * width)
    }
}

/// The width of a number of `digits` digits, for a height of 1.
fn width_of(digits: usize) -> f64 {
    digits as f64 * DIGIT_WIDTH + digits.saturating_sub(1) as f64 * DIGIT_GAP
}

/// The height of the numbers up to `longest` on steps with a going of `going` and `room` across.
fn number_height(going: f64, room: f64, longest: u32) -> f64 {
    let longest = longest.to_string().len();
    NUMBER_HEIGHT
        .min(0.7 * going)
        .min(0.7 * going.min(room) / width_of(longest))
}

/// The digits of `number`, `height` high, with their middle at `centre`.
fn digits(number: u32, centre: Point, height: f64) -> Vec<Polyline> {
    let number = number.to_string();
    let start = centre[0] - width_of(number.len()) * height / 2.0;
    number
        .bytes()
        .enumerate()
        .map(|(place, digit)| {
            let left = start + place as f64 * (DIGIT_WIDTH + DIGIT_GAP) * height;
            DIGITS[usize::from(digit - b'0')]
                .iter()
                .map(|[x, y]| [left + x * height, centre[1] + (y - 0.5) * height])
                .collect()
        })
        .collect()
}

/// A straight piece of the stair in plan: its right and its left side, seen upwards, each from
/// its beginning to its end. On a landing the sides are of different length, the one at the
/// inner corner may have none.
struct Piece {
    right: [Point; 2],
    left: [Point; 2],
}

impl Piece {
    /// The point `along` the piece from 0 to 1 and `across` it from the right side (0) to the
    /// left one (1).
    fn point(&self, along: f64, across: f64) -> Point {
        between(
            between(self.right[0], self.right[1], along),
            between(self.left[0], self.left[1], along),
            across,
        )
    }

    /// Its direction upwards, of length 1.
    fn direction(&self) -> Point {
        let [right, left] = [self.right, self.left].map(|[from, to]| sub(to, from));
        let sum = [right[0] + left[0], right[1] + left[1]];
        let length = sum[0].hypot(sum[1]);
        [sum[0] / length, sum[1] / length]
    }

    fn length(&self) -> f64 {
        [self.right, self.left]
            .map(|[from, to]| distance(from, to))
            .iter()
            .sum::<f64>()
            / 2.0
    }

    fn width(&self) -> f64 {
        dot(sub(self.left[0], self.right[0]), left_of(self.direction()))
    }

    /// `point` as its place across the piece from 0 to 1 and its distance along it (metres)
    /// from the beginning of the right side.
    fn place(&self, point: Point) -> [f64; 2] {
        let direction = self.direction();
        let from = sub(point, self.right[0]);
        [
            dot(from, left_of(direction)) / self.width(),
            dot(from, direction),
        ]
    }

    /// The point at a [`Self::place`].
    fn placed(&self, [across, along]: [f64; 2]) -> Point {
        let direction = self.direction();
        let left = left_of(direction);
        let across = across * self.width();
        [0, 1].map(|axis| self.right[0][axis] + along * direction[axis] + across * left[axis])
    }

    /// The break line whose middle lies `along` the piece from 0 to 1, as places from the right
    /// side to the left one; no corner of it leaves the piece.
    fn break_line(&self, along: f64) -> Vec<[f64; 2]> {
        BREAK_CORNERS
            .iter()
            .map(|&[across, reach]| {
                let [from, middle, to] =
                    [0.0, along, 1.0].map(|along| self.place(self.point(along, across))[1]);
                [across, (middle + reach * BREAK_REACH).max(from).min(to)]
            })
            .collect()
    }
}

/// A line of the band by its pieces: the number of each piece and the two ends of the line on it.
type OnPieces = Vec<(usize, [Point; 2])>;

/// A step or a landing: its height and where it lies, the number of each piece with the part of
/// it from 0 to 1.
struct Level {
    number: u32,
    elevation: f64,
    parts: Vec<(usize, [f64; 2])>,
}

/// The stair as a band of pieces from the Antritt to the Austritt.
struct Band {
    pieces: Vec<Piece>,
    /// Steps and landings from the bottom to the top.
    levels: Vec<Level>,
    /// The edge at the beginning of each level and at the Austritt.
    risers: OnPieces,
}

impl Band {
    fn of(layout: &StairLayout) -> Self {
        let mut band = Self {
            pieces: Vec::new(),
            levels: Vec::new(),
            risers: Vec::new(),
        };
        for (index, run) in layout.runs().iter().enumerate() {
            if let Some([lower_right, upper_right, upper_left, lower_left]) = run.outline() {
                let piece = band.pieces.len();
                band.pieces.push(Piece {
                    right: [lower_right, upper_right],
                    left: [lower_left, upper_left],
                });
                let count = run.steps().len() as f64;
                for (step, at) in run.steps().iter().zip(0_u32..) {
                    let [right, _, _, left] = *step.outline();
                    band.risers.push((piece, [right, left]));
                    band.levels.push(Level {
                        number: step.number(),
                        elevation: step.elevation(),
                        parts: vec![(piece, [at, at + 1].map(|at| f64::from(at) / count))],
                    });
                }
            }
            if let Some(landing) = layout.landings().get(index) {
                let from = band.pieces.len();
                let [right, left] = landing.sides();
                band.pieces
                    .extend(std::iter::zip(right.windows(2), left.windows(2)).map(
                        |(right, left)| Piece {
                            right: [right[0], right[1]],
                            left: [left[0], left[1]],
                        },
                    ));
                band.risers.push((from, [right[0], left[0]]));
                band.levels.push(Level {
                    number: landing.number(),
                    elevation: landing.elevation(),
                    parts: (from..band.pieces.len())
                        .map(|piece| (piece, [0.0, 1.0]))
                        .collect(),
                });
            }
        }
        if let Some(last) = band.pieces.last() {
            let ends = [last.right[1], last.left[1]];
            band.risers.push((band.pieces.len() - 1, ends));
        }
        band
    }

    /// The line `across` the band from 0 to 1, from the Antritt to the Austritt.
    fn along(&self, across: f64) -> OnPieces {
        self.pieces
            .iter()
            .enumerate()
            .map(|(index, piece)| (index, [0.0, 1.0].map(|along| piece.point(along, across))))
            .collect()
    }

    /// Where the stair reaches the cut plane at the height `cut_z`: on the last level not above
    /// it, as far along as the plane lies between this level and the next one.
    fn cut(&self, layout: &StairLayout, cut_z: f64) -> Cut {
        if layout.top() <= cut_z + SAME {
            return Cut::Above;
        }
        if layout.base() >= cut_z - SAME {
            return Cut::Below;
        }
        let at = |piece: usize, along: f64| Cut::At(piece, self.pieces[piece].break_line(along));
        let below = self
            .levels
            .iter()
            .take_while(|level| level.elevation <= cut_z + SAME)
            .count();
        let Some(level) = below.checked_sub(1).map(|index| &self.levels[index]) else {
            // Before the first step: at the Antritt.
            return at(0, 0.0);
        };
        let next = self
            .levels
            .get(below)
            .map_or(layout.top(), |level| level.elevation);
        let share = ((cut_z - level.elevation) / (next - level.elevation)).clamp(0.0, 1.0);
        let length =
            |&(piece, [from, to]): &(usize, [f64; 2])| self.pieces[piece].length() * (to - from);
        let mut way = share * level.parts.iter().map(length).sum::<f64>();
        for part in &level.parts {
            let (length, (piece, [from, to])) = (length(part), *part);
            if way <= length {
                return at(piece, from + (to - from) * way / length);
            }
            way -= length;
        }
        level
            .parts
            .last()
            .map_or(Cut::Below, |&(piece, [_, to])| at(piece, to))
    }

    /// The digits of the number of each level, upright in the plan and all of one height, in the
    /// middle of the level beside the Walking Line, which lies at `middle` across the band.
    fn numbers(&self, layout: &StairLayout, width: f64, middle: f64) -> Vec<Polyline> {
        let (across, room) = beside_walking_line(width, middle);
        let longest = self.levels.last().map_or(1, |level| level.number);
        let height = number_height(layout.going(), room, longest);
        self.levels
            .iter()
            .filter_map(|level| {
                let &(piece, [from, to]) = level.parts.first()?;
                let centre = self.pieces[piece].point((from + to) / 2.0, across);
                Some(digits(level.number, centre, height))
            })
            .flatten()
            .collect()
    }
}

/// Where the cut plane lies.
enum Cut {
    /// Above the whole stair.
    Above,
    /// Below the whole stair.
    Below,
    /// The stair reaches it on the piece with this number, at the break line with these places.
    At(usize, Vec<[f64; 2]>),
}

impl Cut {
    /// Splits the connected line `line` at the break line, its polylines before it into
    /// `visible`, those beyond it into `hidden`.
    fn split(
        &self,
        band: &Band,
        line: &[(usize, [Point; 2])],
        visible: &mut Vec<Polyline>,
        hidden: &mut Vec<Polyline>,
    ) {
        // The polylines so far, each with whether it is hidden.
        let mut parts: Vec<(bool, Polyline)> = Vec::new();
        for &(piece, ends) in line {
            for (is_hidden, [from, to]) in self.sides(band, piece, ends) {
                if distance(from, to) <= SAME {
                    continue;
                }
                match parts.last_mut() {
                    Some((before, points)) if *before == is_hidden => points.push(to),
                    _ => parts.push((is_hidden, vec![from, to])),
                }
            }
        }
        for (is_hidden, points) in parts {
            if is_hidden {
                hidden.push(points);
            } else {
                visible.push(points);
            }
        }
    }

    /// The parts of the line between `ends` on the piece `piece`, each with whether it is hidden.
    fn sides(&self, band: &Band, piece: usize, ends: [Point; 2]) -> Vec<(bool, [Point; 2])> {
        let (at, break_line) = match self {
            Self::Above => return vec![(false, ends)],
            Self::Below => return vec![(true, ends)],
            Self::At(at, _) if piece != *at => return vec![(piece > *at, ends)],
            Self::At(at, break_line) => (&band.pieces[*at], break_line),
        };
        let places = ends.map(|end| at.place(end));
        let place = |share: f64| between(places[0], places[1], share);
        // How far beyond the line through two corners of the break line a place lies.
        let beyond = |[a, b]: [[f64; 2]; 2], [across, along]: [f64; 2]| {
            along - a[1] - (b[1] - a[1]) * (across - a[0]) / (b[0] - a[0])
        };
        let mut shares = vec![0.0, 1.0];
        for corners in break_line.windows(2) {
            let corners = [corners[0], corners[1]];
            let [from, to] = places.map(|place| beyond(corners, place));
            let share = from / (from - to);
            if share > SAME && share < 1.0 - SAME {
                let across = place(share)[0];
                if across >= corners[0][0] - SAME && across <= corners[1][0] + SAME {
                    shares.push(share);
                }
            }
        }
        shares.sort_by(f64::total_cmp);
        shares
            .windows(2)
            .filter(|shares| shares[1] - shares[0] > SAME)
            .map(|shares| {
                let middle = place((shares[0] + shares[1]) / 2.0);
                let section = break_line
                    .windows(2)
                    .find(|corners| middle[0] <= corners[1][0])
                    .unwrap_or(&break_line[break_line.len() - 2..]);
                (
                    beyond([section[0], section[1]], middle) > SAME,
                    [shares[0], shares[1]].map(|share| between(ends[0], ends[1], share)),
                )
            })
            .collect()
    }
}

fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn distance(a: Point, b: Point) -> f64 {
    let [x, y] = sub(a, b);
    x.hypot(y)
}

/// The direction to the left of `direction`.
fn left_of([x, y]: Point) -> Point {
    [-y, x]
}

/// The point from `a` (0) to `b` (1) at `share`, exact at both ends.
fn between(a: Point, b: Point, share: f64) -> Point {
    [0, 1].map(|axis| a[axis] * (1.0 - share) + b[axis] * share)
}
