//! „Attribute ändern“ (`ChangeCadAttributes`): creating, changing and deleting entries of
//! the CAD Attributes under `cad/`, any number of them and of any kind, in one change. Like
//! the Main Node of a tool, each kind is described as a parameter list, whose keys are the
//! fields of an entry; the attribute editor of the UI is built from it. It also says how
//! often each entry is used, so the editor can grey out deleting it.
//!
//! What the list does not allow (an unknown ID or key, a value of the wrong kind) is an
//! invalid change. A value it allows but the project may not have (an empty name, a Layer
//! that a component still uses being deleted) is written, and validation blocks it through
//! the reference that no longer resolves.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};

use crate::cad_attributes::CadAttributeKind;
use crate::id_counters::IdAssignment;
use crate::numerical_interpretation::json_number;
use crate::object_parameters::{
    ParameterDefinition, ParameterGroup, ParameterKind, ParameterSetting, ParameterValue,
    check_setting,
};
use crate::representation::string_field;
use crate::validation::RECORD_SCHEMA_VERSION;
use crate::writing::format_project_record;
use crate::{CadAttribute, ChangedRecord, ProjectKernelError, ProjectSnapshot};

/// One edit of „Attribute ändern“.
#[derive(Debug, Clone, PartialEq)]
pub enum CadAttributeEdit {
    /// A new entry of `kind` with the values of `settings`, at the end of its file, with the
    /// next ID of its kind.
    Create {
        kind: CadAttributeKind,
        settings: Vec<ParameterSetting>,
    },
    /// The entry `id` gets the values of `settings` and keeps every other field.
    Change {
        id: String,
        settings: Vec<ParameterSetting>,
    },
    /// The entry `id` leaves its file; its ID is never given out again.
    Delete { id: String },
}

/// The parameter list of the entries of `kind`, in the order of the editor. In M3 a Layer
/// has its name and whether it is shown; the other kinds have their name so far.
pub fn cad_attribute_parameter_list(kind: CadAttributeKind) -> Vec<ParameterDefinition> {
    let parameter = |key: &str, label: &str, kind| ParameterDefinition {
        key: key.to_string(),
        label: label.to_string(),
        group: ParameterGroup::General,
        kind,
        optional: false,
        min: None,
        max: None,
        condition: None,
    };
    let mut list = vec![parameter("name", "Name", ParameterKind::Text)];
    if kind == CadAttributeKind::Layer {
        list.push(parameter("visible", "Sichtbar", ParameterKind::Switch));
    }
    list
}

/// The values of a new entry of `kind`, for each parameter of its list, e.g. „Neuer Layer“,
/// shown.
pub fn new_cad_attribute_values(kind: CadAttributeKind) -> Vec<ParameterSetting> {
    let name = match kind {
        CadAttributeKind::Layer => "Neuer Layer",
        _ => "Neu",
    };
    cad_attribute_parameter_list(kind)
        .into_iter()
        .map(|parameter| ParameterSetting {
            value: match parameter.key.as_str() {
                "name" => Some(ParameterValue::Text(name.to_string())),
                "visible" => Some(ParameterValue::Switch(true)),
                _ => None,
            },
            key: parameter.key,
        })
        .collect()
}

/// The values of `entry` for each parameter of the list of its kind, in its order; `None`
/// where the entry has none.
pub fn cad_attribute_values(entry: &CadAttribute) -> Vec<ParameterSetting> {
    cad_attribute_parameter_list(entry.kind())
        .into_iter()
        .map(|parameter| ParameterSetting {
            value: entry
                .json()
                .get(&parameter.key)
                .and_then(|value| match value {
                    Value::Number(number) => number.as_f64().map(ParameterValue::Number),
                    Value::String(text) => Some(ParameterValue::Text(text.clone())),
                    Value::Bool(switch) => Some(ParameterValue::Switch(*switch)),
                    _ => None,
                }),
            key: parameter.key,
        })
        .collect()
}

