//! The parts of a stair (#605): what it consists of beside its layout (`layout.rs`), as prisms
//! that touch but never overlap, so that its body is their union and its volume their sum. The
//! geometry builds its solid from them, the quantities add them up; neither works out a second
//! time where a step ends. A part is the section of a run seen from its side, as deep as the run
//! is wide ([`StairSection`]), a level plate ([`StairLevel`]), a facet of the waist of a wound
//! flight ([`StairWedge`]), or a rail of the handrail ([`StairRail`]), which touches none of the
//! others. What follows here holds for straight runs; the parts of a flight with winders or round a
//! column (#611) stand in `flight_parts.rs`.
//!
//! **Steps.** The front of a riser lies on its line of the layout, the riser board behind it. A
//! tread reaches from its nosing back under the next riser board. The last riser, onto the upper
//! floor, has its board in front of the end of the run, standing on the last tread, because
//! behind the end lies the slab; a landing is its own riser with its edge. Without a
//! waist to stand on, the first board of a run reaches down behind the edge of the landing before
//! it as the others do behind their treads.
//!
//! **Waist.** Its raw steps lie under the treads and behind the riser boards. Its thickness is
//! that between its soffit and the inner corners of the raw steps, across the slope. The soffit
//! ends level with the floor it begins on, with the underside of the landing it begins at, and
//! upright at the upper floor; under the landing it leads to it runs on until it meets its
//! underside, at most to the far edge of the landing.
//!
//! **Stringers** (#607). They lie inside the width of the stair, steps and landings between them.
//! Across the slope they are as high as their field says, with the steps in the middle of that:
//! as much of them above the front edges of the nosings as below the lowest corners of the
//! steps. How they run on over the landings stands in `band.rs`, how the handrail does (#608) in
//! `handrail.rs`.

use super::band::Band;
use super::flight_parts::{StairWedge, flight_parts};
use super::handrail::StairRail;
use super::layout::{StairLanding, StairRun};
use super::typed::{StairConstruction, StairParameters, StairPlate, StairStringer};
use crate::plane::{Point, add, cross, dot, scale, sub};
use crate::polygon::{Vertex, signed_area};

/// Lengths up to this are none (metres): the smallest a geometry engine builds, with room to
/// spare.
pub(super) const NO_LENGTH: f64 = 2e-6;

/// What a face of a part of a stair is; `geometry` names it (ADR 0007).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StairFace {
    /// Any face of a tread, and the sides of a riser board.
    Tread,
    /// The front of a riser.
    Riser,
    /// A side or an end of the waist.
    Waist,
    /// The underside of the waist.
    Soffit,
    LandingTop,
    LandingBottom,
    LandingEdge,
    /// Any face of the left or the right stringer, seen upwards.
    StringerLeft,
    StringerRight,
    /// Any face of the handrail.
    Handrail,
    /// Any face of the column of a spiral stair.
    Column,
}

/// A part of a stair.
#[derive(Debug, Clone, PartialEq)]
pub enum StairPart {
    Section(StairSection),
    Level(StairLevel),
    Wedge(StairWedge),
    Rail(StairRail),
}

/// A part of a run: a section upright along the run, extruded across it.
#[derive(Debug, Clone, PartialEq)]
pub struct StairSection {
    /// The point in plan the corners are measured from, and the direction of length 1 they are
    /// measured in.
    pub origin: Point,
    pub direction: Point,
    /// From and to where it lies across the direction, positive to the left (metres).
    pub across: [f64; 2],
    /// Its corners as a ring, each how far along the direction and how high above the project
    /// zero it lies, with the face from it to the next one.
    pub corners: Vec<(Point, StairFace)>,
    /// The face at either end across the direction.
    pub sides: StairFace,
}

/// A level part: an outline in plan extruded upwards.
#[derive(Debug, Clone, PartialEq)]
pub struct StairLevel {
    /// Its corners in plan as a ring, each with the face from it to the next one.
    pub outline: Vec<(Point, StairFace)>,
    /// The heights of its bottom and its top above the project zero.
    pub heights: [f64; 2],
    pub bottom: StairFace,
    pub top: StairFace,
}

