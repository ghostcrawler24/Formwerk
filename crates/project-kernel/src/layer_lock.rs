//! Gesperrter Layer (#171): the 3D Objects on a Layer with `locked` true are seen, but no
//! change reaches them, from the user or from the AI. „Änderung anwenden“ blocks every
//! change whose Change Entries name a 3D Object whose Layer is locked before or after it.
//! A Layer without `locked` is open.
//!
//! Not blocked are the changes whose description is exempt from the locks
//! ([`ChangeDescription::exempt_from_locks`]): Wiederherstellen (Rückgängig and Wiederholen
//! never get stuck), CAD-Attribute ergänzen and Attribute ändern (unlocking a Layer, or a
//! Building Material a locked wall uses, changes no 3D Object), AI Access ändern (#225); and
//! not blocked is a 3D Object whose
//! record changes in nothing but `references.connections`: a wall connected to a locked one
//! can be deleted or moved away, and the connection of the locked wall dissolves. Blocked too
//! is „In Block aufnehmen“ (#642) into a host on a locked Layer, though the record of the host
//! stays: what sits in it is part of it (ADR 0022). For a
//! change of the AI the check is that of `ai_access.rs`, which lets what the user allowed
//! once through.

use std::path::Path;

use serde_json::Value;

use crate::change_description::ChangeDescription;
use crate::component_kind::ComponentKind;
use crate::representation::{EntityKind, string_field};
use crate::validation::ValidationDiagnostic;
use crate::{CadAttribute, CadAttributeKind, ChangeEntry, Object3d, ProjectSnapshot};

/// The error that blocks the change with the description `change` from the project `before`
/// to `after`, whose Change Entries are `entries`: about the first 3D Object among them
/// whose Layer is locked before or after the change, e.g. „Die Wand wall-002 liegt auf dem
/// gesperrten Layer „Tragwerk““. `None` if no such 3D Object changes, or for a change the
/// lock leaves alone (see the module).
pub(crate) fn locked_object_error(
    change: &ChangeDescription,
    before: &ProjectSnapshot,
    after: &ProjectSnapshot,
    entries: &[ChangeEntry],
) -> Option<ValidationDiagnostic> {
    if change.exempt_from_locks() {
        return None;
    }
    entries
        .iter()
        .filter(|entry| entry.entity_kind() == EntityKind::Object3d)
        .find_map(|entry| {
            let paths = entry.record_paths();
            let old = record_json(before, paths.before());
            let new = record_json(after, paths.after());
            if only_connections_change(old, new) {
                return None;
            }
            let message = locked_layer_message(before, after, entry)?;
            let path = paths.after().or(paths.before())?;
            Some(ValidationDiagnostic::entity_error_at(
                path,
                entry.entity_id(),
                message,
            ))
        })
        .or_else(|| {
            let host = receiving_host(change, before, entries)?;
            let message = locked_layer_message_of(before, host.id(), host_json(before, host)?)?;
            Some(ValidationDiagnostic::entity_error_at(
                host.record_path(),
                host.id(),
                message,
            ))
        })
}

/// The 3D Object of `before` that `change` puts components into, if its Change Entries
/// `entries` say that it changes anything.
pub(crate) fn receiving_host<'s>(
    change: &ChangeDescription,
    before: &'s ProjectSnapshot,
    entries: &[ChangeEntry],
) -> Option<&'s Object3d> {
    let host = change.receiving_host().filter(|_| !entries.is_empty())?;
    before.first_object(host)
}

/// The JSON of the record of the 3D Object `host`.
pub(crate) fn host_json<'s>(snapshot: &'s ProjectSnapshot, host: &Object3d) -> Option<&'s Value> {
    record_json(snapshot, Some(host.record_path()))
}

/// The message about the 3D Object of the Change Entry `entry` from `before` to `after` if
/// its Layer is locked before or after the change, e.g. „Die Wand wall-002 liegt auf dem
/// gesperrten Layer „Tragwerk““.
pub(crate) fn locked_layer_message(
    before: &ProjectSnapshot,
    after: &ProjectSnapshot,
    entry: &ChangeEntry,
) -> Option<String> {
    let paths = entry.record_paths();
    let old = record_json(before, paths.before());
    let new = record_json(after, paths.after());
    let layer = old
        .and_then(|json| locked_layer(before, json))
        .or_else(|| new.and_then(|json| locked_layer(after, json)))?;
    let object = new.or(old)?;
    Some(on_locked_layer(entry.entity_id(), object, layer))
}

/// The same message about the 3D Object `id` with the record `object` in `snapshot`.
pub(crate) fn locked_layer_message_of(
    snapshot: &ProjectSnapshot,
    id: &str,
    object: &Value,
) -> Option<String> {
    Some(on_locked_layer(id, object, locked_layer(snapshot, object)?))
}

fn on_locked_layer(id: &str, object: &Value, layer: &CadAttribute) -> String {
    format!(
        "{} {id} liegt auf dem gesperrten Layer „{}“",
        article_and_type(object),
        layer.name()
    )
}

/// Whether a 3D Object whose record is `old` before and `new` after a change keeps it but
/// for `references.connections`.
pub(crate) fn only_connections_change(old: Option<&Value>, new: Option<&Value>) -> bool {
    matches!((old, new), (Some(old), Some(new)) if without_connections(old) == without_connections(new))
}

/// The JSON of the record at `path` of `snapshot`.
pub(crate) fn record_json<'s>(
    snapshot: &'s ProjectSnapshot,
    path: Option<&Path>,
) -> Option<&'s Value> {
    snapshot.record(path?)?.json()
}

/// The Layer of the 3D Object `object` in `snapshot`, if it is locked.
fn locked_layer<'s>(snapshot: &'s ProjectSnapshot, object: &Value) -> Option<&'s CadAttribute> {
    let layer = string_field(object, "layerRef")?;
    snapshot
        .cad_attribute_of(CadAttributeKind::Layer, layer)
        .filter(|layer| layer.json().get("locked").and_then(Value::as_bool) == Some(true))
}

/// The record `object` without `references.connections`.
fn without_connections(object: &Value) -> Value {
    let mut object = object.clone();
    if let Some(references) = object.get_mut("references").and_then(Value::as_object_mut) {
        references.shift_remove("connections");
    }
    object
}

/// What the message calls the 3D Object `object`, e.g. „Die Wand“.
pub(crate) fn article_and_type(object: &Value) -> &'static str {
    ComponentKind::of_record(object).display_name_with_article()
}
