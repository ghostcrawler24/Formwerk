//! The parts of a wound flight (#611): what `parts.rs` gives a straight run as one section, here
//! step by step, because no two steps have the same shape.
//!
//! **Steps.** Every riser board and every tread is a level plate between two risers. Behind and
//! before a riser both keep their distance along either side of the stair; on the narrow side of a
//! winder, where they have no room for it, at most half of the step there.
//!
//! **Waist.** Its underside has one height along the line behind each riser board, the same as
//! under a straight run with this going, and rises evenly between two of them: a surface of plane
//! facets, each the underside of a prism ([`StairWedge`]) up to the tread above it. So the waist
//! is as thick as its field says along the Walking Line, and on the narrow side, where the stair
//! is steeper, as high upright.
//!
//! **Stringers.** Their edges have one height at each riser and are straight between two of them,
//! everywhere as high upright as along the Walking Line. Round a turn a stringer runs level, over
//! as much as its thickness needs for the mitre.
//!
//! **Column.** That of a spiral stair stands from its base to its top; the steps lie against it.
//! It carries them there, so that only the outer side can have a stringer.

use super::flight::{FlightEdge, StairFlight};
use super::layout::ring;
use super::parts::{
    NO_LENGTH, StairFace, StairLevel, StairPart, StairSection, stringer_above_steps,
    without_short_edges,
};
use super::typed::{StairConstruction, StairParameters, StairStringer};
use crate::numerical_interpretation::round_coordinate;
use crate::plane::{Point, add, cross, distance, dot, scale, sub};
use crate::polygon::{Vertex, signed_area};

/// How far a corner may lie from the plane through the others (metres): what rounding its place in
/// plan moves it.
const SAME_PLANE: f64 = 1e-8;

/// A part of the waist of a wound flight: a prism over a convex outline, level at its top, plane
/// at its underside.
#[derive(Debug, Clone, PartialEq)]
pub struct StairWedge {
    /// Its corners in plan, counter-clockwise, each with the height of its underside above the
    /// project zero and the face from it to the next one. The heights lie in one plane.
    pub corners: Vec<(Point, f64, StairFace)>,
    /// The height of its top.
    pub top: f64,
    /// The height its underside does not go below, where it is level.
    pub floor: f64,
    pub top_face: StairFace,
    pub underside: StairFace,
}

impl StairWedge {
    /// Its volume (cubic metres).
    pub fn volume(&self) -> f64 {
        // The part of the outline whose underside lies above the floor, and how far above.
        let mut above: Vec<(Point, f64)> = Vec::new();
        for (index, &(from, height, _)) in self.corners.iter().enumerate() {
            let (to, next, _) = self.corners[(index + 1) % self.corners.len()];
            let [height, next] = [height, next].map(|height| height - self.floor);
            if height >= 0.0 {
                above.push((from, height));
            }
            if height * next < 0.0 {
                let share = height / (height - next);
                above.push((add(from, scale(sub(to, from), share)), 0.0));
            }
        }
        let outline: Vec<Point> = self.corners.iter().map(|&(point, ..)| point).collect();
        let missing: f64 = (1..above.len().saturating_sub(1))
            .map(|corner| {
                let [(a, low), (b, middle), (c, high)] =
                    [above[0], above[corner], above[corner + 1]];
                area(&[a, b, c]) * (low + middle + high) / 3.0
            })
            .sum();
        area(&outline) * (self.top - self.floor) - missing
    }
}

/// The parts of `stair` with its flight `flight`, but for its handrail.
pub(super) fn flight_parts(stair: &StairParameters, flight: &StairFlight) -> Vec<StairPart> {
    let steps = Steps::of(stair, flight);
    let mut parts = steps.steps();
    match stair.construction() {
        StairConstruction::Solid(waist) => parts.extend(steps.waist(waist.thickness)),
        StairConstruction::Stringer(stringer) => {
            parts.extend(stringers(stair, flight, stringer));
        }
    }
    let column = flight.column().map(|column| {
        let corners = column.outline.into_iter();
        StairPart::Level(StairLevel {
            outline: corners.map(|corner| (corner, StairFace::Column)).collect(),
            heights: [stair.layout().base(), stair.layout().top()],
            bottom: StairFace::Column,
            top: StairFace::Column,
        })
    });
    parts.extend(column);
    parts
}

