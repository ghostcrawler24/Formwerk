//! Renumbering the same new ID of both branches (prototype `renumberIncoming`,
//! `rewriteRefs`): when both branches created a component with the same ID and different
//! records, the incoming one gets a new ID when the merge starts, without a question.

use std::collections::BTreeMap;
use std::path::{Component, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::three_way::same;
use super::{Record, Records, Side, kind_of};
use crate::component::component_module;
use crate::id_counters::numbered_id;

/// A component of the incoming branch that got a new ID because the target created another
/// one with the same ID: as the Provenance file of the merge keeps it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Renumbering {
    from: String,
    to: String,
    branch: String,
}

impl Renumbering {
    pub(super) fn new(from: String, to: String, branch: String) -> Self {
        Self { from, to, branch }
    }

    /// The ID the component had on its branch, e.g. `wall-003`.
    pub fn from(&self) -> &str {
        &self.from
    }

    /// The ID it has since the merge, e.g. `wall-004`.
    pub fn to(&self) -> &str {
        &self.to
    }

    /// The branch on which it had the old ID, the source of the merge.
    pub fn branch(&self) -> &str {
        &self.branch
    }
}

/// `incoming` with every new component renumbered whose ID the target has with another
/// record, and the renumberings with the name of the incoming `branch`. Hosts come before
/// their subblocks; each gets the highest number of its prefix in the counters and IDs of
/// both branches, or given out already, plus 1. Every reference to it follows: strings under
/// `references`, also nested as in `connections[].wallRef`, and in fields whose name ends in
/// `Ref` or `Refs`; so does its folder under `objects/`. The counters of `incoming` count
/// the new numbers.
pub(super) fn renumber_incoming(
    base: &Side,
    target: &Side,
    mut incoming: Side,
    branch: &str,
) -> (Side, Vec<Renumbering>) {
    let mut candidates: Vec<&String> = incoming
        .records
        .keys()
        .filter(|id| !base.records.contains_key(*id) && target.records.contains_key(*id))
        .collect();
    candidates.sort_by_key(|id| (depth(id, &incoming.records), *id));
    let mut renamed: BTreeMap<String, String> = BTreeMap::new();
    let mut given: BTreeMap<String, u64> = BTreeMap::new();
    for id in candidates {
        // A subblock of a renumbered host is the same as the target's only with that host.
        let record = &incoming.records[id];
        if same(
            Some(&target.records[id].json),
            Some(&rewrite(&record.json, &renamed, false, "")),
        ) {
            continue;
        }
        let prefix = component_module(&kind_of(record))
            .map(|module| module.id_prefix())
            .or_else(|| numbered_id(id).map(|(prefix, _)| prefix))
            .unwrap_or(id)
            .to_string();
        let sides = [base, target, &incoming];
        let new_id = next_id(
            &prefix,
            sides.map(|side| &side.counters),
            sides.into_iter().flat_map(|side| side.records.keys()),
            &mut given,
        );
        renamed.insert(id.clone(), new_id);
    }
    if renamed.is_empty() {
        return (incoming, Vec::new());
    }

    incoming.records = incoming
        .records
        .into_iter()
        .map(|(id, record)| {
            let mut json = rewrite(&record.json, &renamed, false, "");
            let id = renamed.get(&id).cloned().unwrap_or(id);
            if let Some(object) = json.as_object_mut() {
                object.insert("id".to_string(), Value::from(id.clone()));
            }
            let path = renamed_path(&record.path, &renamed);
            let text = record
                .text
                .filter(|_| path == record.path && same(Some(&json), Some(&record.json)));
            (id, Record { path, json, text })
        })
        .collect();
    for (prefix, number) in given {
        let counter = incoming.counters.entry(prefix).or_insert(0);
        *counter = (*counter).max(number);
    }
    let renumberings = renamed
        .into_iter()
        .map(|(from, to)| Renumbering {
            from,
            to,
            branch: branch.to_string(),
        })
        .collect();
    (incoming, renumberings)
}

/// The new ID of `prefix`, `<prefix>-NNN`: one more than the highest of its counter in each
/// of `counters`, the number of every ID of the form `<prefix>-<digits>` among `ids` and the
/// number given out already (`given`, which keeps the new one). Like `IdAssignment::next_id`
/// of a change, it never gives out an ID one of the states has.
pub(super) fn next_id<'a>(
    prefix: &str,
    counters: impl IntoIterator<Item = &'a BTreeMap<String, u64>>,
    ids: impl IntoIterator<Item = &'a String>,
    given: &mut BTreeMap<String, u64>,
) -> String {
    let highest = counters
        .into_iter()
        .filter_map(|counters| counters.get(prefix).copied())
        .chain(
            ids.into_iter()
                .filter_map(|id| numbered_id(id))
                .filter(|(other, _)| *other == prefix)
                .map(|(_, number)| number),
        )
        .chain(given.get(prefix).copied())
        .max()
        .unwrap_or(0);
    let number = highest.saturating_add(1);
    given.insert(prefix.to_string(), number);
    format!("{prefix}-{number:03}")
}

/// `value` with every reference to a renamed ID renamed: a string under `references` (`in_refs`)
/// or in a field whose name `key` ends in `Ref` or `Refs`. An `id` field stays.
pub(super) fn rewrite(
    value: &Value,
    renamed: &BTreeMap<String, String>,
    in_refs: bool,
    key: &str,
) -> Value {
    match value {
        Value::String(text) if in_refs || key.ends_with("Ref") || key.ends_with("Refs") => {
            Value::from(renamed.get(text).unwrap_or(text).as_str())
        }
        Value::Array(values) => Value::Array(
            values
                .iter()
                .map(|value| rewrite(value, renamed, in_refs, key))
                .collect(),
        ),
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .map(|(field, value)| {
                    let value = if field == "id" {
                        value.clone()
                    } else {
                        rewrite(value, renamed, in_refs || field == "references", field)
                    };
                    (field.clone(), value)
                })
                .collect(),
        ),
        _ => value.clone(),
    }
}

/// `path` with a folder named after a renamed ID, and a file `<id>.json` of one, renamed:
/// `objects/wall-003/window-001.json` becomes `objects/wall-004/window-001.json`.
fn renamed_path(path: &std::path::Path, renamed: &BTreeMap<String, String>) -> PathBuf {
    path.components()
        .map(|component| match component {
            Component::Normal(name) => {
                let name = name.to_string_lossy();
                match name.strip_suffix(".json") {
                    Some(stem) => renamed
                        .get(stem)
                        .map_or_else(|| name.to_string(), |id| format!("{id}.json")),
                    None => renamed
                        .get(name.as_ref())
                        .cloned()
                        .unwrap_or_else(|| name.to_string()),
                }
            }
            other => other.as_os_str().to_string_lossy().to_string(),
        })
        .collect()
}

/// How many hosts the component `id` has in `records`.
fn depth(id: &str, records: &Records) -> usize {
    let mut depth = 0;
    let mut current = id;
    while let Some(host) = records.get(current).and_then(Record::host) {
        depth += 1;
        if host == id || depth > records.len() {
            break;
        }
        current = host;
    }
    depth
}
