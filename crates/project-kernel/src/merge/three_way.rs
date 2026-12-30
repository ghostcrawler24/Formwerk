//! The three-way merge of one record per parameter (prototype `merge3`): objects key by key,
//! anything else (numbers, texts, lists like the axis) as one value. A missing field is a
//! value of its own, not the same as `null` (ADR 0015).
//!
//! A Saved View has either a reference to a combination or values of its own (#594), in two
//! fields: where one side has the one and the other the other, both are one value, so that the
//! merge never gives a record with both.

use serde_json::{Map, Value};

use super::ParameterConflict;
use crate::record_diff::{ParameterState, same_value};
use crate::record_folder::SAVED_VIEWS;
use crate::saved_view::exclusive_fields;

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
        let one_value = if path.is_empty() {
            exclusive_in(target, incoming)
        } else {
            Vec::new()
        };
        let mut taken: Vec<&str> = Vec::new();
        let mut merged = Map::new();
        for key in keys {
            if let Some(fields) = one_value
                .iter()
                .find(|fields| fields.contains(&key.as_str()))
            {
                // At the first of the two; the other is part of it.
                if !taken.contains(&fields[0]) {
                    taken.push(fields[0]);
                    let side = |of: &Map<String, Value>| one_of(of, *fields);
                    let sides = [side(base), side(target), side(incoming)];
                    if let Some((field, value)) =
                        merge_one_value(fields[0], sides, conflicts, takes_incoming)
                    {
                        merged.insert(field.to_string(), value);
                    }
                }
                continue;
            }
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

/// The reference and own values of a kind (`saved_view.rs`) in the record of a Saved View that
/// `target` and `incoming` have differently, one of them own values and the other not.
fn exclusive_in(
    target: &Map<String, Value>,
    incoming: &Map<String, Value>,
) -> Vec<[&'static str; 2]> {
    if target.get("type").and_then(Value::as_str) != Some(SAVED_VIEWS.record_type) {
        return Vec::new();
    }
    exclusive_fields()
        .filter(|[_, own]| target.contains_key(*own) != incoming.contains_key(*own))
        .collect()
}

/// The field of `fields`, a reference and own values, that `record` has, with its value; own
/// values count before a reference.
fn one_of(record: &Map<String, Value>, fields: [&'static str; 2]) -> Option<(&'static str, Value)> {
    fields
        .into_iter()
        .rev()
        .find_map(|field| Some((field, record.get(field)?.clone())))
}

/// The one value that `sides` (base, target, incoming) have in a reference or in own values, each
/// with its field, merged like [`merge_decided`]; a contradiction has the path `path`.
fn merge_one_value(
    path: &str,
    [base, target, incoming]: [Option<(&'static str, Value)>; 3],
    conflicts: &mut Vec<ParameterConflict>,
    takes_incoming: &dyn Fn(&str) -> bool,
) -> Option<(&'static str, Value)> {
    let equal = |left: &Option<(&str, Value)>, right: &Option<(&str, Value)>| match (left, right) {
        (Some((field, left)), Some((other, right))) => field == other && same_value(left, right),
        (left, right) => left.is_none() && right.is_none(),
    };
    if equal(&incoming, &base) {
        return target;
    }
    if equal(&target, &base) {
        return incoming;
    }
    let state =
        |side: &Option<(&str, Value)>| ParameterState::of(side.as_ref().map(|(_, value)| value));
    conflicts.push(ParameterConflict {
        path: path.to_string(),
        base: state(&base),
        target: state(&target),
        incoming: state(&incoming),
        answer: None,
    });
    if takes_incoming(path) {
        incoming
    } else {
        target
    }
}

/// Whether two sides have the same value: both missing, or both set to values that mean the
/// same.
pub(super) fn same(left: Option<&Value>, right: Option<&Value>) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => same_value(left, right),
        (left, right) => left.is_none() && right.is_none(),
    }
}
