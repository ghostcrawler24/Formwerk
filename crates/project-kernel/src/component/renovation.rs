//! Umbau-Status (`renovationStatus`, #319): `existing` (Bestand), `demolish` (Abbruch) or
//! `new` (Neu), a field in the frame of the record of every 3D Object, beside `name`. It is a
//! field of the element, not a parameter of its Main Node (ADR 0020), once here for all
//! Component Kinds and not in the module of each (ADR 0010), like the description
//! (`description.rs`): [`crate::parameter_list`] shows it after the list of the kind, reading
//! and „Einstellungen ändern“ take it from here, and validation checks it for every 3D
//! Object.
//!
//! Without the field a component is new, so a project from before stays as it is; `new` is
//! the standard and so is never written, setting it removes the field. Unlike the
//! description it is a parameter of the Werkzeug-Voreinstellungen: a tool starts its
//! components with it ([`crate::preset_parameter_list`]). It is independent of the Layer and
//! has no look yet; the Umbau-Filter of the floor plan hides by it (#326).

use serde_json::Value;

use crate::host_chain::attribute_holder;
use crate::object_parameters::{
    ParameterDefinition, ParameterGroup, ParameterKind, ParameterOption, ParameterSetting,
    ParameterValue,
};
use crate::validation::ValidationDiagnostic;
use crate::writing::format_project_record;
use crate::{ChangedRecord, ProjectKernelError, ProjectRecord, ProjectSnapshot};

/// The key of the Renovation Status, in the parameter list, in the record and as the field
/// of a criterion.
pub(crate) const RENOVATION_STATUS: &str = "renovationStatus";

/// The Renovation Status of a component without the field.
pub(crate) const NEW: &str = "new";

/// The Renovation Statuses with their labels, in the order of the dialog.
pub(crate) const STATUSES: [(&str, &str); 3] = [
    ("existing", "Bestand"),
    ("demolish", "Abbruch"),
    (NEW, "Neu"),
];

/// The parameter *Umbau-Status*, in the group „Allgemein“.
pub(crate) fn definition() -> ParameterDefinition {
    ParameterDefinition::new(
        RENOVATION_STATUS,
        "Umbau-Status",
        ParameterGroup::General,
        ParameterKind::Choice(
            STATUSES
                .iter()
                .map(|(value, label)| ParameterOption::new(value, label))
                .collect(),
        ),
    )
}

/// The standard value of the parameter: new.
pub(crate) fn standard_value() -> ParameterSetting {
    ParameterSetting {
        key: RENOVATION_STATUS.to_string(),
        value: Some(ParameterValue::Text(NEW.to_string())),
    }
}

/// The Renovation Status in `json`, the record of a component: the field, else new; `None`
/// for a field that is no text.
pub(crate) fn status(json: &Value) -> Option<&str> {
    match json.get(RENOVATION_STATUS) {
        None => Some(NEW),
        Some(value) => value.as_str(),
    }
}

/// IDs of the 3D Objects of `snapshot` whose Renovation Status is one of `statuses` (a
/// component without the field is new, a promoted detail has that of its host), and of every
/// 3D Object that sits in one of them through `references.hostRef`, at any depth, whatever its
/// own status: a window goes with its wall. The Umbau-Filter of the floor plan leaves them out
/// of every scene and out of every selection (#326); it reads, it never writes.
pub fn objects_with_renovation_status(
    snapshot: &ProjectSnapshot,
    statuses: &[&str],
) -> std::collections::BTreeSet<String> {
    let mut found: std::collections::BTreeSet<String> = snapshot
        .object_records()
        .filter_map(|record| record.json())
        .filter(|json| {
            attribute_holder(snapshot, json)
                .and_then(status)
                .is_some_and(|status| statuses.contains(&status))
        })
        .filter_map(|json| json.get("id").and_then(Value::as_str).map(str::to_string))
        .collect();
    loop {
        let hosted = snapshot
            .objects()
            .iter()
            .filter(|object| !found.contains(object.id()))
            .filter(|object| {
                object
                    .host_reference()
                    .is_some_and(|host| found.contains(host))
            })
            .map(|object| object.id().to_string())
            .collect::<Vec<_>>();
        if hosted.is_empty() {
            return found;
        }
        found.extend(hosted);
    }
}

