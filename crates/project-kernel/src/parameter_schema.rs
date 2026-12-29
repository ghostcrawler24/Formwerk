//! The parameter schema (#262): the one layer that reads, writes and checks parameters for
//! the CAD Attributes, the Project Settings and, later, the fields of a component.
//!
//! A schema is a list of fields, each a [`ParameterDefinition`] with the path of its value
//! in the record (by default its key, with dots, e.g. `physical.density` or
//! `textureSize.0`), the value it has while the record does not name it and the value a new
//! record starts with. Reading and writing follow the path; checking a setting follows the
//! kind of its definition, and validation takes the bounds from the definition too (see
//! [`ParameterDefinition::allows`]), so a new field is one entry and its bounds stand in one
//! place.

use serde_json::{Map, Value};

use crate::cad_attributes::CadAttributeKind;
use crate::component::types::next_code;
use crate::object_parameters::{
    ParameterDefinition, ParameterGroup, ParameterKind, ParameterSetting, ParameterValue, ROW,
    check_setting, json_rows, json_value,
};
use crate::{ProjectKernelError, ProjectSnapshot};

/// The value a new record starts with for a field.
#[derive(Debug, Clone)]
pub enum InitialValue {
    /// None: the field is left out.
    None,
    /// Always this value.
    Value(ParameterValue),
    /// Taken from the project when the record is made, e.g. the first Surface; the function
    /// gets the definition of the field, e.g. for the filter of a reference.
    FromProject(fn(&ProjectSnapshot, &ParameterDefinition) -> Option<ParameterValue>),
    /// The next free code (Kürzel) of a type of this kind (`component/types.rs`).
    NextCode(CadAttributeKind),
}

/// One field of a [`ParameterSchema`].
#[derive(Debug, Clone)]
pub struct SchemaField {
    pub definition: ParameterDefinition,
    /// Where the value lives below the record: keys, and indices into arrays.
    pub path: Vec<String>,
    /// The value while the record does not name the field, `None` for none.
    pub standard: Option<ParameterValue>,
    /// The value of a new record.
    pub initial: InitialValue,
    /// Whether no value is written as `null` rather than by leaving the field out.
    pub nullable: bool,
}

impl SchemaField {
    /// The field of `definition`, at the path of its key, without standard or initial value.
    pub fn new(definition: ParameterDefinition) -> Self {
        Self {
            path: definition.key.split('.').map(str::to_string).collect(),
            definition,
            standard: None,
            initial: InitialValue::None,
            nullable: false,
        }
    }

    /// The field at `path` (with dots) instead of the path of its key.
    pub fn at(self, path: &str) -> Self {
        Self {
            path: path.split('.').map(str::to_string).collect(),
            ..self
        }
    }

    /// The field with the standard value `value`.
    pub fn standard(self, value: ParameterValue) -> Self {
        Self {
            standard: Some(value),
            ..self
        }
    }

    /// The field with the initial value `initial`.
    pub fn initial(self, initial: InitialValue) -> Self {
        Self { initial, ..self }
    }

    /// The field written as `null` while it has no value.
    pub fn nullable(self) -> Self {
        Self {
            nullable: true,
            ..self
        }
    }

    /// The value of the field in `record`: the value at its path as a value of its kind,
    /// else its standard value; `None` for none.
    pub fn read(&self, record: &Value) -> Option<ParameterValue> {
        field_at(record, self.path())
            .and_then(|value| value_of(value, &self.definition.kind))
            .or_else(|| self.standard.clone())
    }

    /// Writes `value` into `record` at the path of the field (see [`ParameterSchema::write`]),
    /// `empty_objects` for an object that removing it leaves empty.
    pub fn write(
        &self,
        record: &mut Value,
        value: Option<&ParameterValue>,
        empty_objects: EmptyObjects,
    ) {
        let path = self.path();
        let value =
            match (value, &self.definition.kind) {
                (None, _) if self.nullable => Some(Value::Null),
                (None, _) => None,
                (Some(ParameterValue::Rows(rows)), ParameterKind::Table(columns)) => Some(
                    json_rows(rows, columns, field_at(record, path.iter().copied())),
                ),
                (Some(value), kind) => Some(json_value(value, kind)),
            };
        if !record.is_object() {
            return;
        }
        match value {
            Some(value) => put_in(record, &path, value),
            None => remove_in(record, &path, empty_objects),
        }
    }

