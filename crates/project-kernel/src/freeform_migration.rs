//! The migration of the Freeforms from before they were a kind of their own (#553): a 3D Object
//! `genericObject` with `parameters.kind` `primitive` becomes a `freeform`, whose box stays in
//! `parameters.size`. The Application Orchestrator decides which branches it migrates and
//! commits the records; the renaming itself is [`rename_ids`].
//!
//! The new ID of each is a mapping old ID → new ID made over all states together
//! ([`freeform_ids`]), so that one Freeform in several branches has the same new ID in each. A
//! Branch ID keeps its Branch Code and its random part (`generic~DV-7f3k9q` →
//! `freeform~DV-7f3k9q`), any other ID gets the next number of the counter `freeform`. The
//! migration writes the mapping into the Zuordnungstabelle: `mainIds` of a Provenance file under
//! `provenance/merge/` of the kind `freeform`, the same file in every branch. From there a later
//! migration takes an ID already given out, a merge gives the common state from before the new
//! IDs as well ([`crate::MergeSession::start`]), and texts with an old ID resolve.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use crate::component::component_module;
use crate::component_kind::ComponentKind;
use crate::id_counters::{IdAssignment, numbered_id};
use crate::id_rewrite::{OldId, rename_ids};
use crate::id_scheme::{IdForm, has_id_prefix};
use crate::merge::{MainId, MergeLogKind, ProvenanceStamp, main_ids_record, read_merge_logs};
use crate::representation::string_field;
use crate::writing::{format_project_record, write_changed_records};
use crate::{ChangedRecord, ProjectKernelError, ProjectSnapshot};

/// The fields of `parameters` only the Object has; a primitive never used the last two.
const OBJECT_PARAMETERS: [&str; 4] = ["kind", "primitiveType", "assetRef", "scale"];

/// Whether `text` is the record of a Freeform from before it was a kind of its own.
pub fn is_old_freeform(text: &str) -> bool {
    serde_json::from_str(text).is_ok_and(|json| is_old(&json))
}

/// Whether `snapshot` has a Freeform from before it was a kind of its own.
pub fn has_old_freeforms(snapshot: &ProjectSnapshot) -> bool {
    !old_freeforms(snapshot).is_empty()
}

/// The new ID of every old Freeform of `states` by its old one, and what the
/// Zuordnungstabelle of `states` says already, which counts first. The numbers go up in the
/// order of `states` and of the old IDs in each, from the highest number of a Freeform in any of
/// them. An old Freeform with a `branchId` also gives the Branch ID it has as a Freeform, by
/// which a branch not updated yet still knows it.
pub fn freeform_ids(states: &[&ProjectSnapshot]) -> BTreeMap<String, String> {
    let mut ids = known_freeform_ids(states);
    let in_states = states.iter().flat_map(|state| {
        let counter = IdAssignment::new(state).counter(prefix());
        let numbers = state
            .index()
            .entities()
            .filter_map(|entry| number(entry.id()));
        numbers.chain([counter]).collect::<Vec<_>>()
    });
    let given = ids.values().filter_map(|id| number(id));
    let mut highest = in_states.chain(given).max().unwrap_or(0);
    for state in states {
        for (id, json) in old_freeforms(state) {
            // A state may have both, e.g. an old record written by hand again: then the listed ID
            // is another Freeform.
            if ids
                .get(id)
                .is_some_and(|new| state.index().entity(new).is_some())
            {
                ids.remove(id);
            }
            let new = ids
                .entry(id.to_string())
                .or_insert_with(|| {
                    highest += 1;
                    format!("{}-{highest:03}", prefix())
                })
                .clone();
            let branch_id = string_field(json, BRANCH_ID).and_then(|id| ids.get(id));
            if let Some(branch_id) = branch_id.cloned() {
                ids.entry(branch_id).or_insert(new);
            }
        }
    }
    ids
}

