//! The Provenance files of the merges, `provenance/merge/<time>-<short id>.json`, one per
//! merge (ADR 0016): the kernel reads them as entries of their own, like the Provenance Log
//! of the AI. A file that is no valid entry is a Validation Warning at the log, not an Error:
//! the log is no part of the model.
//!
//! „Aus Branch übernehmen“ (#389) writes a file of the same fields with `"kind":"takeOver"`;
//! it is read the same way. So are those of `"kind":"arrival"` (`arrival.rs`, #544) and of
//! `"kind":"freeform"` (`freeform_migration.rs`, #553), which have no source and no commits.
//!
//! All files together are the table of the Main IDs (ADR 0019): `mainIds` lists, per merge
//! into `main`, which Branch ID got which Main ID; [`current_id`] maps a Branch ID to today's
//! ID without the branch it was written on. Files from before (M8) list `renumbered` instead:
//! there an old reference „#wall-003“ means, depending on the branch it was written on,
//! another component, and [`resolve_old_id`] maps it with that branch or commit.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::MergeInfo;
use crate::ProjectSnapshot;
use crate::validation::ValidationDiagnostic;

/// When a merge, a take-over, an arrival or the migration of the old Freeforms took place, and
/// so the name of its Provenance file.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ProvenanceStamp<'a> {
    /// RFC 3339 in UTC, e.g. `2026-11-19T10:12:00Z`.
    pub(crate) time: &'a str,
    /// Makes the name unique with the time.
    pub(crate) short_id: &'a str,
}

impl ProvenanceStamp<'_> {
    /// `provenance/merge/<time>-<short id>.json`.
    pub(crate) fn record_path(self) -> PathBuf {
        let Self { time, short_id } = self;
        PathBuf::from(format!(
            "{MERGE_PROVENANCE_FOLDER}/{}-{short_id}.json",
            time.replace(':', "-")
        ))
    }
}

/// Folder of the Provenance files of the merges, one file per merge.
const MERGE_PROVENANCE_FOLDER: &str = "provenance/merge";

/// A merge as its Provenance file records it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeLog {
    record_path: PathBuf,
    entry: MergeLogEntry,
}

/// The fields of a Provenance file of a merge the kernel reads; the answers stay unread.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MergeLogEntry {
    /// `takeOver` for „Aus Branch übernehmen“, `arrival` for an arrival in `main` without a
    /// merge, `freeform` for the migration of the old Freeforms; a merge's file has no `kind`.
    #[serde(default)]
    kind: MergeLogKind,
    time: String,
    target: String,
    source: String,
    base_commit: String,
    target_commit: String,
    source_commit: String,
    /// The Main IDs the merge gave out (#458).
    #[serde(default)]
    main_ids: Vec<MainId>,
    /// The Main IDs of the target that moved up to the next free number (Pull on `main`).
    #[serde(default)]
    moved: Vec<IdMove>,
    /// The renumberings of a merge from before the Main ID (M8, #367).
    #[serde(default)]
    renumbered: Vec<Renumbering>,
}

/// The fields every written Provenance file begins with: of a merge, a take-over, an arrival
/// and the migration of the old Freeforms. Their order is the one in the file.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ProvenanceHead<'a> {
    /// Left out in the file of a merge.
    #[serde(skip_serializing_if = "MergeLogKind::is_merge")]
    kind: MergeLogKind,
    time: &'a str,
    target: &'a str,
    source: &'a str,
    base_commit: &'a str,
    target_commit: &'a str,
    source_commit: &'a str,
}

impl<'a> ProvenanceHead<'a> {
    /// Of the merge or the take-over `info`.
    pub(super) fn new(kind: MergeLogKind, stamp: ProvenanceStamp<'a>, info: &'a MergeInfo) -> Self {
        Self {
            kind,
            time: stamp.time,
            target: &info.target,
            source: &info.source,
            base_commit: &info.base_commit,
            target_commit: &info.target_commit,
            source_commit: &info.source_commit,
        }
    }

