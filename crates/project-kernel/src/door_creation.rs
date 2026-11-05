//! „Tür anlegen“ (#335): a new door in a wall, a Subblock in its folder
//! (`objects/<wall-id>/<door-id>.json`) in the coordinate frame of its host, like „Fenster
//! anlegen“ (`window_creation.rs`). The UI sends the anchor point it placed and the quadrant of
//! the second click as hinge side and swing side; only the centre and the two sides are
//! stored.

use serde_json::{Value, json};

use crate::cad_attributes::wall_layer;
use crate::component::door::fields::{self, HINGE_SIDE, SWING_SIDE, door_fields};
use crate::component::opening::typed::WallSide;
use crate::component::opening::types::{TYPE_REF, assign};
use crate::component::renovation::{self, RENOVATION_STATUS};
use crate::component_kind::ComponentKind;
use crate::id_counters::IdAssignment;
use crate::numerical_interpretation::round_coordinate;
use crate::object_parameters::{ParameterSetting, ParameterValue, check_setting};
use crate::representation::block_folder_path;
use crate::validation::RECORD_SCHEMA_VERSION;
use crate::window_creation::OpeningAnchor;
use crate::writing::format_project_record;
use crate::{ChangedRecord, ProjectKernelError, ProjectSnapshot};

/// Input of „Tür anlegen“, in metres.
#[derive(Debug, Clone, PartialEq)]
pub struct NewDoor {
    /// ID of the wall that hosts the door.
    pub host_ref: String,
    /// Distance of the anchor point along the axis of the wall from its start, on an arc
    /// along the arc.
    pub distance: f64,
    /// Which point of the door `distance` gives.
    pub anchor: OpeningAnchor,
    /// The hinge side (`parameters.hingeSide`): `left` for the hinge at the edge nearer the
    /// start of the axis, `right` for the one nearer its end; with `swing_side` the quadrant
    /// of the second click of the tool, it wins over a `hingeSide` of the parameters.
    pub hinge_side: WallSide,
    /// The side of the wall the leaf opens to (`parameters.swingSide`); it wins over a
    /// `swingSide` of the parameters.
    pub swing_side: WallSide,
    /// The parameters of the door's Main Node, by the keys of its parameter list (see
    /// [`crate::parameter_list`]), written in this order over the standard values of a new
    /// door, e.g. `width`, `height` and `leaf.thickness`. Without `layerRef` the door goes on
    /// the Layer „Wand“, else on the first. An unknown key, a computed value or a value of the
    /// wrong kind is an invalid change.
    pub parameters: Vec<ParameterSetting>,
}

/// „Tür anlegen“: the ID of the new door, its record in the folder of its wall and
/// `id-counters.json` with the counter of the ID. The door starts with the standard values of
/// its fields, then `door.parameters`, its hinge side and its swing side; its centre lies half
/// its width after a left anchor point, at a centre one or half its width before a right one,
/// rounded to 1e-9 m. A host that is no wall of the project is an invalid change; a door that
/// overlaps another opening of the wall is a Validation Error that blocks it, one that reaches
/// beyond the wall only a warning (ADR 0014).
pub(crate) fn create_door(
    snapshot: &ProjectSnapshot,
    door: &NewDoor,
) -> Result<(Vec<String>, Vec<ChangedRecord>), ProjectKernelError> {
    let host = &door.host_ref;
    if snapshot
        .first_object(host)
        .is_none_or(|object| object.kind() != &ComponentKind::Wall)
    {
        return Err(ProjectKernelError::invalid_change(format!(
            "door host {host} is no wall of the project"
        )));
    }
    let schema = door_fields();
    let (status, parameters): (Vec<_>, Vec<_>) = door
        .parameters
        .iter()
        .cloned()
        .partition(|setting| setting.key == RENOVATION_STATUS);
    for setting in &parameters {
        schema.check(setting)?;
    }
    let mut ids = IdAssignment::new(snapshot);
    let id = ids.next_id("door");
    let mut json = json!({
        "id": id,
        "recordSchemaVersion": RECORD_SCHEMA_VERSION,
        "type": "door",
        "role": "subblock",
        "name": ComponentKind::Door.display_name(),
    });
    if let Some(layer) = wall_layer(snapshot) {
        json["layerRef"] = json!(layer);
    }
    json["references"] = json!({ "hostRef": host });
    json["placement"] = json!({ "coordinateFrame": "host" });
    // The centre first, where it stands in every opening record.
    json["parameters"] = json!({ "opening": { "centerDistanceAlongHost": 0.0 } });
    let side = |key: &str, side: WallSide| ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Text(side.value().to_string())),
    };
    let sides = [
        side(HINGE_SIDE, door.hinge_side),
        side(SWING_SIDE, door.swing_side),
    ];
    // The standard values with those of the door in their place, written in the order of the
    // fields: a field applying only with another (#336) after it, and only if it applies.
    let mut settings = schema.initial_values(snapshot);
    for setting in parameters.iter().chain(&sides) {
        match settings.iter_mut().find(|other| other.key == setting.key) {
            Some(other) => *other = setting.clone(),
            None => settings.push(setting.clone()),
        }
    }
    for setting in fields::in_field_order(&settings) {
        fields::write(&mut json, setting);
    }
    // With a type of the presets the door takes its values from it (#344).
    if let Some(setting) = parameters.iter().rfind(|setting| setting.key == TYPE_REF) {
        assign(
            snapshot,
            &ComponentKind::Door,
            &mut json,
            setting.value.as_ref(),
        );
    }
    let width = json
        .pointer("/parameters/opening/width")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    let center = match door.anchor {
        OpeningAnchor::Left => door.distance + width / 2.0,
        OpeningAnchor::Center => door.distance,
        OpeningAnchor::Right => door.distance - width / 2.0,
    };
    json["parameters"]["opening"]["centerDistanceAlongHost"] = json!(round_coordinate(center));
    // The Renovation Status (#319) is no field of the door module but of every kind.
    if let Some(setting) = status.last() {
        check_setting(&[renovation::definition()], setting, "a door")?;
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
