//! Notes (#384) of the open project: the list for the panel *Notizblock* and „Notiz
//! anlegen“, „Notiz ändern“ and „Notiz löschen“ on the common path of every change
//! ([`Orchestrator::apply`] in `changes.rs`), each one Undo Step. The author of a new note
//! is the name of the Git configuration (`user.name`), its time now.

use std::time::SystemTime;

use project_kernel::{NewNote, NoteEdit, ProjectChange};
use serde::Serialize;

use crate::calendar::rfc3339_utc;
use crate::{ChangeResult, Orchestrator, OrchestratorError};

/// A Note of the open project: free text with a title.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    /// ID of the note, e.g. `note-001`.
    pub id: String,
    pub title: String,
    pub text: String,
    pub author: String,
    /// RFC 3339 in UTC, e.g. `2026-11-19T10:12:00Z`.
    pub created: String,
}

impl From<&project_kernel::Note> for Note {
    fn from(note: &project_kernel::Note) -> Self {
        Self {
            id: note.id().to_string(),
            title: note.title().to_string(),
            text: note.text().to_string(),
            author: note.author().to_string(),
            created: note.created().to_string(),
        }
    }
}

impl Orchestrator {
    /// The Notes of the open project, by ID. An error means there is no open project.
    pub fn notes(&self) -> Result<Vec<Note>, OrchestratorError> {
        Ok(self
            .current_project()?
            .snapshot
            .notes()
            .iter()
            .map(Note::from)
            .collect())
    }

    /// „Notiz anlegen“: a new note with `title` and `text`, by the author of the Git
    /// configuration, now. Accepted, it is the Undo Step „Notiz anlegen“. An error means
    /// there is no open project, the Git configuration names no author
    /// ([`OrchestratorError::AuthorNameMissing`]), the kernel refuses the change (an empty
    /// title) or the project folder could not be read or written.
    pub fn create_note(
        &mut self,
        title: &str,
        text: &str,
    ) -> Result<ChangeResult, OrchestratorError> {
        let note = NewNote {
            title: title.to_string(),
            text: text.to_string(),
            author: self.author_name()?,
            created: rfc3339_utc(SystemTime::now()),
        };
        self.apply(&ProjectChange::CreateNote(note))
    }

    /// „Notiz ändern“: gives the note `id` the title `title` and the text `text`; author and
    /// creation stay. Accepted, it is the Undo Step „Notiz ändern“. An error means there is
    /// no open project or the kernel refuses the change (an ID that is no note, an empty
    /// title).
    pub fn change_note(
        &mut self,
        id: &str,
        title: &str,
        text: &str,
    ) -> Result<ChangeResult, OrchestratorError> {
        self.apply(&ProjectChange::ChangeNote(NoteEdit {
            id: id.to_string(),
            title: title.to_string(),
            text: text.to_string(),
        }))
    }

    /// „Notiz löschen“: removes the note `id`. Accepted, it is the Undo Step „Notiz
    /// löschen“. An error means there is no open project or `id` is no note.
    pub fn delete_note(&mut self, id: &str) -> Result<ChangeResult, OrchestratorError> {
        self.apply(&ProjectChange::DeleteNote(id.to_string()))
    }
}
