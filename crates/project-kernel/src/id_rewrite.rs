//! Renaming IDs in a whole project state (ADR 0019, #458): the building block of the switch to
//! the Main ID when an object arrives in `main`, and of everything else that gives an entity
//! another ID in every record at once (recognising it by `branchId`, taking it over, moving
//! up a Main ID, the migration).
//!
//! An entity named in the renaming gets its new ID in its `id`, wherever it stands: a 3D
//! Object or subblock (its folder under `objects/` and its file `<id>.json` move with it), an
//! entry of a CAD Attribute file under `cad/` or of `storeys.json`, a Comment Thread or Note
//! (the file `<folder>/<id>.json` moves). Every reference to it follows, in every record,
//! after the rule for reference fields (ADR 0016): a string under `references`, also nested as
//! in `connections[].wallRef`, and a field whose name ends in `Ref` or `Refs`. Texts (the
//! entries of a thread, a note) are never rewritten, and the Provenance files under
//! `provenance/` keep what they recorded.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

use serde_json::{Map, Value};

use crate::cad_attributes::{CadAttributeKind, cad_record_text};
use crate::representation::STOREYS_RECORD;
use crate::writing::format_project_record;
use crate::{ChangedRecord, ProjectSnapshot};

/// What becomes of the old ID of a renamed entity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OldId {
    /// It stays as the field `branchId`, directly after `id`: the switch from a Branch ID to
    /// the Main ID.
    AsBranchId,
    /// It goes, e.g. when a Main ID moves up to the next free number.
    Forget,
}

/// The records that give each entity of `snapshot` named in `renamed` (old ID → new ID) its
/// new ID, with every reference to it (see the module): each changed record with its text
/// after, a record that moves deleted at its old path and written at its new one. Records
/// that stay as they are are left out.
pub fn rename_ids(
    snapshot: &ProjectSnapshot,
    renamed: &BTreeMap<String, String>,
    old_id: OldId,
) -> Vec<ChangedRecord> {
    let mut changes = Vec::new();
    if renamed.is_empty() {
        return changes;
    }
    for record in snapshot.records() {
        let path = record.relative_path();
        if path.starts_with(PROVENANCE_FOLDER) {
            continue;
        }
        let Some(json) = record.json() else {
            continue;
        };
        let mut after = rewrite_references(json, renamed);
        rename_own_id(&mut after, renamed, old_id);
        let cad_kind = cad_kind(path);
        if let Some(entries) = entries_field(path).and_then(|field| after.get_mut(field))
            && let Some(entries) = entries.as_array_mut()
        {
            for entry in entries {
                rename_own_id(entry, renamed, old_id);
            }
        }
        let new_path = renamed_path(path, renamed);
        if new_path == path && after == *json {
            continue;
        }
        let text = match cad_kind {
            Some(kind) => cad_record_text(kind, &after),
            None => format_project_record(&after),
        };
        if new_path != path {
            changes.push(ChangedRecord::new(snapshot, path, None));
        }
        changes.push(ChangedRecord::new(snapshot, new_path, Some(text)));
    }
    // Where one entity takes the ID another gives up, its record takes the path too.
    let written: BTreeSet<PathBuf> = changes
        .iter()
        .filter(|change| change.after().is_some())
        .map(|change| change.path().to_path_buf())
        .collect();
    changes.retain(|change| change.after().is_some() || !written.contains(change.path()));
    changes
}

/// The line of a commit message that names an ID renamed in it, „- wall~DV-7f3k9q heißt jetzt
/// wall-015“: the switch to the Main ID, moving up (#463) and the migration (#465).
pub fn renamed_id_line(old: &str, new: &str) -> String {
    format!("- {old} heißt jetzt {new}\n")
}

/// `snapshot` after [`rename_ids`].
pub fn with_renamed_ids(
    snapshot: &ProjectSnapshot,
    renamed: &BTreeMap<String, String>,
    old_id: OldId,
) -> ProjectSnapshot {
    snapshot.with_changes(&rename_ids(snapshot, renamed, old_id))
}