/// The steps of a flight between their right and their left side.
struct Steps<'s> {
    stair: &'s StairParameters,
    sides: [FlightEdge; 2],
    /// The heights of what its risers stand on: the floor it begins on, then its treads.
    levels: Vec<f64>,
    /// The thickness of its riser boards; 0 for open risers.
    board: f64,
}

/// A line across the flight as its place on the right and on the left side.
type Across = [f64; 2];

impl<'s> Steps<'s> {
    fn of(stair: &'s StairParameters, flight: &StairFlight) -> Self {
        let [left, right] = stair.step_edge_distances();
        let levels = std::iter::once(stair.layout().base())
            .chain(flight.steps().iter().map(|step| step.elevation()))
            .collect();
        Self {
            stair,
            sides: [flight.edge(-right), flight.edge(left)],
            levels,
            board: stair.riser_thickness().unwrap_or(0.0),
        }
    }

    fn across(&self, place: impl Fn(&FlightEdge) -> f64) -> Across {
        [&self.sides[0], &self.sides[1]].map(place)
    }

    /// The line behind the board of the riser `riser`; at the Austritt that of the riser itself.
    fn behind(&self, riser: usize) -> Across {
        if riser + 1 == self.levels.len() {
            self.across(|side| side.crossings()[riser])
        } else {
            self.across(|side| side.behind(riser, self.board))
        }
    }

    /// The plate between the lines `front` and `back` and the heights `heights`; its faces are
    /// `across`, those at the sides of the stair treads.
    fn plate(&self, [front, back]: [Across; 2], heights: [f64; 2], across: StairFace) -> StairPart {
        let [right, left] = [0, 1].map(|index| {
            let side = &self.sides[index];
            let places = side.side(front[index], back[index]).into_iter();
            places.map(|place| side.point(place)).collect::<Vec<_>>()
        });
        let last = right.len() - 1;
        let count = right.len() + left.len();
        let corners = right.into_iter().chain(left.into_iter().rev());
        let outline = corners
            .enumerate()
            .map(|(index, corner)| {
                let is_across = index == last || index + 1 == count;
                (corner, if is_across { across } else { StairFace::Tread })
            })
            .collect();
        StairPart::Level(StairLevel {
            outline: without_short_edges(outline),
            heights,
            bottom: across,
            top: across,
        })
    }

    /// Its treads, each after the board of the riser that leads onto it, then the board onto the
    /// upper floor on the last one.
    fn steps(&self) -> Vec<StairPart> {
        let (thickness, nosing) = (self.stair.tread().thickness, self.stair.tread().nosing);
        let treads = self.levels.len() - 1;
        let mut parts = Vec::new();
        for tread in 0..treads {
            let top = self.levels[tread + 1];
            if self.board > 0.0 {
                let front = self.across(|side| side.crossings()[tread]);
                let heights = [self.levels[tread], top - thickness];
                parts.push(self.plate([front, self.behind(tread)], heights, StairFace::Riser));
            }
            let nose = self.across(|side| side.before(tread, nosing));
            let lines = [nose, self.behind(tread + 1)];
            parts.push(self.plate(lines, [top - thickness, top], StairFace::Tread));
        }
        if self.board > 0.0 {
            let front = self.across(|side| side.before(treads, self.board));
            let heights = [self.levels[treads], self.stair.layout().top()];
            parts.push(self.plate([front, self.behind(treads)], heights, StairFace::Riser));
        }
        parts
    }

    /// Its waist `thickness` thick with the raw steps, facet by facet.
    fn waist(&self, thickness: f64) -> Vec<StairPart> {
        let layout = self.stair.layout();
        let riser = (layout.top() - layout.base()) / f64::from(layout.riser_count());
        let rise = riser / layout.going();
        let below = self.stair.tread().thickness + thickness * rise.hypot(1.0);
        let treads = self.levels.len() - 1;
        // Its height along the line behind each riser board.
        let height = |riser: usize| {
            let height = if riser == treads {
                self.levels[riser] - below - self.board * rise
            } else {
                self.levels[riser] - below
            };
            if (height - layout.base()).abs() <= NO_LENGTH {
                layout.base()
            } else {
                height
            }
        };
        (0..treads)
            .flat_map(|tread| {
                let lines = [self.behind(tread), self.behind(tread + 1)];
                let heights = [height(tread), height(tread + 1)];
                let top = self.levels[tread + 1] - self.stair.tread().thickness;
                self.facets(lines, heights).into_iter().map(move |corners| {
                    StairPart::Wedge(StairWedge {
                        corners,
                        top,
                        floor: layout.base(),
                        top_face: StairFace::Waist,
                        underside: StairFace::Soffit,
                    })
                })
            })
            .collect()
    }

