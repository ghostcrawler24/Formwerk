//! What an AI Patch changes, for the user (#514): its file and, per entry of the file, the
//! changed fields with the names the UI has for them (`parameter_names.rs`), their values
//! before and after and the 3D Objects it touches. The proposals of Approval, the summary of
//! Full Access and the chats show it; the AI reads the same fields by their JSON Pointer.

use std::collections::BTreeSet;
use std::path::Path;

use project_kernel::{CadAttributeKind, ParameterDefinition, ProjectSnapshot};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::change_set::label;
use super::commands::RecordKind;
use super::project_files::shown;
use crate::parameter_names::{ParameterOwner, field_definition, kind_of, parameter_name};
use crate::working_changes::cad_attribute_label;
use crate::{ParameterKind, ParameterState};

/// The most characters of a value in the text for the AI.
const VALUE_LENGTH: usize = 40;

/// What an AI Patch (#513) changes in its file, as the user sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AiPatch {
    /// The path of its file below the project folder, e.g. `cad/layers.json`.
    pub file: String,
    /// What it changes, by the entries of the file and in their order; a component or the
    /// project is one entry. At least one.
    pub entries: Vec<AiPatchedEntry>,
    /// IDs of the 3D Objects it touches: the component it changes, or those that use a CAD
    /// Attribute it changes, also through others (a Surface through its Building Material).
    pub components: Vec<String>,
}

/// An entry of a file with the fields of it that an AI Patch changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AiPatchedEntry {
    /// What the UI calls it, before the patch, e.g. „Layer „Wand““, „Wand wall-001“ or
    /// „Projekt“.
    pub name: String,
    /// Its changed fields in the order of the file, at least one.
    pub fields: Vec<AiPatchedField>,
}

/// A field that an AI Patch changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AiPatchedField {
    /// Its JSON Pointer in the file, e.g. `/entries/0/name`; that of a whole list whose length
    /// changes.
    pub pointer: String,
    /// What the UI calls it, e.g. „Name“ or „Schicht 2: Dicke“; left out for a field without a
    /// name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub label: Option<String>,
    /// Its kind, for showing its values, e.g. `length`; left out for a field without one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub kind: Option<ParameterKind>,
    pub before: ParameterState,
    pub after: ParameterState,
    /// What the UI calls the value before when it is a choice or a reference, e.g. „Vollfläche“
    /// for `solid` or „Putz“ for `surface-plaster`; left out for any other value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub before_name: Option<String>,
    /// The same for the value after.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub after_name: Option<String>,
}

/// A field that differs between two states of a file, with its JSON Pointer; `None` for a value
/// of a field that is not there.
pub(super) struct ChangedField {
    pub(super) pointer: String,
    pub(super) before: Option<Value>,
    pub(super) after: Option<Value>,
}

impl AiPatch {
    /// The changes `fields` of the file `path`, which reads `before` in `snapshot`.
    pub(super) fn of(
        path: &Path,
        before: &Value,
        fields: Vec<ChangedField>,
        snapshot: &ProjectSnapshot,
    ) -> Self {
        let file = shown(path);
        let record = RecordKind::of(path, before);
        let mut entries: Vec<(Option<&Value>, AiPatchedEntry)> = Vec::new();
        for field in fields {
            let entry = entry_of(&record, before, &field.pointer);
            let changed = named(&record, entry, field, snapshot);
            match entries.last_mut() {
                Some((last, patched)) if same_entry(*last, entry) => patched.fields.push(changed),
                _ => {
                    let name = entry_name(&record, entry, snapshot)
                        .unwrap_or_else(|| format!("Datei {file}"));
                    let fields = vec![changed];
                    entries.push((entry, AiPatchedEntry { name, fields }));
                }
            }
        }
        let ids = entries
            .iter()
            .filter_map(|(entry, _)| entry.and_then(id_of).map(str::to_string));
        let components = match &record {
            RecordKind::Component(_) => ids.take(1).collect(),
            RecordKind::CadAttributes(_) => users(snapshot, ids.collect()),
            RecordKind::Project | RecordKind::Storeys => Vec::new(),
        };
        Self {
            file,
            entries: entries.into_iter().map(|(_, entry)| entry).collect(),
            components,
        }
    }

    /// Its short name for the user, e.g. „Layer „Wand“ ändern“.
    pub(super) fn title(&self) -> String {
        match self.entries.as_slice() {
            [] => file_title(&self.file),
            [entry] => format!("{} ändern", entry.name),
            [first, more @ ..] => format!("{} und {} weitere ändern", first.name, more.len()),
        }
    }

    /// It in one line for the AI, with the JSON Pointers and the values as JSON, e.g. „Patch an
    /// cad/layers.json: /entries/0/name "Wand" → "Mauer"“.
    pub(super) fn text(&self) -> String {
        let changes = self.entries.iter().flat_map(|entry| &entry.fields);
        let changes = changes.map(|field| {
            format!(
                "{} {} → {}",
                field.pointer,
                short(&field.before),
                short(&field.after)
            )
        });
        format!(
            "Patch an {}: {}",
            self.file,
            super::patch::listed(changes.collect())
        )
    }
}

