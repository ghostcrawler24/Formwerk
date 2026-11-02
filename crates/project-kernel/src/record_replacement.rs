//! „Records ersetzen“ (#289): Project Records get a new text as a whole, for the patch
//! prototype of the AI, which describes a change as a JSON Patch on a file. Unlike
//! „Wiederherstellen“ (`restoration.rs`) it is a change of the model like any other: the
//! locks apply (gesperrter Layer, AI Access), and only the Validation Errors it adds block
//! it. It neither creates nor deletes a record.

use std::path::{Path, PathBuf};

use crate::id_counters::ID_COUNTERS_RECORD;
use crate::{ChangedRecord, ProjectKernelError, ProjectSnapshot, format_project_record_path};

/// One Project Record that [`crate::ProjectChange::ReplaceRecords`] gives a new text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordReplacement {
    /// Path relative to the project folder, of a record the project has.
    pub path: PathBuf,
    /// The whole text the record gets.
    pub text: String,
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
