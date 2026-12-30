//! What runs along a side of a stair over all its runs and landings (#607): its stringers. The
//! handrail, which is round and is not cut off at the floors, has a way of its own
//! (`handrail.rs`). A [`Band`] keeps its place across the stair and its height above the
//! front edges of the steps; here alone stands how it gets from a run onto a landing and on.
//!
//! **Runs.** Its edges lie parallel to the line through the front edges of the steps, which
//! rises to the height of the landing or floor the run leads onto at its last riser.
//!
//! **Landings.** There it runs level round the turns, its upper edge as far above the landing as
//! above the steps. The next run stands a riser higher, so that the band begins to rise one
//! going before its first riser. Where one of its two sides has no room for that before or
//! after the turn, e.g. at the inner edge of a stair, it is a post on the landing: from the
//! lower edge of the band that arrives up to the upper edge of the one that leaves. Where the one
//! that leaves is so low that it would begin above the landing beside the first riser, it stands
//! on the landing with a foot as long as it is thick: post and riser board would otherwise touch
//! in a line only, and the stair be no closed body.
//!
//! **Floors.** Nothing of it lies below the floor the stair begins on or above the one it leads
//! to; at the Austritt it ends upright.

use super::layout::{StairLanding, StairLayout, StairRun, ring};
use super::parts::{
    NO_LENGTH, Slope, StairFace, StairLevel, StairPart, StairSection, without_short_edges,
};
use crate::plane::{Point, add, distance, scale, sub};

/// A band along a stair, lengths in metres.
pub(super) struct Band<'s> {
    pub layout: &'s StairLayout,
    /// From and to where it lies beside the Walking Line, positive to the left.
    pub across: [f64; 2],
    /// How far its upper edge lies above the front edges of the steps, upright.
    pub above: f64,
    /// Its height, across the slope on a run and upright on a landing.
    pub height: f64,
    /// How far before the first riser of the stair it begins.
    pub before: f64,
    /// What all its faces are.
    pub face: StairFace,
}

/// The upper and the lower edge of a band along a run, lengths along it from its first riser.
struct Edges {
    upper: Slope,
    lower: Slope,
    going: f64,
    length: f64,
}

/// How a band gets over a landing.
struct Joint {
    /// How far the band goes on as that of the run before beyond its last riser, and begins as
    /// that of the run after before its first one.
    tail: f64,
    lead: f64,
    /// Its lower and its upper edge on the landing.
    heights: [f64; 2],
    /// Whether both edges run on level from the runs.
    level: bool,
    /// The height of the landing where the run after begins on it with a foot.
    foot: Option<f64>,
}