    /// The area between the lines `lines`, along which its underside has the heights `heights`,
    /// as convex pieces with a plane underside. The front of a raw step shows as its riser.
    fn facets(
        &self,
        [front, back]: [Across; 2],
        [low, high]: [f64; 2],
    ) -> Vec<Vec<(Point, f64, StairFace)>> {
        let [right, left] = [0, 1].map(|index| {
            let (side, from, to) = (&self.sides[index], front[index], back[index]);
            side.side(from, to)
                .into_iter()
                .map(|place| {
                    let share = (place - from) / (to - from);
                    (side.point(place), low + (high - low) * share)
                })
                .collect::<Vec<_>>()
        });
        let ends = [right[0].0, left[0].0];
        let outline: Vec<(Point, f64)> = right.into_iter().chain(left.into_iter().rev()).collect();
        plane_pieces(outline)
            .into_iter()
            .map(|piece| {
                (0..piece.len())
                    .map(|index| {
                        let (point, height) = piece[index];
                        let next = piece[(index + 1) % piece.len()].0;
                        let is_front = ends == [next, point];
                        let face = if is_front {
                            StairFace::Riser
                        } else {
                            StairFace::Waist
                        };
                        (point, height, face)
                    })
                    .collect()
            })
            .collect()
    }
}

/// The simple polygon `outline`, counter-clockwise, as convex pieces over each of which the
/// heights of its corners lie in one plane: the whole, or triangles.
fn plane_pieces(mut outline: Vec<(Point, f64)>) -> Vec<Vec<(Point, f64)>> {
    let turn = |outline: &[(Point, f64)], corner: usize| {
        let count = outline.len();
        let [before, at, after] =
            [corner + count - 1, corner, corner + 1].map(|corner| outline[corner % count].0);
        cross(sub(at, before), sub(after, at))
    };
    let mut pieces = Vec::new();
    while outline.len() > 3 {
        let corners = 0..outline.len();
        if corners.clone().all(|corner| turn(&outline, corner) > 0.0) && is_plane(&outline) {
            break;
        }
        // The best shaped triangle that can be cut off at a corner.
        let ear = corners
            .filter(|&corner| turn(&outline, corner) > 0.0)
            .filter_map(|corner| {
                let count = outline.len();
                let [before, after] = [(corner + count - 1) % count, (corner + 1) % count];
                let triangle = [outline[before].0, outline[corner].0, outline[after].0];
                let is_free = (0..count)
                    .map(|other| outline[other].0)
                    .filter(|&other| {
                        let is_corner = |&corner: &Point| distance(corner, other) <= NO_LENGTH;
                        !triangle.iter().any(is_corner)
                    })
                    .all(|other| !is_in(triangle, other));
                is_free.then(|| (corner, shape(triangle)))
            })
            // Of two alike the lower one, so that all such steps are cut the same way.
            .reduce(|best, ear| {
                let [low, height] = [best, ear].map(|(corner, _)| outline[corner].1);
                let is_better = ear.1 > best.1 + NO_LENGTH
                    || (ear.1 >= best.1 - NO_LENGTH && height < low - NO_LENGTH);
                if is_better { ear } else { best }
            });
        let Some((corner, _)) = ear else {
            break;
        };
        let count = outline.len();
        pieces.push(vec![
            outline[(corner + count - 1) % count],
            outline[corner],
            outline[(corner + 1) % count],
        ]);
        outline.remove(corner);
    }
    pieces.push(outline);
    // Two corners at one place leave a triangle without an area.
    pieces.retain(|piece| {
        area(&piece.iter().map(|corner| corner.0).collect::<Vec<_>>()) > NO_LENGTH * NO_LENGTH
    });
    pieces
}

/// Whether the heights over the corners of the convex `outline` lie in one plane.
fn is_plane(outline: &[(Point, f64)]) -> bool {
    let [(a, low), (b, middle), (c, high)] = [outline[0], outline[1], outline[2]];
    let ([ab, ac], whole) = ([sub(b, a), sub(c, a)], cross(sub(b, a), sub(c, a)));
    outline[3..].iter().all(|&(point, height)| {
        let offset = sub(point, a);
        let shares = [cross(offset, ac) / whole, cross(ab, offset) / whole];
        let plane = low + shares[0] * (middle - low) + shares[1] * (high - low);
        (plane - height).abs() <= SAME_PLANE
    })
}

