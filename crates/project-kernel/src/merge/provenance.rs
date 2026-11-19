//! The Provenance files of the merges, `provenance/merge/<time>-<short id>.json`, one per
//! merge (ADR 0016): the kernel reads them as entries of their own, like the Provenance Log
//! of the AI. A file that is no valid entry is a Validation Warning at the log, not an Error:
//! the log is no part of the model.
//!
//! „Aus Branch übernehmen“ (#389) writes a file of the same fields with `"kind":"takeOver"`
//! when it renumbered a component; it is read the same way.
//!
//! An old reference „#wall-003“ means, depending on the branch it was written on, another
//! component: [`resolve_old_id`] maps it with that branch or commit to today's ID.

use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::outcome::MERGE_PROVENANCE_FOLDER;
use super::renumber::Renumbering;
use crate::ProjectSnapshot;
use crate::validation::ValidationDiagnostic;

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
    /// `takeOver` for „Aus Branch übernehmen“; a merge's file has no `kind`.
    #[serde(default)]
    kind: MergeLogKind,
    time: String,
    target: String,
    source: String,
    base_commit: String,
    target_commit: String,
    source_commit: String,
    renumbered: Vec<Renumbering>,
}

/// What wrote a Provenance file under `provenance/merge/`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MergeLogKind {
    /// A merge of the source into the target.
    #[default]
    Merge,
    /// „Aus Branch übernehmen“ (#389): components of the source taken into the target, only
    /// written when one was renumbered.
    TakeOver,
}

impl MergeLog {
    pub fn record_path(&self) -> &Path {
        &self.record_path
    }

    /// A merge or a take-over.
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

    /// The components of the source that got a new ID, with their branch.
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