/// [`freeform_ids`] without a new number: only the Zuordnungstabelle of `states`, and the
/// Branch IDs, whose new form follows from the old one.
pub(crate) fn known_freeform_ids(states: &[&ProjectSnapshot]) -> BTreeMap<String, String> {
    let mut ids = listed_freeform_ids(states);
    for state in states {
        for (id, json) in old_freeforms(state) {
            for id in [Some(id), string_field(json, BRANCH_ID)]
                .into_iter()
                .flatten()
            {
                if let Some(IdForm::Branch { code, random, .. }) = IdForm::of(id) {
                    ids.entry(id.to_string())
                        .or_insert_with(|| format!("{}~{code}-{random}", prefix()));
                }
            }
        }
    }
    ids
}

/// The new IDs the Zuordnungstabelle of `states` lists for old Freeforms; the first entry of an
/// ID counts.
pub(crate) fn listed_freeform_ids(states: &[&ProjectSnapshot]) -> BTreeMap<String, String> {
    let mut ids = BTreeMap::new();
    for log in states.iter().flat_map(|state| read_merge_logs(state)) {
        for main_id in log.main_ids() {
            if became_freeform(main_id) {
                ids.entry(main_id.earlier_id().to_string())
                    .or_insert_with(|| main_id.main_id().to_string());
            }
        }
    }
    ids
}

/// Whether `main_id` gave an old Freeform its new ID, and not a Branch ID its Main ID.
pub(crate) fn became_freeform(main_id: &MainId) -> bool {
    has_id_prefix(main_id.main_id(), prefix()) && !has_id_prefix(main_id.earlier_id(), prefix())
}

/// The records that migrate `snapshot` with the new IDs `ids` ([`freeform_ids`]): each old
/// Freeform with its folder, `id`, `type` and every reference to it, without the fields of the
/// Object it was (everything else stays, also a missing or unreadable `size`, which validation
/// reports), the counter `freeform` up to the highest number of `ids`, and the Provenance file
/// with `ids`, named after `time` (RFC 3339 in UTC) and `short_id`. The same file for the same
/// `ids`, `time` and `short_id` in every branch, so that a merge has nothing to unite. Also for a
/// state without an old Freeform, which only takes the counter and the file then. Returns old
/// ID → new ID of the old Freeforms `snapshot` has, for the commit message, and the records.
pub fn migrate_freeforms(
    snapshot: &ProjectSnapshot,
    ids: &BTreeMap<String, String>,
    time: &str,
    short_id: &str,
) -> (BTreeMap<String, String>, Vec<ChangedRecord>) {
    let renamed = old_freeforms(snapshot)
        .into_keys()
        .filter_map(|id| Some((id.to_string(), ids.get(id)?.clone())))
        .collect();
    let mut changes = with_new_ids(snapshot, ids);
    changes.push(main_ids_record(
        snapshot,
        MergeLogKind::Freeform,
        "",
        ids,
        ProvenanceStamp { time, short_id },
    ));
    (renamed, changes)
}

/// Migrates the project folder of `snapshot`, a project without a commit, in place, and gives the
/// state it has then; `None` without an old Freeform, and nothing is written.
pub fn migrate_freeforms_in_folder(
    snapshot: &ProjectSnapshot,
    time: &str,
    short_id: &str,
) -> Result<Option<ProjectSnapshot>, ProjectKernelError> {
    if !has_old_freeforms(snapshot) {
        return Ok(None);
    }
    let ids = freeform_ids(&[snapshot]);
    let (_, changes) = migrate_freeforms(snapshot, &ids, time, short_id);
    write_changed_records(snapshot.root(), &changes)?;
    Ok(Some(snapshot.with_changes(&changes)))
}

/// `snapshot` as the migration of its old Freeforms would leave it, in memory: what says whether
/// a branch whose migration waits may be committed.
pub fn with_migrated_freeforms(snapshot: &ProjectSnapshot) -> ProjectSnapshot {
    snapshot.with_changes(&with_new_ids(snapshot, &freeform_ids(&[snapshot])))
}