/// Whether `point` lies in the counter-clockwise triangle `corners` or on its edge.
fn is_in(corners: [Point; 3], point: Point) -> bool {
    (0..3).all(|corner| {
        let from = corners[corner];
        cross(sub(corners[(corner + 1) % 3], from), sub(point, from)) >= -1e-12
    })
}

/// The shortest height of the triangle `corners`: the larger, the further from a line.
fn shape(corners: [Point; 3]) -> f64 {
    let longest = (0..3)
        .map(|corner| distance(corners[corner], corners[(corner + 1) % 3]))
        .fold(0.0, f64::max);
    2.0 * area(&corners) / longest
}

fn area(outline: &[Point]) -> f64 {
    let ring: Vec<Vertex> = outline
        .iter()
        .map(|&point| Vertex { point, bulge: 0.0 })
        .collect();
    signed_area(&ring)
}

/// The parts of the stringers `stringer` of `stair` along `flight`, the left one first.
fn stringers(
    stair: &StairParameters,
    flight: &StairFlight,
    stringer: &StairStringer,
) -> Vec<StairPart> {
    let layout = stair.layout();
    let riser = (layout.top() - layout.base()) / f64::from(layout.riser_count());
    let rise = riser / layout.going();
    let tread = stair.tread();
    let above = tread.nosing * rise
        + stringer_above_steps(
            [riser, layout.going()],
            [tread.thickness, tread.nosing],
            stair.riser_thickness().unwrap_or(0.0),
            stringer.height,
        );
    let [left, right] = layout.edge_distances();
    let [inner_left, inner_right] = stair.step_edge_distances();
    [
        (inner_left, left, StairFace::StringerLeft),
        (-inner_right, -right, StairFace::StringerRight),
    ]
    .into_iter()
    .filter(|(inner, outer, _)| (outer - inner).abs() > NO_LENGTH)
    .flat_map(|(inner, outer, face)| {
        Stringer {
            inner: flight.edge(inner),
            outer: flight.edge(outer),
            first: layout.base() + riser + above,
            riser,
            height: stringer.height * rise.hypot(1.0),
            before: tread.nosing,
            floors: [layout.base(), layout.top()],
            face,
        }
        .parts()
    })
    .collect()
}

/// A stringer along a flight, lengths in metres.
struct Stringer {
    /// Its side at the steps, along which its heights are measured, and the other one.
    inner: FlightEdge,
    outer: FlightEdge,
    /// The height of its upper edge at the first riser.
    first: f64,
    riser: f64,
    /// Its height upright.
    height: f64,
    /// How far before the first riser it begins.
    before: f64,
    /// Nothing of it lies below the first or above the second.
    floors: [f64; 2],
    face: StairFace,
}

impl Stringer {
    /// The height of its upper edge at the place `along` its inner side.
    fn upper(&self, along: f64) -> f64 {
        self.inner
            .height(along, |riser| self.first + self.riser * riser as f64)
    }

    /// The place at which its upper edge, moved up by `shift`, has the height `height`.
    fn place(&self, height: f64, shift: f64) -> f64 {
        let risers = (height - shift - self.first) / self.riser;
        let crossings = self.inner.crossings();
        let step = (risers.max(0.0) as usize).min(self.inner.steps() - 1);
        crossings[step] + (risers - step as f64) * self.inner.going(step)
    }

    /// Its parts, which touch but never overlap: along each piece of its sides, then at each
    /// turn.
    fn parts(&self) -> Vec<StairPart> {
        let begin = self
            .inner
            .before(0, self.before)
            .max(self.place(self.floors[0], 0.0));
        let last = self.inner.crossings()[self.inner.steps()];
        let end = last.min(self.place(self.floors[1], -self.height));
        let pieces: Vec<_> = self.inner.pieces().collect();
        // How far each turn takes up either piece on the inner side.
        let turns: Vec<(f64, f64)> = self
            .inner
            .turns()
            .zip(pieces.windows(2))
            .zip(self.outer.pieces().skip(1))
            .map(|(((place, _), pieces), (outer, ..))| {
                let (corner, before) = (pieces[1].0, pieces[0].1);
                (place, dot(sub(corner, outer), before).max(0.0))
            })
            .collect();
        let mut parts = Vec::new();
        for (index, &(point, direction, place)) in pieces.iter().enumerate() {
            let from = index
                .checked_sub(1)
                .map_or(begin, |turn| (turns[turn].0 + turns[turn].1).max(begin));
            let to = turns
                .get(index)
                .map_or(end, |&(place, room)| (place - room).min(end));
            if to - from > NO_LENGTH {
                let [outer, ..] = self.outer_piece(index);
                let across = cross(direction, sub(outer, point));
                parts.push(StairPart::Section(StairSection {
                    origin: point,
                    direction,
                    across: [across.min(0.0), across.max(0.0)],
                    corners: self.section(place, from, to),
                    sides: self.face,
                }));
            }
        }
        for (index, &(place, room)) in turns.iter().enumerate() {
            parts.extend(self.on_turn(index, place, room, [begin, end]));
        }
        parts
    }