    fn path(&self) -> Vec<&str> {
        self.path.iter().map(String::as_str).collect()
    }
}

/// What becomes of an object that removing a field leaves empty.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmptyObjects {
    /// It goes too, e.g. `physical` of a Building Material.
    Remove,
    /// It stays, e.g. `settings.projectInfo` of `project.json`.
    Keep,
}

/// The fields of a record, e.g. of a Layer or of the Project Settings, in the order of its
/// parameter list.
#[derive(Debug, Clone)]
pub struct ParameterSchema {
    /// Who has the fields in messages, e.g. „a Layer“.
    owner: String,
    fields: Vec<SchemaField>,
    empty_objects: EmptyObjects,
}

impl ParameterSchema {
    /// The schema of `fields` of `owner`, e.g. „a Layer“; removing a field removes an
    /// object it leaves empty.
    pub fn new(owner: &str, fields: Vec<SchemaField>) -> Self {
        Self {
            owner: owner.to_string(),
            fields,
            empty_objects: EmptyObjects::Remove,
        }
    }

    /// The schema with `empty_objects` for the objects that removing a field leaves empty.
    pub fn with_empty_objects(self, empty_objects: EmptyObjects) -> Self {
        Self {
            empty_objects,
            ..self
        }
    }

    pub fn fields(&self) -> &[SchemaField] {
        &self.fields
    }

    /// The field `key`.
    pub fn field(&self, key: &str) -> Option<&SchemaField> {
        self.fields.iter().find(|field| field.definition.key == key)
    }

    /// The parameter list: the definition of each field, in their order.
    pub fn parameter_list(&self) -> Vec<ParameterDefinition> {
        self.fields
            .iter()
            .map(|field| field.definition.clone())
            .collect()
    }

    /// The definition of the field `key`, or of a column of a table as `table.column`, e.g.
    /// `pens.width`.
    pub fn definition(&self, key: &str) -> Option<&ParameterDefinition> {
        if let Some(field) = self.field(key) {
            return Some(&field.definition);
        }
        let (table, column) = key.split_once('.')?;
        match &self.field(table)?.definition.kind {
            ParameterKind::Table(columns) => {
                columns.iter().find(|definition| definition.key == column)
            }
            _ => None,
        }
    }

    /// The value of the field `key` in `record`: the value at its path as a value of its
    /// kind, else its standard value; `None` for none, also for a key that is no field.
    pub fn read(&self, record: &Value, key: &str) -> Option<ParameterValue> {
        self.field(key)?.read(record)
    }

    /// The values of a new record in `snapshot`, for each field in their order: its initial
    /// value, `None` for none.
    pub fn initial_values(&self, snapshot: &ProjectSnapshot) -> Vec<ParameterSetting> {
        self.fields
            .iter()
            .map(|field| ParameterSetting {
                key: field.definition.key.clone(),
                value: match &field.initial {
                    InitialValue::None => None,
                    InitialValue::Value(value) => Some(value.clone()),
                    InitialValue::FromProject(initial) => initial(snapshot, &field.definition),
                    InitialValue::NextCode(kind) => next_code(snapshot, *kind),
                },
            })
            .collect()
    }

    /// The values the Werkzeug-Voreinstellungen of a tool start with in `snapshot`, for each
    /// field in their order: its initial value, else the standard value of a field that always
    /// applies (one without a condition), `None` for neither.
    /// Unlike [`ParameterSchema::initial_values`] a field a new record leaves out (e.g. the
    /// straight reveal of a window) still has the value it reads without one, so that a
    /// required field of the dialog is not empty before anything is changed (#446).
    pub fn preset_values(&self, snapshot: &ProjectSnapshot) -> Vec<ParameterSetting> {
        self.fields
            .iter()
            .map(|field| ParameterSetting {
                key: field.definition.key.clone(),
                value: match &field.initial {
                    InitialValue::None if field.definition.condition.is_none() => {
                        field.standard.clone()
                    }
                    InitialValue::None => None,
                    InitialValue::Value(value) => Some(value.clone()),
                    InitialValue::FromProject(initial) => initial(snapshot, &field.definition),
                    InitialValue::NextCode(kind) => next_code(snapshot, *kind),
                },
            })
            .collect()
    }