/// How often each CAD Attribute entry of `snapshot` is used, by its ID: the number of 3D
/// Objects (`layerRef`, `parameters.materialRef`, `parameters.assemblyRef`) and of other
/// entries (a Building Material's `cutHatchRef` and `surfaceRef`, the `materialRef` of an
/// Assembly's layers) that reference it, each counted once. An unused entry is missing.
pub fn cad_attribute_usages(snapshot: &ProjectSnapshot) -> BTreeMap<String, usize> {
    let mut usages = BTreeMap::new();
    let mut count = |references: BTreeSet<&str>| {
        for id in references {
            *usages.entry(id.to_string()).or_insert(0) += 1;
        }
    };
    for record in snapshot.object_records() {
        let Some(json) = record.json() else {
            continue;
        };
        let parameters = json.get("parameters");
        let parameter = |key| parameters.and_then(|parameters| string_field(parameters, key));
        count(
            [
                string_field(json, "layerRef"),
                parameter("materialRef"),
                parameter("assemblyRef"),
            ]
            .into_iter()
            .flatten()
            .collect(),
        );
    }
    for entry in snapshot.cad_attributes() {
        let json = entry.json();
        let references = match entry.kind() {
            CadAttributeKind::BuildingMaterial => [
                string_field(json, "cutHatchRef"),
                string_field(json, "surfaceRef"),
            ]
            .into_iter()
            .flatten()
            .collect(),
            CadAttributeKind::Assembly => json
                .get("layers")
                .and_then(Value::as_array)
                .map(|layers| {
                    layers
                        .iter()
                        .filter_map(|layer| string_field(layer, "materialRef"))
                        .collect()
                })
                .unwrap_or_default(),
            _ => BTreeSet::new(),
        };
        count(references);
    }
    usages
}

/// IDs of the 3D Objects of `snapshot` whose `layerRef` names a Layer that is hidden
/// (`visible` false). They are left out of every scene.
pub fn objects_on_hidden_layers(snapshot: &ProjectSnapshot) -> BTreeSet<String> {
    let hidden: BTreeSet<&str> = snapshot
        .cad_attributes()
        .iter()
        .filter(|entry| entry.kind() == CadAttributeKind::Layer)
        .filter(|layer| layer.json().get("visible").and_then(Value::as_bool) == Some(false))
        .map(CadAttribute::id)
        .collect();
    snapshot
        .object_records()
        .filter_map(|record| record.json())
        .filter(|json| string_field(json, "layerRef").is_some_and(|layer| hidden.contains(layer)))
        .filter_map(|json| string_field(json, "id").map(str::to_string))
        .collect()
}

/// „Attribute ändern“: the IDs of the new entries and the changed files under `cad/`, in
/// the order of [`CadAttributeKind::ALL`], then `id-counters.json`. A file without a change
/// is not among them; a kind without a file gets one.
pub(crate) fn change_cad_attributes(
    snapshot: &ProjectSnapshot,
    edits: &[CadAttributeEdit],
) -> Result<(Vec<String>, Vec<ChangedRecord>), ProjectKernelError> {
    let mut ids = IdAssignment::new(snapshot);
    let mut files: BTreeMap<CadAttributeKind, Value> = BTreeMap::new();
    let mut new_ids = Vec::new();
    for edit in edits {
        match edit {
            CadAttributeEdit::Create { kind, settings } => {
                check_settings(*kind, settings)?;
                let id = ids.next_id(kind.id_prefix());
                let mut entry = Map::new();
                entry.insert("id".to_string(), Value::from(id.as_str()));
                write(&mut entry, *kind, settings);
                entries_of(snapshot, &mut files, *kind)?.push(Value::Object(entry));
                new_ids.push(id);
            }
            CadAttributeEdit::Change { id, settings } => {
                let kind = kind_of(snapshot, id)?;
                check_settings(kind, settings)?;
                let entry = entries_of(snapshot, &mut files, kind)?
                    .iter_mut()
                    .find(|entry| string_field(entry, "id") == Some(id))
                    .and_then(Value::as_object_mut)
                    .ok_or_else(|| no_cad_attribute(id))?;
                write(entry, kind, settings);
            }
            CadAttributeEdit::Delete { id } => {
                let kind = kind_of(snapshot, id)?;
                let entries = entries_of(snapshot, &mut files, kind)?;
                let count = entries.len();
                entries.retain(|entry| string_field(entry, "id") != Some(id));
                if entries.len() == count {
                    return Err(no_cad_attribute(id));
                }
                ids.retire(id);
            }
        }
    }

    let mut records: Vec<ChangedRecord> = files
        .into_iter()
        .map(|(kind, json)| {
            ChangedRecord::new(
                snapshot,
                kind.record_path(),
                Some(format_project_record(&json)),
            )
        })
        .filter(|record| record.before() != record.after())
        .collect();
    records.extend(ids.changed_record());
    Ok((new_ids, records))
}

