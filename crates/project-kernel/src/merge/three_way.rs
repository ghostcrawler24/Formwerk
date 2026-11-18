//! The three-way merge of one record per parameter (prototype `merge3`): objects key by key,
//! anything else (numbers, texts, lists like the axis) as one value. A missing field is a
//! value of its own, not the same as `null` (ADR 0015).

use serde_json::{Map, Value};

use super::ParameterConflict;
use crate::record_diff::{ParameterState, same_value};

/// The record of `target` and `incoming` merged against their common state `base` (`None`:
/// missing): where only one side changed a parameter, its value; where both changed it to
/// different values, the target's value and a [`ParameterConflict`] in `conflicts`.
pub(super) fn merge(
    base: Option<&Value>,
    target: Option<&Value>,
    incoming: Option<&Value>,
    conflicts: &mut Vec<ParameterConflict>,
) -> Option<Value> {
    merge_decided(base, target, incoming, conflicts, &|_| false)
}

/// Like [`merge`], but a contradiction whose path `takes_incoming` gets the incoming value
/// („wie hereinkommend“) instead of the target's.
pub(super) fn merge_decided(
    base: Option<&Value>,
    target: Option<&Value>,
    incoming: Option<&Value>,
    conflicts: &mut Vec<ParameterConflict>,
    takes_incoming: &dyn Fn(&str) -> bool,
) -> Option<Value> {
    merge_at(
        &mut Vec::new(),
        base,
        target,
        incoming,
        conflicts,
        takes_incoming,
    )
}

fn merge_at(
    path: &mut Vec<String>,
    base: Option<&Value>,
    target: Option<&Value>,
    incoming: Option<&Value>,
    conflicts: &mut Vec<ParameterConflict>,
    takes_incoming: &dyn Fn(&str) -> bool,
) -> Option<Value> {
    if same(target, incoming) || same(incoming, base) {
        return target.cloned();
    }
    if same(target, base) {
        return incoming.cloned();
    }
    let empty = Map::new();
    let objects = match (base, target, incoming) {
        (None, Some(Value::Object(target)), Some(Value::Object(incoming))) => {
            Some((&empty, target, incoming))
        }
        (Some(Value::Object(base)), Some(Value::Object(target)), Some(Value::Object(incoming))) => {
            Some((base, target, incoming))
        }
        _ => None,
    };
    if let Some((base, target, incoming)) = objects {
        let keys = target
            .keys()
            .chain(incoming.keys().filter(|key| !target.contains_key(*key)))
            .chain(
                base.keys()
                    .filter(|key| !target.contains_key(*key) && !incoming.contains_key(*key)),
            );
        let mut merged = Map::new();
        for key in keys {
            path.push(key.clone());
            if let Some(value) = merge_at(
                path,
                base.get(key),
                target.get(key),
                incoming.get(key),
                conflicts,
                takes_incoming,
            ) {
                merged.insert(key.clone(), value);
            }
            path.pop();
        }
        return Some(Value::Object(merged));
    }
    let path = path.join(".");
    let value = if takes_incoming(&path) {
        incoming.cloned()
    } else {
        target.cloned()
    };
    conflicts.push(ParameterConflict {
        path,
        base: ParameterState::of(base),
        target: ParameterState::of(target),
        incoming: ParameterState::of(incoming),
        answer: None,
    });
    value
}

/// Whether two sides have the same value: both missing, or both set to values that mean the
/// same.
pub(super) fn same(left: Option<&Value>, right: Option<&Value>) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => same_value(left, right),
        (left, right) => left.is_none() && right.is_none(),
    }
}