    /// `settings` in the order of the fields, those of no field at the end, each group in its
    /// own order: so a field is written after the fields before it, e.g. one whose condition
    /// reads another, or a table whose rows another one places (#302, windows and doors).
    pub fn in_field_order<'s>(
        &self,
        settings: &'s [ParameterSetting],
    ) -> Vec<&'s ParameterSetting> {
        let mut ordered: Vec<&ParameterSetting> = settings.iter().collect();
        ordered.sort_by_key(|setting| {
            self.fields
                .iter()
                .position(|field| field.definition.key == setting.key)
                .unwrap_or(self.fields.len())
        });
        ordered
    }

    /// The values of a new record copied from `record`, e.g. a supplied Pen Set, for each
    /// field in their order: the value at its path without standard value, each row of a
    /// table without its position (see [`copied_value`]).
    pub fn copied_values(&self, record: &Value) -> Vec<ParameterSetting> {
        self.fields
            .iter()
            .map(|field| ParameterSetting {
                key: field.definition.key.clone(),
                value: field_at(record, field.path())
                    .and_then(|value| copied_value(value, &field.definition.kind)),
            })
            .collect()
    }

    /// Whether `setting` names a field with a value of its kind; an invalid change if not.
    /// Its bounds are no part of it: a value outside them is written, and validation blocks
    /// it (see [`ParameterDefinition::allows`]).
    pub fn check(&self, setting: &ParameterSetting) -> Result<(), ProjectKernelError> {
        check_setting(&self.parameter_list(), setting, &self.owner)
    }

    /// Writes `setting` into `record` at the path of its field, in its place or at the end,
    /// and creates the objects and arrays on the way (an array where the next key is an
    /// index, filled up with zeros). No value removes the field, or makes it `null` for a
    /// [`SchemaField::nullable`] one; an object it leaves empty goes too, unless the schema
    /// keeps them ([`EmptyObjects::Keep`]). A table replaces its rows, each with the fields
    /// of the row it was read from (see [`json_rows`]); a whole number is written without
    /// decimals. A key that is no field is passed over; [`Self::check`] refuses it.
    pub fn write(&self, record: &mut Value, setting: &ParameterSetting) {
        if let Some(field) = self.field(&setting.key) {
            field.write(record, setting.value.as_ref(), self.empty_objects);
        }
    }
}

/// Sets the field at `path` below `json` to `value`, in its place or at the end, and creates
/// the objects and arrays on the way.
fn put_in(json: &mut Value, path: &[&str], value: Value) {
    let Some((first, rest)) = path.split_first() else {
        *json = value;
        return;
    };
    if let Ok(index) = first.parse::<usize>() {
        if !json.is_array() {
            *json = Value::Array(Vec::new());
        }
        let items = json.as_array_mut().expect("made an array just now");
        while items.len() <= index {
            items.push(Value::from(0));
        }
        put_in(&mut items[index], rest, value);
    } else {
        if !json.is_object() {
            *json = Value::Object(Map::new());
        }
        let object = json.as_object_mut().expect("made an object just now");
        let child = object.entry(first.to_string()).or_insert(Value::Null);
        put_in(child, rest, value);
    }
}

/// Removes the field at `path` below `json`, and with [`EmptyObjects::Remove`] an object
/// that it leaves empty.
fn remove_in(json: &mut Value, path: &[&str], empty_objects: EmptyObjects) {
    let Some(object) = json.as_object_mut() else {
        return;
    };
    match path {
        [] => {}
        [last] => {
            object.shift_remove(*last);
        }
        [first, rest @ ..] => {
            let Some(child) = object.get_mut(*first).filter(|child| child.is_object()) else {
                return;
            };
            remove_in(child, rest, empty_objects);
            if empty_objects == EmptyObjects::Remove && child.as_object().is_some_and(Map::is_empty)
            {
                object.shift_remove(*first);
            }
        }
    }
}

