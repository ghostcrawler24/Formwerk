//! Beschreibung (`description`, #283): a free text at the top of the record of every 3D
//! Object, beside `name`, e.g. „Aussenwand Nord, tragend“, written by the user or the AI. It
//! is a field of the element in every Component Kind, not a parameter of its Main Node
//! (ADR 0020), once here for all of them and not in the module of each (ADR 0010):
//! [`crate::parameter_list`] shows it after the list of the kind, reading and „Einstellungen
//! ändern“ take it from here, and validation checks it for every 3D Object.
//!
//! It belongs to one component, not to a tool: the Werkzeug-Voreinstellungen, the Pipette
//! and the Spritze leave it out (see [`crate::check_tool_setting`]).

use serde_json::Value;

use crate::object_parameters::{
    ParameterDefinition, ParameterGroup, ParameterKind, ParameterSetting, ParameterValue,
};
use crate::validation::ValidationDiagnostic;
use crate::writing::format_project_record;
use crate::{ChangedRecord, ProjectKernelError, ProjectRecord, ProjectSnapshot};

/// The key of the description, in the parameter list and in the record.
pub(crate) const DESCRIPTION: &str = "description";

/// The most characters a description may have.
pub const MAX_CHARACTERS: usize = 500;

/// The parameter *Beschreibung*, in the group „Allgemein“; a component may have none.
pub(crate) fn definition() -> ParameterDefinition {
    ParameterDefinition {
        optional: true,
        ..ParameterDefinition::new(
            DESCRIPTION,
            "Beschreibung",
            ParameterGroup::General,
            ParameterKind::Text,
        )
    }
}

/// The description in `json`, the record of a component, as the overview of the AI shows it;
/// `None` without one, for an empty one and for one that is no text.
pub fn object_description(json: &Value) -> Option<&str> {
    json.get(DESCRIPTION)
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty())
}

/// The description in `json`, the record of a component; `None` without one or for one that
/// is no text.
pub(crate) fn read(json: &Value) -> Option<ParameterValue> {
    json.get(DESCRIPTION)
        .and_then(Value::as_str)
        .map(|text| ParameterValue::Text(text.to_string()))
}

/// `records`, changed by the module of the kind, with the description of each component
/// `entity_ids` set to the last setting of the description in `settings`: in its place,
/// else right after `name`, else at the end; an empty text or none removes it. A record the
/// module did not change is added once; one that is then as before is left out. Without a
/// setting of the description, `records` as they are.
pub(crate) fn write(
    snapshot: &ProjectSnapshot,
    entity_ids: &[String],
    settings: &[ParameterSetting],
    mut records: Vec<ChangedRecord>,
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    let Some(setting) = settings
        .iter()
        .rev()
        .find(|setting| setting.key == DESCRIPTION)
    else {
        return Ok(records);
    };
    let text = match &setting.value {
        Some(ParameterValue::Text(text)) if !text.is_empty() => Some(text.as_str()),
        _ => None,
    };
    for id in entity_ids {
        let object = snapshot.first_object(id).ok_or_else(|| {
            ProjectKernelError::invalid_change(format!("{id} is no 3D Object of the project"))
        })?;
        let path = object.record_path();
        let changed = records.iter().position(|record| record.path() == path);
        let before = match changed.and_then(|index| records[index].after()) {
            Some(after) => serde_json::from_str::<Value>(after).ok(),
            None => snapshot.record(path).and_then(ProjectRecord::json).cloned(),
        };
        let mut json = before.ok_or_else(|| {
            ProjectKernelError::invalid_change(format!("{id} has no readable record"))
        })?;
        put(&mut json, text);
        let record = ChangedRecord::new(snapshot, path, Some(format_project_record(&json)));
        match changed {
            Some(index) => records[index] = record,
            None => records.push(record),
        }
    }
    records.retain(|record| record.before() != record.after());
    Ok(records)
}

/// Sets the description of the record `json` to `text`, in its place, else right after
/// `name`, else at the end; `None` removes it.
fn put(json: &mut Value, text: Option<&str>) {
    let Some(object) = json.as_object_mut() else {
        return;
    };
    let Some(text) = text else {
        object.shift_remove(DESCRIPTION);
        return;
    };
    let value = Value::String(text.to_string());
    if let Some(existing) = object.get_mut(DESCRIPTION) {
        *existing = value;
    } else {
        let index = object
            .keys()
            .position(|key| key == "name")
            .map_or(object.len(), |name| name + 1);
        object.shift_insert(index, DESCRIPTION.to_string(), value);
    }
}

/// The Validation Error of the description of `record`, whose JSON is `json`, a 3D Object:
/// one that is no text or has more than 500 characters. None without a description.
pub(crate) fn validate(record: &ProjectRecord, json: &Value) -> Option<ValidationDiagnostic> {
    let value = json.get(DESCRIPTION)?;
    let fits = value
        .as_str()
        .map(|text| text.chars().count() <= MAX_CHARACTERS);
    let problem = match fits {
        Some(true) => return None,
        Some(false) => format!("must be a text of at most {MAX_CHARACTERS} characters"),
        None => "must be a text".to_string(),
    };
    let kind = json.get("type").and_then(Value::as_str).unwrap_or("object");
    let id = json.get("id").and_then(Value::as_str).unwrap_or("");
    Some(ValidationDiagnostic::error(
        Some(record.relative_path().to_path_buf()),
        format!("{kind} {id} {DESCRIPTION} {problem}"),
    ))
}
