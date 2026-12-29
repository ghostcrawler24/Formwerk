//! The arrival in `main` without a merge (#544, ADR 0019): opening makes the `main` of a
//! repository without a commit from a folder that has objects with Branch IDs, e.g. a copy of
//! the folder of a branch without `.git`. They arrive in `main` with it and get their Main IDs
//! as in a merge ([`switch_to_main_ids`]); what has a Main ID already stays as it is. There is
//! no history that says when each was created, so within hosts and subblocks the Branch ID
//! gives the order. The Provenance file `provenance/merge/<time>-<short id>.json` of the kind
//! `arrival` lists them as `mainIds`.
//!
//! The Application Orchestrator decides when it applies, validates the state after it, writes
//! it and commits it.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::Serialize;

use super::outcome::{MERGE_PROVENANCE_FOLDER, records_between, switch_to_main_ids};
use super::provenance::MainId;
use crate::writing::{format_project_record, write_changed_records};
use crate::{ChangedRecord, ProjectKernelError, ProjectSnapshot};

/// The arrival of the objects with a Branch ID of a project state in `main`, in memory until
/// [`Self::write`].
#[derive(Debug, Clone)]
pub struct ArrivalInMain {
    main_ids: Vec<MainId>,
    records: Vec<ChangedRecord>,
    after: ProjectSnapshot,
}

/// The arrival of every entity of `snapshot` with a Branch ID in `main` (see the module), at
/// `time` (RFC 3339 in UTC), which names the Provenance file with `short_id`; `None` if there
/// is none.
pub fn arrive_in_main(
    snapshot: &ProjectSnapshot,
    time: &str,
    short_id: &str,
) -> Option<ArrivalInMain> {
    let (main_ids, mut records) = switch_to_main_ids(snapshot, &BTreeMap::new());
    if main_ids.is_empty() {
        return None;
    }
    records.push(provenance_record(
        snapshot, "arrival", "main", &main_ids, time, short_id,
    ));
    let after = snapshot.with_changes(&records);
    let records = records_between(snapshot, &after, &[&records]);
    Some(ArrivalInMain {
        main_ids,
        records,
        after,
    })
}

impl ArrivalInMain {
    /// The Branch IDs with the Main IDs they get, in the order the numbers were given out.
    pub fn main_ids(&self) -> &[MainId] {
        &self.main_ids
    }

    /// The state after it, with the ID-Schema of the state before.
    pub fn after(&self) -> &ProjectSnapshot {
        &self.after
    }

    /// Writes it into the project folder, all or nothing.
    pub fn write(&self) -> Result<(), ProjectKernelError> {
        write_changed_records(self.after.root(), &self.records)
    }

    /// Gives the records [`Self::write`] wrote their text from before back, e.g. when the
    /// commit failed after writing.
    pub fn take_back(&self) -> Result<(), ProjectKernelError> {
        let reverted: Vec<ChangedRecord> =
            self.records.iter().map(ChangedRecord::reversed).collect();
        write_changed_records(self.after.root(), &reverted)
    }
}

/// The Provenance file of the kind `kind` that lists `ids` (old ID → new ID) as `mainIds`
/// without a merge, for the migration of the old Freeforms (`freeform_migration.rs`, #553).
pub(crate) fn main_ids_record(
    snapshot: &ProjectSnapshot,
    kind: &'static str,
    target: &str,
    ids: &BTreeMap<String, String>,
    time: &str,
    short_id: &str,
) -> ChangedRecord {
    let main_ids: Vec<MainId> = ids
        .iter()
        .map(|(old, new)| MainId::new(old.clone(), new.clone()))
        .collect();
    provenance_record(snapshot, kind, target, &main_ids, time, short_id)
}

fn provenance_record(
    snapshot: &ProjectSnapshot,
    kind: &'static str,
    target: &str,
    main_ids: &[MainId],
    time: &str,
    short_id: &str,
) -> ChangedRecord {
    ChangedRecord::new(
        snapshot,
        PathBuf::from(format!(
            "{MERGE_PROVENANCE_FOLDER}/{}-{short_id}.json",
            time.replace(':', "-")
        )),
        Some(format_project_record(&ArrivalProvenance {
            kind,
            time,
            target,
            source: "",
            base_commit: "",
            target_commit: "",
            source_commit: "",
            main_ids,
        })),
    )
}

/// The Provenance file `provenance/merge/<time>-<short id>.json` of an arrival and of the
/// migration of the old Freeforms: the fields of a merge's, read by
/// [`super::read_merge_logs`], with `kind`. No branch and no commit is its source, so these
/// fields are empty.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ArrivalProvenance<'a> {
    kind: &'static str,
    time: &'a str,
    target: &'a str,
    source: &'a str,
    base_commit: &'a str,
    target_commit: &'a str,
    source_commit: &'a str,
    /// The IDs that got a new one.
    main_ids: &'a [MainId],
}
