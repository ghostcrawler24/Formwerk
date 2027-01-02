//! Die Details von Fenster und Tür (#638): the frame, the glazing, the sills, the door frame
//! and the leaf, each with the field of `parameters` that holds its values and its groups in
//! the mesh, and the one way to the values of an opening in its record.
//!
//! Whoever reads the values of an opening takes them from [`own_values`] (with the values of
//! its type from [`super::super::types::resolved`]), whoever writes them does so in
//! [`edit_values`]. Between the two everything works on one record with all details at their
//! paths: the field tables, the mirroring, the types. No other code gets `parameters.frame`
//! and its like out of a Project Record (`tests/opening_details.rs`), so where the values of a
//! detail are stored is decided here alone.
//!
//! That is the record of the opening or, once the detail is promoted (Promotion, ADR 0022,
//! #643), that of its `part`: a Subblock of the opening whose `parameters.part` names the detail
//! and which holds the values at the path they had in the opening, always as an object, empty
//! without any. `parameters.hostPosition` is where that object stood among the parameters of the
//! opening, so that taking it back ([`taken_back`]) leaves the file of the opening as it was; it
//! moves along when an edit of the opening moves the object ([`edit_values`]) and is missing
//! where the opening had none.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value, json};

use crate::component::types::{ComponentTypes, types_of_kind, types_of_record, with_type};
use crate::component::window::fields::{WINDOW_KIND, value_of as window_value};
use crate::component_kind::{ComponentKind, ComponentRole};
use crate::connection::RecordEdits;
use crate::object_parameters::{ParameterDefinition, ParameterKind, ParameterValue};
use crate::representation::{object_host_reference, string_field};
use crate::validation::RECORD_SCHEMA_VERSION;
use crate::{CadAttributeKind, Object3d, ProjectKernelError, ProjectSnapshot};

/// The key of a promoted detail in its `part`, below `parameters`.
pub(in crate::component) const PART: &str = "part";

/// The key of the place its values had in the opening (see the module), below `parameters`.
pub(in crate::component) const HOST_POSITION: &str = "hostPosition";

/// A part of a window or door with values of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpeningDetail {
    name: &'static str,
    host: &'static ComponentKind,
    label: &'static str,
    field: &'static str,
    mesh_groups: &'static [&'static str],
    key_values: &'static [(&'static str, &'static str)],
}

/// The frame of a window with its mullions, transoms and sashes and the post of its corner.
pub(in crate::component) const FRAME: OpeningDetail = OpeningDetail {
    name: "frame",
    host: &ComponentKind::Window,
    label: "Rahmen",
    field: "frame",
    // The post of a corner window is in the group `frame` too.
    mesh_groups: &["frame", "mullion", "transom", "sash"],
    key_values: &[("width", "frame.width"), ("depth", "frame.depth")],
};

/// Every detail, those of the window before those of the door. The handle is none: it stays
/// with the door.
const DETAILS: [OpeningDetail; 6] = [
    FRAME,
    OpeningDetail {
        name: "glazing",
        host: &ComponentKind::Window,
        label: "Verglasung",
        field: "glazing",
        mesh_groups: &["glass"],
        key_values: &[("thickness", "glazing.thickness")],
    },
    OpeningDetail {
        name: "sill-interior",
        host: &ComponentKind::Window,
        label: "Fensterbank innen",
        field: "sillInterior",
        mesh_groups: &["sill-interior"],
        key_values: &[
            ("projection", "sillInterior.projection"),
            ("thickness", "sillInterior.thickness"),
        ],
    },
    OpeningDetail {
        name: "sill-exterior",
        host: &ComponentKind::Window,
        label: "Fensterbank außen",
        field: "sillExterior",
        mesh_groups: &["sill-exterior"],
        key_values: &[
            ("projection", "sillExterior.projection"),
            ("thickness", "sillExterior.thickness"),
        ],
    },
    OpeningDetail {
        name: "door-frame",
        host: &ComponentKind::Door,
        label: "Zarge",
        field: "doorFrame",
        mesh_groups: &["door-frame"],
        key_values: &[
            ("frameKind", "doorFrame.kind"),
            ("width", "doorFrame.width"),
            ("depth", "doorFrame.depth"),
        ],
    },
    OpeningDetail {
        name: "leaf",
        host: &ComponentKind::Door,
        label: "Türblatt",
        field: "leaf",
        mesh_groups: &["leaf", "leaf-glass"],
        key_values: &[("leafKind", "leaf.kind"), ("thickness", "leaf.thickness")],
    },
];

