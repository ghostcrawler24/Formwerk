//! The handrail (Handlauf) of a stair (#608): a round rail that runs along one or both sides of
//! the stair from the front edge of its first step to the Austritt without a gap. A project has no
//! profiles yet, so it always has the standard profile, a tube of [`HANDRAIL_DIAMETER`].
//!
//! **Height.** Its upper edge lies as high above the front edges of the steps as its field says,
//! nosing included, and as high above the landings. Along a run it leans like the steps, over a
//! landing it runs level round the turns. The next run stands a riser higher, so that it begins
//! to rise one going before the first nosing of that run. Where the side is too short for that,
//! e.g. at the inner edge of a turn, it rises upright at the last turn up to the line of the run.
//!
//! **Mitres.** Its axis is a line of straight pieces; where two meet, both are cut in the plane
//! that halves their angle ([`StairRail::cuts`]), in which two round rails always fit each other.
//! A piece too short for the mitres at its ends becomes one corner, which moves the rail by less
//! than its diameter.
//!
//! **Ends.** At the Antritt and at the Austritt it is cut off upright. Unlike a stringer it goes on
//! above the upper floor.

use std::f64::consts::PI;

use serde_json::Value;

use super::fields::{HANDRAIL, HANDRAIL_SIDE, is_on, length_of};
use super::layout::{StairLanding, StairLayout};
use super::parts::{NO_LENGTH, Slope, StairFace};
use super::typed::{StairSides, sides};
use crate::plane::{add, distance, scale};

/// The diameter of the standard profile (metres), the usual tube of a handrail.
pub(super) const HANDRAIL_DIAMETER: f64 = 0.042;

/// What a piece keeps at least of its length beside its mitres (metres), so that they do not
/// even touch.
const LEAST_REST: f64 = 0.001;

/// A point or a vector in project coordinates (metres).
type Place = [f64; 3];

/// A round rail along the corners of its axis, upwards.
#[derive(Debug, Clone, PartialEq)]
pub struct StairRail {
    /// The corners of its axis in project coordinates (metres), at least two, none on the one
    /// before.
    pub path: Vec<[f64; 3]>,
    pub radius: f64,
    /// What all its faces are.
    pub face: StairFace,
}

impl StairRail {
    /// Its volume (cubic metres). Every cut goes through the axis, so that a piece loses on the
    /// one side of it what it has more on the other.
    pub fn volume(&self) -> f64 {
        let length: f64 = self
            .path
            .windows(2)
            .map(|ends| length_between(ends[0], ends[1]))
            .sum();
        PI * self.radius * self.radius * length
    }

    /// The normal, of length 1 and upwards along the rail, of the plane that cuts it at each
    /// corner of [`Self::path`]: the mitre between two pieces, upright at either end.
    pub fn cuts(&self) -> Vec<[f64; 3]> {
        cuts(&self.path)
    }

    /// The height of its highest point, at its upper end, above the project zero.
    pub(super) fn top(&self) -> f64 {
        let [.., from, to] = self.path.as_slice() else {
            return f64::NEG_INFINITY;
        };
        let rise = (to[2] - from[2]) / (to[0] - from[0]).hypot(to[1] - from[1]);
        to[2] + self.radius * rise.hypot(1.0)
    }
}

/// The handrail of a stair with the layout `layout`, lengths in metres.
pub(super) struct Handrail<'s> {
    pub layout: &'s StairLayout,
    pub nosing: f64,
    pub sides: StairSides,
    /// How far its upper edge lies above the front edges of the steps, upright.
    pub height: f64,
    /// The clear distance between it and the edge of the stair.
    pub wall_offset: f64,
}

impl<'s> Handrail<'s> {
    /// That of the stair `json` with the layout `layout`; `None` without one.
    pub fn of(layout: &'s StairLayout, json: &Value) -> Option<Self> {
        is_on(HANDRAIL, json).then(|| Self {
            layout,
            nosing: length_of("tread.nosing", json),
            sides: sides(HANDRAIL_SIDE, json),
            height: length_of("handrail.height", json),
            wall_offset: length_of("handrail.wallOffset", json),
        })
    }

    /// How far to the left of the Walking Line the axis of each of its rails lies, the left one
    /// first.
    pub fn across(&self) -> Vec<f64> {
        let [left, right] = self.layout.edge_distances();
        let inset = self.wall_offset + HANDRAIL_DIAMETER / 2.0;
        [
            (self.sides.has_left(), left - inset),
            (self.sides.has_right(), inset - right),
        ]
        .into_iter()
        .filter_map(|(has, across)| has.then_some(across))
        .collect()
    }

    /// Its rails, the left one first.
    pub fn rails(&self) -> Vec<StairRail> {
        let radius = HANDRAIL_DIAMETER / 2.0;
        self.across()
            .into_iter()
            .map(|across| StairRail {
                path: without_short_pieces(self.path(across, radius), radius),
                radius,
                face: StairFace::Handrail,
            })
            .collect()
    }