/// The Main ID of every entity of `snapshot` that has one beside its Branch ID, by its
/// `branchId` (#459): an entity that arrived in `main`, wherever it stands (see the module).
/// A merge recognises it by that on the sides that still have the Branch ID.
pub(crate) fn main_ids_by_branch_id(snapshot: &ProjectSnapshot) -> BTreeMap<String, String> {
    let mut main_ids = BTreeMap::new();
    for record in snapshot.records() {
        let path = record.relative_path();
        if path.starts_with(PROVENANCE_FOLDER) {
            continue;
        }
        let Some(json) = record.json() else {
            continue;
        };
        let entries = entries_field(path)
            .and_then(|field| json.get(field))
            .and_then(Value::as_array);
        for entity in std::iter::once(json).chain(entries.into_iter().flatten()) {
            if let (Some(id), Some(branch_id)) = (
                entity.get(ID).and_then(Value::as_str),
                entity.get(BRANCH_ID).and_then(Value::as_str),
            ) {
                main_ids.insert(branch_id.to_string(), id.to_string());
            }
        }
    }
    main_ids
}

/// `value` with every reference to a renamed ID renamed: a string under `references` or in a
/// field whose name ends in `Ref` or `Refs` (ADR 0016). An `id` field stays.
pub(crate) fn rewrite_references(value: &Value, renamed: &BTreeMap<String, String>) -> Value {
    rewrite(value, renamed, false, "")
}

fn rewrite(value: &Value, renamed: &BTreeMap<String, String>, in_refs: bool, key: &str) -> Value {
    match value {
        Value::String(text) if in_refs || key.ends_with("Ref") || key.ends_with("Refs") => {
            Value::from(renamed.get(text).unwrap_or(text).as_str())
        }
        Value::Array(values) => Value::Array(
            values
                .iter()
                .map(|value| rewrite(value, renamed, in_refs, key))
                .collect(),
        ),
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .map(|(field, value)| {
                    let value = if field == "id" {
                        value.clone()
                    } else {
                        rewrite(value, renamed, in_refs || field == "references", field)
                    };
                    (field.clone(), value)
                })
                .collect(),
        ),
        _ => value.clone(),
    }
}

/// `object` with its `id` renamed, the old one as `branchId` directly after it for
/// [`OldId::AsBranchId`].
fn rename_own_id(object: &mut Value, renamed: &BTreeMap<String, String>, old_id: OldId) {
    let Some(fields) = object.as_object_mut() else {
        return;
    };
    let Some(new) = fields
        .get(ID)
        .and_then(Value::as_str)
        .and_then(|id| renamed.get(id))
    else {
        return;
    };
    let old = fields[ID].clone();
    let mut renamed_fields = Map::new();
    for (field, value) in std::mem::take(fields) {
        if field == BRANCH_ID && old_id == OldId::AsBranchId {
            continue;
        }
        if field == ID {
            renamed_fields.insert(ID.to_string(), Value::from(new.as_str()));
            if old_id == OldId::AsBranchId {
                renamed_fields.insert(BRANCH_ID.to_string(), old.clone());
            }
        } else {
            renamed_fields.insert(field, value);
        }
    }
    *fields = renamed_fields;
}

/// `path` with a folder named after a renamed ID, and a file `<id>.json` of one, renamed:
/// `objects/wall~DV-7f3k9q/window~DV-2m8x4p.json` becomes `objects/wall-003/window-001.json`.
pub(crate) fn renamed_path(path: &Path, renamed: &BTreeMap<String, String>) -> PathBuf {
    path.components()
        .map(|component| match component {
            Component::Normal(name) => {
                let name = name.to_string_lossy();
                match name.strip_suffix(".json") {
                    Some(stem) => renamed
                        .get(stem)
                        .map_or_else(|| name.to_string(), |id| format!("{id}.json")),
                    None => renamed
                        .get(name.as_ref())
                        .cloned()
                        .unwrap_or_else(|| name.to_string()),
                }
            }
            other => other.as_os_str().to_string_lossy().to_string(),
        })
        .collect()
}

/// The field of the record at `path` that lists entities as entries: the Storeys of
/// `storeys.json`, the entries of a CAD Attribute file.
fn entries_field(path: &Path) -> Option<&'static str> {
    if path == Path::new(STOREYS_RECORD) {
        Some(STOREYS)
    } else {
        cad_kind(path).map(|_| ENTRIES)
    }
}

/// The kind of the CAD Attribute file at `path`.
fn cad_kind(path: &Path) -> Option<CadAttributeKind> {
    CadAttributeKind::ALL
        .into_iter()
        .find(|kind| path == Path::new(kind.record_path()))
}

const ID: &str = "id";
const BRANCH_ID: &str = "branchId";
const PROVENANCE_FOLDER: &str = "provenance";
const STOREYS: &str = "storeys";
const ENTRIES: &str = "entries";
