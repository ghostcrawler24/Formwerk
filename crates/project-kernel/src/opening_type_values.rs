//! Typwerte überschreiben (#345, ADR 0015 „Typen mit Überschreibung“): a window or door with
//! a type overrides a value of it by having the field in its own file („Einstellungen ändern“
//! writes it there). „Auf Typ zurücksetzen“ removes the field from the file, so that the
//! window reads the value of its type again; „In Typ übernehmen“ moves the value of the window
//! into its type, which changes every window of the type that does not override it, and the
//! file of the window and the file of the types change in one change; „Als Typ speichern“
//! makes a new type of the values of a window, which then names it and loses them.
//!
//! The values of a promoted detail (`part`, ADR 0022) are those of its window: all three take
//! them from the `part` and leave it promoted. The two that move one value also take the ID of
//! the `part` for a value of its detail, since it shows them (#644).

use serde_json::{Value, json};

use crate::cad_attributes::cad_record_text;
use crate::component::component_module;
use crate::component::opening::details::{
    edit_values, lost_part, opening_of_value, own_values, promoted_detail_stays,
    refuse_type_of_part,
};
use crate::component::types::{
    assign, next_code_among, overrides, read_type_value, reset, type_value_field,
    types_of_component, values_of_component, with_type, write_type_value,
};
use crate::connection::RecordEdits;
use crate::id_counters::IdAssignment;
use crate::object_parameters::{ParameterSetting, ParameterValue, component};
use crate::representation::string_field;
use crate::validation::RECORD_SCHEMA_VERSION;
use crate::{ChangedRecord, ProjectKernelError, ProjectSnapshot};

/// A value of the type of a window or door, by the key of its parameter list.
#[derive(Debug, Clone, PartialEq)]
pub struct OpeningTypeValue {
    /// ID of the window or door, which has a type, or of its promoted detail with the value.
    pub entity_id: String,
    /// The key of the value, one a type holds, e.g. `frame.depth`.
    pub key: String,
}

/// „Als Typ speichern“: a new type of the values of a window or door.
#[derive(Debug, Clone, PartialEq)]
pub struct OpeningTypeSave {
    /// ID of the window or door, with or without a type.
    pub entity_id: String,
    /// The name of the new type; its code is the next free one.
    pub name: String,
}

/// The ID of the new type and the records of „Als Typ speichern“ `save`: the file of the types
/// with a new entry at its end (the next ID and the next code of its kind, the name of `save`
/// and every value of a type the window has, its own or those of its type), the file of the
/// window, which names the new type and loses those values, and `id-counters.json`. An ID that
/// is no window or door is a [`ProjectKernelError::InvalidChange`], that of a promoted detail is
/// refused.
pub(crate) fn save_as_type(
    snapshot: &ProjectSnapshot,
    save: &OpeningTypeSave,
) -> Result<(Vec<String>, Vec<ChangedRecord>), ProjectKernelError> {
    refuse_type_of_part(snapshot, &save.entity_id)?;
    let types = types_of_component(snapshot, &save.entity_id)?;
    let type_kind = types.kind();
    let (_, _, json) = component(snapshot, &save.entity_id)?;
    let path = type_kind.record_path();
    let mut file = match snapshot.record(path) {
        Some(record) => record.json().cloned().ok_or_else(|| unreadable(path))?,
        None => json!({ "recordSchemaVersion": RECORD_SCHEMA_VERSION, "entries": [] }),
    };
    let entries = file
        .get_mut("entries")
        .and_then(Value::as_array_mut)
        .ok_or_else(|| unreadable(path))?;
    let mut ids = IdAssignment::new(snapshot);
    let id = ids.next_id(type_kind.id_prefix());
    let code = next_code_among(type_kind, &entries.iter().collect::<Vec<_>>());
    entries.push(json!({
        "id": id,
        "code": code,
        "name": save.name,
        "values": values_of_component(snapshot, types, json),
    }));
    let mut edits = RecordEdits::new(snapshot);
    edit_values(&mut edits, &save.entity_id, |json| {
        assign(
            snapshot,
            types,
            json,
            Some(&ParameterValue::Text(id.clone())),
        );
    });
    let mut records = vec![ChangedRecord::new(
        snapshot,
        path,
        Some(cad_record_text(type_kind, &file)),
    )];
    records.extend(edits.into_changed_records());
    records.extend(ids.changed_record());
    Ok((vec![id], records))
}

