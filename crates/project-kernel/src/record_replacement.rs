//! „Records ersetzen“ (#289): Project Records get a new text as a whole, for the AI
//! Patch (#513), which describes a change as a JSON Patch on a file. Unlike
//! „Wiederherstellen“ (`restoration.rs`) it is a change of the model like any other: the
//! locks apply (gesperrter Layer, AI Access), and only the Validation Errors it adds block
//! it. It neither creates nor deletes a record.

use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::cad_attributes::{CadAttributeKind, cad_record_text};
use crate::id_counters::ID_COUNTERS_RECORD;
use crate::writing::format_project_record;
use crate::{ChangedRecord, ProjectKernelError, ProjectSnapshot, format_project_record_path};

/// One Project Record that [`crate::ProjectChange::ReplaceRecords`] gives a new text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordReplacement {
    /// Path relative to the project folder, of a record the project has.
    pub path: PathBuf,
    /// The whole text the record gets.
    pub text: String,
}

impl RecordReplacement {
    /// The record at `path` with the content `json`, in the format Formwerk writes it, so a
    /// diff shows only what changed.
    pub fn of_json(path: impl Into<PathBuf>, json: &Value) -> Self {
        let path = path.into();
        let text = CadAttributeKind::ALL
            .into_iter()
            .find(|kind| path == Path::new(kind.record_path()))
            .map_or_else(
                || format_project_record(json),
                |kind| cad_record_text(kind, json),
            );
        Self { path, text }
    }
}

/// The records `replacements` change, each to its new text. A path the project has no
/// record at (the change creates none) and `id-counters.json` (no ID counter goes back) are
/// a [`ProjectKernelError::InvalidChange`].
pub(crate) fn replace_records(
    snapshot: &ProjectSnapshot,
    replacements: &[RecordReplacement],
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    replacements
        .iter()
        .map(|replacement| {
            let path = PathBuf::from(format_project_record_path(&replacement.path));
            if path == Path::new(ID_COUNTERS_RECORD) {
                return Err(ProjectKernelError::InvalidChange {
                    reason: format!("{ID_COUNTERS_RECORD} is never replaced"),
                });
            }
            if snapshot.record(&path).is_none() {
                return Err(ProjectKernelError::InvalidChange {
                    reason: format!("the project has no record {}", path.display()),
                });
            }
            Ok(ChangedRecord::new(
                snapshot,
                path,
                Some(replacement.text.clone()),
            ))
        })
        .collect()
}
