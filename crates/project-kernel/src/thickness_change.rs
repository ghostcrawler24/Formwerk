//! „Dicke ändern“: a wall gets a new total thickness. Only `parameters.thickness` of its
//! record changes; the axis, which is its reference line, stays where it is, and so do its
//! connections, the Subblocks it hosts and every field the kernel does not know.

use serde_json::Value;

use crate::connection::RecordEdits;
use crate::numerical_interpretation::json_number;
use crate::{ChangedRecord, ProjectKernelError, ProjectSnapshot};

/// The record of the wall `wall_id` with the thickness `thickness`, in metres. An ID that is
/// no 3D Object, a component that is no wall and a wall record without `parameters` are a
/// [`ProjectKernelError::InvalidChange`] naming the ID. A thickness of zero or less is
/// written as it is and one that is not finite as `null`, which validation blocks.
pub(crate) fn change_thickness(
    snapshot: &ProjectSnapshot,
    wall_id: &str,
    thickness: f64,
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    if snapshot.first_object(wall_id).is_none() {
        return Err(ProjectKernelError::invalid_change(format!(
            "{wall_id} is no 3D Object of the project"
        )));
    }
    let mut edits = RecordEdits::new(snapshot);
    let Some(wall) = edits
        .object_mut(wall_id)
        .filter(|json| json.get("type").and_then(Value::as_str) == Some("wall"))
    else {
        return Err(ProjectKernelError::invalid_change(format!(
            "{wall_id} is no wall"
        )));
    };
    let Some(parameters) = wall.get_mut("parameters").and_then(Value::as_object_mut) else {
        return Err(ProjectKernelError::invalid_change(format!(
            "{wall_id} has no parameters to change"
        )));
    };
    parameters.insert("thickness".to_string(), json_number(thickness));
    Ok(edits.into_changed_records())
}