fn unreadable(path: &str) -> ProjectKernelError {
    ProjectKernelError::invalid_change(format!("{path} has no readable entries"))
}

/// The records of „In Typ übernehmen“ `value`: the file of the types with the value of the
/// window in its type (as „Attribute ändern“ writes it there), then the file of the window
/// without it; none if the window does not override it. A key that is no value of a type, an
/// ID that is no window or door, one without a type and a value that does not apply to the
/// type as it is (a value of a sill the type has off) are a
/// [`ProjectKernelError::InvalidChange`].
pub(crate) fn take_into_type(
    snapshot: &ProjectSnapshot,
    value: &OpeningTypeValue,
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    let key = &value.key;
    let entity_id = opening_of_value(snapshot, &value.entity_id, key)?;
    let (types, field, entry) = type_value_field(snapshot, entity_id, key)?;
    let (_, _, json) = component(snapshot, entity_id)?;
    if !overrides(types, &field, &own_values(snapshot, json), entry.json()) {
        return Ok(Vec::new());
    }
    let setting = ParameterSetting {
        key: key.clone(),
        value: component_module(&types.component)
            .and_then(|module| module.read(snapshot, json, key)),
    };
    let type_kind = entry.kind();
    let path = type_kind.record_path();
    let mut file = snapshot
        .record(path)
        .and_then(|record| record.json())
        .cloned()
        .ok_or_else(|| {
            ProjectKernelError::invalid_change(format!("{path} has no readable entries"))
        })?;
    let taken = file
        .get_mut("entries")
        .and_then(Value::as_array_mut)
        .and_then(|entries| {
            entries
                .iter_mut()
                .find(|candidate| string_field(candidate, "id") == Some(entry.id()))
        })
        .ok_or_else(|| {
            ProjectKernelError::invalid_change(format!(
                "{} is no CAD Attribute of the project",
                entry.id()
            ))
        })?;
    write_type_value(types, taken, &setting);
    if read_type_value(types, taken, key) != setting.value {
        return Err(ProjectKernelError::invalid_change(format!(
            "{key} does not apply to {} {}",
            type_kind.label(),
            entry.id()
        )));
    }
    let mut edits = RecordEdits::new(snapshot);
    edit_values(&mut edits, entity_id, |json| {
        reset(types, &field, json, taken);
    });
    let mut records = vec![ChangedRecord::new(
        snapshot,
        path,
        Some(cad_record_text(type_kind, &file)),
    )];
    records.extend(edits.into_changed_records());
    records.retain(|record| record.before() != record.after());
    Ok(records)
}

/// The records of „Auf Typ zurücksetzen“ `value`: the file of the window without the value,
/// none if it does not override it. A key that is no value of a type, an ID that is no window
/// or door and one without a type are a [`ProjectKernelError::InvalidChange`]; switching off a
/// promoted sill the type lacks is refused.
pub(crate) fn reset_to_type(
    snapshot: &ProjectSnapshot,
    value: &OpeningTypeValue,
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    let entity_id = opening_of_value(snapshot, &value.entity_id, &value.key)?;
    let (types, field, entry) = type_value_field(snapshot, entity_id, &value.key)?;
    let mut edits = RecordEdits::new(snapshot);
    let lost = edit_values(&mut edits, entity_id, |json| {
        reset(types, &field, json, entry.json());
        lost_part(snapshot, entity_id, &with_type(snapshot, json))
    });
    if let Some((detail, part)) = lost.flatten() {
        return Err(promoted_detail_stays(entity_id, detail, &part));
    }
    let mut records = edits.into_changed_records();
    records.retain(|record| record.before() != record.after());
    Ok(records)
}
