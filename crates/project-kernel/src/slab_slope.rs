//! „Gefälle setzen“, „Gefälle verschieben“, „Gefälle drehen“ and „Gefälle löschen“ (#314, ADR
//! 0013): one change on the slope arrows of a slab, the operation as data, which writes
//! `parameters.slopes` of its record and nothing else. The UI turns a value in % or ° into
//! the ratio; the kernel stores only the ratio and a direction of unit length. Whether a
//! slope may be there (its layer, the one slope without slope dividers) is validation's.

use serde_json::{Map, Value, json};

use crate::component::slab::slopes::{slab_slopes, unit};
use crate::component_kind::ComponentKind;
use crate::connection::RecordEdits;
use crate::numerical_interpretation::{json_number, round_coordinate};
use crate::{ChangedRecord, ProjectKernelError, ProjectSnapshot};

/// Input of the change on the slopes of a slab.
#[derive(Debug, Clone, PartialEq)]
pub struct SlabSlopeEdit {
    /// ID of the slab.
    pub slab_id: String,
    /// What happens to its slopes.
    pub operation: SlopeOperation,
}

/// An operation on the slope arrows of a slab; `index` counts the entries of
/// `parameters.slopes` from 0.
#[derive(Debug, Clone, PartialEq)]
pub enum SlopeOperation {
    /// „Gefälle setzen“: `slope` as a new last entry, or in place of the entry `index`.
    Set {
        index: Option<usize>,
        slope: NewSlope,
    },
    /// „Gefälle verschieben“: the start of the arrow `index` moves by `offset` [dx, dy].
    Move { index: usize, offset: [f64; 2] },
    /// „Gefälle drehen“: the arrow `index` points along `direction` [dx, dy] (any length).
    Turn { index: usize, direction: [f64; 2] },
    /// „Gefälle löschen“: the arrow `index` goes; with the last one `parameters.slopes`.
    Delete { index: usize },
}

impl SlopeOperation {
    /// The title of the change and the start of its message when blocked.
    pub(crate) fn wording(&self) -> (&'static str, &'static str) {
        match self {
            Self::Set { .. } => ("Gefälle setzen", "Das Gefälle wurde nicht gesetzt"),
            Self::Move { .. } => ("Gefälle verschieben", "Das Gefälle wurde nicht verschoben"),
            Self::Turn { .. } => ("Gefälle drehen", "Das Gefälle wurde nicht gedreht"),
            Self::Delete { .. } => ("Gefälle löschen", "Das Gefälle wurde nicht gelöscht"),
        }
    }
}

/// A slope arrow as „Gefälle setzen“ gets it, in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NewSlope {
    /// Start of the arrow in plan, `[x, y]`; there the slab lies as without slope.
    pub start: [f64; 2],
    /// The way the slab falls, `[dx, dy]` of any length but 0.
    pub direction: [f64; 2],
    /// The slope as a ratio of height to length, 0 or more (0.02 is 2 %).
    pub slope: f64,
    /// The number of the layer in slope from the top (1 the topmost); `None` for the whole
    /// slab.
    pub layer: Option<u32>,
}

/// The record of the slab of `edit` with its slopes changed by the operation: coordinates
/// rounded to 1e-9, the direction scaled to unit length; with the last slope deleted,
/// without `parameters.slopes`. An ID that is no slab, slopes the record has that cannot be
/// read, an index without a slope, a direction without length, a negative slope and a
/// coordinate that is not finite are a [`ProjectKernelError::InvalidChange`].
pub(crate) fn edit_slab_slope(
    snapshot: &ProjectSnapshot,
    edit: &SlabSlopeEdit,
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    let SlabSlopeEdit { slab_id, operation } = edit;
    let invalid = |reason: String| ProjectKernelError::invalid_change(reason);
    if snapshot
        .first_object(slab_id)
        .is_none_or(|object| object.kind() != &ComponentKind::Slab)
    {
        return Err(invalid(format!("{slab_id} is no slab")));
    }
    let mut edits = RecordEdits::new(snapshot);
    let json = edits
        .object_mut(slab_id)
        .expect("a slab of the snapshot has a JSON record");
    let count = slab_slopes(json)
        .ok_or_else(|| invalid(format!("the slopes of {slab_id} cannot be read")))?
        .len();
    let entry = |index: usize| {
        if index < count {
            Ok(index)
        } else {
            Err(invalid(format!("{slab_id} has no slope {}", index + 1)))
        }
    };
    let finite = |values: &[f64]| {
        if values.iter().all(|value| value.is_finite()) {
            Ok(())
        } else {
            Err(invalid("the slope must have finite numbers".to_string()))
        }
    };
    let direction_of = |direction: [f64; 2]| {
        unit(direction)
            .ok_or_else(|| invalid("the slope must have a direction of some length".to_string()))
    };

    let parameters = json
        .as_object_mut()
        .expect("a slab record is an object")
        .entry("parameters")
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
        .ok_or_else(|| invalid(format!("the parameters of {slab_id} are no object")))?;
    let slopes = parameters
        .entry("slopes")
        .or_insert_with(|| Value::Array(Vec::new()))
        .as_array_mut()
        .expect("readable slopes are a list");
    match *operation {
        SlopeOperation::Set { index, slope } => {
            let NewSlope {
                start,
                direction,
                slope,
                layer,
            } = slope;
            finite(&[start[0], start[1], slope])?;
            let direction = direction_of(direction)?;
            if slope < 0.0 {
                return Err(invalid("the slope must not be negative".to_string()));
            }
            let mut value = json!({
                "start": point(start),
                "direction": point(direction),
                "slope": json_number(slope),
            });
            if let Some(layer) = layer {
                value["layer"] = Value::from(layer);
            }
            match index {
                None => slopes.push(value),
                Some(index) => slopes[entry(index)?] = value,
            }
        }
        SlopeOperation::Move { index, offset } => {
            finite(&offset)?;
            let slope = &mut slopes[entry(index)?];
            let start = &slope["start"];
            let moved = [
                start[0].as_f64().unwrap_or_default() + offset[0],
                start[1].as_f64().unwrap_or_default() + offset[1],
            ];
            slope["start"] = point(moved);
        }
        SlopeOperation::Turn { index, direction } => {
            let direction = direction_of(direction)?;
            slopes[entry(index)?]["direction"] = point(direction);
        }
        SlopeOperation::Delete { index } => {
            slopes.remove(entry(index)?);
        }
    }
    if slopes.is_empty() {
        parameters.remove("slopes");
    }
    Ok(edits.into_changed_records())
}

/// `[x, y]` rounded to 1e-9 as a JSON list.
fn point([x, y]: [f64; 2]) -> Value {
    json!([
        json_number(round_coordinate(x)),
        json_number(round_coordinate(y))
    ])
}