impl StairPart {
    /// Points in project coordinates whose bounding box is that of the part.
    pub(super) fn extent(&self) -> Vec<[f64; 3]> {
        match self {
            Self::Section(section) => {
                let [dx, dy] = section.direction;
                section
                    .corners
                    .iter()
                    .flat_map(|&([along, height], _)| {
                        section.across.map(|across| {
                            let aside = scale([-dy, dx], across);
                            let [x, y] = add(add(section.origin, scale([dx, dy], along)), aside);
                            [x, y, height]
                        })
                    })
                    .collect()
            }
            Self::Level(level) => level
                .outline
                .iter()
                .flat_map(|&([x, y], _)| level.heights.map(|height| [x, y, height]))
                .collect(),
            Self::Wedge(wedge) => wedge
                .corners
                .iter()
                .flat_map(|&([x, y], height, _)| {
                    [[x, y, height.max(wedge.floor)], [x, y, wedge.top]]
                })
                .collect(),
            Self::Rail(rail) => rail.extent(),
        }
    }

    /// Its volume (cubic metres).
    pub fn volume(&self) -> f64 {
        let (ring, [from, to]) = match self {
            Self::Section(section) => (&section.corners, section.across),
            Self::Level(level) => (&level.outline, level.heights),
            Self::Wedge(wedge) => return wedge.volume(),
            Self::Rail(rail) => return rail.volume(),
        };
        let ring: Vec<Vertex> = ring
            .iter()
            .map(|&(point, _)| Vertex { point, bulge: 0.0 })
            .collect();
        signed_area(&ring).abs() * (to - from)
    }
}

/// The parts of `stair`: treads and riser boards of its runs, its landings, then the waist of
/// each run if it has one, or its stringers, and its handrail.
pub(super) fn parts(stair: &StairParameters) -> Vec<StairPart> {
    let mut parts = match stair.layout().flight() {
        Some(flight) => flight_parts(stair, flight),
        None => run_parts(stair),
    };
    if let Some(handrail) = stair.rails() {
        parts.extend(handrail.rails().into_iter().map(StairPart::Rail));
    }
    parts
}

/// The parts of a `stair` of straight runs, but for its handrail.
fn run_parts(stair: &StairParameters) -> Vec<StairPart> {
    let runs = runs(stair);
    let mut parts: Vec<StairPart> = runs.iter().flat_map(Run::steps).collect();
    parts.extend(runs.iter().flat_map(Run::landing_after));
    parts.extend(runs.iter().filter_map(Run::waist));
    if let StairConstruction::Stringer(stringer) = stair.construction() {
        parts.extend(stringers(stair, stringer));
    }
    parts
}

/// How far the upper edge of a stringer `height` high lies above the front edges of the nosings,
/// upright, on a stair with risers of `riser` and a going of `going`; below them it is negative.
/// `board` is the thickness of its riser boards, 0 for open risers.
pub(super) fn stringer_above_steps(
    [riser, going]: [f64; 2],
    [tread_thickness, nosing]: [f64; 2],
    board: f64,
    height: f64,
) -> f64 {
    let rise = riser / going;
    // How far the steps reach down from there to their lowest corners.
    let steps = nosing * rise + tread_thickness + riser + board * rise;
    (height * rise.hypot(1.0) - steps) / 2.0
}

/// The parts of the stringers `stringer` of `stair`, the left one first.
fn stringers(stair: &StairParameters, stringer: &StairStringer) -> Vec<StairPart> {
    let layout = stair.layout();
    let riser = (layout.top() - layout.base()) / f64::from(layout.riser_count());
    let tread = stair.tread();
    // The front edges of the nosings lie above the line through those of the risers.
    let above = tread.nosing * riser / layout.going()
        + stringer_above_steps(
            [riser, layout.going()],
            [tread.thickness, tread.nosing],
            stair.riser_thickness().unwrap_or(0.0),
            stringer.height,
        );
    let [left, right] = layout.edge_distances();
    let [inner_left, inner_right] = stair.step_edge_distances();
    let has_nosing = layout
        .runs()
        .first()
        .is_some_and(|run| !run.steps().is_empty());
    [
        (
            stringer.sides.has_left(),
            [inner_left, left],
            StairFace::StringerLeft,
        ),
        (
            stringer.sides.has_right(),
            [-right, -inner_right],
            StairFace::StringerRight,
        ),
    ]
    .into_iter()
    .filter(|&(has, ..)| has)
    .flat_map(|(_, across, face)| {
        Band {
            layout,
            across,
            above,
            height: stringer.height,
            before: if has_nosing { tread.nosing } else { 0.0 },
            face,
        }
        .parts()
    })
    .collect()
}