/// The details of windows and doors.
pub fn opening_details() -> &'static [OpeningDetail] {
    &DETAILS
}

/// The details of a `host`, a window or door, for a rule text: each by its name with what the UI
/// calls it, e.g. „door-frame (Zarge) oder leaf (Türblatt)“.
pub(in crate::component) fn listed_details(host: &ComponentKind) -> String {
    let named: Vec<String> = DETAILS
        .iter()
        .filter(|detail| detail.host == host)
        .map(|detail| format!("{} ({})", detail.name, detail.label))
        .collect();
    match named.split_last() {
        Some((last, others)) if !others.is_empty() => format!("{} oder {last}", others.join(", ")),
        _ => named.concat(),
    }
}

/// The detail whose mesh has the group `group`; `None` for a group of no detail, e.g. `handle`.
pub fn opening_detail_of_mesh_group(group: &str) -> Option<&'static OpeningDetail> {
    DETAILS
        .iter()
        .find(|detail| detail.mesh_groups.contains(&group))
}

impl OpeningDetail {
    /// Its name, e.g. `sill-interior`.
    pub fn name(&self) -> &'static str {
        self.name
    }

    /// The kind of the openings that have it.
    pub fn host(&self) -> &'static ComponentKind {
        self.host
    }

    /// What the UI and the chat call it, e.g. „Fensterbank innen“.
    pub fn label(&self) -> &'static str {
        self.label
    }

    /// The field of `parameters` that holds its values, e.g. `sillInterior`.
    pub fn field(&self) -> &'static str {
        self.field
    }

    /// The names of its groups in the mesh of the opening.
    pub fn mesh_groups(&self) -> &'static [&'static str] {
        self.mesh_groups
    }

    /// The few of its parameters worth having at a glance, each by its name there and its key.
    pub(in crate::component) fn key_values(&self) -> &'static [(&'static str, &'static str)] {
        self.key_values
    }

    /// The types of its host, whose field table has its parameters.
    pub(in crate::component) fn types(&self) -> &'static ComponentTypes {
        types_of_kind(self.host).expect("windows and doors have types")
    }

    /// Whether the parameter `key` of its host is one of its own, e.g. `frame.width` or
    /// `frame.sides` of the frame; the switch of a sill (`sillInterior`) is one of the window.
    pub(in crate::component) fn has(&self, key: &str) -> bool {
        key.strip_prefix(self.field)
            .is_some_and(|rest| rest.starts_with('.'))
    }

    /// Its parameters, in the order of the parameter list of its host, with their conditions
    /// there.
    pub(in crate::component) fn parameters(&self) -> Vec<ParameterDefinition> {
        let mut list = self.types().schema().parameter_list();
        list.retain(|parameter| self.has(&parameter.key));
        list
    }

    /// Whether its host can be without it by a switch: a sill.
    pub(crate) fn is_switched(&self) -> bool {
        self.types().schema().field(self.field).is_some()
    }

    /// Whether the opening `resolved`, with the values of its type, has it: a sill while it is
    /// on, the frame and the glazing but for an empty window, a detail of a door always.
    pub(crate) fn is_in(&self, resolved: &Value) -> bool {
        let types = self.types();
        if self.is_switched() {
            return (types.fields.read)(self.field, resolved) == Some(ParameterValue::Switch(true));
        }
        *self.host != ComponentKind::Window
            || window_value(WINDOW_KIND, resolved) != Some(ParameterValue::Text("empty".into()))
    }

    /// What the record `json` has at its field, whatever it is: also the `null` of a sill
    /// switched off over the type.
    pub(crate) fn written<'j>(&self, json: &'j Value) -> Option<&'j Value> {
        json.get("parameters")?.get(self.field)
    }

    /// Its values in the opening `json` (see [`own_values`]); `None` without an object of them.
    pub(crate) fn values<'j>(&self, json: &'j Value) -> Option<&'j Map<String, Value>> {
        self.written(json)?.as_object()
    }

    /// Gives its `part` `json` the values `values` instead of those it has.
    pub(crate) fn replace_values(&self, json: &mut Value, values: Map<String, Value>) {
        json["parameters"][self.field] = Value::Object(values);
    }

    /// The same for editing, an empty object where the opening has none; `None` without `parameters` and
    /// for a detail that is no object.
    pub(in crate::component) fn values_or_new<'j>(
        &self,
        json: &'j mut Value,
    ) -> Option<&'j mut Map<String, Value>> {
        json.get_mut("parameters")?
            .as_object_mut()?
            .entry(self.field)
            .or_insert_with(|| Value::Object(Map::new()))
            .as_object_mut()
    }
}

