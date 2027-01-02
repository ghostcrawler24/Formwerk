//! Typen mit Überschreibung (ADR 0015, for every Component Kind since #550, ADR 0020): a type
//! is a CAD Attribute, e.g. a Window Type in `cad/window-types.json` (#344), its entry with
//! `id`, `code` (Kürzel, e.g. `F01`), `name` and `values`, the values of a component below
//! `values` at the paths they have below `parameters` of its record. A component names its
//! type in `references.typeRef` and takes from it every value its own record lacks: the value
//! of the component before the value of the type before the standard value of the field.
//!
//! The module of a Component Kind registers its types as [`ComponentTypes`]
//! ([`ComponentModule::types`]); a kind that registers none has none. Whoever needs to know
//! which kind of CAD Attribute belongs to which Component Kind asks the registration
//! ([`types_of_kind`], [`types_of_attribute`]).
//!
//! Which fields a type holds follows from the field table of the kind, so a field a later
//! ticket adds there is a value of the type without a line here: every field but those of the
//! groups and with the keys that stay with the component, what is computed and what is no
//! parameter of the record (the Layer, the type itself).

use std::borrow::Cow;
use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

#[cfg(doc)]
use super::ComponentModule;
use super::cache_inputs::CacheInput;
use super::component_module;
use super::opening::details::{own_values, promoted_from};
use crate::cad_attributes::CadAttributeKind;
use crate::component_kind::ComponentKind;
use crate::id_counters::IdAssignment;
use crate::object_parameters::{
    ParameterDefinition, ParameterGroup, ParameterKind, ParameterSetting, ParameterValue, component,
};
use crate::parameter_schema::{ParameterSchema, SchemaField};
use crate::{CadAttribute, ProjectKernelError, ProjectSnapshot};

/// Key of the type of a component, at `references.typeRef`.
pub(crate) const TYPE_REF: &str = "typeRef";

/// The types of a Component Kind, as its module registers them ([`ComponentModule::types`]).
pub struct ComponentTypes {
    /// The Component Kind whose components have these types.
    pub(crate) component: ComponentKind,
    /// The kind of CAD Attribute whose entries are the types.
    pub(crate) kind: CadAttributeKind,
    /// The pattern of their codes (Kürzel), e.g. `F{nn}`: a prefix and the digits of the
    /// number, at least as many as `n` stand in braces. M21 replaces it by its numbering.
    pub(crate) code_pattern: &'static str,
    /// The field table of the component, whose fields the types have too.
    pub(crate) fields: FieldTable,
    /// The groups of the fields that stay with the component, e.g. its position and size.
    pub(crate) own_groups: &'static [ParameterGroup],
    /// The keys of further fields that stay with it, e.g. its sides.
    pub(crate) own_keys: &'static [&'static str],
    /// The types of a new project (#346), made of its Building Materials.
    pub(crate) standard: fn(&StandardMaterials) -> Vec<StandardType>,
}

/// The Building Materials of the standard set: their IDs by their names.
pub(crate) type StandardMaterials = BTreeMap<String, String>;

/// A type of the standard set: its name and its values, by the keys of the field table.
pub(crate) type StandardType = (&'static str, Vec<ParameterSetting>);

/// The field table of a Component Kind, as its types read and write it.
pub(crate) struct FieldTable {
    /// The fields, in the order of the parameter list.
    pub(crate) schema: fn() -> &'static ParameterSchema,
    /// Where the value of a key stands in the record, with dots; `None` for one that does not
    /// stand there ([`ComponentModule::record_path`]).
    pub(crate) record_path: fn(&str) -> Option<String>,
    /// The value of a key in a record, else its standard value.
    pub(crate) read: fn(&str, &Value) -> Option<ParameterValue>,
    /// Writes a setting into the first record; what the record holds before and the condition
    /// of the field it reads from the second, the record as it resolves with its type.
    pub(crate) write: fn(&mut Value, &ParameterSetting, &Value),
    /// What a record holds outside the bounds of its fields, as ends of messages.
    pub(crate) bound_errors: fn(&Value) -> Vec<String>,
}

impl ComponentTypes {
    /// The kind of CAD Attribute whose entries are the types.
    pub fn kind(&self) -> CadAttributeKind {
        self.kind
    }

    /// The fields of the component.
    pub(crate) fn schema(&self) -> &'static ParameterSchema {
        (self.fields.schema)()
    }

    /// Writes `setting` into the record `json` of a component without a type.
    pub(crate) fn write(&self, json: &mut Value, setting: &ParameterSetting) {
        let reads = json.clone();
        (self.fields.write)(json, setting, &reads);
    }

    /// Whether the field `definition` of the component is a value of its type.
    fn holds(&self, definition: &ParameterDefinition) -> bool {
        !definition.read_only
            && !self.own_groups.contains(&definition.group)
            && !self.own_keys.contains(&definition.key.as_str())
            && definition.key != TYPE_REF
    }
}

