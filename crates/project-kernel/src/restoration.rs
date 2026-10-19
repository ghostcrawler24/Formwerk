//! „Wiederherstellen“: Rückgängig and Wiederholen give Project Records back the text they
//! had before or after an accepted change. The kernel names both restorations with every
//! accepted change, over every record it changed except `id-counters.json`, so a counter
//! never goes back (ADR 0005).

use std::path::{Component, Path, PathBuf};

use crate::id_counters::ID_COUNTERS_RECORD;
use crate::{
    ChangedRecord, ProjectChange, ProjectKernelError, ProjectRecord, ProjectSnapshot,
    format_project_record_path,
};

/// One Project Record that [`ProjectChange::RestoreRecords`] restores.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordRestoration {
    /// Path relative to the project folder, joined with `/`.
    pub path: PathBuf,
    /// Text the file must have on disk now, byte for byte; `None`: there must be no file.
    pub expected: Option<String>,
    /// Text the record gets; `None` deletes it.
    pub target: Option<String>,
}

/// The records `restorations` change, each to its target text, once every entry is valid
/// and every file on `snapshot`'s disk has its expected text. An entry for
/// `id-counters.json` or for a path outside the project folder is a
/// [`ProjectKernelError::InvalidChange`]; a file without the expected text was changed
/// outside the kernel, a [`ProjectKernelError::RestoreConflict`] naming the first one.
pub(crate) fn restore_records(
    snapshot: &ProjectSnapshot,
    restorations: &[RecordRestoration],
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    let paths = restorations
        .iter()
        .map(|restoration| restored_path(&restoration.path))
        .collect::<Result<Vec<_>, _>>()?;
    for (path, restoration) in paths.iter().zip(restorations) {
        // The snapshot holds the text of every record just as it was read from disk.
        let on_disk = snapshot.record(path).map(ProjectRecord::text);
        if on_disk != restoration.expected.as_deref() {
            return Err(ProjectKernelError::RestoreConflict { path: path.clone() });
        }
    }
    Ok(paths
        .into_iter()
        .zip(restorations)
        .map(|(path, restoration)| ChangedRecord::new(snapshot, path, restoration.target.clone()))
        .collect())
}

/// `path` joined with `/`, if the kernel may restore a record there: inside the project
/// folder, and not `id-counters.json`.
fn restored_path(path: &Path) -> Result<PathBuf, ProjectKernelError> {
    let mut components = path.components().peekable();
    let inside = components.peek().is_some()
        && components.all(|component| matches!(component, Component::Normal(_)));
    if !inside {
        return Err(ProjectKernelError::InvalidChange {
            reason: format!("{} is not a path inside the project folder", path.display()),
        });
    }
    let path = PathBuf::from(format_project_record_path(path));
    if path == Path::new(ID_COUNTERS_RECORD) {
        return Err(ProjectKernelError::InvalidChange {
            reason: format!("{ID_COUNTERS_RECORD} is never restored, so no ID counter goes back"),
        });
    }
    Ok(path)
}

/// Rückgängig and Wiederholen of an accepted change that changed `records`.
pub(crate) fn undo_and_redo(records: &[ChangedRecord]) -> (ProjectChange, ProjectChange) {
    let restored = || {
        records
            .iter()
            .filter(|record| record.path() != Path::new(ID_COUNTERS_RECORD))
    };
    let restoration =
        |record: &ChangedRecord, expected: Option<&str>, target: Option<&str>| RecordRestoration {
            path: record.path().to_path_buf(),
            expected: expected.map(str::to_string),
            target: target.map(str::to_string),
        };
    let undo = restored()
        .map(|record| restoration(record, record.after(), record.before()))
        .collect();
    let redo = restored()
        .map(|record| restoration(record, record.before(), record.after()))
        .collect();
    (
        ProjectChange::RestoreRecords(undo),
        ProjectChange::RestoreRecords(redo),
    )
}