/// The Renovation Status in `json`, the record of a component, as a parameter value.
pub(crate) fn read(json: &Value) -> Option<ParameterValue> {
    status(json).map(|status| ParameterValue::Text(status.to_string()))
}

/// `records`, changed by the module of the kind, with the Renovation Status of each component
/// `entity_ids` set to the last setting of the status in `settings`: in its place, else
/// after the description, else after `name`, else at the end; new removes it. A record the
/// module did not change is added once; one that is then as before is left out. Without a
/// setting of the status, `records` as they are.
pub(crate) fn write(
    snapshot: &ProjectSnapshot,
    entity_ids: &[String],
    settings: &[ParameterSetting],
    mut records: Vec<ChangedRecord>,
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    let Some(setting) = settings
        .iter()
        .rev()
        .find(|setting| setting.key == RENOVATION_STATUS)
    else {
        return Ok(records);
    };
    let status = match &setting.value {
        Some(ParameterValue::Text(text)) if text != NEW => Some(text.as_str()),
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
        put(&mut json, status);
        let record = ChangedRecord::new(snapshot, path, Some(format_project_record(&json)));
        match changed {
            Some(index) => records[index] = record,
            None => records.push(record),
        }
    }
    records.retain(|record| record.before() != record.after());
    Ok(records)
}

/// Sets the Renovation Status of the record `json` to `status`, in its place, else after the
/// description, else after `name`, else at the end; `None` (new) removes it.
pub(crate) fn put(json: &mut Value, status: Option<&str>) {
    let Some(object) = json.as_object_mut() else {
        return;
    };
    let Some(status) = status else {
        object.shift_remove(RENOVATION_STATUS);
        return;
    };
    let value = Value::String(status.to_string());
    if let Some(existing) = object.get_mut(RENOVATION_STATUS) {
        *existing = value;
    } else {
        let index = ["description", "name"]
            .iter()
            .find_map(|key| object.keys().position(|field| field == key))
            .map_or(object.len(), |position| position + 1);
        object.shift_insert(index, RENOVATION_STATUS.to_string(), value);
    }
}

/// The Validation Error of the Renovation Status of `record`, whose JSON is `json`, a 3D
/// Object: one that is none of the three. None without the field.
pub(crate) fn validate(record: &ProjectRecord, json: &Value) -> Option<ValidationDiagnostic> {
    let value = json.get(RENOVATION_STATUS)?;
    if value
        .as_str()
        .is_some_and(|text| STATUSES.iter().any(|(status, _)| *status == text))
    {
        return None;
    }
    let kind = json.get("type").and_then(Value::as_str).unwrap_or("object");
    let id = json.get("id").and_then(Value::as_str).unwrap_or("");
    Some(ValidationDiagnostic::error(
        Some(record.relative_path().to_path_buf()),
        format!("{kind} {id} {RENOVATION_STATUS} must be existing, demolish or new"),
    ))
}

/// The colours of the floor plan of a Pen Set that colours by the Renovation Status (#327),
/// by status: new red, demolish yellow, existing black.
pub const PLAN_COLORS: [(&str, &str); 3] = [
    ("new", "#ff0000"),
    ("demolish", "#ffcc00"),
    ("existing", "#000000"),
];

/// The Renovation Status of the 3D Object `entity_id` of `snapshot` as the floor plan colours
/// it (#327): the field of its record, for a promoted detail that of its host, new without one,
/// for an unreadable record and for a value that is none of the three.
pub fn plan_status<'s>(snapshot: &'s ProjectSnapshot, entity_id: &str) -> &'s str {
    snapshot
        .first_object(entity_id)
        .and_then(|object| snapshot.record(object.record_path()))
        .and_then(ProjectRecord::json)
        .and_then(|json| attribute_holder(snapshot, json))
        .and_then(status)
        .filter(|status| STATUSES.iter().any(|(known, _)| known == status))
        .unwrap_or(NEW)
}
