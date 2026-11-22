//! The wall pocket (Wandtasche, #443) of a sliding door that runs into its wall (`slidingKind`
//! `pocket`): a cavity inside the wall beside the opening, on the side it runs to (`slideTo`),
//! as long as its leaf and as thick as the leaf and the clearance of the Project Settings
//! (`pocketClearance`) on either side, across the middle of the wall and as high as the
//! opening. The leaf closes against the far edge of the opening and stays by its overlap in the
//! pocket, so it is as long as the opening is wide and the overlap, and runs the width of the
//! opening into the pocket.
//!
//! The pocket belongs to the door: it reaches beyond its wall like the door (ADR 0018, the
//! derived value `protrudes`), touches it with the door, and „In Wand einpassen“ brings it into
//! the wall with the door (`fitted`). A pocket that overlaps another opening of the wall or the
//! pocket of another door (`pocketOverlap`) and a wall not thicker than the pocket
//! (`wallTooThinForPocket`) are Validation Errors.

use serde_json::Value;

use super::fields::{self, DOOR_KIND, OVERLAP, POCKET, SLIDE_TO, SLIDING, SLIDING_KIND};
use crate::component::opening::{Coverage, types};
use crate::component::wall::wall_faces;
use crate::component_kind::ComponentKind;
use crate::numerical_interpretation::{number_field, round_coordinate};
use crate::object_parameters::ParameterValue;
use crate::project_settings::project_settings;
use crate::representation::{object_host_reference, string_field};
use crate::validation::ValidationDiagnostic;
use crate::{ProjectRecord, ProjectSnapshot};

/// The code of the Validation Error „Wandtasche überschneidet eine Öffnung“ (#443).
const POCKET_OVERLAP: &str = "pocketOverlap";

/// The code of the Validation Error „Wand zu dünn für die Wandtasche“ (#443).
const WALL_TOO_THIN_FOR_POCKET: &str = "wallTooThinForPocket";

/// The wall is thicker than its pocket only by more than this many metres, so that one exactly
/// as thick, also after rounding, is not.
const TOLERANCE: f64 = 1e-9;

/// The leaf of a pocket door as its pocket needs it: the rough opening it closes, the side it
/// runs to and its overlap.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PocketLeaf {
    center: f64,
    width: f64,
    /// Whether it runs to the end of the axis of the wall (`slideTo` `right`).
    to_end: bool,
    overlap: f64,
}

impl PocketLeaf {
    /// The leaf of the pocket door `json`, with the values of its type (#344); `None` for a
    /// window, a hinged door, a sliding door in front of the wall and one without a readable
    /// rough opening.
    pub(crate) fn of(snapshot: &ProjectSnapshot, json: &Value) -> Option<Self> {
        let json = types::resolved(snapshot, json);
        let text = |key: &str| fields::value_of(key, &json);
        let is = |value: &str| Some(ParameterValue::Text(value.to_string()));
        if text(DOOR_KIND) != is(SLIDING) || text(SLIDING_KIND) != is(POCKET) {
            return None;
        }
        let opening = json.pointer("/parameters/opening")?;
        Some(Self {
            center: number_field(opening, "centerDistanceAlongHost")?,
            width: number_field(opening, "width")?,
            to_end: fields::side_of(SLIDE_TO, &json) == "right",
            overlap: fields::length_of(OVERLAP, &json),
        })
    }

    /// The length of the leaf: the width of the opening and the overlap.
    fn length(&self) -> f64 {
        self.width + self.overlap
    }

    /// From and to where the pocket lies along the axis of the wall (metres from its start),
    /// rounded to 1e-9 m: beside the opening on the side the leaf runs to, as long as the leaf.
    pub(crate) fn along(&self) -> [f64; 2] {
        let edge = if self.to_end {
            self.center + self.width / 2.0
        } else {
            self.center - self.width / 2.0 - self.length()
        };
        [edge, edge + self.length()].map(round_coordinate)
    }

    /// The centre and the width of the opening of „In Wand einpassen“ (#347) for a wall
    /// `length` long, so that the opening and its pocket together lie within it: shifted if
    /// they are shorter than the wall, else the opening narrowed so that both fill it; `None`
    /// for a wall shorter than the overlap, whose opening is fitted alone.
    pub(crate) fn fitted(&self, length: f64) -> Option<[f64; 2]> {
        let together = 2.0 * self.width + self.overlap;
        let [width, start] = if together >= length {
            let width = (length - self.overlap) / 2.0;
            if width <= 0.0 {
                return None;
            }
            [width, 0.0]
        } else {
            let [from, to] = self.along();
            let start = from.min(self.center - self.width / 2.0);
            let end = to.max(self.center + self.width / 2.0);
            [self.width, start.clamp(0.0, length - (end - start))]
        };
        let center = if self.to_end {
            start + width / 2.0
        } else {
            start + width + self.overlap + width / 2.0
        };
        Some([center, width])
    }
}

