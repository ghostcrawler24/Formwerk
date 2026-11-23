//! „Subblock darf herausragen, muss seinen Host berühren“ (ADR 0018, #432): a window or door
//! may reach beyond the length and the height of its wall; in which directions it does is a
//! derived value of the opening, like its quantities, never stored and no Validation Error or
//! Warning. Only a Subblock that has no point in common with its host is an error
//! (`subblockDetached`, checked in `mod.rs`). Both work on a part of the Subblock, the area it
//! covers in the unrolled side of its wall, so that a Subblock of several parts can ask each.

use serde_json::Value;

use super::Coverage;
use crate::ProjectSnapshot;
use crate::component::door::pocket;
use crate::numerical_interpretation::{resolved_wall_height, wall_axis_length};
use crate::representation::object_host_reference;

/// A part reaches beyond its wall, and does not touch it, only by more than this many metres,
/// so that one brought exactly to the edge by „In Wand einpassen“ (#347), or touching it at an
/// edge or corner, does neither, also after rounding.
const FIT_TOLERANCE: f64 = 1e-9;

/// A direction in which a Subblock reaches beyond its wall: above its top, below its bottom,
/// before the start or past the end of its axis (along the arc of an arc wall).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Protrusion {
    Top,
    Bottom,
    Start,
    End,
}

impl Protrusion {
    /// The name of the direction in the overview of the AI: `top`, `bottom`, `start` or `end`.
    pub fn value(self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Bottom => "bottom",
            Self::Start => "start",
            Self::End => "end",
        }
    }
}

/// The area of a wall a part of a Subblock is measured against: its length along the axis (on
/// an arc along the arc) and its height above its floor (metres).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct HostArea {
    pub(super) length: f64,
    pub(super) height: f64,
}

impl HostArea {
    /// The area of the wall `host_json`; `None` if its axis or height is unreadable (a
    /// Validation Error of the wall itself).
    pub(super) fn of(snapshot: &ProjectSnapshot, host_json: &Value) -> Option<Self> {
        Some(Self {
            length: wall_axis_length(host_json)?,
            height: resolved_wall_height(snapshot, host_json)?,
        })
    }

    /// The directions in which the part `coverage` reaches beyond the area, in the order top,
    /// bottom, start, end; empty for one that lies whole in it.
    pub(super) fn protrusions(&self, coverage: &Coverage) -> Vec<Protrusion> {
        [
            (
                coverage.up[1] > self.height + FIT_TOLERANCE,
                Protrusion::Top,
            ),
            (coverage.up[0] < -FIT_TOLERANCE, Protrusion::Bottom),
            (coverage.along[0] < -FIT_TOLERANCE, Protrusion::Start),
            (
                coverage.along[1] > self.length + FIT_TOLERANCE,
                Protrusion::End,
            ),
        ]
        .into_iter()
        .filter_map(|(beyond, direction)| beyond.then_some(direction))
        .collect()
    }

    /// Whether the part `coverage` has at least one point in common with the area; touching
    /// it at an edge or a corner is enough.
    pub(super) fn touches(&self, coverage: &Coverage) -> bool {
        let common = |[from, to]: [f64; 2], extent: f64| {
            from <= extent + FIT_TOLERANCE && to >= -FIT_TOLERANCE
        };
        common(coverage.along, self.length) && common(coverage.up, self.height)
    }
}

/// The directions in which the opening `json` reaches beyond its host wall, in the order top,
/// bottom, start, end, with those of the pocket of a pocket door (#443); empty for one that lies
/// whole in it and for one whose wall or rough opening is unreadable.
pub(crate) fn protrudes(snapshot: &ProjectSnapshot, json: &Value) -> Vec<Protrusion> {
    let host_json = object_host_reference(json)
        .and_then(|host| snapshot.first_object(host))
        .and_then(|host| snapshot.record(host.record_path()))
        .and_then(|record| record.json());
    host_json
        .and_then(|host_json| {
            let area = HostArea::of(snapshot, host_json)?;
            let coverage = Coverage::of(snapshot, host_json, json)?;
            let mut directions = area.protrusions(&coverage);
            // The pocket of a pocket door reaches beyond the wall like the door (#443).
            if let Some(pocket) = pocket::coverage(snapshot, json, &coverage) {
                directions.extend(area.protrusions(&pocket));
                directions.sort();
                directions.dedup();
            }
            Some(directions)
        })
        .unwrap_or_default()
}
