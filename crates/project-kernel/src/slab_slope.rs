//! „Gefälle setzen“, „Gefälle verschieben“, „Gefälle drehen“ and „Gefälle löschen“ (#314, ADR
//! 0013): one change on the slope arrows of a slab, the operation as data, which writes
//! `parameters.slopes` of its record and nothing else. The UI turns a value in % or ° into
//! the ratio; the kernel stores only the ratio and a direction of unit length. Whether a
//! slope may be there (its layer, the one slope without slope dividers) is validation's.
//! „Teilungslinie setzen“, „Teilungslinie verschieben“, „Teilungslinie drehen“ and
//! „Teilungslinie löschen“ (#315) are operations of the same change on
//! `parameters.slopeDividers`; whether a slope divider divides the outline is validation's too.

use serde_json::{Map, Value, json};

use crate::component::slab::slopes::{slab_dividers, slab_slopes, unit};
use crate::component_kind::ComponentKind;
use crate::connection::RecordEdits;
use crate::numerical_interpretation::{json_number, round_coordinate};
use crate::plane::{TOLERANCE, distance};
use crate::{ChangedRecord, ProjectKernelError, ProjectSnapshot};

/// Input of the change on the slopes of a slab.
#[derive(Debug, Clone, PartialEq)]
pub struct SlabSlopeEdit {
    /// ID of the slab.
    pub slab_id: String,
    /// What happens to its slopes.
    pub operation: SlopeOperation,
}

/// An operation on the slope arrows of a slab, or on its slope dividers (#315); `index`
/// counts the entries of `parameters.slopes`, or of `parameters.slopeDividers`, from 0.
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
    /// „Teilungslinie setzen“: the slope divider from `from` to `to` [x, y] as a new last entry,
    /// or in place of the entry `index`.
    SetDivider {
        index: Option<usize>,
        from: [f64; 2],
        to: [f64; 2],
    },
    /// „Teilungslinie verschieben“: both ends of the slope divider `index` move by `offset`
    /// [dx, dy].
    MoveDivider { index: usize, offset: [f64; 2] },
    /// „Teilungslinie drehen“ (US 50): the slope divider `index` turns about its end at
    /// `centre` [x, y], which stays; its other end goes to `to` [x, y].
    TurnDivider {
        index: usize,
        centre: [f64; 2],
        to: [f64; 2],
    },
    /// „Teilungslinie löschen“: the slope divider `index` goes; with the last one
    /// `parameters.slopeDividers`.
    DeleteDivider { index: usize },
}

