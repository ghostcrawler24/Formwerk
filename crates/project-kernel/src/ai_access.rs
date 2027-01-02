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
//!
//! The AI neither puts a component into a locked 3D Object nor takes one out of it („In Block
//! aufnehmen“, „Aus Block lösen“, #642), though the record of that one stays: what sits in it is
//! part of it. The user takes out of a host on a locked Layer.
//!
//! A promoted detail (`part`, ADR 0022) is part of its window or door: the locks of its host
//! hold for it, and it is the host that is named, asked for and allowed once.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::path::Path;

use serde_json::Value;

use crate::change_description::ChangeDescription;
use crate::connection::RecordEdits;
use crate::host_chain::attribute_holder;
use crate::layer_lock::{
    article_and_type, locked_layer_message, locked_layer_message_of, only_connections_change,
    receiving_host, record_json,
};
use crate::representation::{EntityKind, object_json, string_field};
use crate::validation::ValidationDiagnostic;
use crate::view_override::target_of;
use crate::writing::format_project_record;
use crate::{
    ChangeEntry, ChangedRecord, Object3d, ProjectKernelError, ProjectRecord, ProjectSnapshot,
};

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

/// IDs of the 3D Objects of `snapshot` whose AI Access is `locked`, their promoted details
/// among them.
pub fn objects_locked_for_ai(snapshot: &ProjectSnapshot) -> BTreeSet<String> {
    snapshot
        .object_records()
        .filter_map(ProjectRecord::json)
        .filter(|json| is_locked(json) || attribute_holder(snapshot, json).is_some_and(is_locked))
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
/// them, that is locked for the AI and not among `allowed_once`, with the error that names it,
/// in the order of the entries, and last the host the change puts components into and those it
/// takes them out of (#642), if they are locked; for a promoted detail its host, each 3D Object
/// once. Empty for a change the locks leave alone (see the module).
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
    let mut locked = Vec::<(LockedForAi, ValidationDiagnostic)>::new();
    let mut check = |entity_id: &str, path: &Path, states: States<'_>, layer: Option<String>| {
        let own_lock = states.iter().any(|(_, json)| json.is_some_and(is_locked));
        let holders =
            states.map(|(snapshot, json)| json.and_then(|json| attribute_holder(snapshot, json)));
        // Itself, but for a promoted detail without a lock of its own its host.
        let [before, after] = if own_lock {
            states.map(|(_, json)| json)
        } else {
            holders
        };
        let Some(holder) = after.or(before) else {
            return;
        };
        let id = string_field(holder, "id").unwrap_or(entity_id);
        let is_known = |known: &str| known == id || known == entity_id;
        if allowed_once.iter().any(|allowed| is_known(allowed))
            || locked.iter().any(|(known, _)| known.entity_id == id)
        {
            return;
        }
        let ai_access = own_lock || holders.into_iter().flatten().any(is_locked);
        let Some((lock, message)) = lock_of(id, holder, layer, ai_access) else {
            return;
        };
        let path = states
            .iter()
            .rev()
            .find_map(|(snapshot, _)| snapshot.first_object(id))
            .map_or(path, |object| object.record_path());
        locked.push((
            LockedForAi::new(id, lock),
            ValidationDiagnostic::entity_error_at(path, id, message),
        ));
    };
    for entry in entries.iter() {
        let paths = entry.record_paths();
        let old = record_json(before, paths.before());
        let new = record_json(after, paths.after());
        let Some(path) = paths.after().or(paths.before()) else {
            continue;
        };
        let (id, old, new) = match entry.entity_kind() {
            EntityKind::Object3d if only_connections_change(old, new) => continue,
            EntityKind::Object3d => (entry.entity_id(), old, new),
            EntityKind::ViewOverride => {
                let Some(id) = new.or(old).and_then(target_of) else {
                    continue;
                };
                (id, object_json(before, id), object_json(after, id))
            }
            _ => continue,
        };
        let layer = locked_layer_message(id, (before, old), (after, new));
        check(id, path, [(before, old), (after, new)], layer);
    }
    let hosts = receiving_host(change, before, entries)
        .into_iter()
        .chain(hosts_left(change, before, after));
    for host in hosts {
        let Some(json) = object_json(before, host.id()) else {
            continue;
        };
        let layer = locked_layer_message_of(before, host.id(), json);
        check(
            host.id(),
            host.record_path(),
            [(before, Some(json)); 2],
            layer,
        );
    }
    locked
}

/// The 3D Objects of `before` that `change` takes components out of, so that they sit in
/// another host in `after` or in none: what sits in a host is part of it (ADR 0022).
fn hosts_left<'s>(
    change: &ChangeDescription,
    before: &'s ProjectSnapshot,
    after: &ProjectSnapshot,
) -> Vec<&'s Object3d> {
    change
        .moved()
        .iter()
        .filter_map(|id| {
            let host = before.first_object(id)?.host_reference()?;
            let now = after.first_object(id)?.host_reference();
            before.first_object(host).filter(|_| now != Some(host))
        })
        .collect()
}

/// A 3D Object in the project before and after a change, each with its record there.
type States<'s> = [(&'s ProjectSnapshot, Option<&'s Value>); 2];

/// What locks the 3D Object `id` with the record `object` for the AI, with the message that
/// says so: `layer`, the message about its locked Layer, before its own AI Access, which is
/// locked if `ai_access`; `None` if neither does.
fn lock_of(
    id: &str,
    object: &Value,
    layer: Option<String>,
    ai_access: bool,
) -> Option<(AiLock, String)> {
    let by_layer = layer.map(|message| (AiLock::Layer, message));
    by_layer.or_else(|| {
        let message = format!("{} {id} ist für die KI gesperrt", article_and_type(object));
        ai_access.then_some((AiLock::AiAccess, message))
    })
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
