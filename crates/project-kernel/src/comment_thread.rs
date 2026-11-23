//! Comment Threads (#383): remarks attached to components, a Project Record without host
//! each (`record_folder.rs`), `comments/comment-001.json`:
//!
//! ```json
//! {"id":"comment-001","recordSchemaVersion":1,"type":"commentThread",
//!  "references":{"objectRefs":["wall-001"]},
//!  "resolved":false,
//!  "entries":{"20261119T101200Z-k3f9":{"author":"Pascal Waas","time":"2026-11-19T10:12:00Z","text":"Brüstung prüfen"}}}
//! ```
//!
//! `entries` is an object keyed by time and a short ID, not a list, so that entries two
//! branches add merge key by key without a contradiction (ADR 0016); they are shown by
//! `time`. `objectRefs` ends in `Refs`, so renaming an ID rewrites it (`id_rewrite.rs`). A reference to a component
//! that is gone is no warning: the thread stays.
//!
//! A thread may point at an issue on GitHub (#414): the optional field `issue`, the address of
//! the issue as one text, `"https://github.com/anna/haus/issues/12"`, so that two branches that
//! link different issues contradict in this one field and nobody mixes the halves of two links.
//! Number and title are not stored: the number is the end of the address, the title comes from
//! GitHub. Its name must not end in `Ref` or `Refs`, or renaming an ID would take it for a
//! component ID.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::record_folder::COMMENT_THREADS;
use crate::representation::{EntityKind, deduplicate_preserving_order, string_field};
use crate::validation::ValidationDiagnostic;
use crate::writing::format_project_record;
use crate::{ChangedRecord, ProjectKernelError, ProjectRecord, ProjectSnapshot};

/// Input of „Kommentar anlegen“: a new thread with its first entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewComment {
    /// IDs of the 3D Objects it is attached to, at least one.
    pub object_refs: Vec<String>,
    /// Its first entry.
    pub entry: NewCommentEntry,
}

/// Input of „Antworten“ (#387): a new entry of the thread `id`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommentReply {
    /// ID of the thread, e.g. `comment-001`.
    pub id: String,
    pub entry: NewCommentEntry,
}

/// Input of „Erledigt“ and „Wieder öffnen“ (#387): the thread `id` is marked as done or
/// open again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommentResolution {
    /// ID of the thread, e.g. `comment-001`.
    pub id: String,
    pub resolved: bool,
}

/// Input of „Mit Issue verknüpfen“ and „Verknüpfung lösen“ (#414): the thread `id` points at
/// the issue `issue`, or at none (`None`) again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommentIssueLink {
    /// ID of the thread, e.g. `comment-001`.
    pub id: String,
    /// The address of the issue, e.g. `https://github.com/anna/haus/issues/12`.
    pub issue: Option<String>,
}

/// A new entry of a Comment Thread. Author and time come from outside the kernel: the
/// orchestrator gives the author of the Git configuration (`user.name`) and the time now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewCommentEntry {
    pub author: String,
    /// RFC 3339 in UTC with whole seconds, e.g. `2026-11-19T10:12:00Z`.
    pub time: String,
    /// A few letters or digits drawn by the caller, e.g. `k3f9`, which keep the keys of
    /// entries of the same second apart.
    pub short_id: String,
    pub text: String,
}

impl NewCommentEntry {
    /// The key of the entry in `entries`: its time without `-` and `:`, then its short ID,
    /// e.g. `20261119T101200Z-k3f9`.
    pub(crate) fn key(&self) -> String {
        let time = self
            .time
            .chars()
            .filter(|character| !matches!(character, '-' | ':'))
            .collect::<String>();
        format!("{time}-{}", self.short_id)
    }

    /// The entry as it stands in `entries`.
    pub(crate) fn json(&self) -> Value {
        json!({ "author": self.author, "time": self.time, "text": self.text })
    }
}

/// A Comment Thread as the project has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommentThread {
    id: String,
    record_path: PathBuf,
    object_refs: Vec<String>,
    resolved: bool,
    issue: Option<String>,
    entries: Vec<CommentEntry>,
}

impl CommentThread {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn record_path(&self) -> &Path {
        &self.record_path
    }

