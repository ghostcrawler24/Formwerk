//! „Öffnung multiplizieren“ (#339): `n` copies of a window or door along its wall. Each copy
//! is a Subblock of its own with a new ID, in the folder of the wall; only its centre
//! (`parameters.opening.centerDistanceAlongHost`) differs from the original, copy `i` lies at
//! `i` spacings. What sits in the opening, at any depth, is copied into each copy
//! (`component_copies.rs`). A copy that does not touch its wall or overlaps another opening is a
//! Validation Error that blocks the whole change; one that reaches beyond it is allowed
//! (ADR 0018). The validation of the project does both.

use crate::component_copies::copy_round;
use crate::id_counters::IdAssignment;
use crate::numerical_interpretation::{json_number, round_coordinate};
use crate::writing::format_project_record;
use crate::{ChangedRecord, ComponentKind, ProjectKernelError, ProjectSnapshot};

/// Input of „Öffnung multiplizieren“, in metres.
#[derive(Debug, Clone, PartialEq)]
pub struct MultiplyOpening {
    /// ID of the window or door to copy.
    pub entity_id: String,
    /// The number of copies, at least one.
    pub count: u32,
    /// The distance between two copies along the axis of the wall, and from the original to
    /// the first copy; negative towards the start of the axis.
    pub distance: f64,
}

const CENTER: &str = "/parameters/opening/centerDistanceAlongHost";

/// „Öffnung multiplizieren“: the IDs of the copies, each followed by those of the copies of
/// what sits in it, and their records next to the original, with `id-counters.json`.
///
/// An ID that is no window or door of the project, no copy at all, a distance that is not
/// finite and an opening without a readable centre are a
/// [`ProjectKernelError::InvalidChange`].
pub(crate) fn multiply_opening(
    snapshot: &ProjectSnapshot,
    multiply: &MultiplyOpening,
) -> Result<(Vec<String>, Vec<ChangedRecord>), ProjectKernelError> {
    let MultiplyOpening {
        entity_id,
        count,
        distance,
    } = multiply;
    let object = snapshot
        .objects_with_id(entity_id)
        .find(|object| matches!(object.kind(), ComponentKind::Window | ComponentKind::Door))
        .ok_or_else(|| {
            ProjectKernelError::invalid_change(format!(
                "{entity_id} is no window or door of the project"
            ))
        })?;
    if *count == 0 {
        return Err(ProjectKernelError::invalid_change(
            "at least one copy of the opening must be made",
        ));
    }
    if !distance.is_finite() {
        return Err(ProjectKernelError::invalid_change(format!(
            "the distance of the copies must be finite, not {distance}"
        )));
    }
    let original = snapshot
        .record(object.record_path())
        .and_then(|record| record.json())
        .ok_or_else(|| {
            ProjectKernelError::invalid_change(format!("{entity_id} has no readable record"))
        })?;
    let center = original
        .pointer(CENTER)
        .and_then(serde_json::Value::as_f64)
        .ok_or_else(|| {
            ProjectKernelError::invalid_change(format!(
                "{entity_id} has no parameters.opening.centerDistanceAlongHost"
            ))
        })?;
    let mut ids = IdAssignment::new(snapshot);
    let mut new_ids = Vec::new();
    let mut records = Vec::new();
    for step in 1..=*count {
        let round = copy_round(snapshot, &[object], &mut ids, |copied| {
            let mut json = snapshot.record(copied.record_path())?.json()?.clone();
            if copied.id() == object.id() {
                *json.pointer_mut(CENTER)? =
                    json_number(round_coordinate(center + f64::from(step) * distance));
            }
            Some(json)
        });
        for copy in round {
            records.push(ChangedRecord::new(
                snapshot,
                copy.path,
                Some(format_project_record(&copy.json)),
            ));
            new_ids.push(copy.id);
        }
    }
    records.extend(ids.changed_record());
    Ok((new_ids, records))
}
