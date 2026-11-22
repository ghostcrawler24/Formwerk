//! Fenster- und Türtypen (#344, ADR 0015 „Typen mit Überschreibung“): CAD Attributes in
//! `cad/window-types.json` and `cad/door-types.json`, each entry with `id`, `code` (Kürzel,
//! e.g. `F01`), `name` and `values`, the values of a window or door below `values` at the paths
//! they have below `parameters` of its record. A window or door names its type in
//! `references.typeRef` and takes from it every value its own record lacks: the value of the
//! window before the value of the type before the standard value of the field.
//!
//! Which fields a type holds follows from the field table of the window or door, so a field a
//! later ticket adds there is a value of the type without a line here: every field but those
//! of the groups Lage, Maße and Höhe, the sides, what is computed and what is no parameter of
//! the record (the Layer, the type itself).

use std::borrow::Cow;

use serde_json::{Map, Value, json};

use crate::cad_attributes::CadAttributeKind;
use crate::component::component_module;
use crate::component::door::fields::{self as door, HINGE_SIDE, SLIDE_TO, SWING_SIDE};
use crate::component::window::fields::{self as window, EXTERIOR_SIDE};
use crate::component_kind::ComponentKind;
use crate::object_parameters::{
    ParameterDefinition, ParameterGroup, ParameterKind, ParameterSetting, ParameterValue, component,
};
use crate::parameter_schema::{ParameterSchema, SchemaField};
use crate::{CadAttribute, ProjectKernelError, ProjectSnapshot};

/// Key of the type of a window or door, at `references.typeRef`.
pub(crate) const TYPE_REF: &str = "typeRef";

/// The keys of the sides of a window or door, which stay with it.
const SIDES: [&str; 4] = [EXTERIOR_SIDE, HINGE_SIDE, SWING_SIDE, SLIDE_TO];

/// The groups of the fields that stay with a window or door: its position (with the
/// installation position), its size (with the installation gap), its height, its Layer and the
/// corner of a corner window (M5.1).
const OWN_GROUPS: [ParameterGroup; 5] = [
    ParameterGroup::Placement,
    ParameterGroup::Dimensions,
    ParameterGroup::Height,
    ParameterGroup::Display,
    ParameterGroup::Corner,
];

/// The schema of the fields of the window or door `kind`.
fn schema_of(kind: &ComponentKind) -> ParameterSchema {
    match kind {
        ComponentKind::Door => door::door_fields(),
        _ => window::window_fields(),
    }
}

/// Whether the field `definition` of a window or door is a value of its type.
fn is_type_value(definition: &ParameterDefinition) -> bool {
    !definition.read_only
        && !OWN_GROUPS.contains(&definition.group)
        && !SIDES.contains(&definition.key.as_str())
        && definition.key != TYPE_REF
}

/// The fields of a type of the window or door `kind`, in the order of its parameter list,
/// each at its path below `values` instead of below `parameters`, and each optional: a value
/// the type lacks is the standard value of the field.
pub(crate) fn type_fields(kind: &ComponentKind) -> Vec<SchemaField> {
    schema_of(kind)
        .fields()
        .iter()
        .filter(|field| is_type_value(&field.definition))
        .map(|field| {
            let mut field = field.clone();
            field.definition.optional = true;
            if field.path.first().map(String::as_str) == Some("parameters") {
                field.path[0] = "values".to_string();
            }
            field
        })
        .collect()
}

/// The keys below `parameters` that hold the values of a type of the window or door `kind`,
/// e.g. `frame` and `glazing`, in the order of its fields: below `values` of a type only they
/// may stand, and the value of the type below each fills what the record of a window lacks.
pub(crate) fn type_keys(kind: &ComponentKind) -> Vec<String> {
    let mut keys: Vec<String> = Vec::new();
    for field in schema_of(kind).fields() {
        if let ["parameters", key, ..] =
            field.path.iter().map(String::as_str).collect::<Vec<_>>()[..]
            && is_type_value(&field.definition)
            && !keys.iter().any(|known| known == key)
        {
            keys.push(key.to_string());
        }
    }
    keys
}

/// The kind of type the window or door `json` may name: a Window Type for a window, a Door
/// Type for a door; `None` for another record.
fn type_kind_of(json: &Value) -> Option<(ComponentKind, CadAttributeKind)> {
    match json.get("type")?.as_str()? {
        "window" => Some((ComponentKind::Window, CadAttributeKind::WindowType)),
        "door" => Some((ComponentKind::Door, CadAttributeKind::DoorType)),
        _ => None,
    }
}

