//! The migration of a Model Branch from before the ID system of ADR 0019 (#465): what exists
//! only in the branch gets a Branch ID with the code of the branch, the rest keeps its ID as
//! a Main ID. The Application Orchestrator decides which branches it migrates and commits the
//! records; the renaming itself is [`rename_ids`].

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use crate::id_counters::{IdAssignment, counters_reset_to};
use crate::id_rewrite::{OldId, rename_ids};
use crate::id_scheme::{IdForm, IdScheme};
use crate::representation::EntityKind;
use crate::{ChangedRecord, ProjectSnapshot};

/// The Branch IDs of the state `branch` of a branch from before, with the records that give
/// them (folders, `id`, every reference, see [`rename_ids`]). An entity gets one if its ID is
/// a Main ID that the common state `common` of the branch and `main` does not have (`None`:
/// the histories have none), and `main` does not have it exactly so (its record, or its entry
/// in a file of many, differs or is missing). The new IDs follow `scheme`, the *Branch with
/// Code* of the branch, in the order of the old IDs; the old ones go. The counters of
/// `id-counters.json` go back to `common` for the prefixes renamed, because these numbers were
/// never in `main`. An entity that has a Branch ID already stays, so migrating twice changes
/// nothing. Returns old ID → Branch ID and the records; both empty if nothing changes.
pub fn migrate_to_branch_ids(
    branch: &ProjectSnapshot,
    common: Option<&ProjectSnapshot>,
    main: &ProjectSnapshot,
    scheme: IdScheme,
) -> (BTreeMap<String, String>, Vec<ChangedRecord>) {
    let only_in_branch: BTreeSet<&str> = branch
        .index()
        .entities()
        .filter(|entry| !matches!(entry.kind(), EntityKind::Project | EntityKind::Asset))
        .map(|entry| entry.id())
        .filter(|id| matches!(IdForm::of(id), Some(IdForm::Main { .. })))
        .filter(|id| common.is_none_or(|common| common.index().entity(id).is_none()))
        .filter(|id| entity_json(main, id) != entity_json(branch, id))
        .collect();
    let in_branch = branch.clone().with_id_scheme(scheme);
    let mut assignment = IdAssignment::new(&in_branch);
    let renamed: BTreeMap<String, String> = only_in_branch
        .into_iter()
        .filter_map(|id| {
            let prefix = IdForm::of(id)?.prefix();
            Some((id.to_string(), assignment.next_id(prefix)))
        })
        .collect();
    let mut records = rename_ids(branch, &renamed, OldId::Forget);
    let prefixes = renamed
        .keys()
        .filter_map(|id| IdForm::of(id).map(|form| form.prefix().to_string()))
        .collect();
    records.extend(counters_reset_to(branch, common, &prefixes));
    (renamed, records)
}

/// The JSON of the entity `id` in `snapshot`: its record, or its entry in a file of many such
/// as `storeys.json` or a CAD Attribute file; `None` without it.
fn entity_json<'a>(snapshot: &'a ProjectSnapshot, id: &str) -> Option<&'a Value> {
    let path = snapshot.index().entity(id)?.record_path().to_path_buf();
    let json = snapshot.record(path)?.json()?;
    let has_id = |value: &&Value| value.get("id").and_then(Value::as_str) == Some(id);
    if has_id(&json) {
        return Some(json);
    }
    json.as_object()?
        .values()
        .filter_map(Value::as_array)
        .flatten()
        .find(has_id)
}
