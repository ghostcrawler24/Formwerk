//! The one format and the file operations for Project Records the kernel writes.
//!
//! Written records are JSON with two-space indentation, LF line endings and a
//! final line break. Fields keep the declaration order of the serialized struct,
//! or of the record read before for a rewritten `Value` (`serde_json` with
//! `preserve_order`), so equal input gives byte-identical files on every
//! operating system. The pens of `cad/pen-sets.json` stand on one line each (#184).

use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::ser::{Formatter, PrettyFormatter};

use crate::{ChangedRecord, ProjectKernelError};

/// Text of a written Project Record.
pub(crate) fn format_project_record(record: &impl Serialize) -> String {
    let mut text = serde_json::to_string_pretty(record)
        .expect("Project Record structs have string keys and serialize to JSON");
    text.push('\n');
    text
}

/// Text of a written Project Record as [`format_project_record`] writes it, but each object
/// or array nested `depth` deep or deeper on one line, `{ "number": 1, "width": 0.13 }`;
/// the record itself is at depth 1. So each pen of `cad/pen-sets.json` (depth 5: record,
/// `entries`, Pen Set, `pens`, pen) has its own line, and a Git diff shows the changed pen
/// (#184).
pub(crate) fn format_project_record_one_line_from(record: &impl Serialize, depth: usize) -> String {
    let mut bytes = Vec::new();
    let mut serializer = serde_json::Serializer::with_formatter(
        &mut bytes,
        OneLineFrom {
            pretty: PrettyFormatter::new(),
            depth: 0,
            one_line_from: depth,
            filled: Vec::new(),
        },
    );
    record
        .serialize(&mut serializer)
        .expect("Project Record structs have string keys and serialize to JSON");
    let mut text = String::from_utf8(bytes).expect("serde_json writes UTF-8");
    text.push('\n');
    text
}

/// The formatter of [`format_project_record_one_line_from`]: pretty above `one_line_from`,
/// on one line from there on, with a space after `:` and `,` and inside the braces.
struct OneLineFrom {
    pretty: PrettyFormatter<'static>,
    /// How deep the open object or array is, 1 for the record.
    depth: usize,
    one_line_from: usize,
    /// For each open object on one line, whether it has a field yet.
    filled: Vec<bool>,
}

impl OneLineFrom {
    fn one_line(&self) -> bool {
        self.depth >= self.one_line_from
    }
}

impl Formatter for OneLineFrom {
    fn begin_array<W: ?Sized + Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.depth += 1;
        if self.one_line() {
            writer.write_all(b"[")
        } else {
            self.pretty.begin_array(writer)
        }
    }

    fn end_array<W: ?Sized + Write>(&mut self, writer: &mut W) -> io::Result<()> {
        let written = if self.one_line() {
            writer.write_all(b"]")
        } else {
            self.pretty.end_array(writer)
        };
        self.depth -= 1;
        written
    }

    fn begin_array_value<W: ?Sized + Write>(
        &mut self,
        writer: &mut W,
        first: bool,
    ) -> io::Result<()> {
        match (self.one_line(), first) {
            (true, true) => Ok(()),
            (true, false) => writer.write_all(b", "),
            (false, _) => self.pretty.begin_array_value(writer, first),
        }
    }

    fn end_array_value<W: ?Sized + Write>(&mut self, writer: &mut W) -> io::Result<()> {
        if self.one_line() {
            Ok(())
        } else {
            self.pretty.end_array_value(writer)
        }
    }

    fn begin_object<W: ?Sized + Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.depth += 1;
        if self.one_line() {
            self.filled.push(false);
            writer.write_all(b"{")
        } else {
            self.pretty.begin_object(writer)
        }
    }

    fn end_object<W: ?Sized + Write>(&mut self, writer: &mut W) -> io::Result<()> {
        let written = if self.one_line() {
            let filled = self.filled.pop().unwrap_or(false);
            writer.write_all(if filled { b" }" } else { b"}" })
        } else {
            self.pretty.end_object(writer)
        };
        self.depth -= 1;
        written
    }

    fn begin_object_key<W: ?Sized + Write>(
        &mut self,
        writer: &mut W,
        first: bool,
    ) -> io::Result<()> {
        if !self.one_line() {
            return self.pretty.begin_object_key(writer, first);
        }
        if let Some(filled) = self.filled.last_mut() {
            *filled = true;
        }
        writer.write_all(if first { b" " } else { b", " })
    }

    fn begin_object_value<W: ?Sized + Write>(&mut self, writer: &mut W) -> io::Result<()> {
        if self.one_line() {
            writer.write_all(b": ")
        } else {
            self.pretty.begin_object_value(writer)
        }
    }

    fn end_object_value<W: ?Sized + Write>(&mut self, writer: &mut W) -> io::Result<()> {
        if self.one_line() {
            Ok(())
        } else {
            self.pretty.end_object_value(writer)
        }
    }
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

