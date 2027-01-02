//! AI Access (#225): a lock on a 3D Object for the AI only. The record of the 3D Object
//! carries `aiAccess` `"locked"` among its frame fields; without the field, or with `"free"`,
//! it is free, and „AI Access ändern“ never writes `free`, it removes the field.
//!
//! For a change of the AI ([`ChangeSource::Ai`]), „Änderung anwenden“ and Prüfen ohne
//! Anwenden block every change whose Change Entries name a 3D Object that is locked before
//! or after it, also indirectly (a window deleted with its wall), with the message „Das
//! Fenster window-002 ist für die KI gesperrt“ and every such 3D Object listed in
//! [`crate::ChangeOutcome::locked_for_ai`]. A 3D Object on a locked Layer (#171) is locked
//! for the AI the same way, with the Layer's message. What the user allowed once
//! (`allowed_once`) is changed despite both locks. For the user nothing changes: AI Access
//! never blocks, the Layer blocks as before (`layer_lock.rs`).
//!
//! A View Override (#591) is no part of its component, but it says how the component is drawn:
//! the AI sets, changes and removes none of a locked 3D Object (#596), with the same message.
//!
//! Like the Layer lock, it leaves alone the changes whose description is exempt from the
//! locks (Wiederherstellen, CAD-Attribute ergänzen, Attribute ändern), and a 3D Object whose record changes in nothing but
//! `references.connections`: the AI may delete a wall connected to a locked one. Reading a
//! locked 3D Object, and a warning at it, stay possible.

use std::borrow::Cow;
use std::collections::BTreeSet;

use serde_json::Value;

use crate::change_description::ChangeDescription;
use crate::connection::RecordEdits;
use crate::layer_lock::{
    article_and_type, locked_layer_message, only_connections_change, record_json,
};
use crate::representation::{EntityKind, string_field};
use crate::validation::ValidationDiagnostic;
use crate::view_override::target_of;
use crate::writing::format_project_record;
use crate::{ChangeEntry, ChangedRecord, ProjectKernelError, ProjectRecord, ProjectSnapshot};

/// The field of AI Access in the record of a 3D Object.
const FIELD: &str = "aiAccess";

/// AI Access of a 3D Object: whether the AI may change it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiAccess {
    /// The AI may change it; the default, never written.
    Free,
    /// The AI may change it in no way, unless the user allows it once.
    Locked,
}

/// Which lock keeps the AI from changing a 3D Object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiLock {
    /// Its AI Access is `locked`; the user may lift it („Sperre aufheben“) or allow it once.
    AiAccess,
    /// Its Layer is locked (#171); the user may only allow it once, the Layer is unlocked in
    /// the panel „Ebenen“. It goes before [`AiLock::AiAccess`] when both hold.
    Layer,
}

/// A 3D Object a change of the AI would change though it is locked for it: the kind of
/// error that blocked the change, for the question to the user (#226).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockedForAi {
    entity_id: String,
    lock: AiLock,
}

impl LockedForAi {
    pub fn new(entity_id: impl Into<String>, lock: AiLock) -> Self {
        Self {
            entity_id: entity_id.into(),
            lock,
        }
    }

    /// The ID of the 3D Object.
    pub fn entity_id(&self) -> &str {
        &self.entity_id
    }

    pub fn lock(&self) -> AiLock {
        self.lock
    }
}

/// IDs of the 3D Objects of `snapshot` whose AI Access is `locked`.
pub fn objects_locked_for_ai(snapshot: &ProjectSnapshot) -> BTreeSet<String> {
    snapshot
        .object_records()
        .filter_map(ProjectRecord::json)
        .filter(|json| is_locked(json))
        .filter_map(|json| string_field(json, "id").map(str::to_string))
        .collect()
}

/// The text of `record` as an input of a wall, a slab, a stair or an opening (their cache keys):
/// without the AI Access, which shapes no component, as „AI Access ändern“ writes the record when
/// it frees it. So neither locking nor freeing a component the kernel wrote builds it anew (#618).
pub(crate) fn text_without_ai_access(record: &ProjectRecord) -> Cow<'_, str> {
    match record.json() {
        Some(json) if json.get(FIELD).is_some() => Cow::Owned(without_ai_access(json)),
        _ => Cow::Borrowed(record.text()),
    }
}

/// The text of the record `json` without the AI Access, as the kernel writes it.
pub(crate) fn without_ai_access(json: &Value) -> String {
    let mut json = json.clone();
    if let Some(json) = json.as_object_mut() {
        json.shift_remove(FIELD);
    }
    format_project_record(&json)
}