    /// IDs of the components it is attached to, in the order of the record; a component
    /// that is gone stays.
    pub fn object_refs(&self) -> &[String] {
        &self.object_refs
    }

    /// Whether it is marked as done („Erledigt“); false without the field.
    pub fn resolved(&self) -> bool {
        self.resolved
    }

    /// The address of the issue it is linked to (#414); none without the field.
    pub fn issue(&self) -> Option<&str> {
        self.issue.as_deref()
    }

    /// Its entries by time, then by key.
    pub fn entries(&self) -> &[CommentEntry] {
        &self.entries
    }
}

/// One entry of a [`CommentThread`]; a field it lacks is empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommentEntry {
    key: String,
    author: String,
    time: String,
    text: String,
}

impl CommentEntry {
    /// Its key in `entries`, e.g. `20261119T101200Z-k3f9`.
    pub fn key(&self) -> &str {
        &self.key
    }

    pub fn author(&self) -> &str {
        &self.author
    }

    /// RFC 3339 in UTC, e.g. `2026-11-19T10:12:00Z`.
    pub fn time(&self) -> &str {
        &self.time
    }

    pub fn text(&self) -> &str {
        &self.text
    }
}

/// The Comment Threads of `records`, by path; a record without `id` is left out.
pub(crate) fn parse_comment_threads(records: &[ProjectRecord]) -> Vec<CommentThread> {
    COMMENT_THREADS
        .records(records)
        .filter_map(|(record, json)| {
            let mut entries = json
                .get("entries")
                .and_then(Value::as_object)
                .into_iter()
                .flatten()
                .map(|(key, entry)| {
                    let field = |name| string_field(entry, name).unwrap_or("").to_string();
                    CommentEntry {
                        key: key.clone(),
                        author: field("author"),
                        time: field("time"),
                        text: field("text"),
                    }
                })
                .collect::<Vec<_>>();
            entries.sort_by(|left, right| {
                (left.time.as_str(), left.key.as_str()).cmp(&(right.time.as_str(), &right.key))
            });
            Some(CommentThread {
                id: string_field(json, "id")?.to_string(),
                record_path: record.relative_path().to_path_buf(),
                object_refs: object_refs(json)
                    .map(|refs| refs.filter_map(Value::as_str).map(str::to_string).collect())
                    .unwrap_or_default(),
                resolved: json.get("resolved").and_then(Value::as_bool) == Some(true),
                issue: string_field(json, "issue").map(str::to_string),
                entries,
            })
        })
        .collect()
}

/// `references.objectRefs` of a thread, if it is a list.
fn object_refs(json: &Value) -> Option<impl Iterator<Item = &Value>> {
    Some(
        json.get("references")?
            .get("objectRefs")?
            .as_array()?
            .iter(),
    )
}

/// The checks of the Comment Threads beyond those of every record without host:
/// `references.objectRefs` a list of IDs, `resolved` true or false, `entries` an object of
/// entries with `author`, `time` and `text`.
pub(crate) fn validate_comment_threads(
    snapshot: &ProjectSnapshot,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    for (record, json) in COMMENT_THREADS.validate(snapshot, diagnostics) {
        let id = string_field(json, "id").unwrap_or("<unknown>");
        let mut error = |message: String| {
            diagnostics.push(ValidationDiagnostic::error(
                Some(record.relative_path().to_path_buf()),
                message,
            ));
        };
        if !object_refs(json).is_some_and(|mut refs| refs.all(Value::is_string)) {
            error(format!(
                "Comment Thread {id} must list its components in references.objectRefs"
            ));
        }
        if !json.get("resolved").is_some_and(Value::is_boolean) {
            error(format!(
                "Comment Thread {id} resolved must be true or false"
            ));
        }
        if json.get("issue").is_some_and(|issue| !issue.is_string()) {
            error(format!("Comment Thread {id} issue must be a text"));
        }
        match json.get("entries").and_then(Value::as_object) {
            None => error(format!(
                "Comment Thread {id} must contain an entries object"
            )),
            Some(entries) => {
                for (key, entry) in entries {
                    if !["author", "time", "text"]
                        .into_iter()
                        .all(|name| string_field(entry, name).is_some())
                    {
                        error(format!(
                            "Comment Thread {id} entry {key} must have an author, a time and a text"
                        ));
                    }
                }
            }
        }
    }
}