/// The type the window or door `json` names in `references.typeRef`, if `snapshot` has it.
pub(crate) fn type_of<'s>(snapshot: &'s ProjectSnapshot, json: &Value) -> Option<&'s CadAttribute> {
    let (_, kind) = type_kind_of(json)?;
    let id = json.get("references")?.get(TYPE_REF)?.as_str()?;
    snapshot
        .cad_attributes()
        .iter()
        .find(|entry| entry.id() == id && entry.kind() == kind)
}

/// The window or door `json` as its values resolve: below `parameters`, what its record lacks
/// of the values of its type filled in from the type, object by object, so that the value of
/// the window wins over the value of the type and the standard value of a field reads where
/// both lack it. The record itself without a type (or with one `snapshot` lacks).
pub(crate) fn resolved<'j>(snapshot: &ProjectSnapshot, json: &'j Value) -> Cow<'j, Value> {
    let (Some((kind, _)), Some(entry)) = (type_kind_of(json), type_of(snapshot, json)) else {
        return Cow::Borrowed(json);
    };
    let Some(values) = entry.json().get("values").and_then(Value::as_object) else {
        return Cow::Borrowed(json);
    };
    let mut resolved = json.clone();
    let Some(parameters) = resolved
        .as_object_mut()
        .map(|record| {
            record
                .entry("parameters")
                .or_insert_with(|| Value::Object(Map::new()))
        })
        .and_then(Value::as_object_mut)
    else {
        return Cow::Borrowed(json);
    };
    for key in type_keys(&kind) {
        if let Some(value) = values.get(&key) {
            fill(parameters, &key, value);
        }
    }
    Cow::Owned(resolved)
}

/// Puts `value` at `key` of `object` where it has none; an object into an object key by key.
fn fill(object: &mut Map<String, Value>, key: &str, value: &Value) {
    match object.get_mut(key) {
        None => {
            object.insert(key.to_string(), value.clone());
        }
        Some(Value::Object(own)) => {
            if let Some(value) = value.as_object() {
                for (key, value) in value {
                    fill(own, key, value);
                }
            }
        }
        Some(_) => {}
    }
}

/// Gives the window or door `json` of `kind` in `snapshot` the type `value` (Typ zuweisen):
/// with a type it names the type in `references.typeRef` and loses every value of a type, so
/// that it takes them all from the type; without one it keeps the values it resolved to with
/// its former type, in its own record, and loses `typeRef`.
pub(crate) fn assign(
    snapshot: &ProjectSnapshot,
    kind: &ComponentKind,
    json: &mut Value,
    value: Option<&ParameterValue>,
) {
    match value {
        Some(ParameterValue::Text(id)) => {
            if let Some(parameters) = json.get_mut("parameters").and_then(Value::as_object_mut) {
                for key in type_keys(kind) {
                    parameters.shift_remove(&key);
                }
            }
            if let Some(references) = json.get_mut("references").and_then(Value::as_object_mut) {
                references.insert(TYPE_REF.to_string(), Value::from(id.as_str()));
            }
        }
        _ => {
            *json = resolved(snapshot, json).into_owned();
            if let Some(references) = json.get_mut("references").and_then(Value::as_object_mut) {
                references.shift_remove(TYPE_REF);
            }
            // A sill or division switched off over the type is off without it (#345).
            if let Some(parameters) = json.get_mut("parameters").and_then(Value::as_object_mut) {
                for key in type_keys(kind) {
                    match parameters.get(&key).map(without_nulls) {
                        Some(Some(value)) => {
                            parameters.insert(key, value);
                        }
                        Some(None) => {
                            parameters.shift_remove(&key);
                        }
                        None => {}
                    }
                }
            }
        }
    }
}

/// The derivation input of the type the window or door `json` names in `snapshot`: the ID
/// and the JSON of its entry, so that a change to the type changes the cache key of every
/// window or door of it and of its wall; empty without a type.
pub(crate) fn type_derivation_input(snapshot: &ProjectSnapshot, json: &Value) -> String {
    type_of(snapshot, json).map_or_else(String::new, |entry| {
        format!("\n# type {}\n{}", entry.id(), entry.json())
    })
}