/// The landing a run leads onto.
struct LandingAfter<'s> {
    landing: &'s StairLanding,
    /// The height of its underside, not below the floor the stair begins on.
    bottom: f64,
    /// How far beyond the end of the run it reaches over the whole width.
    reach: f64,
}

/// A run with everything its section follows from; lengths along it from its first riser.
struct Run<'s> {
    stair: &'s StairParameters,
    run: &'s StairRun,
    /// The heights of what its risers stand on: the floor or landing it begins on, then its
    /// treads.
    levels: Vec<f64>,
    /// The height its underside does not go below: the floor, or the underside of the landing
    /// it begins at.
    floor: f64,
    after: Option<LandingAfter<'s>>,
    going: f64,
    /// The thickness of its riser boards; 0 for open risers.
    board: f64,
}

fn runs(stair: &StairParameters) -> Vec<Run<'_>> {
    let layout = stair.layout();
    let bottom = |landing: &StairLanding| {
        (landing.elevation() - stair.landing().thickness).max(layout.base())
    };
    layout
        .runs()
        .iter()
        .enumerate()
        .map(|(index, run)| {
            let before = index
                .checked_sub(1)
                .and_then(|before| layout.landings().get(before));
            let after = layout.landings().get(index).map(|landing| LandingAfter {
                landing,
                bottom: bottom(landing),
                reach: layout.runs().get(index + 1).map_or(f64::INFINITY, |next| {
                    reach(landing, run, next, layout.edge_distances())
                }),
            });
            Run {
                stair,
                run,
                levels: std::iter::once(before.map_or(layout.base(), StairLanding::elevation))
                    .chain(run.steps().iter().map(|step| step.elevation()))
                    .collect(),
                floor: before.map_or(layout.base(), bottom),
                after,
                going: match run.steps().len() {
                    0 => layout.going(),
                    treads => run.length() / treads as f64,
                },
                board: stair.riser_thickness().unwrap_or(0.0),
            }
        })
        .collect()
}

/// How far beyond the end of `run` the landing `landing` reaches over the whole width of the
/// run, whose edges lie `left` and `right` of the Walking Line. Where the run `next` begins the
/// stair goes on.
fn reach(landing: &StairLanding, run: &StairRun, next: &StairRun, [left, right]: [f64; 2]) -> f64 {
    let begins_next =
        |point: Point| dot(sub(point, next.start()), next.direction()).abs() <= NO_LENGTH;
    let mut reach = f64::INFINITY;
    for (from, to) in edges(landing.outline()) {
        if ends_at(run, from) && ends_at(run, to) || begins_next(from) && begins_next(to) {
            continue;
        }
        let [a, b] = [from, to].map(|point| {
            let offset = sub(point, run.end());
            [dot(offset, run.direction()), cross(run.direction(), offset)]
        });
        let across = b[1] - a[1];
        if across.abs() <= NO_LENGTH {
            continue;
        }
        // The part of the edge ahead of the run.
        let shares = [-right, left].map(|side| ((side - a[1]) / across).clamp(0.0, 1.0));
        if (shares[1] - shares[0]).abs() * across.abs() <= NO_LENGTH {
            continue;
        }
        for share in shares {
            reach = reach.min(a[0] + (b[0] - a[0]) * share);
        }
    }
    reach
}

/// Whether `point` lies on the line of the last riser of `run`.
fn ends_at(run: &StairRun, point: Point) -> bool {
    dot(sub(point, run.end()), run.direction()).abs() <= NO_LENGTH
}

/// The edges of the ring `outline`.
fn edges(outline: &[Point]) -> impl Iterator<Item = (Point, Point)> + '_ {
    let ends = outline.iter().cycle().skip(1);
    outline.iter().copied().zip(ends.copied())
}