/// The area the pocket of the door `json` covers in the unrolled side of its wall, beside the
/// area `opening` of the door and as high; `None` for no pocket door.
pub(in crate::component) fn coverage(
    snapshot: &ProjectSnapshot,
    json: &Value,
    opening: &Coverage,
) -> Option<Coverage> {
    Some(Coverage {
        along: PocketLeaf::of(snapshot, json)?.along(),
        up: opening.up,
    })
}

/// How thick the pocket of the door `json` is: its leaf and the clearance of the Project
/// Settings on either side (metres, rounded to 1e-9 m).
fn thickness(snapshot: &ProjectSnapshot, json: &Value) -> f64 {
    let leaf = fields::length_of("leaf.thickness", &types::resolved(snapshot, json));
    round_coordinate(leaf + 2.0 * project_settings(snapshot).pocket_clearance)
}

/// The pocket of the door `json` in its wall `host_json`, with the values of its type: where it
/// lies along the axis (metres from its start), and across it, towards its left like the
/// faces of the wall, round the middle of the wall; `None` for no pocket door and for a wall
/// whose faces are unreadable.
pub(in crate::component) fn of(
    snapshot: &ProjectSnapshot,
    host_json: &Value,
    json: &Value,
) -> Option<([f64; 2], [f64; 2])> {
    let leaf = PocketLeaf::of(snapshot, json)?;
    let [right, left] = wall_faces(snapshot, host_json)?;
    let middle = (right + left) / 2.0;
    let half = thickness(snapshot, json) / 2.0;
    Some((
        leaf.along(),
        [middle - half, middle + half].map(round_coordinate),
    ))
}

/// The derivation input of the pocket of the door `json`: the clearance of the Project
/// Settings, which its pocket and the body of its wall follow; empty for no pocket door, so
/// that the cache key of another stays as it was.
pub(crate) fn derivation_input(snapshot: &ProjectSnapshot, json: &Value) -> String {
    if PocketLeaf::of(snapshot, json).is_none() {
        return String::new();
    }
    format!(
        "\n# pocket clearance {}",
        project_settings(snapshot).pocket_clearance
    )
}

/// The Validation Errors of the pocket of the door `json` (with the values of its type) in its
/// wall: `wallTooThinForPocket` for a wall not thicker than the pocket, and `pocketOverlap` for
/// each other opening of the wall the pocket overlaps, and for each pocket of another door
/// with a smaller ID it overlaps, so that a pair of pockets is reported once. None for no
/// pocket door.
pub(super) fn errors(
    snapshot: &ProjectSnapshot,
    record: &ProjectRecord,
    json: &Value,
) -> Vec<ValidationDiagnostic> {
    let mut diagnostics = Vec::new();
    let Some(host_ref) = object_host_reference(json) else {
        return diagnostics;
    };
    let Some(host_json) = snapshot
        .last_object(host_ref)
        .and_then(|host| snapshot.record(host.record_path()))
        .and_then(ProjectRecord::json)
    else {
        return diagnostics;
    };
    let Some(opening) = Coverage::of(snapshot, host_json, json) else {
        return diagnostics;
    };
    let Some(pocket) = coverage(snapshot, json, &opening) else {
        return diagnostics;
    };
    let id = string_field(json, "id").unwrap_or("<unknown>");
    let error = |code: &'static str, message: String| {
        ValidationDiagnostic::error(Some(record.relative_path().to_path_buf()), message)
            .with_code(code)
    };

    if let Some([right, left]) = wall_faces(snapshot, host_json) {
        let [needed, wall] = [thickness(snapshot, json), round_coordinate(left - right)];
        if wall <= needed + TOLERANCE {
            diagnostics.push(error(
                WALL_TOO_THIN_FOR_POCKET,
                format!(
                    "door {id} needs a pocket {needed} m thick in its wall {host_ref}, which is only {wall} m thick"
                ),
            ));
        }
    }

    // Only the 3D Objects of the same wall, like the overlap of the openings (`opening/mod.rs`).
    let others = snapshot
        .objects()
        .iter()
        .filter(|object| object.host_reference() == Some(host_ref))
        .filter_map(|object| snapshot.record(object.record_path()));
    for other_record in others {
        let Some(other) = other_record.json() else {
            continue;
        };
        let other_kind = ComponentKind::of_record(other);
        let other_id = string_field(other, "id").unwrap_or("<unknown>");
        if !other_kind.is_hosted_opening()
            || string_field(other, "role") != Some("subblock")
            || other_record.relative_path() == record.relative_path()
        {
            continue;
        }
        let Some(other_opening) = Coverage::of(snapshot, host_json, other) else {
            continue;
        };
        if pocket.overlaps(&other_opening) {
            diagnostics.push(error(
                POCKET_OVERLAP,
                format!(
                    "the pocket of door {id} overlaps {} opening {other_id}",
                    other_kind.record_text()
                ),
            ));
        } else if other_id < id
            && coverage(snapshot, other, &other_opening)
                .is_some_and(|other_pocket| pocket.overlaps(&other_pocket))
        {
            diagnostics.push(error(
                POCKET_OVERLAP,
                format!("the pocket of door {id} overlaps the pocket of door {other_id}"),
            ));
        }
    }
    diagnostics
}