/// „Kommentar anlegen“: the ID of the new thread, its record and `id-counters.json` with the
/// counter `comment`. No component, a reference that is no 3D Object of the project and a
/// text of only spaces are an invalid change.
pub(crate) fn create_comment(
    snapshot: &ProjectSnapshot,
    comment: &NewComment,
) -> Result<(Vec<String>, Vec<ChangedRecord>), ProjectKernelError> {
    if comment.object_refs.is_empty() {
        return Err(ProjectKernelError::invalid_change(
            "a comment needs at least one component",
        ));
    }
    if let Some(id) = comment.object_refs.iter().find(|id| {
        snapshot
            .index()
            .entity(id)
            .is_none_or(|entry| entry.kind() != EntityKind::Object3d)
    }) {
        return Err(ProjectKernelError::invalid_change(format!(
            "{id} is no 3D Object"
        )));
    }
    if comment.entry.text.trim().is_empty() {
        return Err(ProjectKernelError::invalid_change("a comment needs a text"));
    }

    let mut entries = Map::new();
    entries.insert(comment.entry.key(), comment.entry.json());
    let (id, records) = COMMENT_THREADS.create(
        snapshot,
        json!({
            "references": {
                "objectRefs": deduplicate_preserving_order(comment.object_refs.clone()),
            },
            "resolved": false,
            "entries": entries,
        }),
    );
    Ok((vec![id], records))
}

/// The path of the record of the thread `id` of `snapshot` and its JSON; an ID that is no
/// Comment Thread is an invalid change.
fn thread_record(
    snapshot: &ProjectSnapshot,
    id: &str,
) -> Result<(PathBuf, Value), ProjectKernelError> {
    COMMENT_THREADS
        .existing(snapshot, id)
        .ok_or_else(|| ProjectKernelError::invalid_change(format!("{id} is no Comment Thread")))
}

/// „Antworten“: the record of the thread with one more entry. An ID that is no Comment
/// Thread, a text of only spaces and a key the thread has already are an invalid change.
/// The thread stays as it is otherwise, also when its components are gone.
pub(crate) fn reply_to_comment(
    snapshot: &ProjectSnapshot,
    reply: &CommentReply,
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    let (path, mut record) = thread_record(snapshot, &reply.id)?;
    if reply.entry.text.trim().is_empty() {
        return Err(ProjectKernelError::invalid_change("a reply needs a text"));
    }
    let key = reply.entry.key();
    let Some(entries) = record.get_mut("entries").and_then(Value::as_object_mut) else {
        return Err(ProjectKernelError::invalid_change(format!(
            "{} has no entries",
            reply.id
        )));
    };
    if entries.contains_key(&key) {
        return Err(ProjectKernelError::invalid_change(format!(
            "{} has an entry {key} already",
            reply.id
        )));
    }
    entries.insert(key, reply.entry.json());
    Ok(vec![ChangedRecord::new(
        snapshot,
        path,
        Some(format_project_record(&record)),
    )])
}

/// „Erledigt“ and „Wieder öffnen“: the record of the thread with `resolved` as given. An ID
/// that is no Comment Thread is an invalid change.
pub(crate) fn resolve_comment(
    snapshot: &ProjectSnapshot,
    resolution: &CommentResolution,
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    let (path, mut record) = thread_record(snapshot, &resolution.id)?;
    record["resolved"] = Value::Bool(resolution.resolved);
    Ok(vec![ChangedRecord::new(
        snapshot,
        path,
        Some(format_project_record(&record)),
    )])
}

/// „Mit Issue verknüpfen“ and „Verknüpfung lösen“: the record of the thread with the field
/// `issue` set or, without an issue, removed. An ID that is no Comment Thread is an invalid
/// change.
pub(crate) fn link_comment_to_issue(
    snapshot: &ProjectSnapshot,
    link: &CommentIssueLink,
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    let (path, mut record) = thread_record(snapshot, &link.id)?;
    match &link.issue {
        Some(issue) => record["issue"] = Value::from(issue.as_str()),
        None => {
            record.as_object_mut().map(|fields| fields.remove("issue"));
        }
    }
    Ok(vec![ChangedRecord::new(
        snapshot,
        path,
        Some(format_project_record(&record)),
    )])
}