/// What is wrong with `values` of the type `entry` of the window or door `kind`, as the end
/// of a message after the type, e.g. `values.sillHeight is no value of a Window Type`:
/// `values` is an object (a type without it has no values), each of its keys one of
/// [`type_keys`], and each number within the bounds of its field, as the field table checks a
/// window or door.
pub(crate) fn value_errors(kind: &ComponentKind, label: &str, entry: &Value) -> Vec<String> {
    let Some(values) = entry.get("values") else {
        return Vec::new();
    };
    let Some(values) = values.as_object() else {
        return vec!["values must be an object".to_string()];
    };
    let keys = type_keys(kind);
    let record = as_record(entry);
    values
        .keys()
        .filter(|key| !keys.contains(key))
        .map(|key| format!("values.{key} is no value of a {label}"))
        .chain(
            match kind {
                ComponentKind::Door => door::bound_errors(&record),
                _ => window::bound_errors(&record),
            }
            .into_iter()
            .map(|message| format!("values.{message}")),
        )
        .collect()
}

/// What is wrong with the type the window or door `json` names, as the end of a message
/// after it, e.g. `references.typeRef references missing Window Type window-type-009`; none
/// without `typeRef`.
pub(crate) fn reference_errors(snapshot: &ProjectSnapshot, json: &Value) -> Vec<String> {
    let (Some((_, kind)), Some(reference)) = (
        type_kind_of(json),
        json.get("references")
            .and_then(|references| references.get(TYPE_REF)),
    ) else {
        return Vec::new();
    };
    match reference.as_str() {
        None => vec![format!(
            "references.{TYPE_REF} must be the ID of a {}",
            kind.label()
        )],
        Some(id) if type_of(snapshot, json).is_none() => vec![format!(
            "references.{TYPE_REF} references missing {} {id}",
            kind.label()
        )],
        Some(_) => Vec::new(),
    }
}

/// The type `entry` as the record of a window or door that has its values as parameters.
pub(crate) fn as_record(entry: &Value) -> Value {
    json!({ "parameters": entry.get("values").cloned().unwrap_or_else(|| json!({})) })
}

/// The value `key` of the type `entry` of the window or door `kind`, as its field table reads
/// it from a window or door with these values.
pub(crate) fn read_type_value(
    kind: &ComponentKind,
    entry: &Value,
    key: &str,
) -> Option<ParameterValue> {
    let record = as_record(entry);
    match kind {
        ComponentKind::Door => door::value_of(key, &record),
        _ => window::value_of(key, &record),
    }
}

/// Writes `setting` into `values` of the type `entry` of the window or door `kind`, as its
/// field table writes it into a window or door.
pub(crate) fn write_type_value(
    kind: &ComponentKind,
    entry: &mut Value,
    setting: &ParameterSetting,
) {
    let mut record = as_record(entry);
    match kind {
        ComponentKind::Door => door::write(&mut record, setting),
        _ => window::write(&mut record, setting),
    }
    if let (Some(entry), Some(values)) = (entry.as_object_mut(), record.get_mut("parameters")) {
        entry.insert("values".to_string(), values.take());
    }
}

/// Where a value of a window or door with a type comes from (#345): from its type, or from
/// its own file, which overrides the type („überschrieben“: the field stands in the file).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueOrigin {
    Type,
    Override,
}

/// For each value of a type of the window or door `entity_id` of `snapshot`, in the order of
/// its parameter list, whether it comes from its type or is overridden (see [`ValueOrigin`]);
/// none for a window or door without a type and for another component. A switch whose object
/// holds further values (a sill, the division) is overridden while the window has it off
/// (`null`) or on where the type has it off. An ID that is no 3D Object with a readable record
/// is a [`ProjectKernelError::InvalidChange`].
pub fn parameter_origins(
    snapshot: &ProjectSnapshot,
    entity_id: &str,
) -> Result<Vec<(String, ValueOrigin)>, ProjectKernelError> {
    let (module, _, json) = component(snapshot, entity_id)?;
    let kind = module.kind();
    let Some(entry) = type_of(snapshot, json) else {
        return Ok(Vec::new());
    };
    let of_type = as_record(entry.json());
    let schema = schema_of(&kind);
    Ok(own_fields(&kind)
        .into_iter()
        .map(|field| {
            let origin = if is_overridden(&schema, &field, json, &of_type) {
                ValueOrigin::Override
            } else {
                ValueOrigin::Type
            };
            (field.definition.key, origin)
        })
        .collect())
}

/// The fields of the window or door `kind` that are values of a type and stand in its record
/// (not `frame.sides`), at their paths below `parameters`.
fn own_fields(kind: &ComponentKind) -> Vec<SchemaField> {
    let module = component_module(kind);
    schema_of(kind)
        .fields()
        .iter()
        .filter(|field| {
            is_type_value(&field.definition)
                && field.path.first().map(String::as_str) == Some("parameters")
                && module.is_some_and(|module| module.record_path(&field.definition.key).is_some())
        })
        .cloned()
        .collect()
}