/// The detail the `part` `json` names in `parameters.part`; `None` for a name of none.
pub(crate) fn detail_of_part(json: &Value) -> Option<&'static OpeningDetail> {
    detail_named(string_field(json.get("parameters")?, PART)?)
}

/// The detail with the name `name`, e.g. `sill-interior`.
pub(crate) fn detail_named(name: &str) -> Option<&'static OpeningDetail> {
    DETAILS.iter().find(|detail| detail.name == name)
}

/// The detail of the `part` `json` and the opening of `snapshot` it was promoted from; `None`
/// where it names no detail, no 3D Object as its host or one of another kind than has the
/// detail, all Validation Errors.
pub(crate) fn promoted_from<'s>(
    snapshot: &'s ProjectSnapshot,
    json: &Value,
) -> Option<(&'static OpeningDetail, &'s Object3d)> {
    let detail = detail_of_part(json)?;
    let host = snapshot.first_object(object_host_reference(json)?)?;
    (host.kind() == detail.host).then_some((detail, host))
}

/// The change would take the promoted detail `detail`, the `part` `part`, off the opening
/// `id` (ADR 0022).
pub(crate) fn promoted_detail_stays(
    id: &str,
    detail: &OpeningDetail,
    part: &str,
) -> ProjectKernelError {
    ProjectKernelError::Refused {
        message: format!(
            "{} von {id} hat als {part} eine eigene Datei und lässt sich nicht wegnehmen; nimm zuerst das Detail zurück („Detail zurücknehmen“)",
            detail.label()
        ),
    }
}

/// A type is one of a whole window or door (#644): for the promoted detail `entity_id` of
/// `snapshot`, assigning one and „Als Typ speichern“ are refused, naming its host. Anything else
/// passes.
pub(crate) fn refuse_type_of_part(
    snapshot: &ProjectSnapshot,
    entity_id: &str,
) -> Result<(), ProjectKernelError> {
    let Some((detail, host)) = promoted_part(snapshot, entity_id) else {
        return Ok(());
    };
    Err(ProjectKernelError::Refused {
        message: format!(
            "{entity_id} ist ein gefördertes Detail ({}) und hat keinen eigenen Typ; wähle {}, dessen Typ auch für das Detail gilt",
            detail.label(),
            host.id()
        ),
    })
}

/// The opening whose value `key` a command on a value of a type means by the ID `entity_id`
/// (#644): for a promoted detail its host, if the value is one of the detail, else
/// [`ProjectKernelError::InvalidChange`]; any other ID itself.
pub(crate) fn opening_of_value<'s>(
    snapshot: &'s ProjectSnapshot,
    entity_id: &'s str,
    key: &str,
) -> Result<&'s str, ProjectKernelError> {
    match promoted_part(snapshot, entity_id) {
        None => Ok(entity_id),
        Some((detail, host)) if detail.has(key) => Ok(host.id()),
        Some((detail, _)) => Err(ProjectKernelError::invalid_change(format!(
            "{key} is no value of the detail {}",
            detail.name()
        ))),
    }
}