/// The name for the user of a patch of `file` that does not apply, so that nothing says what it
/// changes.
pub(super) fn file_title(file: &str) -> String {
    format!("Datei {file} ändern")
}

/// The entry of a file `before` of the kind `record` that the field at `pointer` belongs to, the
/// whole of a file without entries; `None` for a field outside the entries.
fn entry_of<'v>(record: &RecordKind, before: &'v Value, pointer: &str) -> Option<&'v Value> {
    let Some(list) = record.list() else {
        return Some(before);
    };
    let (_, index) = pointer.strip_prefix('/')?.split_once('/')?;
    let index = index.split('/').next()?;
    record.field(pointer)?;
    before.get(list)?.get(index.parse::<usize>().ok()?)
}

/// Whether both are the same entry of the file, not only equal ones.
fn same_entry(left: Option<&Value>, right: Option<&Value>) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => std::ptr::eq(left, right),
        (None, None) => true,
        _ => false,
    }
}

fn id_of(entry: &Value) -> Option<&str> {
    entry["id"].as_str()
}

/// What the UI calls the `entry` of a file of the kind `record`; `None` for what is outside the
/// entries.
fn entry_name(
    record: &RecordKind,
    entry: Option<&Value>,
    snapshot: &ProjectSnapshot,
) -> Option<String> {
    let entry = entry?;
    let id = id_of(entry).unwrap_or_default();
    Some(match record {
        RecordKind::Project => "Projekt".to_string(),
        RecordKind::CadAttributes(kind) => {
            let name = entry["name"].as_str().filter(|name| !name.is_empty());
            match name {
                Some(name) => format!("{} „{name}“", cad_attribute_label(*kind)),
                None => format!("{} {id}", cad_attribute_label(*kind)),
            }
        }
        RecordKind::Storeys | RecordKind::Component(_) => label(id, &[snapshot]),
    })
}

/// `field` of `entry` with the names of the field and its values, as far as they have some.
fn named(
    record: &RecordKind,
    entry: Option<&Value>,
    field: ChangedField,
    snapshot: &ProjectSnapshot,
) -> AiPatchedField {
    let name = entry
        .and_then(|entry| Some((entry, record.field(&field.pointer)?)))
        .map(|(entry, path)| FieldName::of(record, entry, &path))
        .unwrap_or_default();
    let value_name = |value: &Option<Value>| {
        value
            .as_ref()
            .and_then(|value| name.value_name(value, snapshot))
    };
    AiPatchedField {
        before_name: value_name(&field.before),
        after_name: value_name(&field.after),
        pointer: field.pointer,
        kind: name.kind,
        label: name.label,
        before: state(field.before),
        after: state(field.after),
    }
}

fn state(value: Option<Value>) -> ParameterState {
    value.map_or(ParameterState::Missing, |value| ParameterState::Set {
        value,
    })
}

/// The field of the uses of a Hatch Pattern or Assembly (#181), a list, whose uses the parameter
/// list has as a switch each.
const USE_WITH: &str = "useWith";

/// What the UI calls a field of an entry.
#[derive(Default)]
struct FieldName {
    label: Option<String>,
    kind: Option<ParameterKind>,
    /// The field in the parameter list, whose options and references name its values.
    definition: Option<ParameterDefinition>,
    /// For the uses of a Hatch Pattern or Assembly: what the UI calls each.
    uses: Vec<(String, String)>,
}

impl FieldName {
    /// The name of the field at `path` of `entry`, an entry of a file of the kind `record`.
    fn of(record: &RecordKind, entry: &Value, path: &[String]) -> Self {
        let owner = match record {
            RecordKind::Project => ParameterOwner::ProjectSettings,
            RecordKind::Storeys => ParameterOwner::None,
            RecordKind::CadAttributes(kind) => ParameterOwner::CadAttribute {
                kind: *kind,
                pen: false,
            },
            RecordKind::Component(kind) => ParameterOwner::Component(kind),
        };
        let mut joined = path.join(".");
        if let (RecordKind::Project, Some(setting)) = (record, joined.strip_prefix("settings.")) {
            joined = setting.to_string();
        }
        if let Some((label, kind)) = parameter_name(owner, &joined) {
            return Self {
                label: Some(label),
                kind: Some(kind),
                definition: field_definition(owner, &joined),
                ..Self::default()
            };
        }
        if let (RecordKind::CadAttributes(kind), Some(USE_WITH)) =
            (record, path.first().map(String::as_str))
        {
            return Self::uses(*kind, owner);
        }
        Self::cell(record, owner, entry, path).unwrap_or_default()
    }

    /// The name of the uses of an entry of `kind`: „Verwenden mit“, which the label of each
    /// switch begins with.
    fn uses(kind: CadAttributeKind, owner: ParameterOwner<'_>) -> Self {
        const LABEL: &str = "Verwenden mit";
        let uses = kind.uses().into_iter().filter_map(|value| {
            let (label, _) = parameter_name(owner, &format!("{USE_WITH}.{value}"))?;
            let name = label.strip_prefix(LABEL)?.trim().to_string();
            Some((value.to_string(), name))
        });
        Self {
            label: Some(LABEL.to_string()),
            uses: uses.collect(),
            ..Self::default()
        }
    }

