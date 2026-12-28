//! Comparison of two Project Records by meaning, not by text (M8): the parameters of a
//! record that differ, for the Change Summary and the merge of branches.
//!
//! A parameter is a path below the record. Objects compare key by key, numbers, texts and
//! lists (e.g. the axis) as one value. A missing field is a value of its own, not the same as
//! `null` (ADR 0015). The object of the Surfaces of the sides, which comes with the first side
//! and goes with the last, compares side by side also where one record has none (#478), so
//! that a change names the side. Formatting alone (indentation, order of keys, `3` for
//! `3.0`) is no difference.

use serde_json::Value;

use crate::side_surfaces::SIDE_SURFACES;

/// One parameter of an updated entity that changed: its path below the record, joined
/// with `.` (e.g. `parameters.height`), with its value before and after.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParameterChange {
    path: String,
    before: ParameterState,
    after: ParameterState,
}

impl ParameterChange {
    /// Path of the parameter below the record, e.g. `parameters.height` or
    /// `placement.axis`.
    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn before(&self) -> &ParameterState {
        &self.before
    }

    pub fn after(&self) -> &ParameterState {
        &self.after
    }
}

/// The value of a parameter on one side of a change. A missing field is a state of its
/// own, not the same as `null` (ADR 0015): it stands for the value of the type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParameterState {
    /// The field is not in the record.
    Missing,
    /// The field is in the record with this value, which may be `null`.
    Set(Value),
}

impl ParameterState {
    pub(crate) fn of(value: Option<&Value>) -> Self {
        value.map_or(Self::Missing, |value| Self::Set(value.clone()))
    }
}

/// The parameters that differ between the records `before` and `after`.
pub(crate) fn parameter_changes(before: &Value, after: &Value) -> Vec<ParameterChange> {
    let mut changes = Vec::new();
    compare_parameters(&mut Vec::new(), Some(before), Some(after), &mut changes);
    changes
}

/// Compares the parameter at `path` with the value `before` and `after` (`None`: missing):
/// objects key by key, also `parameters.sideSurfaces` beside a missing one, anything else as
/// one value.
fn compare_parameters<'v>(
    path: &mut Vec<&'v str>,
    before: Option<&'v Value>,
    after: Option<&'v Value>,
    changes: &mut Vec<ParameterChange>,
) {
    let (old, new) = (
        before.and_then(Value::as_object),
        after.and_then(Value::as_object),
    );
    // An object without a side is a change of its own.
    let sides_of_one = path.as_slice() == ["parameters", SIDE_SURFACES]
        && (before.is_none() || after.is_none())
        && old.or(new).is_some_and(|sides| !sides.is_empty());
    if (old.is_some() && new.is_some()) || sides_of_one {
        let added = new
            .into_iter()
            .flat_map(|new| new.keys())
            .filter(|key| !old.is_some_and(|old| old.contains_key(*key)));
        for key in old.into_iter().flat_map(|old| old.keys()).chain(added) {
            path.push(key);
            compare_parameters(
                path,
                old.and_then(|old| old.get(key)),
                new.and_then(|new| new.get(key)),
                changes,
            );
            path.pop();
        }
        return;
    }
    let unchanged = match (before, after) {
        (Some(old), Some(new)) => same_value(old, new),
        (old, new) => old.is_none() && new.is_none(),
    };
    if !unchanged {
        changes.push(ParameterChange {
            path: path.join("."),
            before: ParameterState::of(before),
            after: ParameterState::of(after),
        });
    }
}

/// Whether two JSON values mean the same: numbers by their value (`3` is `3.0`), objects
/// regardless of the order of their keys.
pub(crate) fn same_value(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Number(left), Value::Number(right)) => left.as_f64() == right.as_f64(),
        (Value::Array(left), Value::Array(right)) => {
            left.len() == right.len()
                && left
                    .iter()
                    .zip(right)
                    .all(|(left, right)| same_value(left, right))
        }
        (Value::Object(left), Value::Object(right)) => {
            left.len() == right.len()
                && left
                    .iter()
                    .all(|(key, left)| right.get(key).is_some_and(|right| same_value(left, right)))
        }
        _ => left == right,
    }
}
