//! „Lauflinie bearbeiten“ (#610): one change for every edit of the Walking Line of a stair, with
//! the operation as data ([`WalkingLineOperation`]) like „Umriss bearbeiten“ (ADR 0013); its Undo
//! Step is named after the operation. Only `placement.walkingLine` of the stair changes: its
//! runs, landings and steps follow from it when the layout is computed.

use serde_json::json;

use crate::component::stair::typed::walking_line;
use crate::component_kind::ComponentKind;
use crate::connection::RecordEdits;
use crate::plane::Point;
use crate::{ChangedRecord, ProjectKernelError, ProjectSnapshot};

/// Input of „Lauflinie bearbeiten“: which stair, and what is done to its Walking Line.
#[derive(Debug, Clone, PartialEq)]
pub struct WalkingLineEdit {
    /// ID of the stair.
    pub stair_id: String,
    /// What is done to its Walking Line.
    pub operation: WalkingLineOperation,
}

/// What „Lauflinie bearbeiten“ does. Points and pieces are counted from 0, from the Antritt to
/// the Austritt: piece `i` runs from point `i` to point `i + 1`. Points in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WalkingLineOperation {
    /// „Knick einfügen“: a new point on piece `segment`, at `point`.
    InsertPoint { segment: usize, point: Point },
    /// „Punkt der Lauflinie verschieben“: point `index` goes to `to`.
    MovePoint { index: usize, to: Point },
    /// „Knick löschen“: point `index` goes, while at least two stay. Without its first or last
    /// point the stair begins or ends at the next one.
    DeletePoint { index: usize },
}

impl WalkingLineOperation {
    /// The title of its Undo Step and the start of its message when blocked.
    pub(crate) fn title_and_failure(&self) -> (&'static str, &'static str) {
        match self {
            Self::InsertPoint { .. } => ("Knick einfügen", "Der Knick wurde nicht eingefügt"),
            Self::MovePoint { .. } => (
                "Punkt der Lauflinie verschieben",
                "Der Punkt der Lauflinie wurde nicht verschoben",
            ),
            Self::DeletePoint { .. } => ("Knick löschen", "Der Knick wurde nicht gelöscht"),
        }
    }
}

/// The record of „Lauflinie bearbeiten“ `edit`: the stair with the operation done to its Walking
/// Line.
///
/// An ID that is no stair, a point or piece its Walking Line lacks, a point that is not finite
/// and one of the last two points deleted are a [`ProjectKernelError::InvalidChange`]. A Walking
/// Line no stair can be built on is a Validation Error, which blocks the change.
pub(crate) fn edit_walking_line(
    snapshot: &ProjectSnapshot,
    edit: &WalkingLineEdit,
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    let WalkingLineEdit {
        stair_id,
        operation,
    } = edit;
    let invalid = |reason: String| ProjectKernelError::invalid_change(reason);
    let no_stair = || invalid(format!("{stair_id} is no stair"));
    snapshot
        .first_object(stair_id)
        .filter(|object| object.kind() == &ComponentKind::Stair)
        .ok_or_else(no_stair)?;
    let mut edits = RecordEdits::new(snapshot);
    let json = edits.object_mut(stair_id).ok_or_else(no_stair)?;
    let mut line = walking_line(json)
        .ok_or_else(|| invalid(format!("the Walking Line of {stair_id} cannot be read")))?;
    let finite = |point: Point| {
        if point.iter().all(|coordinate| coordinate.is_finite()) {
            Ok(point)
        } else {
            Err(invalid(
                "a point of a Walking Line must be finite".to_string(),
            ))
        }
    };
    let no_point = |index: usize| {
        invalid(format!(
            "{stair_id} has no point {index} in its Walking Line"
        ))
    };
    match *operation {
        WalkingLineOperation::InsertPoint { segment, point } => {
            if segment + 1 >= line.len() {
                return Err(invalid(format!(
                    "{stair_id} has no piece {segment} in its Walking Line"
                )));
            }
            line.insert(segment + 1, finite(point)?);
        }
        WalkingLineOperation::MovePoint { index, to } => {
            *line.get_mut(index).ok_or_else(|| no_point(index))? = finite(to)?;
        }
        WalkingLineOperation::DeletePoint { index } => {
            if index >= line.len() {
                return Err(no_point(index));
            }
            if line.len() <= 2 {
                return Err(invalid(format!(
                    "at least 2 points must stay in the Walking Line of {stair_id}"
                )));
            }
            line.remove(index);
        }
    }
    json["placement"]["walkingLine"] = json!(line);
    Ok(edits.into_changed_records())
}