/// Whether `field` is a switch whose object holds the values of other fields of `schema`, a
/// sill or the division: on while the record has the object.
fn is_switch_object(schema: &ParameterSchema, field: &SchemaField) -> bool {
    field.definition.kind == ParameterKind::Switch
        && schema
            .fields()
            .iter()
            .any(|other| other.path.len() > field.path.len() && other.path.starts_with(&field.path))
}

/// Whether the window `own` overrides the value of `field` of its type, the record `of_type`
/// (see [`as_record`]): whether the field stands in its file; a switch of `schema` with an
/// object of values (see [`is_switch_object`]) only while it is off there or on where the
/// type has it off.
fn is_overridden(
    schema: &ParameterSchema,
    field: &SchemaField,
    own: &Value,
    of_type: &Value,
) -> bool {
    let Some(value) = value_at(own, &field.path) else {
        return false;
    };
    !is_switch_object(schema, field)
        || !value.is_object()
        || !value_at(of_type, &field.path).is_some_and(Value::is_object)
}

/// The value at `path` below `json`.
fn value_at<'v>(json: &'v Value, path: &[String]) -> Option<&'v Value> {
    path.iter().try_fold(json, |json, key| json.get(key))
}

/// The kind of the window or door `entity_id` of `snapshot`, with the kind of its types; an ID
/// that is no window or door is a [`ProjectKernelError::InvalidChange`].
pub(crate) fn opening_kind(
    snapshot: &ProjectSnapshot,
    entity_id: &str,
) -> Result<(ComponentKind, CadAttributeKind), ProjectKernelError> {
    snapshot
        .objects()
        .iter()
        .find(|object| object.id() == entity_id)
        .and_then(|object| match object.kind() {
            ComponentKind::Window => Some((ComponentKind::Window, CadAttributeKind::WindowType)),
            ComponentKind::Door => Some((ComponentKind::Door, CadAttributeKind::DoorType)),
            _ => None,
        })
        .ok_or_else(|| {
            ProjectKernelError::invalid_change(format!(
                "{entity_id} is no window or door of the project"
            ))
        })
}

/// For a command on the value `key` of the type of the window or door `entity_id` of
/// `snapshot` (#345): its kind, the field of `key` and the entry of its type. A key that is
/// no value of a type standing in the record, an ID that is no window or door and one without
/// a type are a [`ProjectKernelError::InvalidChange`].
pub(crate) fn type_value_field<'s>(
    snapshot: &'s ProjectSnapshot,
    entity_id: &str,
    key: &str,
) -> Result<(ComponentKind, SchemaField, &'s CadAttribute), ProjectKernelError> {
    let (kind, type_kind) = opening_kind(snapshot, entity_id)?;
    let field = own_fields(&kind)
        .into_iter()
        .find(|field| field.definition.key == key)
        .ok_or_else(|| {
            ProjectKernelError::invalid_change(format!(
                "{key} is no value of a {}",
                type_kind.label()
            ))
        })?;
    let (_, _, json) = component(snapshot, entity_id)?;
    let entry = type_of(snapshot, json)
        .ok_or_else(|| ProjectKernelError::invalid_change(format!("{entity_id} has no type")))?;
    Ok((kind, field, entry))
}

/// Whether the window or door `json` of `kind` overrides the value of `field` of its type
/// `entry` (see [`parameter_origins`]).
pub(crate) fn overrides(
    kind: &ComponentKind,
    field: &SchemaField,
    json: &Value,
    entry: &Value,
) -> bool {
    is_overridden(&schema_of(kind), field, json, &as_record(entry))
}

/// Auf Typ zurücksetzen (#345): removes the value of `field` from the window or door `json`
/// of `kind` if it overrides its type `entry`, so that it reads the value of the type; an
/// object left empty on the way goes too, but not the object of a switch the type has off (a
/// sill the window switches on).
pub(crate) fn reset(kind: &ComponentKind, field: &SchemaField, json: &mut Value, entry: &Value) {
    let schema = schema_of(kind);
    let of_type = as_record(entry);
    if !is_overridden(&schema, field, json, &of_type) {
        return;
    }
    remove_at(json, &field.path);
    for end in (2..field.path.len()).rev() {
        let path = &field.path[..end];
        let empty = value_at(json, path)
            .and_then(Value::as_object)
            .is_some_and(Map::is_empty);
        let switches_on = schema
            .fields()
            .iter()
            .any(|other| other.path == path && is_switch_object(&schema, other))
            && !value_at(&of_type, path).is_some_and(Value::is_object);
        if !empty || switches_on {
            break;
        }
        remove_at(json, path);
    }
}

