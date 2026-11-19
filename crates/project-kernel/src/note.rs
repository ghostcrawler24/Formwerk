//! Notes (#384): free text of the project with a title, a Project Record without host each
//! (`record_folder.rs`), `notes/note-001.json`:
//!
//! ```json
//! {"id":"note-001","recordSchemaVersion":1,"type":"note",
//!  "title":"Besprechung","text":"Brüstung mit Bauherr klären",
//!  "author":"Pascal Waas","created":"2026-11-19T10:12:00Z"}
//! ```
//!
//! A note stands for itself: it is neither a Comment Thread (attached to components) nor the
//! Description of a component. The merge takes it per field like a Comment Thread (#395).

use serde_json::{Value, json};

use crate::id_counters::IdAssignment;
use crate::record_folder::NOTES;
use crate::representation::{EntityKind, string_field};
use crate::validation::{RECORD_SCHEMA_VERSION, ValidationDiagnostic};
use crate::writing::format_project_record;
use crate::{ChangedRecord, ProjectKernelError, ProjectRecord, ProjectSnapshot};

/// Input of „Notiz anlegen“. Author and time come from outside the kernel: the orchestrator
/// gives the author of the Git configuration (`user.name`) and the time now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewNote {
    pub title: String,
    pub text: String,
    pub author: String,
    /// RFC 3339 in UTC with whole seconds, e.g. `2026-11-19T10:12:00Z`.
    pub created: String,
}

/// Input of „Notiz ändern“: the new title and text of the note `id`; author and creation
/// stay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteEdit {
    pub id: String,
    pub title: String,
    pub text: String,
}

/// A note as the project has it; a field it lacks is empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    id: String,
    record_path: std::path::PathBuf,
    title: String,
    text: String,
    author: String,
    created: String,
}

impl Note {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn record_path(&self) -> &std::path::Path {
        &self.record_path
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn author(&self) -> &str {
        &self.author
    }

    /// RFC 3339 in UTC, e.g. `2026-11-19T10:12:00Z`.
    pub fn created(&self) -> &str {
        &self.created
    }
}

/// The notes of `records`, by path; a record without `id` is left out.
pub(crate) fn parse_notes(records: &[ProjectRecord]) -> Vec<Note> {
    NOTES
        .records(records)
        .filter_map(|(record, json)| {
            let field = |name| string_field(json, name).unwrap_or("").to_string();
            Some(Note {
                id: string_field(json, "id")?.to_string(),
                record_path: record.relative_path().to_path_buf(),
                title: field("title"),
                text: field("text"),
                author: field("author"),
                created: field("created"),
            })
        })
        .collect()
}

/// The checks of the notes beyond those of every record without host: `title`, `text`,
/// `author` and `created` are strings.
pub(crate) fn validate_notes(
    snapshot: &ProjectSnapshot,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    for (record, json) in NOTES.validate(snapshot, diagnostics) {
        if !["title", "text", "author", "created"]
            .into_iter()
            .all(|name| string_field(json, name).is_some())
        {
            let id = string_field(json, "id").unwrap_or("<unknown>");
            diagnostics.push(ValidationDiagnostic::error(
                Some(record.relative_path().to_path_buf()),
                format!("Note {id} must have a title, a text, an author and a creation time"),
            ));
        }
    }
}

/// „Notiz anlegen“: the ID of the new note, its record and `id-counters.json` with the
/// counter `note`. A title of only spaces is an invalid change.
pub(crate) fn create_note(
    snapshot: &ProjectSnapshot,
    note: &NewNote,
) -> Result<(Vec<String>, Vec<ChangedRecord>), ProjectKernelError> {
    require_title(&note.title)?;
    let mut ids = IdAssignment::new(snapshot);
    let id = ids.next_id(NOTES.prefix);
    let record = json!({
        "id": id,
        "recordSchemaVersion": RECORD_SCHEMA_VERSION,
        "type": NOTES.record_type,
        "title": note.title,
        "text": note.text,
        "author": note.author,
        "created": note.created,
    });
    let mut records = vec![ChangedRecord::new(
        snapshot,
        NOTES.record_path(&id),
        Some(format_project_record(&record)),
    )];
    records.extend(ids.changed_record());
    Ok((vec![id], records))
}

/// „Notiz ändern“: the record of the note with the new title and text. An ID that is no note
/// and a title of only spaces are an invalid change.
pub(crate) fn change_note(
    snapshot: &ProjectSnapshot,
    edit: &NoteEdit,
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    let note = existing_note(snapshot, &edit.id)?;
    require_title(&edit.title)?;
    let record = snapshot
        .record(note.record_path())
        .ok_or_else(|| ProjectKernelError::invalid_change(format!("{} is no note", edit.id)))?;
    let mut json = record
        .json()
        .cloned()
        .ok_or_else(|| ProjectKernelError::invalid_change(format!("{} is no note", edit.id)))?;
    let Some(fields) = json.as_object_mut() else {
        return Err(ProjectKernelError::invalid_change(format!(
            "{} is no note",
            edit.id
        )));
    };
    fields.insert("title".to_string(), Value::from(edit.title.as_str()));
    fields.insert("text".to_string(), Value::from(edit.text.as_str()));
    Ok(vec![ChangedRecord::new(
        snapshot,
        note.record_path(),
        Some(format_project_record(&json)),
    )])
}

/// „Notiz löschen“: removes the record of the note `id`; its ID is not given out again. An
/// ID that is no note is an invalid change.
pub(crate) fn delete_note(
    snapshot: &ProjectSnapshot,
    id: &str,
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    let note = existing_note(snapshot, id)?;
    let mut ids = IdAssignment::new(snapshot);
    ids.retire(id);
    let mut records = vec![ChangedRecord::new(snapshot, note.record_path(), None)];
    records.extend(ids.changed_record());
    Ok(records)
}

fn existing_note<'s>(
    snapshot: &'s ProjectSnapshot,
    id: &str,
) -> Result<&'s Note, ProjectKernelError> {
    snapshot
        .index()
        .entity(id)
        .filter(|entry| entry.kind() == EntityKind::Note)
        .and_then(|_| snapshot.notes().iter().find(|note| note.id() == id))
        .ok_or_else(|| ProjectKernelError::invalid_change(format!("{id} is no note")))
}

fn require_title(title: &str) -> Result<(), ProjectKernelError> {
    if title.trim().is_empty() {
        return Err(ProjectKernelError::invalid_change("a note needs a title"));
    }
    Ok(())
}