    /// The point its outer side has at the beginning of the piece `piece`, and its direction.
    fn outer_piece(&self, piece: usize) -> [Point; 2] {
        self.outer
            .pieces()
            .nth(piece)
            .map(|(point, direction, _)| [point, direction])
            .expect("both sides have the same pieces")
    }

    /// The section between the places `from` and `to`, measured from `origin`.
    fn section(&self, origin: f64, from: f64, to: f64) -> Vec<(Point, StairFace)> {
        let edge = |shift: f64| {
            let [low, high] = self.floors;
            let bends = [low, high].map(|height| self.place(height, shift));
            let mut places: Vec<f64> = self
                .inner
                .crossings()
                .iter()
                .copied()
                .chain(bends)
                .filter(|place| place - from > NO_LENGTH && to - place > NO_LENGTH)
                .collect();
            places.extend([from, to]);
            places.sort_by(f64::total_cmp);
            places
                .into_iter()
                .map(|place| {
                    let height = (self.upper(place) + shift).clamp(low, high);
                    [place - origin, height]
                })
                .collect::<Vec<Point>>()
        };
        let corners = edge(-self.height)
            .into_iter()
            .chain(edge(0.0).into_iter().rev())
            .map(|corner| (corner, self.face))
            .collect();
        without_bends_of_nothing(without_short_edges(corners))
    }

    /// Its level part round the turn `turn` at `place`, which takes up `room` of either piece.
    fn on_turn(
        &self,
        turn: usize,
        place: f64,
        room: f64,
        [begin, end]: [f64; 2],
    ) -> Option<StairPart> {
        if place - room < begin - NO_LENGTH || place + room > end + NO_LENGTH {
            return None;
        }
        let [low, high] = self.floors;
        let bottom = (self.upper(place - room) - self.height).clamp(low, high);
        let top = self.upper(place + room).clamp(low, high);
        if top - bottom <= NO_LENGTH {
            return None;
        }
        let corner = self.inner.point(place);
        let [_, before] = self.outer_piece(turn);
        let [outer, after] = self.outer_piece(turn + 1);
        // Straight across each piece from where the other side begins or ends.
        let ends = [(before, -room), (after, room)].map(|(direction, along)| {
            let inner = add(corner, scale(direction, along));
            let aside = sub(outer, inner);
            let off = scale(direction, dot(aside, direction));
            [inner, sub(outer, off)]
        });
        let [[from_inner, from_outer], [to_inner, to_outer]] = ends;
        let mut outline = ring(
            [from_inner, corner, to_inner, to_outer, outer, from_outer]
                .map(|point| point.map(round_coordinate))
                .into_iter(),
        );
        if area(&outline) < 0.0 {
            outline.reverse();
        }
        Some(StairPart::Level(StairLevel {
            outline: without_short_edges(
                outline
                    .into_iter()
                    .map(|corner| (corner, self.face))
                    .collect(),
            ),
            heights: [bottom, top],
            bottom: self.face,
            top: self.face,
        }))
    }
}

/// The ring `corners` without those on the straight line between their neighbours.
fn without_bends_of_nothing(corners: Vec<(Point, StairFace)>) -> Vec<(Point, StairFace)> {
    let count = corners.len();
    (0..count)
        .filter(|&index| {
            let [before, at, after] =
                [index + count - 1, index, index + 1].map(|corner| corners[corner % count].0);
            let whole = distance(before, after);
            whole <= NO_LENGTH || cross(sub(at, before), sub(after, before)).abs() / whole > 1e-8
        })
        .map(|index| corners[index])
        .collect()
}
