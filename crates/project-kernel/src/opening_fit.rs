//! „In Wand einpassen“ (#347): a window or door that reaches beyond its wall (allowed, the
//! derived value `protrudes`, ADR 0018) or no longer touches it (the Validation Error
//! `subblockDetached`) is brought into it. Its centre is shifted into the range where
//! the opening lies within the length of the wall, and its height above the floor into the
//! range within the height of the wall (at the fixed edge of its anchor and measured from its
//! reference, `height.rs`); only an opening wider or taller than the wall is
//! shrunk, to the wall, round its middle. Its anchor and everything else stay. An overlap with
//! another opening afterwards blocks the change, the validation of the project says so. A pocket
//! door is fitted with its pocket (#443): the two together are brought into the length of the
//! wall, and only its opening is narrowed where they are longer than the wall.

use serde_json::Value;

use crate::component::door::pocket::PocketLeaf;
use crate::component::opening::height::fit_into_height;
use crate::connection::RecordEdits;
use crate::numerical_interpretation::{
    json_number, resolved_wall_height, round_coordinate, wall_axis_length,
};
use crate::representation::object_host_reference;
use crate::{ChangedRecord, ComponentKind, ProjectKernelError, ProjectSnapshot};

const CENTER: &str = "/parameters/opening/centerDistanceAlongHost";
const WIDTH: &str = "/parameters/opening/width";

/// The records of „In Wand einpassen“ for the openings `ids`, one per opening that does not
/// fit its wall; an opening that fits stays as it is.
///
/// No ID and an ID that is no window or door of the project are a
/// [`ProjectKernelError::InvalidChange`]; so is an opening whose wall or size is unreadable.
pub(crate) fn fit_openings(
    snapshot: &ProjectSnapshot,
    ids: &[String],
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    if ids.is_empty() {
        return Err(ProjectKernelError::invalid_change(
            "at least one opening must be fitted into its wall",
        ));
    }
    let mut edits = RecordEdits::new(snapshot);
    for id in ids {
        let object = snapshot
            .objects()
            .iter()
            .find(|object| {
                object.id() == id
                    && matches!(object.kind(), ComponentKind::Window | ComponentKind::Door)
            })
            .ok_or_else(|| {
                ProjectKernelError::invalid_change(format!(
                    "{id} is no window or door of the project"
                ))
            })?;
        let unreadable = || {
            ProjectKernelError::invalid_change(format!(
                "{id} and its wall cannot be read to fit it into the wall"
            ))
        };
        let wall = snapshot
            .record(object.record_path())
            .and_then(|record| record.json())
            .and_then(object_host_reference)
            .and_then(|host| snapshot.first_object(host))
            .and_then(|host| snapshot.record(host.record_path()))
            .and_then(|record| record.json())
            .ok_or_else(unreadable)?;
        let (length, wall_height) = wall_axis_length(wall)
            .zip(resolved_wall_height(snapshot, wall))
            .ok_or_else(unreadable)?;
        let pocket = snapshot
            .record(object.record_path())
            .and_then(|record| record.json())
            .and_then(|json| PocketLeaf::of(snapshot, json));
        let json = edits.object_mut(id).ok_or_else(unreadable)?;
        let read = |json: &Value, pointer: &str| json.pointer(pointer).and_then(Value::as_f64);
        let (Some(center), Some(width)) = (read(json, CENTER), read(json, WIDTH)) else {
            return Err(unreadable());
        };
        let [center, width] = pocket
            .and_then(|pocket| pocket.fitted(length))
            .unwrap_or_else(|| fitted(center, width, length));
        set(json, CENTER, center);
        set(json, WIDTH, width);
        // Height and heights above the floor, at the fixed edge of the anchor.
        fit_into_height(snapshot, wall, json, wall_height).ok_or_else(unreadable)?;
    }
    let mut records = edits.into_changed_records();
    records.retain(|record| record.before() != record.after());
    Ok(records)
}

/// The middle and the extent of a span of `extent` round `middle` brought into `0 ..= limit`:
/// shifted if it is shorter than `limit`, else as long as it and round its middle.
fn fitted(middle: f64, extent: f64, limit: f64) -> [f64; 2] {
    if extent >= limit {
        [limit / 2.0, limit]
    } else {
        [middle.clamp(extent / 2.0, limit - extent / 2.0), extent]
    }
}

/// `value`, rounded to 1e-9 m, at `pointer` of `json`; a number that is already the same is
/// not written, so that a file that fits stays byte for byte as it is.
fn set(json: &mut Value, pointer: &str, value: f64) {
    let Some(old) = json.pointer(pointer).and_then(Value::as_f64) else {
        return;
    };
    let value = round_coordinate(value);
    if (old - value).abs() > 1e-9 {
        *json.pointer_mut(pointer).expect("the pointer was read") = json_number(value);
    }
}