impl Run<'_> {
    fn length(&self) -> f64 {
        self.run.length()
    }

    /// How far along the run its riser `index` stands, counted from 0.
    fn riser(&self, index: usize) -> f64 {
        if index + 1 == self.levels.len() {
            self.length()
        } else {
            self.going * index as f64
        }
    }

    /// The height of its last tread, or of what it begins on without one.
    fn last_level(&self) -> f64 {
        self.levels[self.levels.len() - 1]
    }

    /// The section `corners` over the whole width, with stringers between them.
    fn section(&self, corners: Vec<(Point, StairFace)>, sides: StairFace) -> StairPart {
        let [left, right] = self.stair.step_edge_distances();
        StairPart::Section(StairSection {
            origin: self.run.start(),
            direction: self.run.direction(),
            across: [-right, left],
            corners: without_short_edges(corners),
            sides,
        })
    }

    /// The landing after the run where it is so thin that its underside lies above the last
    /// tread, on which the last riser board then stands.
    fn thin_landing(&self) -> Option<&LandingAfter<'_>> {
        self.after
            .as_ref()
            .filter(|after| after.bottom - self.last_level() > NO_LENGTH)
    }

    /// Its treads with their riser boards as one section, with open risers each tread by
    /// itself.
    fn steps(&self) -> Vec<StairPart> {
        use StairFace::{Riser, Tread};
        let (thickness, nosing) = (self.stair.tread().thickness, self.stair.tread().nosing);
        let treads = self.levels.len() - 1;
        if self.board == 0.0 {
            return (1..=treads)
                .map(|tread| {
                    let (from, to) = (self.riser(tread - 1) - nosing, self.riser(tread));
                    let top = self.levels[tread];
                    let bottom = top - thickness;
                    let corners = [[from, bottom], [to, bottom], [to, top], [from, top]];
                    self.section(corners.map(|corner| (corner, Tread)).to_vec(), Tread)
                })
                .collect();
        }
        let (end, last) = (self.length(), self.last_level());
        // The board on the last tread: from, to and up to where.
        let board = match &self.after {
            None => Some([end - self.board, end, self.stair.layout().top()]),
            Some(_) => self
                .thin_landing()
                .map(|after| [end, end + self.board, after.bottom]),
        };
        if treads == 0 {
            return board
                .map(|[from, to, top]| {
                    let corners = [[from, last], [to, last], [to, top], [from, top]];
                    self.section(corners.map(|corner| (corner, Riser)).to_vec(), Tread)
                })
                .into_iter()
                .collect();
        }
        // What the board of its first riser reaches down to.
        let foot = match self.stair.construction() {
            StairConstruction::Solid(_) => self.levels[0],
            StairConstruction::Stringer(_) => (self.levels[0] - thickness).max(self.floor),
        };
        // Up along the front of the risers and treads, down behind and under them.
        let mut corners = Vec::new();
        for tread in 1..=treads {
            let (front, top) = (self.riser(tread - 1), self.levels[tread]);
            let below = if tread == 1 {
                foot
            } else {
                self.levels[tread - 1]
            };
            corners.extend([
                ([front, below], Riser),
                ([front, top - thickness], Tread),
                ([front - nosing, top - thickness], Tread),
                ([front - nosing, top], Tread),
            ]);
        }
        match board {
            Some([from, to, top]) => corners.extend([
                ([from, last], Riser),
                ([from, top], Riser),
                ([to, top], Riser),
                ([to, last - thickness], Tread),
            ]),
            None => corners.extend([([end, last], Tread), ([end, last - thickness], Tread)]),
        }
        for tread in (1..=treads).rev() {
            let back = self.riser(tread - 1) + self.board;
            let below = match tread {
                1 => foot,
                _ => self.levels[tread - 1] - thickness,
            };
            corners.extend([
                ([back, self.levels[tread] - thickness], Riser),
                ([back, below], Tread),
            ]);
        }
        vec![self.section(corners, Tread)]
    }

    /// The plate of the landing after the run. Its edge above the last tread is the last riser
    /// of the run; where the landing shows below the run too it is two plates, one on the other.
    fn landing_after(&self) -> Vec<StairPart> {
        let Some(after) = &self.after else {
            return Vec::new();
        };
        let outline = after
            .landing
            .outline_between(self.stair.step_edge_distances());
        let plate = |[bottom, top]: [f64; 2], front: StairFace| {
            StairPart::Level(StairLevel {
                outline: edges(&outline)
                    .map(|(from, to)| {
                        let is_front = ends_at(self.run, from) && ends_at(self.run, to);
                        let face = if is_front {
                            front
                        } else {
                            StairFace::LandingEdge
                        };
                        (from, face)
                    })
                    .collect(),
                heights: [bottom, top],
                bottom: StairFace::LandingBottom,
                top: StairFace::LandingTop,
            })
        };
        let (bottom, top) = (after.bottom, after.landing.elevation());
        let last = self.last_level();
        let hidden = self
            .slope()
            .is_some_and(|slope| slope.at(self.length()) <= bottom + NO_LENGTH);
        if last - bottom > NO_LENGTH && !hidden {
            vec![
                plate([bottom, last], StairFace::LandingEdge),
                plate([last, top], StairFace::Riser),
            ]
        } else {
            vec![plate([bottom, top], StairFace::Riser)]
        }
    }

    /// The slope of its waist; `None` for a stair without one.
    fn slope(&self) -> Option<Slope> {
        let StairConstruction::Solid(StairPlate { thickness, .. }) = self.stair.construction()
        else {
            return None;
        };
        let layout = self.stair.layout();
        let rise = (layout.top() - layout.base()) / f64::from(layout.riser_count()) / self.going;
        let upright = thickness * rise.hypot(1.0);
        Some(Slope {
            start: self.board,
            height: self.levels[0] - self.stair.tread().thickness - upright,
            rise,
        })
    }

    /// Its waist with the raw steps; `None` without one, and for a run of one riser that has
    /// nothing to carry.
    fn waist(&self) -> Option<StairPart> {
        use StairFace::{Riser, Soffit, Waist};
        let slope = self.slope()?;
        let treads = self.levels.len() - 1;
        if treads == 0 && self.thin_landing().is_none() {
            return None;
        }
        let underside = |along: f64| slope.at(along).max(self.floor);
        let raw = |tread: usize| self.levels[tread] - self.stair.tread().thickness;
        let first = self.levels[0];
        let mut corners = Vec::new();
        // Under its first riser board, beside the landing it begins at.
        if first - underside(0.0) > NO_LENGTH {
            corners.extend([([0.0, underside(0.0)], Waist), ([0.0, first], Waist)]);
        }
        corners.push(([self.board, first], Riser));
        let end = match self.thin_landing() {
            Some(_) => self.length() + self.board,
            None => self.length(),
        };
        for tread in 1..=treads {
            let next = if tread == treads {
                end
            } else {
                self.riser(tread) + self.board
            };
            let up = tread < treads || self.thin_landing().is_some();
            corners.extend([
                ([self.riser(tread - 1) + self.board, raw(tread)], Waist),
                ([next, raw(tread)], if up { Riser } else { Waist }),
            ]);
        }
        let last = match &self.after {
            Some(after) if after.bottom - underside(end) > NO_LENGTH => {
                let last = slope
                    .along(after.bottom)
                    .min(self.length() + after.reach.max(self.board));
                corners.extend([([end, after.bottom], Waist), ([last, after.bottom], Waist)]);
                last
            }
            _ => end,
        };
        corners.push(([last, underside(last)], Soffit));
        let fold = slope.along(self.floor);
        if fold > 0.0 && fold < last {
            corners.push(([fold, self.floor], Soffit));
        }
        Some(self.section(corners, Waist))
    }
}

/// A line that rises along a run, e.g. that of a soffit: at `start` it lies at `height`, and it
/// rises by `rise` per metre.
pub(super) struct Slope {
    pub start: f64,
    pub height: f64,
    pub rise: f64,
}

impl Slope {
    /// Its height `along` the run.
    pub fn at(&self, along: f64) -> f64 {
        self.height + (along - self.start) * self.rise
    }

    /// Where along the run it has the height `height`.
    pub fn along(&self, height: f64) -> f64 {
        self.start + (height - self.height) / self.rise
    }
}

/// The ring `corners` without the edges that have no length, e.g. those of a nosing of 0.
pub(super) fn without_short_edges(corners: Vec<(Point, StairFace)>) -> Vec<(Point, StairFace)> {
    let mut ring: Vec<(Point, StairFace)> = Vec::new();
    for corner in corners {
        let short =
            |&(last, _): &(Point, StairFace)| crate::plane::distance(last, corner.0) <= NO_LENGTH;
        if ring.last().is_some_and(short) {
            ring.pop();
        }
        ring.push(corner);
    }
    while ring.len() > 1 && crate::plane::distance(ring[0].0, ring[ring.len() - 1].0) <= NO_LENGTH {
        ring.pop();
    }
    ring
}
