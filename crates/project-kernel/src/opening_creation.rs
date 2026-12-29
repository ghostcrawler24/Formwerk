//! Anlegen einer Öffnung, gemeinsam für „Fenster anlegen“ (`window_creation.rs`, #331) und
//! „Tür anlegen“ (`door_creation.rs`, #335): a new window or door in a wall, a Subblock in its
//! folder (`objects/<wall-id>/<id>.json`) in the coordinate frame of its host. The UI sends
//! the anchor point it placed (linke Kante, Mitte, rechte Kante); only the centre is stored,
//! `parameters.opening.centerDistanceAlongHost`. The anchor itself is not stored.

use serde_json::{Value, json};

use crate::cad_attributes::wall_layer;
use crate::component::opening::types::{TYPE_REF, assign};
use crate::component::renovation::{self, RENOVATION_STATUS};
use crate::component_kind::ComponentKind;
use crate::id_counters::IdAssignment;
use crate::numerical_interpretation::round_coordinate;
use crate::object_parameters::{ParameterSetting, ParameterValue, check_setting};
use crate::parameter_schema::ParameterSchema;
use crate::representation::block_folder_path;
use crate::validation::RECORD_SCHEMA_VERSION;
use crate::writing::format_project_record;
use crate::{ChangedRecord, ProjectKernelError, ProjectSnapshot};

/// Which point of a window or door its distance along the wall gives: its edge nearer the
/// start of the axis (links), its centre or its edge nearer the end (rechts).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpeningAnchor {
    Left,
    Center,
    Right,
}

/// A new window or door, as „Fenster anlegen“ and „Tür anlegen“ give it, in metres.
pub(crate) struct NewOpening<'a> {
    /// `Window` or `Door`: the type of the record and the prefix of its ID.
    pub(crate) kind: ComponentKind,
    /// The fields of the kind.
    pub(crate) schema: &'static ParameterSchema,
    /// Writes a setting into the record of the kind (`window::fields::write`,
    /// `door::fields::write`).
    pub(crate) write: fn(&mut Value, &ParameterSetting),
    /// ID of the wall that hosts the opening.
    pub(crate) host_ref: &'a str,
    /// Distance of the anchor point along the axis of the wall from its start, on an arc
    /// along the arc.
    pub(crate) distance: f64,
    /// Which point of the opening `distance` gives.
    pub(crate) anchor: OpeningAnchor,
    /// The parameters of its Main Node, by the keys of its parameter list.
    pub(crate) parameters: &'a [ParameterSetting],
    /// The sides from the tool (exterior side; hinge and swing side), which win over those of
    /// the parameters.
    pub(crate) sides: Vec<ParameterSetting>,
}

/// The side `key` of a new opening, `left` or `right`, as a setting.
pub(crate) fn side_setting(key: &str, side: &str) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Text(side.to_string())),
    }
}

/// „Fenster anlegen“ and „Tür anlegen“: the ID of the new opening, its record in the folder of
/// its wall and `id-counters.json` with the counter of the ID. The opening starts with the
/// standard values of its fields with `opening.parameters` and its sides in their place,
/// written in the order of the fields, so that a field applying only with another (#336) and
/// the tables of a division (#341) follow the field they depend on; with a type among them it
/// takes its values from the type (#344). Its centre lies half its width after a left anchor
/// point, at a centre one or half its width before a right one, rounded to 1e-9 m. The
/// Renovation Status (#319) is no field of the kind but of every kind. A host that is no wall
/// of the project, an unknown key and a value of the wrong kind are invalid changes; an
/// opening that overlaps another one of the wall or does not touch it is a Validation Error
/// that blocks it; one that reaches beyond it is allowed (ADR 0018).
pub(crate) fn create_opening(
    snapshot: &ProjectSnapshot,
    opening: NewOpening<'_>,
) -> Result<(Vec<String>, Vec<ChangedRecord>), ProjectKernelError> {
    let kind = opening.kind.record_text();
    let host = opening.host_ref;
    if snapshot
        .first_object(host)
        .is_none_or(|object| object.kind() != &ComponentKind::Wall)
    {
        return Err(ProjectKernelError::invalid_change(format!(
            "{kind} host {host} is no wall of the project"
        )));
    }
    let schema = opening.schema;
    let (status, parameters): (Vec<_>, Vec<_>) = opening
        .parameters
        .iter()
        .cloned()
        .partition(|setting| setting.key == RENOVATION_STATUS);
    for setting in &parameters {
        schema.check(setting)?;
    }
    let mut ids = IdAssignment::new(snapshot);
    let id = ids.next_id(kind);
    let mut json = json!({
        "id": id,
        "recordSchemaVersion": RECORD_SCHEMA_VERSION,
        "type": kind,
        "role": "subblock",
        "name": opening.kind.display_name(),
    });
    if let Some(layer) = wall_layer(snapshot) {
        json["layerRef"] = json!(layer);
    }
    json["references"] = json!({ "hostRef": host });
    json["placement"] = json!({ "coordinateFrame": "host" });
    // The centre first, where it stands in every opening record.
    json["parameters"] = json!({ "opening": { "centerDistanceAlongHost": 0.0 } });
    let mut settings = schema.initial_values(snapshot);
    for setting in parameters.iter().chain(&opening.sides) {
        match settings.iter_mut().find(|other| other.key == setting.key) {
            Some(other) => *other = setting.clone(),
            None => settings.push(setting.clone()),
        }
    }
    for setting in schema.in_field_order(&settings) {
        (opening.write)(&mut json, setting);
    }
    // With a type of the presets the opening takes its values from it (#344), whatever the
    // presets hold besides.
    if let Some(setting) = parameters.iter().rfind(|setting| setting.key == TYPE_REF) {
        assign(snapshot, &opening.kind, &mut json, setting.value.as_ref());
    }
    let width = json
        .pointer("/parameters/opening/width")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    let center = match opening.anchor {
        OpeningAnchor::Left => opening.distance + width / 2.0,
        OpeningAnchor::Center => opening.distance,
        OpeningAnchor::Right => opening.distance - width / 2.0,
    };
    json["parameters"]["opening"]["centerDistanceAlongHost"] = json!(round_coordinate(center));
    if let Some(setting) = status.last() {
        check_setting(&[renovation::definition()], setting, &format!("a {kind}"))?;
        if let Some(ParameterValue::Text(text)) = &setting.value {
            renovation::put(
                &mut json,
                (text != renovation::NEW).then_some(text.as_str()),
            );
        }
    }
    let mut records = vec![ChangedRecord::new(
        snapshot,
        block_folder_path(host, &format!("{id}.json")),
        Some(format_project_record(&json)),
    )];
    records.extend(ids.changed_record());
    Ok((vec![id], records))
}