/// „AI Access ändern“: the records of the 3D Objects `entity_ids` with `access`, a 3D Object
/// named twice changed once and one that has it already left out. `locked` stands after
/// `layerRef` (at the end without it); `free` removes the field. No ID or one that names no
/// 3D Object is a [`ProjectKernelError::InvalidChange`] naming it.
pub(crate) fn change_ai_access(
    snapshot: &ProjectSnapshot,
    entity_ids: &[String],
    access: AiAccess,
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    if entity_ids.is_empty() {
        return Err(ProjectKernelError::invalid_change(
            "changing AI Access needs at least one 3D Object",
        ));
    }
    let mut edits = RecordEdits::new(snapshot);
    for id in entity_ids {
        let json = edits
            .object_mut(id)
            .and_then(Value::as_object_mut)
            .ok_or_else(|| {
                ProjectKernelError::invalid_change(format!("{id} is no 3D Object of the project"))
            })?;
        match access {
            AiAccess::Free => {
                json.shift_remove(FIELD);
            }
            AiAccess::Locked => {
                json.shift_remove(FIELD);
                let at = json
                    .keys()
                    .position(|key| key == "layerRef")
                    .map_or(json.len(), |index| index + 1);
                json.shift_insert(at, FIELD.to_string(), "locked".into());
            }
        }
    }
    Ok(edits
        .into_changed_records()
        .into_iter()
        .filter(|record| !same_json(record.before(), record.after()))
        .collect())
}

/// For a change of the AI: every 3D Object among the Change Entries `entries` of the change
/// with the description `change` from `before` to `after`, or whose View Override is among
/// them, that is locked for the AI and not among `allowed_once`, each once with the error that
/// names it, in the order of the entries. Empty for a change the locks leave alone (see the
/// module).
pub(crate) fn locked_for_ai(
    change: &ChangeDescription,
    before: &ProjectSnapshot,
    after: &ProjectSnapshot,
    entries: &[ChangeEntry],
    allowed_once: &[String],
) -> Vec<(LockedForAi, ValidationDiagnostic)> {
    if change.exempt_from_locks() {
        return Vec::new();
    }
    let mut found = BTreeSet::new();
    entries
        .iter()
        .filter_map(|entry| {
            let paths = entry.record_paths();
            let old = record_json(before, paths.before());
            let new = record_json(after, paths.after());
            let path = paths.after().or(paths.before())?;
            let (id, old, new) = match entry.entity_kind() {
                EntityKind::Object3d if only_connections_change(old, new) => return None,
                EntityKind::Object3d => (entry.entity_id(), old, new),
                EntityKind::ViewOverride => {
                    let id = new.or(old).and_then(target_of)?;
                    (id, object_json(before, id), object_json(after, id))
                }
                _ => return None,
            };
            let object = new.or(old)?;
            if allowed_once.iter().any(|allowed| allowed == id) {
                return None;
            }
            let (lock, message) = if let Some(message) =
                locked_layer_message(id, (before, old), (after, new))
            {
                (AiLock::Layer, message)
            } else if old.is_some_and(is_locked) || new.is_some_and(is_locked) {
                let message = format!("{} {id} ist für die KI gesperrt", article_and_type(object));
                (AiLock::AiAccess, message)
            } else {
                return None;
            };
            // A component deleted with its View Override is among the entries twice.
            found.insert(id.to_string()).then(|| {
                (
                    LockedForAi::new(id, lock),
                    ValidationDiagnostic::entity_error_at(path, id, message),
                )
            })
        })
        .collect()
}

/// The JSON of the record of the 3D Object `id` in `snapshot`.
fn object_json<'s>(snapshot: &'s ProjectSnapshot, id: &str) -> Option<&'s Value> {
    record_json(snapshot, Some(snapshot.first_object(id)?.record_path()))
}

/// The error for a record of a 3D Object whose `aiAccess` is neither `free` nor `locked`.
pub(crate) fn ai_access_error(
    record: &ProjectRecord,
    json: &Value,
) -> Option<ValidationDiagnostic> {
    let value = json.get(FIELD)?;
    if matches!(value.as_str(), Some("free" | "locked")) {
        return None;
    }
    let id = string_field(json, "id").unwrap_or("<unknown>");
    Some(ValidationDiagnostic::error(
        Some(record.relative_path().to_path_buf()),
        format!("3D Object {id} aiAccess must be free or locked"),
    ))
}

/// Whether the record `object` of a 3D Object is locked for the AI.
fn is_locked(object: &Value) -> bool {
    string_field(object, FIELD) == Some("locked")
}

/// Whether the texts `before` and `after` of a record hold the same JSON.
fn same_json(before: Option<&str>, after: Option<&str>) -> bool {
    let parse = |text: Option<&str>| text.and_then(|text| serde_json::from_str::<Value>(text).ok());
    match (parse(before), parse(after)) {
        (Some(before), Some(after)) => before == after,
        _ => false,
    }
}
