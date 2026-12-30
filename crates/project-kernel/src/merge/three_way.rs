//! The three-way merge of one record per parameter (prototype `merge3`): objects key by key,
//! anything else (numbers, texts, lists like the axis) as one value. A missing field is a
//! value of its own, not the same as `null` (ADR 0015).
//!
//! Where a component stands is one parameter, too: its host with the role, Storey and coordinate
//! frame that go with it (`PLACE`). Value by value, a component one side took out of its host and
//! the other put into another one would be a Block with a host.

use serde_json::{Map, Value};

use super::ParameterConflict;
use crate::record_diff::{ParameterState, same_value};

/// The fields that say where a component stands, that of the host first (ADR 0022).
const PLACE: [&[&str]; 4] = [
    &["references", "hostRef"],
    &["role"],
    &["references", "baseStorey"],
    &["placement", "coordinateFrame"],
];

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
    let known = conflicts.len();
    let mut merged = merge_at(
        &mut Vec::new(),
        base,
        target,
        incoming,
        conflicts,
        takes_incoming,
    )?;
    if let (Some(target), Some(incoming)) = (target, incoming)
        && moved_apart(base, target, incoming)
    {
        let host = PLACE[0];
        let paths = PLACE.map(|field| field.join("."));
        let of_the_record = conflicts.split_off(known);
        conflicts.extend(
            of_the_record
                .into_iter()
                .filter(|conflict| !paths.contains(&conflict.path)),
        );
        conflicts.push(ParameterConflict {
            path: paths[0].clone(),
            base: ParameterState::of(base.and_then(|base| field_of(base, host))),
            target: ParameterState::of(field_of(target, host)),
            incoming: ParameterState::of(field_of(incoming, host)),
            answer: None,
        });
        let from = if takes_incoming(&paths[0]) {
            incoming
        } else {
            target
        };
        for field in PLACE {
            set_field(&mut merged, field, field_of(from, field));
        }
    }
    Some(merged)
}

/// Whether both sides changed where the component stands and it has another host on each.
fn moved_apart(base: Option<&Value>, target: &Value, incoming: &Value) -> bool {
    let differ = |left: Option<&Value>, right: &Value, fields: &[&[&str]]| {
        fields.iter().any(|field| {
            !same(
                left.and_then(|left| field_of(left, field)),
                field_of(right, field),
            )
        })
    };
    differ(Some(target), incoming, &PLACE[..1])
        && differ(base, target, &PLACE)
        && differ(base, incoming, &PLACE)
}

fn field_of<'v>(json: &'v Value, field: &[&str]) -> Option<&'v Value> {
    field.iter().try_fold(json, |json, key| json.get(key))
}

/// Gives `json` the `value` at `field`, or takes it out.
fn set_field(json: &mut Value, field: &[&str], value: Option<&Value>) {
    let Some((key, parents)) = field.split_last() else {
        return;
    };
    let parent = parents
        .iter()
        .try_fold(json, |json, parent| json.get_mut(*parent));
    let Some(parent) = parent.and_then(Value::as_object_mut) else {
        return;
    };
    match value {
        Some(value) => {
            parent.insert((*key).to_string(), value.clone());
        }
        None => {
            parent.shift_remove(*key);
        }
    }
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