/// Removes the value at `path` below `json`, if it has one.
fn remove_at(json: &mut Value, path: &[String]) {
    let Some((key, parent)) = path.split_last() else {
        return;
    };
    if let Some(parent) = parent
        .iter()
        .try_fold(json, |json, key| json.get_mut(key))
        .and_then(Value::as_object_mut)
    {
        parent.shift_remove(key);
    }
}

/// The values of a new type made of the window or door `json` of `kind` in `snapshot`
/// („Als Typ speichern“, #345): every value of a type it has, its own or its type's, at its
/// path below `parameters`; a sill or a division it has off (`null`) the type lacks.
pub(crate) fn values_of_window(
    snapshot: &ProjectSnapshot,
    kind: &ComponentKind,
    json: &Value,
) -> Value {
    let resolved = resolved(snapshot, json);
    let parameters = resolved.get("parameters").and_then(Value::as_object);
    let mut values = Map::new();
    for key in type_keys(kind) {
        if let Some(value) = parameters.and_then(|parameters| parameters.get(&key))
            && let Some(value) = without_nulls(value)
        {
            values.insert(key, value);
        }
    }
    Value::Object(values)
}

/// `value` without the `null`s that override a value of a type, which a type does not hold.
fn without_nulls(value: &Value) -> Option<Value> {
    match value {
        Value::Null => None,
        Value::Object(object) => Some(Value::Object(
            object
                .iter()
                .filter_map(|(key, value)| Some((key.clone(), without_nulls(value)?)))
                .collect(),
        )),
        other => Some(other.clone()),
    }
}

/// The pattern of the codes (Kürzel) of each kind of type, as data: a prefix and the digits
/// of the number, at least as many as `n` stand in braces. M21 replaces it by its numbering.
const CODE_PATTERNS: [(CadAttributeKind, &str); 2] = [
    (CadAttributeKind::WindowType, "F{nn}"),
    (CadAttributeKind::DoorType, "T{nn}"),
];

/// The code of a new Window Type: the next free one after the pattern `F{nn}`.
pub(crate) fn next_window_type_code(
    snapshot: &ProjectSnapshot,
    _definition: &ParameterDefinition,
) -> Option<ParameterValue> {
    next_code(snapshot, CadAttributeKind::WindowType)
}

/// The code of a new Door Type: the next free one after the pattern `T{nn}`.
pub(crate) fn next_door_type_code(
    snapshot: &ProjectSnapshot,
    _definition: &ParameterDefinition,
) -> Option<ParameterValue> {
    next_code(snapshot, CadAttributeKind::DoorType)
}

/// The next free code of an entry of `kind` in `snapshot`: the number after the highest of
/// the codes of the pattern of the kind, e.g. `F08` after `F01` and `F07`, `F01` without one.
/// Like IDs, a gap is not filled; a code not of the pattern counts for nothing.
fn next_code(snapshot: &ProjectSnapshot, kind: CadAttributeKind) -> Option<ParameterValue> {
    let entries: Vec<&Value> = snapshot
        .cad_attributes()
        .iter()
        .filter(|entry| entry.kind() == kind)
        .map(CadAttribute::json)
        .collect();
    next_code_among(kind, &entries).map(ParameterValue::Text)
}

/// The next free code of an entry of `kind` among `entries`, the entries of its kind (see
/// [`next_window_type_code`]); `None` for a kind without codes. „Attribute ändern“ gives it a
/// new type without one, so that two new types of one change get two codes.
pub(crate) fn next_code_among(kind: CadAttributeKind, entries: &[&Value]) -> Option<String> {
    let (_, pattern) = CODE_PATTERNS.iter().find(|(of, _)| *of == kind)?;
    let (prefix, digits) = pattern.split_once('{')?;
    let digits = digits.trim_end_matches('}').len();
    let highest = entries
        .iter()
        .filter_map(|entry| entry.get("code")?.as_str()?.strip_prefix(prefix))
        .filter(|number| !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit()))
        .filter_map(|number| number.parse::<u32>().ok())
        .max()
        .unwrap_or(0);
    Some(format!("{prefix}{:0digits$}", highest + 1))
}