/// Writes the records of one change below the project folder `root`, all or none.
///
/// Every new text goes to a temporary file next to its target first, named
/// `<file name>.tmp`, which loading never reads as a Project Record. Then the
/// temporary files are renamed to their targets, and deleted records are removed
/// last, each with its folder below `objects/` or `views/` if that is empty afterwards. A new
/// record never replaces an existing file. If a step fails, every record already
/// changed gets its text from before back, the temporary files and the folders
/// created on the way are removed, and the error names the path that failed.
pub(crate) fn write_changed_records(
    root: &Path,
    records: &[ChangedRecord],
) -> Result<(), ProjectKernelError> {
    let mut writing = Writing {
        root,
        created_folders: Vec::new(),
        temporary_files: Vec::new(),
        changed: Vec::new(),
    };
    let result = writing.write(records);
    if result.is_err() {
        writing.roll_back();
    }
    result
}

/// What one call of [`write_changed_records`] has done so far, so it can be undone.
struct Writing<'a> {
    root: &'a Path,
    /// Folders created on the way to new records, outermost first.
    created_folders: Vec<PathBuf>,
    /// Temporary files not renamed to their target (yet).
    temporary_files: Vec<PathBuf>,
    /// Records changed on disk, in the order they were changed.
    changed: Vec<&'a ChangedRecord>,
}

impl<'a> Writing<'a> {
    fn write(&mut self, records: &'a [ChangedRecord]) -> Result<(), ProjectKernelError> {
        for record in records {
            let Some(text) = record.after() else {
                continue;
            };
            let target = self.root.join(record.path());
            let temporary = temporary_path(&target);
            self.create_folders(&target).map_err(write_error(&target))?;
            self.temporary_files.push(temporary.clone());
            fs::write(&temporary, text).map_err(write_error(&target))?;
        }

        for record in records.iter().filter(|record| record.after().is_some()) {
            let target = self.root.join(record.path());
            if record.before().is_none() && fs::symlink_metadata(&target).is_ok() {
                return Err(write_error(&target)(ErrorKind::AlreadyExists.into()));
            }
            let temporary = temporary_path(&target);
            fs::rename(&temporary, &target).map_err(write_error(&target))?;
            self.temporary_files.retain(|path| *path != temporary);
            self.changed.push(record);
        }

        for record in records.iter().filter(|record| record.after().is_none()) {
            let target = self.root.join(record.path());
            fs::remove_file(&target).map_err(write_error(&target))?;
            self.changed.push(record);

            // The folder of the 3D Object or View, for an Annotation Object first
            // `annotations/` in it.
            let folders = record.path().ancestors().skip(1).take_while(|folder| {
                folder.components().count() > 1
                    && (folder.starts_with("objects") || folder.starts_with("views"))
            });
            for folder in folders {
                let folder = self.root.join(folder);
                let is_empty = fs::read_dir(&folder)
                    .map_err(write_error(&folder))?
                    .next()
                    .is_none();
                if !is_empty {
                    break;
                }
                fs::remove_dir(&folder).map_err(write_error(&folder))?;
            }
        }
        Ok(())
    }

    /// Creates the folders missing on the way to `target` and remembers them.
    fn create_folders(&mut self, target: &Path) -> io::Result<()> {
        let Some(folder) = target.parent() else {
            return Ok(());
        };
        let missing = folder
            .ancestors()
            .take_while(|ancestor| !ancestor.exists())
            .collect::<Vec<_>>();
        for ancestor in missing.into_iter().rev() {
            fs::create_dir(ancestor)?;
            self.created_folders.push(ancestor.to_path_buf());
        }
        Ok(())
    }

    /// Restores the state before [`Self::write`] as far as the file system lets it. Errors
    /// are ignored: the error that made the change fail is the one to report.
    fn roll_back(&self) {
        for temporary in &self.temporary_files {
            let _ = fs::remove_file(temporary);
        }
        for record in self.changed.iter().rev() {
            let target = self.root.join(record.path());
            let _ = match record.before() {
                Some(text) => target
                    .parent()
                    .map_or(Ok(()), fs::create_dir_all)
                    .and_then(|()| fs::write(&target, text)),
                None => fs::remove_file(&target),
            };
        }
        for folder in self.created_folders.iter().rev() {
            let _ = fs::remove_dir(folder);
        }
    }
}

/// The temporary file next to `target`: its file name plus `.tmp`.
fn temporary_path(target: &Path) -> PathBuf {
    let mut file_name = target.file_name().unwrap_or_default().to_os_string();
    file_name.push(".tmp");
    target.with_file_name(file_name)
}

/// `map_err` adapter for a failed write of the record at `target`.
fn write_error(target: &Path) -> impl FnOnce(io::Error) -> ProjectKernelError {
    let path = target.to_path_buf();
    move |source| ProjectKernelError::WritePath { path, source }
}