impl Band<'_> {
    /// Its parts, which touch but never overlap: along each run, then on each landing.
    pub fn parts(&self) -> Vec<StairPart> {
        let runs = self.layout.runs();
        let edges: Vec<Edges> = runs
            .iter()
            .enumerate()
            .map(|(index, run)| self.edges(index, run))
            .collect();
        let landings = self.layout.landings();
        let joints: Vec<Joint> = landings
            .iter()
            .zip(edges.windows(2))
            .map(|(landing, edges)| self.joint(landing, &edges[0], &edges[1]))
            .collect();
        let along_runs = runs
            .iter()
            .zip(&edges)
            .enumerate()
            .map(|(index, (run, edges))| {
                let before = index.checked_sub(1).map(|before| &joints[before]);
                self.along_run(run, edges, before, joints.get(index))
            });
        let on_landings = landings
            .iter()
            .zip(&joints)
            .map(|(landing, joint)| self.on_landing(landing, joint));
        along_runs.chain(on_landings).flatten().collect()
    }

    /// Its edges along `run`, the one at `index`.
    fn edges(&self, index: usize, run: &StairRun) -> Edges {
        let layout = self.layout;
        let going = match run.steps().len() {
            0 => layout.going(),
            treads => run.length() / treads as f64,
        };
        let riser = (layout.top() - layout.base()) / f64::from(layout.riser_count());
        let rise = riser / going;
        let floor = index.checked_sub(1).map_or(layout.base(), |before| {
            layout.landings()[before].elevation()
        });
        let upper = floor + riser + self.above;
        let edge = |height: f64| Slope {
            start: 0.0,
            height,
            rise,
        };
        Edges {
            upper: edge(upper),
            lower: edge(upper - self.height * rise.hypot(1.0)),
            going,
            length: run.length(),
        }
    }

    /// `height`, or that of the floor it lies beyond.
    fn between_floors(&self, height: f64) -> f64 {
        height.clamp(self.layout.base(), self.layout.top())
    }

    /// How it gets over `landing` from the run with the edges `from` to that with `to`.
    fn joint(&self, landing: &StairLanding, from: &Edges, to: &Edges) -> Joint {
        let upper = landing.elevation() + self.above;
        let lower = upper - self.height;
        // Where the lower edges are level, too.
        let tail = (from.lower.along(lower) - from.length).max(0.0);
        let lead = to.going;
        let level = self.across.iter().all(|&offset| {
            let path = landing.beside(offset);
            let last = path.len() - 1;
            distance(path[0], path[1]) >= tail - NO_LENGTH
                && distance(path[last - 1], path[last]) >= lead - NO_LENGTH
        });
        let (tail, lead, heights) = if level {
            (tail, lead, [lower, upper])
        } else {
            (0.0, 0.0, [from.lower.at(from.length), to.upper.at(0.0)])
        };
        let gap = to.lower.at(0.0) - landing.elevation();
        let riser = to.lower.rise * to.going;
        Joint {
            tail,
            lead,
            heights: heights.map(|height| self.between_floors(height)),
            level,
            foot: (!level && gap > NO_LENGTH && gap < riser).then_some(landing.elevation()),
        }
    }

    /// Its part along `run`, between the landings with the joints `before` and `after`.
    fn along_run(
        &self,
        run: &StairRun,
        edges: &Edges,
        before: Option<&Joint>,
        after: Option<&Joint>,
    ) -> Option<StairPart> {
        let floors = [self.layout.base(), self.layout.top()];
        // Between which heights each edge follows the slope: beyond them it is level.
        let level = |joint: Option<&Joint>, edge: usize, floor: f64| {
            joint
                .filter(|joint| joint.level)
                .map_or(floor, |joint| joint.heights[edge])
        };
        let [lower, upper] = [0, 1].map(|edge| {
            [
                level(before, edge, floors[0]),
                level(after, edge, floors[1]),
            ]
        });
        let begin = before.map_or(-self.before, |joint| -joint.lead);
        let end = edges.length + after.map_or(0.0, |joint| joint.tail);
        // Not where all of it lies below the one floor or above the other.
        let begin = if before.is_some_and(|joint| joint.level) {
            begin
        } else {
            begin.max(edges.upper.along(floors[0]))
        };
        let end = if after.is_some_and(|joint| joint.level) {
            end
        } else {
            end.min(edges.lower.along(floors[1]))
        };
        if end - begin <= NO_LENGTH {
            return None;
        }
        let along = |slope: &Slope, [low, high]: [f64; 2]| {
            let bends = [low, high]
                .map(|height| [slope.along(height), height])
                .into_iter()
                .filter(|bend| bend[0] - begin > NO_LENGTH && end - bend[0] > NO_LENGTH);
            let at = |along: f64| [along, slope.at(along).clamp(low, high)];
            std::iter::once(at(begin))
                .chain(bends)
                .chain([at(end)])
                .collect::<Vec<Point>>()
        };
        let mut under = along(&edges.lower, lower);
        if let Some(landing) = before.and_then(|joint| joint.foot) {
            let thickness = self.across[1] - self.across[0];
            let foot = begin + thickness.min(edges.going).min(end - begin);
            let feet = [
                [begin, landing],
                [foot, landing],
                [foot, edges.lower.at(foot)],
            ];
            under.splice(..1, feet);
        }
        let corners = under
            .into_iter()
            .chain(along(&edges.upper, upper).into_iter().rev());
        Some(StairPart::Section(StairSection {
            origin: run.start(),
            direction: run.direction(),
            across: self.across,
            corners: without_short_edges(corners.map(|corner| (corner, self.face)).collect()),
            sides: self.face,
        }))
    }

    /// Its part on `landing`, round the turns between the parts along the runs.
    fn on_landing(&self, landing: &StairLanding, joint: &Joint) -> Option<StairPart> {
        let [bottom, top] = joint.heights;
        if top - bottom <= NO_LENGTH {
            return None;
        }
        let [right, left] = self.across.map(|offset| {
            let mut path = landing.beside(offset);
            let last = path.len() - 1;
            let ends = [
                towards(path[0], path[1], joint.tail),
                towards(path[last], path[last - 1], joint.lead),
            ];
            [path[0], path[last]] = ends;
            path
        });
        Some(StairPart::Level(StairLevel {
            outline: ring(right.into_iter().chain(left.into_iter().rev()))
                .into_iter()
                .map(|corner| (corner, self.face))
                .collect(),
            heights: [bottom, top],
            bottom: self.face,
            top: self.face,
        }))
    }
}

/// The point `length` from `from` towards `to`, at most at `to`.
fn towards(from: Point, to: Point, length: f64) -> Point {
    let whole = distance(from, to);
    if whole <= length {
        return to;
    }
    add(from, scale(sub(to, from), length / whole))
}