    /// The name of a field in a table of `entry`, by its row and column: „Schicht 2: Dicke“, of
    /// a pen by its number, „Stift 5: Farbe“; `None` if `path` is in no table.
    fn cell(
        record: &RecordKind,
        owner: ParameterOwner<'_>,
        entry: &Value,
        path: &[String],
    ) -> Option<Self> {
        let at = path.iter().position(|part| part.parse::<usize>().is_ok())?;
        let table = field_definition(owner, &path[..at].join("."))?;
        let project_kernel::ParameterKind::Table(columns) = &table.kind else {
            return None;
        };
        let index: usize = path[at].parse().ok()?;
        let pen = matches!(record, RecordKind::CadAttributes(CadAttributeKind::PenSet));
        let row = if pen {
            let pens = path[..at].iter().try_fold(entry, |json, key| json.get(key));
            let number = pens.and_then(|pens| pens.get(index)?.get("number")?.as_u64());
            format!("Stift {}", number.unwrap_or(index as u64 + 1))
        } else {
            let row = table.row_label.as_ref().unwrap_or(&table.label);
            format!("{row} {}", index + 1)
        };
        let key = path[at + 1..].join(".");
        let column = columns.iter().find(|column| column.key == key);
        Some(Self {
            label: Some(match column {
                Some(column) => format!("{row}: {}", column.label),
                None if key.is_empty() => row,
                None => format!("{row}: {key}"),
            }),
            kind: column.map(|column| kind_of(&column.kind)),
            definition: column.cloned(),
            uses: Vec::new(),
        })
    }

    /// What the UI calls `value` of this field: the label of a choice, the name of the entry a
    /// reference names, the uses of a Hatch Pattern or Assembly; `None` for any other value.
    fn value_name(&self, value: &Value, snapshot: &ProjectSnapshot) -> Option<String> {
        if !self.uses.is_empty() {
            return self.uses_name(value);
        }
        let text = value.as_str()?;
        let name = match &self.definition.as_ref()?.kind {
            project_kernel::ParameterKind::Choice(options) => options
                .iter()
                .find(|option| option.value == text)
                .map(|option| option.label.clone()),
            project_kernel::ParameterKind::CadAttribute(kind) => snapshot
                .cad_attributes()
                .iter()
                .find(|entry| entry.kind() == *kind && entry.id() == text)
                .and_then(|entry| entry.json()["name"].as_str())
                .map(str::to_string),
            project_kernel::ParameterKind::Storey => snapshot
                .storeys()
                .iter()
                .find(|storey| storey.id() == text)
                .map(|storey| storey.name().to_string()),
            _ => None,
        };
        name.filter(|name| !name.is_empty())
    }

    /// The names of the uses `value` lists, or of the one it is; `None` with an unknown one.
    fn uses_name(&self, value: &Value) -> Option<String> {
        let name = |value: &Value| {
            let value = value.as_str()?;
            let (_, name) = self.uses.iter().find(|(other, _)| other == value)?;
            Some(name.clone())
        };
        match value.as_array() {
            Some(uses) if uses.is_empty() => None,
            Some(uses) => Some(
                uses.iter()
                    .map(name)
                    .collect::<Option<Vec<_>>>()?
                    .join(", "),
            ),
            None => name(value),
        }
    }
}

/// IDs of the 3D Objects of `snapshot` that use one of the CAD Attributes `ids`, themselves or
/// through other CAD Attributes, e.g. the Surface of a Building Material of an Assembly.
fn users(snapshot: &ProjectSnapshot, ids: BTreeSet<String>) -> Vec<String> {
    let mut used = ids;
    loop {
        let more: Vec<String> = snapshot
            .cad_attributes()
            .iter()
            .filter(|entry| !used.contains(entry.id()) && references(entry.json(), &used))
            .map(|entry| entry.id().to_string())
            .collect();
        if more.is_empty() {
            break;
        }
        used.extend(more);
    }
    snapshot
        .objects()
        .iter()
        .filter(|object| {
            snapshot
                .record(object.record_path())
                .and_then(|record| record.json())
                .is_some_and(|json| references(json, &used))
        })
        .map(|object| object.id().to_string())
        .collect()
}

/// Whether a field of `json` names one of `ids`; its own ID and its texts do not count.
fn references(json: &Value, ids: &BTreeSet<String>) -> bool {
    match json {
        Value::String(text) => ids.contains(text),
        Value::Array(items) => items.iter().any(|item| references(item, ids)),
        Value::Object(fields) => fields.iter().any(|(key, value)| {
            !matches!(key.as_str(), "id" | "name" | "description") && references(value, ids)
        }),
        _ => false,
    }
}

/// `state` as JSON for the AI, cut after [`VALUE_LENGTH`] characters; „(leer)“ for none.
fn short(state: &ParameterState) -> String {
    let ParameterState::Set { value } = state else {
        return "(leer)".to_string();
    };
    let text = value.to_string();
    match text.char_indices().nth(VALUE_LENGTH) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text,
    }
}