/// Whether each of `settings` names a parameter of the list of `kind` with a value of its
/// kind.
fn check_settings(
    kind: CadAttributeKind,
    settings: &[ParameterSetting],
) -> Result<(), ProjectKernelError> {
    let list = cad_attribute_parameter_list(kind);
    let owner = match kind {
        CadAttributeKind::Assembly => format!("an {}", kind.label()),
        _ => format!("a {}", kind.label()),
    };
    settings
        .iter()
        .try_for_each(|setting| check_setting(&list, setting, &owner))
}

/// The kind of the entry `id` of `snapshot`.
fn kind_of(snapshot: &ProjectSnapshot, id: &str) -> Result<CadAttributeKind, ProjectKernelError> {
    snapshot
        .cad_attributes()
        .iter()
        .find(|entry| entry.id() == id)
        .map(CadAttribute::kind)
        .ok_or_else(|| no_cad_attribute(id))
}

fn no_cad_attribute(id: &str) -> ProjectKernelError {
    ProjectKernelError::invalid_change(format!("{id} is no CAD Attribute of the project"))
}

/// The `entries` of the file of `kind` as this change leaves it, read from `snapshot` the
/// first time; a new, empty file if the project has none.
fn entries_of<'f>(
    snapshot: &ProjectSnapshot,
    files: &'f mut BTreeMap<CadAttributeKind, Value>,
    kind: CadAttributeKind,
) -> Result<&'f mut Vec<Value>, ProjectKernelError> {
    let path = kind.record_path();
    let json = match files.entry(kind) {
        Entry::Occupied(entry) => entry.into_mut(),
        Entry::Vacant(entry) => entry.insert(match snapshot.record(path) {
            Some(record) => record.json().cloned().ok_or_else(|| unreadable(path))?,
            None => serde_json::json!({
                "recordSchemaVersion": RECORD_SCHEMA_VERSION,
                "entries": [],
            }),
        }),
    };
    json.get_mut("entries")
        .and_then(Value::as_array_mut)
        .ok_or_else(|| unreadable(path))
}

fn unreadable(path: &str) -> ProjectKernelError {
    ProjectKernelError::invalid_change(format!("{path} has no readable entries"))
}

/// Writes `settings` into `entry`, an entry of `kind`: a value in its place or at the end,
/// `None` removes the field.
fn write(entry: &mut Map<String, Value>, kind: CadAttributeKind, settings: &[ParameterSetting]) {
    let list = cad_attribute_parameter_list(kind);
    for setting in settings {
        let whole = list.iter().any(|parameter| {
            parameter.key == setting.key && parameter.kind == ParameterKind::Integer
        });
        match &setting.value {
            None => {
                entry.shift_remove(&setting.key);
            }
            Some(value) => {
                let value = match value {
                    // A whole number is written without decimals; `check_setting` made sure.
                    ParameterValue::Number(number) if whole => Value::from(*number as i64),
                    ParameterValue::Number(number) => json_number(*number),
                    ParameterValue::Text(text) => Value::String(text.clone()),
                    ParameterValue::Switch(switch) => Value::Bool(*switch),
                };
                entry.insert(setting.key.clone(), value);
            }
        }
    }
}