/// The types of every Component Kind that has some, in the order of [`ComponentKind::KNOWN`].
pub(crate) fn all_types() -> impl Iterator<Item = &'static ComponentTypes> {
    ComponentKind::KNOWN
        .into_iter()
        .filter_map(|kind| types_of_kind(&kind))
}

/// The types of the Component Kind `kind`; `None` for one without.
pub(crate) fn types_of_kind(kind: &ComponentKind) -> Option<&'static ComponentTypes> {
    component_module(kind)?.types()
}

/// The types whose entries are the CAD Attributes of `kind`; `None` for a kind of CAD
/// Attribute that is no type of a component.
pub(crate) fn types_of_attribute(kind: CadAttributeKind) -> Option<&'static ComponentTypes> {
    all_types().find(|types| types.kind == kind)
}

/// The fields of a type of `types`, in the order of the parameter list of the component,
/// each at its path below `values` instead of below `parameters`, and each optional: a value
/// the type lacks is the standard value of the field.
pub(crate) fn type_fields(types: &ComponentTypes) -> Vec<SchemaField> {
    types
        .schema()
        .fields()
        .iter()
        .filter(|field| types.holds(&field.definition))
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

/// The keys below `parameters` that hold the values of a type of `types`, e.g. `frame` and `glazing`, in the order of its fields: below `values` of a type only they
/// may stand, and the value of the type below each fills what the record of a window lacks.
pub(crate) fn type_keys(types: &ComponentTypes) -> Vec<String> {
    let mut keys: Vec<String> = Vec::new();
    for field in types.schema().fields() {
        if let ["parameters", key, ..] =
            field.path.iter().map(String::as_str).collect::<Vec<_>>()[..]
            && types.holds(&field.definition)
            && !keys.iter().any(|known| known == key)
        {
            keys.push(key.to_string());
        }
    }
    keys
}

/// The types the component `json` may name one of; `None` for a kind without types.
pub(crate) fn types_of_record(json: &Value) -> Option<&'static ComponentTypes> {
    types_of_kind(&ComponentKind::from_record_text(
        json.get("type")?.as_str()?,
    ))
}

/// The type the component `json` names in `references.typeRef`, if `snapshot` has it.
pub(crate) fn type_of<'s>(snapshot: &'s ProjectSnapshot, json: &Value) -> Option<&'s CadAttribute> {
    let id = json.get("references")?.get(TYPE_REF)?.as_str()?;
    snapshot.cad_attribute_of(types_of_record(json)?.kind, id)
}

/// The component `json` as its values resolve: below `parameters`, what its record lacks
/// of the values of its type filled in from the type, object by object, so that the value of
/// the component wins over the value of the type and the standard value of a field reads where
/// both lack it. The record itself without a type (or with one `snapshot` lacks).
///
/// Only for a component as `snapshot` has it; one under edit resolves by [`with_type`].
pub(crate) fn resolved<'j>(snapshot: &ProjectSnapshot, json: &'j Value) -> Cow<'j, Value> {
    match own_values(snapshot, json) {
        Cow::Borrowed(own) => with_type(snapshot, own),
        Cow::Owned(own) => Cow::Owned(with_type(snapshot, &own).into_owned()),
    }
}