/// The same as [`promoted_from`] by the ID of the `part`; `None` for another 3D Object, too.
fn promoted_part<'s>(
    snapshot: &'s ProjectSnapshot,
    entity_id: &str,
) -> Option<(&'static OpeningDetail, &'s Object3d)> {
    let object = snapshot
        .first_object(entity_id)
        .filter(|object| object.kind() == &ComponentKind::Part)?;
    promoted_from(snapshot, record_of(snapshot, object)?)
}

/// The promoted details of the opening `host_id` of `snapshot`, each with its `part`, in the
/// order of the snapshot. Of two `part` of one detail, a Validation Error, only the first.
pub(crate) fn parts_of<'s>(
    snapshot: &'s ProjectSnapshot,
    host_id: &str,
) -> Vec<(&'static OpeningDetail, &'s Object3d)> {
    let mut parts = Vec::<(&OpeningDetail, &Object3d)>::new();
    for object in snapshot.objects_hosted_by([host_id]) {
        if object.kind() == &ComponentKind::Part
            && let Some(json) = record_of(snapshot, object)
            && let Some((detail, _)) = promoted_from(snapshot, json)
            && !parts.iter().any(|(known, _)| *known == detail)
        {
            parts.push((detail, object));
        }
    }
    parts
}

/// The promoted details of `snapshot` by the ID of the opening each sits in, with the ID of its
/// `part`, as [`parts_of`] has them. An opening without one is missing.
pub fn promoted_details(
    snapshot: &ProjectSnapshot,
) -> BTreeMap<&str, Vec<(&'static OpeningDetail, &str)>> {
    let hosts: BTreeSet<&str> = snapshot
        .objects()
        .iter()
        .filter(|object| object.kind() == &ComponentKind::Part)
        .filter_map(|part| object_host_reference(record_of(snapshot, part)?))
        .collect();
    hosts
        .into_iter()
        .map(|host| {
            let parts = parts_of(snapshot, host)
                .into_iter()
                .map(|(detail, part)| (detail, part.id()));
            (host, parts.collect::<Vec<_>>())
        })
        .filter(|(_, parts)| !parts.is_empty())
        .collect()
}

fn record_of<'s>(snapshot: &'s ProjectSnapshot, object: &Object3d) -> Option<&'s Value> {
    snapshot.record(object.record_path())?.json()
}

/// The record of the new `part` `id` of the detail `detail` of the opening `host_id`, with
/// `parameters` as [`split_off`] gives them.
pub(crate) fn part_with(
    id: &str,
    host_id: &str,
    detail: &OpeningDetail,
    parameters: Value,
) -> Value {
    json!({
        "id": id,
        "recordSchemaVersion": RECORD_SCHEMA_VERSION,
        "type": ComponentKind::Part.record_text(),
        "role": ComponentRole::Subblock.record_text(),
        "name": detail.label(),
        "references": { "hostRef": host_id },
        "parameters": parameters,
    })
}

/// The same with the object `values` as its values and without a [`HOST_POSITION`].
pub(crate) fn part_record(id: &str, host_id: &str, detail: &OpeningDetail, values: Value) -> Value {
    let mut parameters = Map::new();
    parameters.insert(PART.to_string(), Value::from(detail.name));
    parameters.insert(detail.field.to_string(), values);
    part_with(id, host_id, detail, Value::Object(parameters))
}

/// Takes the [`HOST_POSITION`] out of the `part` `json`.
pub(crate) fn take_position(json: &mut Value) -> Option<u64> {
    json.get_mut("parameters")?
        .as_object_mut()?
        .shift_remove(HOST_POSITION)?
        .as_u64()
}

