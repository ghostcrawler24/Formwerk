//! „Links/rechts spiegeln“ und „Aufschlag wechseln“ (#342): the settings of windows and doors
//! change like in „Einstellungen ändern“, but under a title of their own. Mirroring a door
//! swaps its hinge side (`hingeSide`), mirroring a window mirrors its division with the hinge
//! of every field; changing the swing swaps the swing side (`swingSide`) of a door. The
//! direction after DIN is computed from the sides and follows by itself. A sliding door has no
//! hinge (#442): mirroring it swaps its direction (`slideTo`), the wall side it runs on is its
//! swing side.

use serde_json::Value;

use crate::component::door::fields::{self as door_fields, SLIDE_TO};
use crate::component::opening::details::{edit_values, own_values};
use crate::component::opening::typed::DoorKind;
use crate::component::types;
use crate::component::window::fields::mirror;
use crate::connection::RecordEdits;
use crate::object_parameters::ParameterValue;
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
            (ComponentKind::Window, OpeningFlipKind::Hinge) => mirror(&mut json),
            (ComponentKind::Window, OpeningFlipKind::Swing) => {
                return Err(ProjectKernelError::invalid_change(format!(
                    "{entity_id} is a window, which has no swing to change"
                )));
            }
            (_, OpeningFlipKind::Hinge) if sliding(snapshot, &json) => {
                swap_slide(&mut json, snapshot);
            }
            (_, OpeningFlipKind::Hinge) => swap_side(&mut json, entity_id, "hingeSide")?,
            (_, OpeningFlipKind::Swing) => swap_side(&mut json, entity_id, "swingSide")?,
        }
        // A window without a division or per-side frame widths stays as it is.
        if json != *before {
            edit_values(&mut edits, entity_id, |values| *values = json);
        }
    }
    Ok(edits.into_changed_records())
}

/// Swaps `parameters.<key>` of the door `json` between `left` and `right`.
fn swap_side(json: &mut Value, entity_id: &str, key: &str) -> Result<(), ProjectKernelError> {
    let side = json
        .pointer_mut(&format!("/parameters/{key}"))
        .ok_or_else(|| {
            ProjectKernelError::invalid_change(format!("{entity_id} has no parameters.{key}"))
        })?;
    *side = match side.as_str() {
        Some("left") => Value::from("right"),
        Some("right") => Value::from("left"),
        other => {
            return Err(ProjectKernelError::invalid_change(format!(
                "{entity_id} has {other:?} in parameters.{key}, not left or right"
            )));
        }
    };
    Ok(())
}

/// Whether the door `json` is a sliding door, with the values of its type.
fn sliding(snapshot: &ProjectSnapshot, json: &Value) -> bool {
    door_fields::door_kind(&types::resolved(snapshot, json)) == DoorKind::Sliding
}

/// The value of the door parameter `key` of `json` with the values of its type.
fn door_value(snapshot: &ProjectSnapshot, json: &Value, key: &str) -> Option<ParameterValue> {
    door_fields::value_of(key, &types::resolved(snapshot, json))
}

/// Swaps `parameters.slideTo` of the sliding door `json` between `left` and `right`; a door
/// without one runs to the left, as its standard value says.
fn swap_slide(json: &mut Value, snapshot: &ProjectSnapshot) {
    let to_right =
        door_value(snapshot, json, SLIDE_TO) != Some(ParameterValue::Text("right".into()));
    json["parameters"][SLIDE_TO] = Value::from(if to_right { "right" } else { "left" });
}