/// The component `json`, which has all its own values, e.g. one under edit, with those of its
/// type (see [`resolved`]).
pub(crate) fn with_type<'j>(snapshot: &ProjectSnapshot, json: &'j Value) -> Cow<'j, Value> {
    let (Some(types), Some(entry)) = (types_of_record(json), type_of(snapshot, json)) else {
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
    for key in type_keys(types) {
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

/// Gives the component `json` of `types`, under edit, the type `value` (Typ zuweisen):
/// with a type it names the type in `references.typeRef` and loses every value of a type, so
/// that it takes them all from the type; without one it keeps the values it resolved to with
/// its former type, in its own record, and loses `typeRef`.
pub(crate) fn assign(
    snapshot: &ProjectSnapshot,
    types: &ComponentTypes,
    json: &mut Value,
    value: Option<&ParameterValue>,
) {
    match value {
        Some(ParameterValue::Text(id)) => {
            if let Some(parameters) = json.get_mut("parameters").and_then(Value::as_object_mut) {
                for key in type_keys(types) {
                    parameters.shift_remove(&key);
                }
            }
            if let Some(references) = json.get_mut("references").and_then(Value::as_object_mut) {
                references.insert(TYPE_REF.to_string(), Value::from(id.as_str()));
            }
        }
        _ => {
            *json = with_type(snapshot, json).into_owned();
            if let Some(references) = json.get_mut("references").and_then(Value::as_object_mut) {
                references.shift_remove(TYPE_REF);
            }
            // A sill or division switched off over the type is off without it (#345).
            if let Some(parameters) = json.get_mut("parameters").and_then(Value::as_object_mut) {
                for key in type_keys(types) {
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

/// The type the component `json` names in `snapshot`: the ID and the JSON of its entry, so
/// that a change to the type changes the cache key of every component of it and of the wall of
/// an opening; `None` without a type.
pub(crate) fn type_input(snapshot: &ProjectSnapshot, json: &Value) -> Option<CacheInput> {
    type_of(snapshot, json).map(|entry| {
        CacheInput::new(
            entry.id(),
            format!("\n# type {}\n{}", entry.id(), entry.json()),
        )
    })
}

/// What is wrong with `values` of the type `entry` of `types`, as the end
/// of a message after the type, e.g. `values.sillHeight is no value of a Window Type`:
/// `values` is an object (a type without it has no values), each of its keys one of
/// [`type_keys`], and each number within the bounds of its field, as the field table checks a
/// component.
pub(crate) fn value_errors(types: &ComponentTypes, entry: &Value) -> Vec<String> {
    let Some(values) = entry.get("values") else {
        return Vec::new();
    };
    let Some(values) = values.as_object() else {
        return vec!["values must be an object".to_string()];
    };
    let keys = type_keys(types);
    let label = types.kind.label();
    let record = as_record(entry);
    values
        .keys()
        .filter(|key| !keys.contains(key))
        .map(|key| format!("values.{key} is no value of a {label}"))
        .chain(
            (types.fields.bound_errors)(&record)
                .into_iter()
                .map(|message| format!("values.{message}")),
        )
        .collect()
}

/// What is wrong with the type the component `json` names, as the end of a message
/// after it, e.g. `references.typeRef references missing Window Type window-type-009`; none
/// without `typeRef`.
pub(crate) fn reference_errors(snapshot: &ProjectSnapshot, json: &Value) -> Vec<String> {
    let (Some(kind), Some(reference)) = (
        types_of_record(json).map(ComponentTypes::kind),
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

/// The type `entry` as the record of a component that has its values as parameters.
pub(crate) fn as_record(entry: &Value) -> Value {
    json!({ "parameters": entry.get("values").cloned().unwrap_or_else(|| json!({})) })
}

/// The value `key` of the type `entry` of `types`, as the field table reads it from a
/// component with these values.
pub(crate) fn read_type_value(
    types: &ComponentTypes,
    entry: &Value,
    key: &str,
) -> Option<ParameterValue> {
    (types.fields.read)(key, &as_record(entry))
}

/// Writes `setting` into `values` of the type `entry` of `types`, as the field table writes
/// it into a component.
pub(crate) fn write_type_value(
    types: &ComponentTypes,
    entry: &mut Value,
    setting: &ParameterSetting,
) {
    let mut record = as_record(entry);
    types.write(&mut record, setting);
    if let (Some(entry), Some(values)) = (entry.as_object_mut(), record.get_mut("parameters")) {
        entry.insert("values".to_string(), values.take());
    }
}

/// Where a value of a component with a type comes from (#345): from its type, or from
/// its own file, which overrides the type („überschrieben“: the field stands in the file).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueOrigin {
    Type,
    Override,
}

/// For each value of a type of the component `entity_id` of `snapshot`, in the order of its
/// parameter list, whether it comes from its type or is overridden (see [`ValueOrigin`]);
/// none for a component without a type. A switch whose object
/// holds further values (a sill, the division) is overridden while the window has it off
/// (`null`) or on where the type has it off. For a promoted detail (`part`) those of its host
/// that are its own. An ID that is no 3D Object with a readable record
/// is a [`ProjectKernelError::InvalidChange`].
pub fn parameter_origins(
    snapshot: &ProjectSnapshot,
    entity_id: &str,
) -> Result<Vec<(String, ValueOrigin)>, ProjectKernelError> {
    let (module, _, json) = component(snapshot, entity_id)?;
    // The values of a promoted detail are those of its host.
    if module.inherits_from_host() {
        let Some((detail, host)) = promoted_from(snapshot, json) else {
            return Ok(Vec::new());
        };
        let mut origins = parameter_origins(snapshot, host.id())?;
        origins.retain(|(key, _)| detail.has(key));
        return Ok(origins);
    }
    let (Some(types), Some(entry)) = (module.types(), type_of(snapshot, json)) else {
        return Ok(Vec::new());
    };
    let own = own_values(snapshot, json);
    let of_type = as_record(entry.json());
    let schema = types.schema();
    Ok(own_fields(types)
        .into_iter()
        .map(|field| {
            let origin = if is_overridden(schema, &field, &own, &of_type) {
                ValueOrigin::Override
            } else {
                ValueOrigin::Type
            };
            (field.definition.key, origin)
        })
        .collect())
}

/// The fields of the component of `types` that are values of a type and stand in its record
/// (not `frame.sides` of a window), at their paths below `parameters`.
fn own_fields(types: &ComponentTypes) -> Vec<SchemaField> {
    types
        .schema()
        .fields()
        .iter()
        .filter(|field| {
            types.holds(&field.definition)
                && field.path.first().map(String::as_str) == Some("parameters")
                && (types.fields.record_path)(&field.definition.key).is_some()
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

/// Whether the component `own` overrides the value of `field` of its type, the record `of_type`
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

/// The types of the component `entity_id` of `snapshot`; an ID that is no component of a kind
/// with types is a [`ProjectKernelError::InvalidChange`].
pub(crate) fn types_of_component(
    snapshot: &ProjectSnapshot,
    entity_id: &str,
) -> Result<&'static ComponentTypes, ProjectKernelError> {
    snapshot
        .first_object(entity_id)
        .and_then(|object| types_of_kind(object.kind()))
        .ok_or_else(|| {
            let kinds: Vec<&str> = all_types()
                .map(|types| types.component.record_text())
                .collect();
            ProjectKernelError::invalid_change(format!(
                "{entity_id} is no {} of the project",
                kinds.join(" or ")
            ))
        })
}

/// For a command on the value `key` of the type of the component `entity_id` of `snapshot`
/// (#345): its types, the field of `key` and the entry of its type. A key that is
/// no value of a type standing in the record, an ID that is no component of a kind with types
/// and one without a type are a [`ProjectKernelError::InvalidChange`].
pub(crate) fn type_value_field<'s>(
    snapshot: &'s ProjectSnapshot,
    entity_id: &str,
    key: &str,
) -> Result<(&'static ComponentTypes, SchemaField, &'s CadAttribute), ProjectKernelError> {
    let types = types_of_component(snapshot, entity_id)?;
    let field = own_fields(types)
        .into_iter()
        .find(|field| field.definition.key == key)
        .ok_or_else(|| {
            ProjectKernelError::invalid_change(format!(
                "{key} is no value of a {}",
                types.kind.label()
            ))
        })?;
    let (_, _, json) = component(snapshot, entity_id)?;
    let entry = type_of(snapshot, json)
        .ok_or_else(|| ProjectKernelError::invalid_change(format!("{entity_id} has no type")))?;
    Ok((types, field, entry))
}

/// Whether the component `json` of `types` overrides the value of `field` of its type
/// `entry` (see [`parameter_origins`]).
pub(crate) fn overrides(
    types: &ComponentTypes,
    field: &SchemaField,
    json: &Value,
    entry: &Value,
) -> bool {
    is_overridden(types.schema(), field, json, &as_record(entry))
}

/// Auf Typ zurücksetzen (#345): removes the value of `field` from the component `json`
/// of `types` if it overrides its type `entry`, so that it reads the value of the type; an
/// object left empty on the way goes too, but not the object of a switch the type has off (a
/// sill the window switches on).
pub(crate) fn reset(types: &ComponentTypes, field: &SchemaField, json: &mut Value, entry: &Value) {
    let schema = types.schema();
    let of_type = as_record(entry);
    if !is_overridden(schema, field, json, &of_type) {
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
            .any(|other| other.path == path && is_switch_object(schema, other))
            && !value_at(&of_type, path).is_some_and(Value::is_object);
        if !empty || switches_on {
            break;
        }
        remove_at(json, path);
    }
}

/// Makes the component `json`, under edit, resolve to `value` in the field `key` (`None`: to
/// none), e.g. a value mirrored from the one it resolved to: a value of its own, but none where
/// its type has the same value (see [`reset`]), so that taking a change back gives back the
/// file; to none over a value of its type with `null` (#345). Where it resolves to `value`
/// already, nothing changes. A new value stands where the field table has its field among those
/// the object holds.
pub(crate) fn set_resolved(
    snapshot: &ProjectSnapshot,
    json: &mut Value,
    key: &str,
    value: Option<Value>,
) {
    let Some(types) = types_of_record(json) else {
        return;
    };
    let Some(field) = types.schema().field(key) else {
        return;
    };
    if value_at(&with_type(snapshot, json), &field.path) == value.as_ref() {
        return;
    }
    let entry = type_of(snapshot, json)
        .map(CadAttribute::json)
        .filter(|_| types.holds(&field.definition));
    let of_type = entry.and_then(|entry| value_at(&as_record(entry), &field.path).cloned());
    match (value, entry) {
        (Some(value), Some(entry)) if of_type.as_ref() == Some(&value) => {
            reset(types, field, json, entry);
        }
        (Some(value), _) => put_at(types.schema(), json, &field.path, value),
        (None, _) if of_type.as_ref().is_some_and(|value| !value.is_null()) => {
            put_at(types.schema(), json, &field.path, Value::Null);
        }
        (None, Some(entry)) => reset(types, field, json, entry),
        (None, None) => remove_at(json, &field.path),
    }
}

/// Puts `value` at `path` below `json`: in its place, else before the fields that come after it
/// in `schema`, with the objects on the way.
fn put_at(schema: &ParameterSchema, json: &mut Value, path: &[String], value: Value) {
    let mut place = json;
    for (depth, key) in path.iter().enumerate() {
        let Some(object) = place.as_object_mut() else {
            return;
        };
        if !object.contains_key(key) {
            let later = schema
                .fields()
                .iter()
                .filter(|field| field.path.starts_with(&path[..depth]))
                .filter_map(|field| field.path.get(depth))
                .skip_while(|other| *other != key)
                .collect::<Vec<_>>();
            let index = object
                .keys()
                .position(|other| other != key && later.contains(&other))
                .unwrap_or(object.len());
            object.shift_insert(index, key.clone(), Value::Object(Map::new()));
        }
        place = &mut object[key];
    }
    *place = value;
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

/// The values of a new type made of the component `json` of `types` in `snapshot`
/// („Als Typ speichern“, #345): every value of a type it has, its own or its type's, at its
/// path below `parameters`; a sill or a division it has off (`null`) the type lacks.
pub(crate) fn values_of_component(
    snapshot: &ProjectSnapshot,
    types: &ComponentTypes,
    json: &Value,
) -> Value {
    let resolved = resolved(snapshot, json);
    let parameters = resolved.get("parameters").and_then(Value::as_object);
    let mut values = Map::new();
    for key in type_keys(types) {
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

/// The next free code of an entry of `kind` in `snapshot`: the number after the highest of
/// the codes of the pattern of the kind, e.g. `F08` after `F01` and `F07`, `F01` without one.
/// Like IDs, a gap is not filled; a code not of the pattern counts for nothing.
pub(crate) fn next_code(
    snapshot: &ProjectSnapshot,
    kind: CadAttributeKind,
) -> Option<ParameterValue> {
    let entries: Vec<&Value> = snapshot
        .cad_attributes()
        .iter()
        .filter(|entry| entry.kind() == kind)
        .map(CadAttribute::json)
        .collect();
    next_code_among(kind, &entries).map(ParameterValue::Text)
}

/// The next free code of an entry of `kind` among `entries`, the entries of its kind (see
/// [`next_code`]); `None` for a kind without codes. „Attribute ändern“ gives it a
/// new type without one, so that two new types of one change get two codes.
pub(crate) fn next_code_among(kind: CadAttributeKind, entries: &[&Value]) -> Option<String> {
    let (prefix, digits) = types_of_attribute(kind)?.code_pattern.split_once('{')?;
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

/// The entries of the standard set (#346) of `types`, with IDs from `ids` and the first codes
/// of their pattern, e.g. `F01`–`F03`, made of the Building Materials `materials`. Their
/// values are written like one a user enters in the editor ([`write_type_value`]), so they
/// stand in the file in the form the component reads.
pub(crate) fn standard_entries(
    types: &ComponentTypes,
    materials: &StandardMaterials,
    ids: &mut IdAssignment<'_>,
) -> Vec<Value> {
    let mut entries: Vec<Value> = Vec::new();
    for (name, settings) in (types.standard)(materials) {
        let mut entry = json!({
            "id": ids.next_id(types.kind.id_prefix()),
            "code": next_code_among(types.kind, &entries.iter().collect::<Vec<_>>()),
            "name": name,
            "values": {}
        });
        for setting in &settings {
            write_type_value(types, &mut entry, setting);
        }
        entries.push(entry);
    }
    entries
}