    /// Of an arrival in `main` or the migration of the old Freeforms, which have no source and
    /// no commits.
    pub(super) fn without_commits(
        kind: MergeLogKind,
        target: &'a str,
        stamp: ProvenanceStamp<'a>,
    ) -> Self {
        Self {
            kind,
            time: stamp.time,
            target,
            source: "",
            base_commit: "",
            target_commit: "",
            source_commit: "",
        }
    }
}

/// An earlier ID and the one its entity has since, as `mainIds` of a Provenance file lists it: a
/// Branch ID and the Main ID it got when its entity arrived in `main`,
/// `{"branchId": "wall~DV-7f3k9q", "mainId": "wall-015"}`, or the ID of an old Freeform and its
/// new one (#553), `{"branchId": "generic-001", "mainId": "freeform-001"}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MainId {
    #[serde(rename = "branchId")]
    earlier_id: String,
    main_id: String,
}

impl MainId {
    pub(crate) fn new(earlier_id: String, main_id: String) -> Self {
        Self {
            earlier_id,
            main_id,
        }
    }

    /// The ID the entity had before, e.g. in its branch `wall~DV-7f3k9q`, or as an old Freeform
    /// `generic-001`.
    pub fn earlier_id(&self) -> &str {
        &self.earlier_id
    }

    /// The ID it has since, e.g. `wall-015`.
    pub fn main_id(&self) -> &str {
        &self.main_id
    }
}

/// A Main ID that moved up to another, as `moved` of a Provenance file lists it:
/// `{"from": "wall-016", "to": "wall-017"}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdMove {
    from: String,
    to: String,
}

impl IdMove {
    pub(super) fn new(from: String, to: String) -> Self {
        Self { from, to }
    }

    /// The Main ID the entity had on the local `main`, e.g. `wall-016`.
    pub fn from(&self) -> &str {
        &self.from
    }

    /// The next free number it has since, e.g. `wall-017`.
    pub fn to(&self) -> &str {
        &self.to
    }
}

/// `moved` followed by `later`, which starts from the IDs after it: what moved twice is one move,
/// and what is back at its ID is none. The moves of `later` are one step, in which two entities
/// may change their IDs with each other.
pub(super) fn moved_on(mut moved: Vec<IdMove>, mut later: Vec<IdMove>) -> Vec<IdMove> {
    for before in &mut moved {
        if let Some(next) = later.iter().position(|next| next.from == before.to) {
            before.to = later.remove(next).to;
        }
    }
    moved.extend(later);
    moved.retain(|moved| moved.from != moved.to);
    moved
}

/// A component of the incoming branch that got a new ID because the target created another
/// one with the same ID (M8, #367), as the Provenance files from before the Main ID list it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Renumbering {
    from: String,
    to: String,
    branch: String,
}

impl Renumbering {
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

/// What wrote a Provenance file under `provenance/merge/`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MergeLogKind {
    /// A merge of the source into the target.
    #[default]
    Merge,
    /// „Aus Branch übernehmen“ (#389): components of the source taken into the target.
    TakeOver,
    /// The objects of a folder that became the first commit of `main` on opening (#544).
    Arrival,
    /// The old Freeforms with the IDs they got as a kind of their own on opening (#553).
    Freeform,
}

impl MergeLogKind {
    fn is_merge(&self) -> bool {
        *self == Self::Merge
    }
}

impl MergeLog {
    pub fn record_path(&self) -> &Path {
        &self.record_path
    }

    /// What wrote the file.
    pub fn kind(&self) -> MergeLogKind {
        self.entry.kind
    }

    /// When the merge finished, RFC 3339 in UTC.
    pub fn time(&self) -> &str {
        &self.entry.time
    }

    /// The branch merged into.
    pub fn target(&self) -> &str {
        &self.entry.target
    }

    /// The branch merged.
    pub fn source(&self) -> &str {
        &self.entry.source
    }

    pub fn base_commit(&self) -> &str {
        &self.entry.base_commit
    }

    pub fn target_commit(&self) -> &str {
        &self.entry.target_commit
    }

