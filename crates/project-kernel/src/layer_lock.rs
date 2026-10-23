//! Gesperrter Layer (#171): the 3D Objects on a Layer with `locked` true are seen, but no
//! change reaches them, from the user or from the AI. „Änderung anwenden“ blocks every
//! change whose Change Entries name a 3D Object whose Layer is locked before or after it.
//! A Layer without `locked` is open.
//!
//! Not blocked are Wiederherstellen (Rückgängig and Wiederholen never get stuck),
//! CAD-Attribute ergänzen and Attribute ändern (unlocking a Layer, or a Building Material a
//! locked wall uses, changes no 3D Object), AI Access ändern (#225), and a 3D Object whose
//! record changes in nothing but `references.connections`: a wall connected to a locked one
//! can be deleted or moved away, and the connection of the locked wall dissolves. For a
//! change of the AI the check is that of `ai_access.rs`, which lets what the user allowed
//! once through.

use std::path::Path;

use serde_json::Value;

use crate::change_application::ProjectChange;
use crate::representation::{EntityKind, string_field};
use crate::validation::ValidationDiagnostic;
use crate::{CadAttribute, CadAttributeKind, ChangeEntry, ProjectSnapshot};

/// The error that blocks `change` from the project `before` to `after`, whose Change
/// Entries are `entries`: about the first 3D Object among them whose Layer is locked before
/// or after the change, e.g. „Die Wand wall-002 liegt auf dem gesperrten Layer
/// „Tragwerk““. `None` if no such 3D Object changes, or for a change the lock leaves alone
/// (see the module).
pub(crate) fn locked_object_error(
    change: &ProjectChange,
    before: &ProjectSnapshot,
    after: &ProjectSnapshot,
    entries: &[ChangeEntry],
) -> Option<ValidationDiagnostic> {
    if object_change_is_exempt(change) {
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
}

/// Whether the lock leaves `change` alone: Wiederherstellen, CAD-Attribute ergänzen,
/// Attribute ändern and AI Access ändern (#225), which change no 3D Object in the model.
pub(crate) fn object_change_is_exempt(change: &ProjectChange) -> bool {
    matches!(
        change,
        ProjectChange::RestoreRecords(_)
            | ProjectChange::CompleteCadAttributes
            | ProjectChange::ChangeCadAttributes(_)
            | ProjectChange::ChangeAiAccess { .. }
    )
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
    Some(format!(
        "{} {} liegt auf dem gesperrten Layer „{}“",
        article_and_type(object),
        entry.entity_id(),
        layer.name()
    ))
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
        .cad_attributes()
        .iter()
        .find(|entry| entry.kind() == CadAttributeKind::Layer && entry.id() == layer)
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
    match string_field(object, "type") {
        Some("wall") => "Die Wand",
        Some("window") => "Das Fenster",
        Some("door") => "Die Tür",
        _ => "Das Bauteil",
    }
}