/// The field at `path` (keys and array indices) below `json`.
fn field_at<'v, 'k>(json: &'v Value, path: impl IntoIterator<Item = &'k str>) -> Option<&'v Value> {
    path.into_iter().try_fold(json, |json, key| match json {
        Value::Array(items) => key.parse::<usize>().ok().and_then(|index| items.get(index)),
        _ => json.get(key),
    })
}

/// `value` of a field as the value of a parameter of `kind`; `None` for `null` or a value
/// of another kind. Each row of a table has a cell per column and then the cell [`ROW`]
/// with its position.
fn value_of(value: &Value, kind: &ParameterKind) -> Option<ParameterValue> {
    if let ParameterKind::Table(columns) = kind {
        return value.as_array().map(|rows| {
            ParameterValue::Rows(
                rows.iter()
                    .enumerate()
                    .map(|(position, row)| {
                        columns
                            .iter()
                            .map(|column| ParameterSetting {
                                key: column.key.clone(),
                                value: row
                                    .get(&column.key)
                                    .and_then(|value| value_of(value, &column.kind)),
                            })
                            .chain([ParameterSetting::number(ROW, position as f64)])
                            .collect()
                    })
                    .collect(),
            )
        });
    }
    match value {
        Value::Number(number) => number.as_f64().map(ParameterValue::Number),
        Value::String(text) => Some(ParameterValue::Text(text.clone())),
        Value::Bool(switch) => Some(ParameterValue::Switch(*switch)),
        _ => None,
    }
}

/// `value` of a field as the value of a parameter of `kind` for a new record: each row of a
/// table without its position, so that it gets its columns only.
pub(crate) fn copied_value(value: &Value, kind: &ParameterKind) -> Option<ParameterValue> {
    value_of(value, kind).map(|value| match value {
        ParameterValue::Rows(rows) => ParameterValue::Rows(
            rows.into_iter()
                .map(|row| row.into_iter().filter(|cell| cell.key != ROW).collect())
                .collect(),
        ),
        value => value,
    })
}

impl ParameterDefinition {
    /// The parameter `key` with `label`, in `group`, of `kind`: required, without bounds,
    /// condition, filter, grid or detail.
    pub fn new(key: &str, label: &str, group: ParameterGroup, kind: ParameterKind) -> Self {
        Self {
            key: key.to_string(),
            label: label.to_string(),
            group,
            kind,
            optional: false,
            min: None,
            max: None,
            condition: None,
            use_with: None,
            grid: None,
            detail: false,
            row_label: None,
            read_only: false,
        }
    }

    /// Whether `number` is finite and within the bounds of the parameter.
    pub fn allows(&self, number: f64) -> bool {
        let above = self
            .min
            .is_none_or(|min| number > min.value || (min.inclusive && number == min.value));
        let below = self
            .max
            .is_none_or(|max| number < max.value || (max.inclusive && number == max.value));
        number.is_finite() && above && below
    }

    /// The bounds of the parameter for a message, e.g. `from 0 to 100`, `of at least 0` or
    /// `greater than zero`; empty without bounds.
    pub fn bounds_text(&self) -> String {
        match (self.min, self.max) {
            (Some(min), Some(max)) if min.inclusive && max.inclusive => {
                format!("from {} to {}", min.value, max.value)
            }
            (min, max) => {
                let lower = min.map(|min| {
                    if min.inclusive {
                        format!("of at least {}", min.value)
                    } else if min.value == 0.0 {
                        "greater than zero".to_string()
                    } else {
                        format!("greater than {}", min.value)
                    }
                });
                let upper = max.map(|max| {
                    if max.inclusive {
                        format!("of at most {}", max.value)
                    } else {
                        format!("less than {}", max.value)
                    }
                });
                lower
                    .into_iter()
                    .chain(upper)
                    .collect::<Vec<_>>()
                    .join(" and ")
            }
        }
    }
}
