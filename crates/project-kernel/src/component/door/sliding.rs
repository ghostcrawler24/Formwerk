//! The check of a sliding door (Schiebetür, #442): its leaf runs in front of the wall, on the
//! side of the wall it is given, from the closed position to the open one, and it may run over
//! the end of the wall, e.g. at a free edge of the wall. That is no error that blocks, only the
//! warning `slideBeyondWall`, which the user may leave be. The distance the leaf runs is that of
//! [`travel`], which the floor plan of the door draws too (`Sliding::travel`).

use serde_json::Value;

use super::fields::{self, OVERLAP, POCKET, SLIDE_TO, SLIDING, SLIDING_KIND};
use crate::numerical_interpretation::{number_field, round_coordinate, wall_axis_length};
use crate::object_parameters::ParameterValue;
use crate::representation::{object_host_reference, string_field};
use crate::validation::ValidationDiagnostic;
use crate::{ProjectRecord, ProjectSnapshot};

/// The code of the warning „Schiebetür läuft über das Wandende“ (#442).
const SLIDE_BEYOND_WALL: &str = "slideBeyondWall";

/// The leaf runs beyond the wall only by more than this many metres, so that one that stops at
/// its end, also after rounding, does not.
const TOLERANCE: f64 = 1e-9;

/// How far the leaf of a sliding door runs for a rough opening `opening_width` wide and an
/// `overlap` of its leaf: the width of the opening and the overlap, rounded to 1e-9 m. The
/// leaf is `opening_width` + 2 `overlap` wide, so that its edge reaches the edge of the opening
/// where it has run that far.
pub(in crate::component) fn travel(opening_width: f64, overlap: f64) -> f64 {
    round_coordinate(opening_width + overlap)
}

/// The warning `slideBeyondWall` for the sliding door `json` if its leaf, from where it is
/// closed to where it has run, leaves the length of the axis of its wall (on an arc wall along
/// the arc); none for another door, a pocket door (#443) and one without a readable wall or
/// rough opening.
pub(super) fn beyond_wall(
    snapshot: &ProjectSnapshot,
    record: &ProjectRecord,
    json: &Value,
) -> Option<ValidationDiagnostic> {
    if fields::value_of(fields::DOOR_KIND, json) != Some(ParameterValue::Text(SLIDING.to_string()))
    {
        return None;
    }
    // The leaf of a pocket door runs into its pocket, which reaches beyond the wall like the
    // door (#443).
    if fields::value_of(SLIDING_KIND, json) == Some(ParameterValue::Text(POCKET.to_string())) {
        return None;
    }
    let opening = json.pointer("/parameters/opening")?;
    let centre = number_field(opening, "centerDistanceAlongHost")?;
    let width = number_field(opening, "width")?;
    let overlap = fields::length_of(OVERLAP, json);
    let left = fields::value_of(SLIDE_TO, json) != Some(ParameterValue::Text("right".to_string()));
    let closed = [
        centre - width / 2.0 - overlap,
        centre + width / 2.0 + overlap,
    ];
    let shift = travel(width, overlap) * if left { -1.0 } else { 1.0 };
    let run = [
        closed[0].min(closed[0] + shift),
        closed[1].max(closed[1] + shift),
    ]
    .map(round_coordinate);
    let host = object_host_reference(json)?;
    let host_json = snapshot
        .first_object(host)
        .and_then(|host| snapshot.record(host.record_path()))
        .and_then(ProjectRecord::json)?;
    let length = wall_axis_length(host_json)?;
    (run[0] < -TOLERANCE || run[1] > length + TOLERANCE).then(|| {
        let id = string_field(json, "id").unwrap_or("<unknown>");
        ValidationDiagnostic::warning(
            Some(record.relative_path().to_path_buf()),
            format!(
                "door {id} slides beyond its wall {host}: its leaf runs from {} m to {} m of {} m",
                run[0],
                run[1],
                round_coordinate(length)
            ),
        )
        .with_code(SLIDE_BEYOND_WALL)
    })
}