/// `before`, an earlier state compared with `after`, with the IDs `after` knows its old Freeforms
/// by, so that a migrated Freeform is the same component in both; one `after` never had a new ID
/// for keeps the old one. `None` if there is nothing to translate: `before` has no old Freeform,
/// or `after` still has one itself.
pub fn with_freeforms_as_in(
    before: &ProjectSnapshot,
    after: &ProjectSnapshot,
) -> Option<ProjectSnapshot> {
    if !has_old_freeforms(before) || has_old_freeforms(after) {
        return None;
    }
    let ids = known_freeform_ids(&[after, before]);
    Some(before.with_changes(&with_new_ids(before, &ids)))
}

/// [`migrate_freeforms`] without the Provenance file. A reference to an old Freeform `snapshot`
/// does not have (any more) follows as well; an entity that is no old Freeform keeps its ID, also
/// if `ids` names it.
pub(crate) fn with_new_ids(
    snapshot: &ProjectSnapshot,
    ids: &BTreeMap<String, String>,
) -> Vec<ChangedRecord> {
    if ids.is_empty() {
        return Vec::new();
    }
    let old: BTreeSet<&str> = old_freeforms(snapshot).into_keys().collect();
    let renamed: BTreeMap<String, String> = ids
        .iter()
        .filter(|(id, _)| !has_id_prefix(id, prefix()))
        .filter(|(id, _)| old.contains(id.as_str()) || snapshot.index().entity(id).is_none())
        .map(|(id, new)| (id.clone(), new.clone()))
        .collect();
    let new: BTreeSet<&str> = old
        .iter()
        .filter_map(|id| renamed.get(*id))
        .map(String::as_str)
        .collect();
    let mut changes: Vec<ChangedRecord> = rename_ids(snapshot, &renamed, OldId::Forget)
        .into_iter()
        .map(|change| {
            let json = change.after().and_then(|text| {
                let json: Value = serde_json::from_str(text).ok()?;
                let is_new = string_field(&json, "id").is_some_and(|id| new.contains(id));
                (is_new && is_old(&json)).then(|| as_freeform(json, ids))
            });
            match json {
                Some(json) => {
                    ChangedRecord::new(snapshot, change.path(), Some(format_project_record(&json)))
                }
                None => change,
            }
        })
        .collect();
    let mut counters = IdAssignment::new(snapshot);
    ids.values().for_each(|id| counters.retire(id));
    changes.extend(counters.changed_record());
    changes
}

/// The old Freeform `json` as a `freeform`; its `branchId` gets its new form.
fn as_freeform(mut json: Value, ids: &BTreeMap<String, String>) -> Value {
    json["type"] = Value::from(ComponentKind::Freeform.record_text());
    if let Some(branch_id) = string_field(&json, BRANCH_ID).and_then(|id| ids.get(id)) {
        json[BRANCH_ID] = Value::from(branch_id.as_str());
    }
    if let Some(parameters) = json.get_mut("parameters").and_then(Value::as_object_mut) {
        for field in OBJECT_PARAMETERS {
            parameters.shift_remove(field);
        }
    }
    json
}

/// The records of the old Freeforms of `snapshot`, by ID.
pub(crate) fn old_freeforms(snapshot: &ProjectSnapshot) -> BTreeMap<&str, &Value> {
    snapshot
        .objects()
        .iter()
        .filter(|object| *object.kind() == ComponentKind::GenericObject)
        .filter_map(|object| {
            let json = snapshot.record(object.record_path())?.json()?;
            is_old(json).then_some((object.id(), json))
        })
        .collect()
}

fn is_old(json: &Value) -> bool {
    string_field(json, "type") == Some(ComponentKind::GenericObject.record_text())
        && json
            .get("parameters")
            .and_then(|parameters| string_field(parameters, "kind"))
            == Some("primitive")
}

/// The number of the Main ID `id` of a Freeform, e.g. 7 for `freeform-007`.
fn number(id: &str) -> Option<u64> {
    numbered_id(id)
        .filter(|(id_prefix, _)| *id_prefix == prefix())
        .map(|(_, number)| number)
}

/// The ID prefix of a Freeform, which its module knows.
fn prefix() -> &'static str {
    component_module(&ComponentKind::Freeform)
        .expect("the Freeform has a module")
        .id_prefix()
}

const BRANCH_ID: &str = "branchId";