impl SlopeOperation {
    /// The title of the change and the start of its message when blocked.
    pub(crate) fn wording(&self) -> (&'static str, &'static str) {
        match self {
            Self::Set { .. } => ("Gefälle setzen", "Das Gefälle wurde nicht gesetzt"),
            Self::Move { .. } => ("Gefälle verschieben", "Das Gefälle wurde nicht verschoben"),
            Self::Turn { .. } => ("Gefälle drehen", "Das Gefälle wurde nicht gedreht"),
            Self::Delete { .. } => ("Gefälle löschen", "Das Gefälle wurde nicht gelöscht"),
            Self::SetDivider { .. } => (
                "Teilungslinie setzen",
                "Die Teilungslinie wurde nicht gesetzt",
            ),
            Self::MoveDivider { .. } => (
                "Teilungslinie verschieben",
                "Die Teilungslinie wurde nicht verschoben",
            ),
            Self::DeleteDivider { .. } => (
                "Teilungslinie löschen",
                "Die Teilungslinie wurde nicht gelöscht",
            ),
            Self::TurnDivider { .. } => (
                "Teilungslinie drehen",
                "Die Teilungslinie wurde nicht gedreht",
            ),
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

/// The record of the slab of `edit` with its slopes or its slope dividers changed by the
/// operation: coordinates rounded to 1e-9, the direction scaled to unit length; with the
/// last slope deleted, without `parameters.slopes`, with the last slope divider, without
/// `parameters.slopeDividers`. An ID that is no slab, slopes or slope dividers the record has
/// that cannot be read, an index without a slope or slope divider, a direction without
/// length, a negative slope, a slope divider without length and a coordinate that is not
/// finite are a [`ProjectKernelError::InvalidChange`].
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
    if let SlopeOperation::SetDivider { .. }
    | SlopeOperation::MoveDivider { .. }
    | SlopeOperation::TurnDivider { .. }
    | SlopeOperation::DeleteDivider { .. } = operation
    {
        edit_dividers(json, slab_id, operation)?;
        return Ok(edits.into_changed_records());
    }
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
        SlopeOperation::SetDivider { .. }
        | SlopeOperation::MoveDivider { .. }
        | SlopeOperation::TurnDivider { .. }
        | SlopeOperation::DeleteDivider { .. } => unreachable!("slope dividers are edited apart"),
    }
    if slopes.is_empty() {
        parameters.remove("slopes");
    }
    Ok(edits.into_changed_records())
}

/// `json`, the record of the slab `slab_id`, with its slope dividers changed by `operation`,
/// one of the operations on them (#315), as [`edit_slab_slope`] says.
fn edit_dividers(
    json: &mut Value,
    slab_id: &str,
    operation: &SlopeOperation,
) -> Result<(), ProjectKernelError> {
    let invalid = |reason: String| ProjectKernelError::invalid_change(reason);
    let count = slab_dividers(json)
        .ok_or_else(|| invalid(format!("the slope dividers of {slab_id} cannot be read")))?
        .len();
    let entry = |index: usize| {
        if index < count {
            Ok(index)
        } else {
            Err(invalid(format!(
                "{slab_id} has no slope divider {}",
                index + 1
            )))
        }
    };
    let finite = |values: &[f64]| {
        if values.iter().all(|value| value.is_finite()) {
            Ok(())
        } else {
            Err(invalid(
                "the slope divider must have finite numbers".to_string(),
            ))
        }
    };
    let parameters = json
        .as_object_mut()
        .expect("a slab record is an object")
        .entry("parameters")
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
        .ok_or_else(|| invalid(format!("the parameters of {slab_id} are no object")))?;
    let dividers = parameters
        .entry("slopeDividers")
        .or_insert_with(|| Value::Array(Vec::new()))
        .as_array_mut()
        .expect("readable slope dividers are a list");
    match *operation {
        SlopeOperation::SetDivider { index, from, to } => {
            finite(&[from[0], from[1], to[0], to[1]])?;
            if distance(from, to) <= TOLERANCE {
                return Err(invalid(
                    "the slope divider must have some length".to_string(),
                ));
            }
            let value = json!({ "from": point(from), "to": point(to) });
            match index {
                None => dividers.push(value),
                Some(index) => dividers[entry(index)?] = value,
            }
        }
        SlopeOperation::MoveDivider { index, offset } => {
            finite(&offset)?;
            let divider = &mut dividers[entry(index)?];
            for end in ["from", "to"] {
                let at = &divider[end];
                let moved = [
                    at[0].as_f64().unwrap_or_default() + offset[0],
                    at[1].as_f64().unwrap_or_default() + offset[1],
                ];
                divider[end] = point(moved);
            }
        }
        SlopeOperation::TurnDivider { index, centre, to } => {
            finite(&[centre[0], centre[1], to[0], to[1]])?;
            let divider = &mut dividers[entry(index)?];
            let end_at = |end: &str| {
                let at = &divider[end];
                [
                    at[0].as_f64().unwrap_or_default(),
                    at[1].as_f64().unwrap_or_default(),
                ]
            };
            // The end that goes to `to`: the other one than that at the centre.
            let moved = if distance(end_at("from"), centre) <= TOLERANCE {
                "to"
            } else if distance(end_at("to"), centre) <= TOLERANCE {
                "from"
            } else {
                return Err(invalid(
                    "the slope divider turns about one of its ends".to_string(),
                ));
            };
            if distance(centre, to) <= TOLERANCE {
                return Err(invalid(
                    "the slope divider must have some length".to_string(),
                ));
            }
            divider[moved] = point(to);
        }
        SlopeOperation::DeleteDivider { index } => {
            dividers.remove(entry(index)?);
        }
        SlopeOperation::Set { .. }
        | SlopeOperation::Move { .. }
        | SlopeOperation::Turn { .. }
        | SlopeOperation::Delete { .. } => unreachable!("only slope dividers are edited here"),
    }
    if dividers.is_empty() {
        parameters.remove("slopeDividers");
    }
    Ok(())
}

/// `[x, y]` rounded to 1e-9 as a JSON list.
fn point([x, y]: [f64; 2]) -> Value {
    json!([
        json_number(round_coordinate(x)),
        json_number(round_coordinate(y))
    ])
}
