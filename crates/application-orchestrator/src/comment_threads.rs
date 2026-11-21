//! Comment Threads (#383) of the open project: the list for the panel *Kommentare* and
//! „Kommentar anlegen“ on the common path of every change ([`Orchestrator::apply`] in
//! `changes.rs`), one Undo Step. The author of an entry is the name of the Git
//! configuration (`user.name`), its time now; the kernel writes them as given.

use std::hash::BuildHasher;
use std::time::{SystemTime, UNIX_EPOCH};

use project_kernel::{CommentReply, CommentResolution, NewComment, NewCommentEntry, ProjectChange};
use serde::Serialize;

use crate::calendar::rfc3339_utc;
use crate::model_commit::version_control_error;
use crate::{ChangeResult, Orchestrator, OrchestratorError};

/// A Comment Thread of the open project: remarks attached to components.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CommentThread {
    /// ID of the thread, e.g. `comment-001`.
    pub id: String,
    /// IDs of the components it is attached to, in their order; a component that is gone
    /// stays.
    pub object_refs: Vec<String>,
    /// Whether it is marked as done („Erledigt“).
    pub resolved: bool,
    /// Its entries by time, the first one first.
    pub entries: Vec<CommentEntry>,
}

/// One entry of a [`CommentThread`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CommentEntry {
    /// Its key in the record, time and short ID, e.g. `20261119T101200Z-k3f9`.
    pub key: String,
    pub author: String,
    /// RFC 3339 in UTC, e.g. `2026-11-19T10:12:00Z`.
    pub time: String,
    pub text: String,
}

impl From<&project_kernel::CommentThread> for CommentThread {
    fn from(thread: &project_kernel::CommentThread) -> Self {
        Self {
            id: thread.id().to_string(),
            object_refs: thread.object_refs().to_vec(),
            resolved: thread.resolved(),
            entries: thread
                .entries()
                .iter()
                .map(|entry| CommentEntry {
                    key: entry.key().to_string(),
                    author: entry.author().to_string(),
                    time: entry.time().to_string(),
                    text: entry.text().to_string(),
                })
                .collect(),
        }
    }
}

impl Orchestrator {
    /// The Comment Threads of the open project, by ID. An error means there is no open
    /// project.
    pub fn comment_threads(&self) -> Result<Vec<CommentThread>, OrchestratorError> {
        Ok(self
            .current_project()?
            .snapshot
            .comment_threads()
            .iter()
            .map(CommentThread::from)
            .collect())
    }

    /// „Kommentar anlegen“: a new thread at the components `object_refs` with the first
    /// entry `text`, by the author of the Git configuration, now. Accepted, it is the Undo
    /// Step „Kommentar anlegen“. An error means there is no open project, the Git
    /// configuration names no author ([`OrchestratorError::AuthorNameMissing`]), the kernel
    /// refuses the change (no component, an ID that is no 3D Object, an empty text) or the
    /// project folder could not be read or written.
    pub fn create_comment(
        &mut self,
        object_refs: &[String],
        text: &str,
    ) -> Result<ChangeResult, OrchestratorError> {
        let entry = self.new_comment_entry(text)?;
        self.apply(&ProjectChange::CreateComment(NewComment {
            object_refs: object_refs.to_vec(),
            entry,
        }))
    }

    /// „Antworten“: a new entry `text` of the thread `id`, by the author of the Git
    /// configuration, now. Accepted, it is the Undo Step „Antworten“. An error means as for
    /// [`Orchestrator::create_comment`], an ID that is no Comment Thread and an empty text
    /// the kernel refuses.
    pub fn reply_to_comment(
        &mut self,
        id: &str,
        text: &str,
    ) -> Result<ChangeResult, OrchestratorError> {
        let entry = self.new_comment_entry(text)?;
        self.apply(&ProjectChange::ReplyToComment(CommentReply {
            id: id.to_string(),
            entry,
        }))
    }

    /// „Erledigt“ (`resolved` true) and „Wieder öffnen“ (false) of the thread `id`, each one
    /// Undo Step. An error means there is no open project, the kernel refuses an ID that is
    /// no Comment Thread or the project folder could not be read or written.
    pub fn resolve_comment(
        &mut self,
        id: &str,
        resolved: bool,
    ) -> Result<ChangeResult, OrchestratorError> {
        self.apply(&ProjectChange::ResolveComment(CommentResolution {
            id: id.to_string(),
            resolved,
        }))
    }

    /// A new entry `text` of a Comment Thread by the author of the Git configuration, now,
    /// with a short ID of its own.
    pub(crate) fn new_comment_entry(
        &self,
        text: &str,
    ) -> Result<NewCommentEntry, OrchestratorError> {
        Ok(NewCommentEntry {
            author: self.author_name()?,
            time: rfc3339_utc(SystemTime::now()),
            short_id: short_id(),
            text: text.to_string(),
        })
    }
}

impl Orchestrator {
    /// The name of the author from the Git configuration (`user.name`) of the open project
    /// for what is written into it (#383, #384).
    pub(crate) fn author_name(&self) -> Result<String, OrchestratorError> {
        let folder = self.open_folder()?;
        self.version_control
            .author_name(&folder)
            .map_err(version_control_error)?
            .ok_or(OrchestratorError::AuthorNameMissing)
    }
}

/// Four letters or digits drawn anew each time, e.g. `k3f9`: the short ID of an entry.
fn short_id() -> String {
    const DIGITS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let mut random = std::collections::hash_map::RandomState::new().hash_one(nanos);
    (0..4)
        .map(|_| {
            let digit = DIGITS[(random % 36) as usize];
            random /= 36;
            char::from(digit)
        })
        .collect()
}