/// The `part` `json` with `position` as its [`HOST_POSITION`], or without one.
pub(crate) fn with_position(json: &Value, position: Option<u64>) -> Value {
    let mut json = json.clone();
    take_position(&mut json);
    if let Some(position) = position
        && let Some(parameters) = json.get_mut("parameters").and_then(Value::as_object_mut)
    {
        let place = parameters.keys().position(|key| key == PART);
        parameters.shift_insert(
            place.map_or(0, |place| place + 1),
            HOST_POSITION.to_string(),
            Value::from(position),
        );
    }
    json
}

/// Takes what the opening `json` has at the field of `detail` out of it; whether there was
/// anything.
pub(crate) fn take_out(json: &mut Value, detail: &OpeningDetail) -> bool {
    json.get_mut("parameters")
        .and_then(Value::as_object_mut)
        .and_then(|parameters| parameters.shift_remove(detail.field))
        .is_some()
}

/// Where the field of `detail` stands among the parameters of the opening `host`, those of its
/// promoted details, the `parts`, among them.
pub(crate) fn place_of(
    host: &Value,
    parts: &[(&'static OpeningDetail, &Value)],
    detail: &OpeningDetail,
) -> Option<u64> {
    let place = position_of(&assembled(host, parts), detail)?;
    u64::try_from(place).ok()
}

/// The opening `host`, whose other promoted details are the `parts`, with `value` at the field
/// of `detail`, at `position` among all its parameters or at the end.
pub(crate) fn put_back(
    host: &Value,
    parts: &[(&'static OpeningDetail, &Value)],
    detail: &OpeningDetail,
    position: Option<u64>,
    value: Value,
) -> Value {
    let mut full = assembled(host, parts);
    if let Some(record) = full.as_object_mut()
        && let Some(parameters) = record
            .entry("parameters")
            .or_insert_with(|| Value::Object(Map::new()))
            .as_object_mut()
    {
        parameters.shift_remove(detail.field);
        let place = position
            .and_then(|position| usize::try_from(position).ok())
            .map_or(parameters.len(), |position| position.min(parameters.len()));
        parameters.shift_insert(place, detail.field.to_string(), value);
        for (other, _) in parts {
            parameters.shift_remove(other.field);
        }
    }
    full
}

/// The opening `host` with the values of the `parts` of its details at their paths: each at its
/// [`HOST_POSITION`], one without at the end.
fn assembled(host: &Value, parts: &[(&'static OpeningDetail, &Value)]) -> Value {
    let mut full = host.clone();
    let Some(record) = full.as_object_mut() else {
        return full;
    };
    let parameters = record
        .entry("parameters")
        .or_insert_with(|| Value::Object(Map::new()));
    let Some(parameters) = parameters.as_object_mut() else {
        return full;
    };
    let mut placed = parts
        .iter()
        .map(|(detail, part)| {
            parameters.shift_remove(detail.field);
            let position = part
                .get("parameters")
                .and_then(|parameters| parameters.get(HOST_POSITION))
                .and_then(Value::as_u64)
                .map_or(usize::MAX, |position| {
                    usize::try_from(position).unwrap_or(usize::MAX)
                });
            (position, detail, detail.values(part))
        })
        .collect::<Vec<_>>();
    placed.sort_by_key(|(position, _, _)| *position);
    for (position, detail, values) in placed {
        parameters.shift_insert(
            position.min(parameters.len()),
            detail.field.to_string(),
            Value::Object(values.cloned().unwrap_or_default()),
        );
    }
    full
}

/// The opening `json`, a record of `snapshot`, with the values of all its details at their paths
/// below `parameters`, without those of its type: the record itself, with the values of a
/// promoted detail out of its `part`, always an object, so that a promoted sill is on.
///
/// Only for a record as `snapshot` has it: one under edit has its values from [`edit_values`].
pub(crate) fn own_values<'j>(snapshot: &ProjectSnapshot, json: &'j Value) -> Cow<'j, Value> {
    let parts = string_field(json, "id")
        .filter(|_| ComponentKind::of_record(json).is_opening())
        .map(|id| parts_of(snapshot, id))
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(detail, part)| Some((detail, record_of(snapshot, part)?)))
        .collect::<Vec<_>>();
    if parts.is_empty() {
        return Cow::Borrowed(json);
    }
    Cow::Owned(assembled(json, &parts))
}

/// Edits the opening `entity_id` in `edits`: `edit` gets it as [`own_values`] gives it, as
/// edited so far, and what it leaves there is written where each value is stored: those of a
/// promoted detail into its `part`, which keeps an empty object without any, the rest into the
/// record of the opening. The [`HOST_POSITION`] of a `part` with values follows where they stand
/// now. Of an opening with a `part` only the records that change are edited.
/// `None` if there is no such 3D Object or its record is no JSON.
pub(crate) fn edit_values<R>(
    edits: &mut RecordEdits<'_>,
    entity_id: &str,
    edit: impl FnOnce(&mut Value) -> R,
) -> Option<R> {
    let snapshot = edits.snapshot();
    let parts = parts_of(snapshot, entity_id)
        .into_iter()
        .filter_map(|(detail, part)| Some((detail, part.id(), edits.object(part.id())?.clone())))
        .collect::<Vec<_>>();
    if parts.is_empty() {
        return edits.object_mut(entity_id).map(edit);
    }
    let host = edits.object(entity_id)?.clone();
    let of_details = parts
        .iter()
        .map(|(detail, _, part)| (*detail, part))
        .collect::<Vec<_>>();
    let mut full = assembled(&host, &of_details);
    let result = edit(&mut full);
    let positions = parts
        .iter()
        .map(|(detail, ..)| position_of(&full, detail))
        .collect::<Vec<_>>();
    for ((detail, id, before), position) in parts.into_iter().zip(positions) {
        let values = full
            .get_mut("parameters")
            .and_then(Value::as_object_mut)
            .and_then(|parameters| parameters.shift_remove(detail.field));
        let mut part = before.clone();
        if let Some(parameters) = part.get_mut("parameters").and_then(Value::as_object_mut) {
            let values = values.filter(Value::is_object).unwrap_or_else(|| {
                parameters.shift_remove(HOST_POSITION);
                Value::Object(Map::new())
            });
            parameters.insert(detail.field.to_string(), values);
            if let (Some(stored), Some(position)) = (parameters.get_mut(HOST_POSITION), position) {
                *stored = Value::from(position);
            }
        }
        if part != before {
            *edits.object_mut(id)? = part;
        }
    }
    if full != host {
        *edits.object_mut(entity_id)? = full;
    }
    Some(result)
}

/// Where the values of `detail` stand among the parameters of the opening `json`.
fn position_of(json: &Value, detail: &OpeningDetail) -> Option<usize> {
    json.get("parameters")?
        .as_object()?
        .keys()
        .position(|key| key == detail.field)
}

/// The opening `json` of `snapshot` once `detail` is promoted, and the `parameters` of the new
/// `part`: the own values of the detail go over, and nothing changes in an opening without any.
/// `None` where they are no object.
pub(crate) fn split_off(
    snapshot: &ProjectSnapshot,
    json: &Value,
    detail: &OpeningDetail,
) -> Option<(Value, Value)> {
    let mut host = json.clone();
    let mut parameters = Map::new();
    parameters.insert(PART.to_string(), Value::from(detail.name));
    let values = host
        .get_mut("parameters")
        .and_then(Value::as_object_mut)
        .and_then(|parameters| parameters.shift_remove(detail.field));
    let values = match values {
        Some(Value::Object(values)) => {
            // Among all its parameters, so also those of the details promoted before.
            let position = position_of(&own_values(snapshot, json), detail)?;
            parameters.insert(HOST_POSITION.to_string(), Value::from(position));
            values
        }
        Some(_) => return None,
        None => Map::new(),
    };
    parameters.insert(detail.field.to_string(), Value::Object(values));
    Some((host, Value::Object(parameters)))
}

/// The opening `json` of `snapshot` once those of its `part` among `part_ids` are taken back:
/// with their values where they stood before they were promoted. A `part` without any, promoted
/// from an opening without any, leaves nothing, but for a sill the opening would then no longer
/// have, which stays on. A detail another `part` still holds keeps the values of that one.
pub(crate) fn taken_back(
    snapshot: &ProjectSnapshot,
    json: &Value,
    part_ids: &BTreeSet<&str>,
) -> Value {
    let Some(host_id) = string_field(json, "id") else {
        return json.clone();
    };
    let held_on: Vec<_> = snapshot
        .objects_hosted_by([host_id])
        .filter(|object| object.kind() == &ComponentKind::Part && !part_ids.contains(object.id()))
        .filter_map(|object| detail_of_part(record_of(snapshot, object)?))
        .collect();
    let (taken, kept): (Vec<_>, Vec<_>) = parts_of(snapshot, host_id)
        .into_iter()
        .partition(|(detail, part)| part_ids.contains(part.id()) && !held_on.contains(detail));
    if taken.is_empty() {
        return json.clone();
    }
    let mut full = own_values(snapshot, json).into_owned();
    if let Some(parameters) = full.get_mut("parameters").and_then(Value::as_object_mut) {
        for (detail, _) in kept {
            parameters.shift_remove(detail.field);
        }
    }
    for (detail, part) in taken {
        let nothing_to_leave = record_of(snapshot, part).is_some_and(|record| {
            detail.values(record).is_none_or(Map::is_empty)
                && record["parameters"].get(HOST_POSITION).is_none()
        });
        if !nothing_to_leave {
            continue;
        }
        let mut without = full.clone();
        if let Some(parameters) = without.get_mut("parameters").and_then(Value::as_object_mut) {
            parameters.shift_remove(detail.field);
        }
        if detail.is_in(&with_type(snapshot, &without)) {
            full = without;
        }
    }
    full
}

/// The first promoted detail of the opening `entity_id` of `snapshot` that `resolved`, the
/// opening after a change with the values of its type, no longer has, with the ID of its `part`:
/// a sill switched off, the frame of a window become empty.
pub(crate) fn lost_part(
    snapshot: &ProjectSnapshot,
    entity_id: &str,
    resolved: &Value,
) -> Option<(&'static OpeningDetail, String)> {
    parts_of(snapshot, entity_id)
        .into_iter()
        .find(|(detail, _)| !detail.is_in(resolved))
        .map(|(detail, part)| (detail, part.id().to_string()))
}

/// The Building Materials the details in the record `json` of an opening name, those of its
/// type not among them, each with its key, e.g. `frame.materialRef`, in the order of the
/// fields, and those a `part` names for its detail; none for a record of another kind. It asks
/// the record, not the opening: what stands in another file is a reference of that file.
pub(crate) fn material_references(json: &Value) -> Vec<(&'static str, &str)> {
    if ComponentKind::of_record(json) == ComponentKind::Part {
        let Some(detail) = detail_of_part(json) else {
            return Vec::new();
        };
        let mut materials = material_references_below(detail.types(), json, "parameters");
        materials.retain(|(key, _)| detail.has(key));
        return materials;
    }
    types_of_record(json).map_or_else(Vec::new, |types| {
        material_references_below(types, json, "parameters")
    })
}

/// The same for the values of the type `entry` of `types`.
pub(crate) fn type_material_references<'j>(
    types: &ComponentTypes,
    entry: &'j Value,
) -> Vec<(&'static str, &'j str)> {
    material_references_below(types, entry, "values")
}

fn material_references_below<'j>(
    types: &ComponentTypes,
    json: &'j Value,
    values: &str,
) -> Vec<(&'static str, &'j str)> {
    let material = ParameterKind::CadAttribute(CadAttributeKind::BuildingMaterial);
    types
        .schema()
        .fields()
        .iter()
        .filter(|field| field.definition.kind == material)
        .filter_map(|field| {
            let (key, parents) = field.path.get(1..)?.split_last()?;
            let parent = parents
                .iter()
                .try_fold(json.get(values)?, |json, key| json.get(key))?;
            let id = string_field(parent, key).filter(|id| !id.is_empty())?;
            Some((field.definition.key.as_str(), id))
        })
        .collect()
}
