//! „In andere Wand verschieben“ (#338): a window or door changes its host wall. It keeps its
//! ID and its values; `references.hostRef` names the new wall, its file goes into the folder
//! of that wall (a rename in Git, the old file is gone), with those of all that sits in it at
//! any depth, and its centre along the new wall is given. If the new wall runs the other way than the old one, the sides swap, so that the
//! side in the room stays: outside stays outside, the hinge stays where it is in the room.
//! Overlap with an opening of the new wall and not touching it are Validation Errors that
//! block the change; reaching beyond it is allowed (ADR 0018). The validation of the project
//! does both.

use serde_json::Value;

use crate::connection::RecordEdits;
use crate::numerical_interpretation::{json_number, round_coordinate};
use crate::{ChangedRecord, ComponentKind, ProjectKernelError, ProjectSnapshot};

/// The new host and the new centre of one opening.
#[derive(Debug, Clone, PartialEq)]
pub struct OpeningRehost {
    /// ID of the window or door.
    pub entity_id: String,
    /// ID of the wall that hosts it from now on.
    pub host_ref: String,
    /// The distance of its centre from the start of the axis of the new wall, in metres.
    pub center_distance: f64,
}

/// The parameters that name a side of the wall, as `left` or `right`.
const SIDES: [&str; 4] = ["exteriorSide", "hingeSide", "swingSide", "slideTo"];

/// The records of „In andere Wand verschieben“ `rehost`: the opening and what sits in it in the
/// folder of the new wall, their old records deleted.
///
/// An ID that is no window or door, a host that is no wall with an axis in plan and a centre
/// that is not finite are a [`ProjectKernelError::InvalidChange`].
pub(crate) fn rehost_opening(
    snapshot: &ProjectSnapshot,
    rehost: &OpeningRehost,
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    let OpeningRehost {
        entity_id,
        host_ref,
        center_distance,
    } = rehost;
    let object = snapshot
        .objects_with_id(entity_id)
        .find(|object| matches!(object.kind(), ComponentKind::Window | ComponentKind::Door))
        .ok_or_else(|| {
            ProjectKernelError::invalid_change(format!(
                "{entity_id} is no window or door of the project"
            ))
        })?;
    if snapshot
        .first_object(host_ref)
        .is_none_or(|host| host.kind() != &ComponentKind::Wall)
    {
        return Err(ProjectKernelError::invalid_change(format!(
            "opening host {host_ref} is no wall of the project"
        )));
    }
    if !center_distance.is_finite() {
        return Err(ProjectKernelError::invalid_change(format!(
            "the centre of {entity_id} must be finite, not {center_distance}"
        )));
    }
    let mut edits = RecordEdits::new(snapshot);
    let old_host = object.host_reference().map(str::to_string);
    let opposite = match old_host.as_deref() {
        Some(old) if old != host_ref => {
            let [old_start, old_end] = edits.plan_axis(old)?;
            let [new_start, new_end] = edits.plan_axis(host_ref)?;
            let dot = (old_end[0] - old_start[0]) * (new_end[0] - new_start[0])
                + (old_end[1] - old_start[1]) * (new_end[1] - new_start[1]);
            dot < 0.0
        }
        _ => false,
    };
    let json = edits.object_mut(entity_id).ok_or_else(|| {
        ProjectKernelError::invalid_change(format!("{entity_id} has no readable record"))
    })?;
    *json.pointer_mut("/references/hostRef").ok_or_else(|| {
        ProjectKernelError::invalid_change(format!("{entity_id} has no references.hostRef"))
    })? = Value::from(host_ref.as_str());
    *json
        .pointer_mut("/parameters/opening/centerDistanceAlongHost")
        .ok_or_else(|| {
            ProjectKernelError::invalid_change(format!(
                "{entity_id} has no parameters.opening.centerDistanceAlongHost"
            ))
        })? = json_number(round_coordinate(*center_distance));
    if opposite {
        for key in SIDES {
            if let Some(side) = json.pointer_mut(&format!("/parameters/{key}")) {
                match side.as_str() {
                    Some("left") => *side = Value::from("right"),
                    Some("right") => *side = Value::from("left"),
                    _ => {}
                }
            }
        }
    }
    let unchanged = snapshot
        .record(object.record_path())
        .and_then(|record| record.json())
        == Some(&*json);
    edits.move_into_folder_of(object, host_ref);
    let records = edits.into_changed_records();
    if unchanged && records.len() == 1 {
        return Ok(Vec::new());
    }
    Ok(records)
}
