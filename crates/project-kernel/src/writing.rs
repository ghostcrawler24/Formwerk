//! The one format and file operation for Project Records the kernel writes.
//!
//! Written records are JSON with two-space indentation, LF line endings and a
//! final line break. Fields keep the declaration order of the serialized struct
//! (`serde_json` sorts the keys of a `Value` map), so equal input gives
//! byte-identical files on every operating system.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

use serde::Serialize;

use crate::ProjectKernelError;

/// Text of a written Project Record.
pub(crate) fn format_project_record(record: &impl Serialize) -> String {
    let mut text = serde_json::to_string_pretty(record)
        .expect("Project Record structs have string keys and serialize to JSON");
    text.push('\n');
    text
}

/// Writes `text` as a new Project Record at `relative_path` (joined with `/`)
/// below the project folder `root` and creates missing folders on the way. An
/// existing file is never overwritten.
pub(crate) fn write_new_project_record(
    root: &Path,
    relative_path: &str,
    text: &str,
) -> Result<(), ProjectKernelError> {
    let path = root.join(relative_path);
    let write = || -> io::Result<()> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?
            .write_all(text.as_bytes())
    };
    write().map_err(|source| ProjectKernelError::WritePath { path, source })
}