    pub fn source_commit(&self) -> &str {
        &self.entry.source_commit
    }

    /// The Branch IDs that got their Main ID, and the old Freeforms that got their new ID.
    pub fn main_ids(&self) -> &[MainId] {
        &self.entry.main_ids
    }

    /// The Main IDs of the target that moved up.
    pub fn moved(&self) -> &[IdMove] {
        &self.entry.moved
    }

    /// The components of the source that got a new ID, with their branch (files from M8).
    pub fn renumbered(&self) -> &[Renumbering] {
        &self.entry.renumbered
    }
}

/// Every valid Provenance file of a merge in `snapshot`, by path, which begins with the time.
pub fn read_merge_logs(snapshot: &ProjectSnapshot) -> Vec<MergeLog> {
    merge_log_records(snapshot)
        .filter_map(|(record_path, entry)| {
            Some(MergeLog {
                record_path: record_path.to_path_buf(),
                entry: entry.ok()?,
            })
        })
        .collect()
}

/// Today's ID of the entity with the Branch ID `id`: the Main ID a merge into `main` gave it
/// (`mainIds` of `logs`), wherever the reference was written; otherwise `id` itself. An old
/// Freeform (#553) had more than one ID: `generic~DV-7f3k9q`, `freeform~DV-7f3k9q` and then
/// `freeform-001`.
pub fn current_id(logs: &[MergeLog], id: &str) -> String {
    later_ids(logs, id).pop().unwrap_or_else(|| id.to_string())
}

/// The IDs the entity with the ID `id` got since, one after the other (`mainIds` of `logs`).
pub(crate) fn later_ids(logs: &[MergeLog], id: &str) -> Vec<String> {
    let mut later: Vec<String> = Vec::new();
    loop {
        let last = later.last().map_or(id, String::as_str);
        let next = logs
            .iter()
            .flat_map(MergeLog::main_ids)
            .find(|main_id| main_id.earlier_id() == last)
            .map(|main_id| main_id.main_id().to_string());
        match next {
            Some(next) if next != id && !later.contains(&next) => later.push(next),
            _ => return later,
        }
    }
}

/// Today's ID of the component that had the ID `id` where it was written, `written_on` the
/// name of a branch or the ID of a commit: the ID a merge gave it, if a merge renumbered it
/// from that branch or from that commit of the source; otherwise `id` itself.
pub fn resolve_old_id(logs: &[MergeLog], id: &str, written_on: &str) -> String {
    logs.iter()
        .find_map(|log| {
            log.renumbered()
                .iter()
                .find(|renumbering| {
                    renumbering.from() == id
                        && (renumbering.branch() == written_on || log.source_commit() == written_on)
                })
                .map(|renumbering| renumbering.to().to_string())
        })
        .unwrap_or_else(|| id.to_string())
}

/// Whether `path` is a Provenance file of a merge: a JSON file under `provenance/merge/`.
pub(crate) fn is_merge_log_path(path: &Path) -> bool {
    path.starts_with(MERGE_PROVENANCE_FOLDER)
        && path.extension().and_then(|extension| extension.to_str()) == Some("json")
}

/// A Validation Warning per Provenance file of a merge that is no valid entry.
pub(crate) fn merge_log_warnings(
    snapshot: &ProjectSnapshot,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    for (record_path, entry) in merge_log_records(snapshot) {
        if let Err(reason) = entry {
            diagnostics.push(ValidationDiagnostic::warning(
                Some(record_path.to_path_buf()),
                format!("Merge Provenance file is not a valid merge entry: {reason}"),
            ));
        }
    }
}

fn merge_log_records(
    snapshot: &ProjectSnapshot,
) -> impl Iterator<Item = (&Path, Result<MergeLogEntry, String>)> {
    snapshot
        .records()
        .iter()
        .filter(|record| is_merge_log_path(record.relative_path()))
        .map(|record| {
            (
                record.relative_path(),
                serde_json::from_str(record.text()).map_err(|error| error.to_string()),
            )
        })
}
