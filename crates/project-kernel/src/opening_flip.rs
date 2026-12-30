//! „Links/rechts spiegeln“ und „Aufschlag wechseln“ (#342): the settings of windows and doors
//! change like in „Einstellungen ändern“, but under a title of their own. Mirroring a door
//! swaps its hinge side (`hingeSide`), mirroring a window mirrors its division with the hinge
//! of every field and its frame widths, as when its wall is mirrored
//! (`component/opening/mirror.rs`); changing the swing swaps the swing side (`swingSide`) of a
//! door. The direction after DIN is computed from the sides and follows by itself. A sliding
//! door has no hinge (#442): mirroring it swaps its direction (`slideTo`), the wall side it runs
//! on is its swing side.

use serde_json::Value;

use crate::component::door::fields::{HINGE_SIDE, SWING_SIDE};
use crate::component::opening::details::{edit_values, own_values};
use crate::component::opening::mirror::{mirror, side_that_mirrors};
use crate::component::types;
use crate::connection::RecordEdits;
use crate::{ChangedRecord, ComponentKind, ProjectKernelError, ProjectSnapshot};

/// What is flipped on the windows and doors of an [`OpeningFlip`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpeningFlipKind {
    /// „Links/rechts spiegeln“: the hinge side of a door, the hinges of the fields of a window.
    Hinge,
    /// „Aufschlag wechseln“: the wall side a door swings to. Only doors have one.
    Swing,
}

/// The windows and doors to flip, and what to flip.
#[derive(Debug, Clone, PartialEq)]
pub struct OpeningFlip {
    /// IDs of the windows and doors.
    pub entity_ids: Vec<String>,
    /// What is flipped.
    pub flip: OpeningFlipKind,
}

/// The records of the flip `flip`, one per opening.
///
/// No ID, an ID that is no window or door of the project, a swing of a window and a door
/// without the side to swap are a [`ProjectKernelError::InvalidChange`].
pub(crate) fn flip_openings(
    snapshot: &ProjectSnapshot,
    flip: &OpeningFlip,
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    if flip.entity_ids.is_empty() {
        return Err(ProjectKernelError::invalid_change(
            "at least one opening must be flipped",
        ));
    }
    let mut edits = RecordEdits::new(snapshot);
    for entity_id in &flip.entity_ids {
        let object = snapshot
            .first_object(entity_id)
            .filter(|object| matches!(object.kind(), ComponentKind::Window | ComponentKind::Door))
            .ok_or_else(|| {
                ProjectKernelError::invalid_change(format!(
                    "{entity_id} is no window or door of the project"
                ))
            })?;
        let kind = object.kind().clone();
        // Edited on a copy and written only if it differs, so that an opening with nothing to
        // flip is no change.
        let before = snapshot
            .record(object.record_path())
            .and_then(|record| record.json())
            .map(|json| own_values(snapshot, json))
            .ok_or_else(|| {
                ProjectKernelError::invalid_change(format!("{entity_id} has no readable record"))
            })?;
        let mut json = before.clone().into_owned();
        match (kind, flip.flip) {
            (ComponentKind::Window, OpeningFlipKind::Swing) => {
                return Err(ProjectKernelError::invalid_change(format!(
                    "{entity_id} is a window, which has no swing to change"
                )));
            }
            (kind, OpeningFlipKind::Hinge) => {
                if kind == ComponentKind::Door
                    && side_that_mirrors(&types::with_type(snapshot, &json)) == HINGE_SIDE
                {
                    other_side(&json, entity_id, HINGE_SIDE)?;
                }
                mirror(snapshot, &mut json);
            }
            (_, OpeningFlipKind::Swing) => {
                json["parameters"][SWING_SIDE] =
                    Value::from(other_side(&json, entity_id, SWING_SIDE)?);
            }
        }
        // A window without a division or per-side frame widths stays as it is.
        if json != *before {
            edit_values(&mut edits, entity_id, |values| *values = json);
        }
    }
    Ok(edits.into_changed_records())
}

/// The side of the door `json` opposite to its `parameters.<key>`, `left` or `right`.
fn other_side(
    json: &Value,
    entity_id: &str,
    key: &str,
) -> Result<&'static str, ProjectKernelError> {
    let side = json.pointer(&format!("/parameters/{key}")).ok_or_else(|| {
        ProjectKernelError::invalid_change(format!("{entity_id} has no parameters.{key}"))
    })?;
    match side.as_str() {
        Some("left") => Ok("right"),
        Some("right") => Ok("left"),
        other => Err(ProjectKernelError::invalid_change(format!(
            "{entity_id} has {other:?} in parameters.{key}, not left or right"
        ))),
    }
}
