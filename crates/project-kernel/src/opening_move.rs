//! „Öffnung verschieben“ (#337): the centre of windows and doors moves along their wall.
//! Only `parameters.opening.centerDistanceAlongHost` of each file changes, rounded to 1e-9 m;
//! the side, the heights and the host stay. An opening that no longer touches its wall after
//! the move or overlaps another opening is a Validation Error that blocks the change; one
//! that reaches beyond it is allowed (ADR 0018). The validation of the project does both.

use crate::connection::RecordEdits;
use crate::numerical_interpretation::{json_number, round_coordinate};
use crate::{ChangedRecord, ComponentKind, ProjectKernelError, ProjectSnapshot};

/// The new centre of one opening, in metres.
#[derive(Debug, Clone, PartialEq)]
pub struct OpeningMove {
    /// ID of the window or door.
    pub entity_id: String,
    /// The distance of its centre from the start of the axis of its wall, along the axis.
    pub center_distance: f64,
}

const CENTER: &str = "/parameters/opening/centerDistanceAlongHost";

/// The records of „Öffnung verschieben“ `moves`, one per opening whose centre changes.
///
/// No move, an ID that is no window or door of the project, a centre that is not finite and an
/// opening without a readable centre are a [`ProjectKernelError::InvalidChange`].
pub(crate) fn move_openings(
    snapshot: &ProjectSnapshot,
    moves: &[OpeningMove],
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    if moves.is_empty() {
        return Err(ProjectKernelError::invalid_change(
            "at least one opening must be moved",
        ));
    }
    let mut edits = RecordEdits::new(snapshot);
    let mut changed = false;
    for OpeningMove {
        entity_id,
        center_distance,
    } in moves
    {
        let is_opening = snapshot.objects().iter().any(|object| {
            object.id() == entity_id
                && matches!(object.kind(), ComponentKind::Window | ComponentKind::Door)
        });
        if !is_opening {
            return Err(ProjectKernelError::invalid_change(format!(
                "{entity_id} is no window or door of the project"
            )));
        }
        if !center_distance.is_finite() {
            return Err(ProjectKernelError::invalid_change(format!(
                "the centre of {entity_id} must be finite, not {center_distance}"
            )));
        }
        let center = edits
            .object_mut(entity_id)
            .and_then(|json| json.pointer_mut(CENTER))
            .filter(|center| center.is_number())
            .ok_or_else(|| {
                ProjectKernelError::invalid_change(format!(
                    "{entity_id} has no parameters.opening.centerDistanceAlongHost"
                ))
            })?;
        let moved = json_number(round_coordinate(*center_distance));
        if *center != moved {
            *center = moved;
            changed = true;
        }
    }
    if !changed {
        return Ok(Vec::new());
    }
    Ok(edits.into_changed_records())
}