    /// The axis of the rail `across` to the left of the Walking Line, its pieces of any length.
    fn path(&self, across: f64, radius: f64) -> Vec<Place> {
        let layout = self.layout;
        let riser = (layout.top() - layout.base()) / f64::from(layout.riser_count());
        let level = |landing: &StairLanding| landing.elevation() + self.height - radius;
        let mut path = Vec::new();
        for (index, run) in layout.runs().iter().enumerate() {
            let before = index
                .checked_sub(1)
                .and_then(|before| layout.landings().get(before));
            let after = layout.landings().get(index);
            // Without a tread there is no nosing; one deeper than its tread counts as deep.
            let (going, nosing) = match run.steps().len() {
                0 => (layout.going(), 0.0),
                treads => {
                    let going = run.length() / treads as f64;
                    (going, self.nosing.min(going))
                }
            };
            let rise = riser / going;
            let floor = before.map_or(layout.base(), StairLanding::elevation);
            let slope = Slope {
                start: -nosing,
                height: floor + riser + self.height - radius * rise.hypot(1.0),
                rise,
            };
            let [dx, dy] = run.direction();
            let beside = add(run.start(), scale([-dy, dx], across));
            let at = |along: f64, height: f64| {
                let [x, y] = add(beside, scale([dx, dy], along));
                [x, y, height]
            };
            match (before, after) {
                (Some(landing), _) => {
                    let line = landing.beside(across);
                    let [_, turns @ .., end] = line.as_slice() else {
                        continue;
                    };
                    let height = level(landing);
                    path.extend(turns.iter().map(|&[x, y]| [x, y, height]));
                    // From the last turn to the first riser.
                    let room = turns.last().map_or(0.0, |&turn| distance(turn, *end));
                    let bend = slope.along(height);
                    path.push(if -bend < room {
                        at(bend, height)
                    } else {
                        at(-room, slope.at(-room))
                    });
                }
                // The landing is the first step.
                (None, Some(landing)) if run.steps().is_empty() => {
                    path.push(at(0.0, level(landing)));
                    continue;
                }
                (None, _) => path.push(at(-nosing, slope.at(-nosing))),
            }
            path.push(match after {
                Some(landing) => {
                    let line = landing.beside(across);
                    let end = run.length() + distance(line[0], line[1]);
                    let height = level(landing);
                    at(slope.along(height).min(end), height)
                }
                None => at(run.length(), slope.at(run.length())),
            });
        }
        path
    }
}

/// `path` with every piece as long as the cuts at its ends need for a rail of `radius`, so that
/// they do not meet inside it: one that is shorter becomes a corner in its middle, or at the end
/// of the rail the end itself. A piece between two turns that together lead back keeps its length
/// where its mitres just touch: as one corner the rail would run back into itself.
fn without_short_pieces(mut path: Vec<Place>, radius: f64) -> Vec<Place> {
    while path.len() > 2 {
        let cuts = cuts(&path);
        let leads_back = |index: usize| {
            index > 0
                && index + 2 < path.len()
                && dot(
                    unit(minus(path[index], path[index - 1])),
                    unit(minus(path[index + 2], path[index + 1])),
                ) < -0.5
        };
        let short = path
            .windows(2)
            .enumerate()
            .map(|(index, ends)| (index, ends, length_between(ends[0], ends[1])))
            .filter(|&(index, ends, length)| {
                // How far each cut shifts along the piece per metre off its axis.
                let direction = unit(minus(ends[1], ends[0]));
                let [from, to] = [cuts[index], cuts[index + 1]]
                    .map(|cut| cut.map(|part| part / dot(direction, cut)));
                let rest = length - radius * size(minus(to, from));
                let least = if leads_back(index) {
                    -NO_LENGTH
                } else {
                    LEAST_REST
                };
                length <= NO_LENGTH || rest < least
            })
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(index, ..)| index);
        let Some(index) = short else {
            break;
        };
        if index == 0 {
            path.remove(1);
        } else if index + 2 == path.len() {
            path.remove(index);
        } else {
            let to = path.remove(index + 1);
            let from = path[index];
            path[index] = [0, 1, 2].map(|axis| (from[axis] + to[axis]) / 2.0);
        }
    }
    path
}

/// See [`StairRail::cuts`].
fn cuts(path: &[Place]) -> Vec<Place> {
    let directions: Vec<Place> = path
        .windows(2)
        .map(|ends| unit(minus(ends[1], ends[0])))
        .collect();
    let (Some(&first), Some(&last)) = (directions.first(), directions.last()) else {
        return Vec::new();
    };
    let upright = |[x, y, z]: Place| {
        if x.hypot(y) > NO_LENGTH {
            unit([x, y, 0.0])
        } else {
            [x, y, z]
        }
    };
    let mitres = directions
        .windows(2)
        .map(|pair| unit([0, 1, 2].map(|axis| pair[0][axis] + pair[1][axis])));
    std::iter::once(upright(first))
        .chain(mitres)
        .chain([upright(last)])
        .collect()
}

fn minus(a: Place, b: Place) -> Place {
    [0, 1, 2].map(|axis| a[axis] - b[axis])
}

fn dot(a: Place, b: Place) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn size(vector: Place) -> f64 {
    dot(vector, vector).sqrt()
}

fn unit(vector: Place) -> Place {
    let size = size(vector);
    vector.map(|part| part / size)
}

fn length_between(from: Place, to: Place) -> f64 {
    size(minus(to, from))
}
