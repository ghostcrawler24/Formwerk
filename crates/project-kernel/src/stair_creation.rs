//! „Treppe anlegen“ (#604): a new stair along its Walking Line from its Base Storey up to its
//! Top Storey. How the Walking Line was drawn is not stored, only its points from the Antritt to
//! the Austritt.

use serde_json::json;

use crate::cad_attributes::wall_layer;
use crate::component::renovation::{self, RENOVATION_STATUS};
use crate::component::stair::stair_fields;
use crate::component_kind::{ComponentKind, ComponentRole};
use crate::id_counters::IdAssignment;
use crate::object_parameters::{ParameterSetting, ParameterValue, check_condition, check_setting};
use crate::representation::block_record_path;
use crate::storey_move::{BASE_STOREY, TOP_STOREY};
use crate::validation::RECORD_SCHEMA_VERSION;
use crate::writing::format_project_record;
use crate::{ChangedRecord, ProjectKernelError, ProjectSnapshot};

/// Input of „Treppe anlegen“, in metres.
#[derive(Debug, Clone, PartialEq)]
pub struct NewStair {
    /// ID of the Storey the stair stands on; it wins over a `baseStorey` of the parameters.
    pub base_storey: String,
    /// ID of the Storey the stair leads to, higher than its Base Storey; it wins over a
    /// `topStorey` of the parameters.
    pub top_storey: String,
    /// The points `[x, y]` of the Walking Line in plan, from the Antritt at the bottom to the
    /// Austritt at the top.
    pub walking_line: Vec<[f64; 2]>,
    /// The settings of the stair, by the keys of its parameter list (see
    /// [`crate::parameter_list`]), written over the standard values of a new stair, e.g. `width`
    /// and `construction`. Without `layerRef` the stair goes on the Layer „Wand“, else on the
    /// first. An unknown key, a computed value, a value of the wrong kind and a parameter whose
    /// condition does not hold are an invalid change; a value the project may not have is
    /// blocked.
    pub parameters: Vec<ParameterSetting>,
}

/// „Treppe anlegen“: the ID of the new stair, its record and `id-counters.json` with the counter
/// of the ID. The stair starts with the standard values of its fields with `stair.parameters` and
/// its Storeys in their place, also with those of the parts it does not have (e.g. the stringer
/// of a solid stair), so that such a part has its Building Material once it is switched on. A
/// Walking Line on which no stair can be built and Storeys the project lacks or in the wrong
/// order are Validation Errors that block it.
pub(crate) fn create_stair(
    snapshot: &ProjectSnapshot,
    stair: &NewStair,
) -> Result<(Vec<String>, Vec<ChangedRecord>), ProjectKernelError> {
    let schema = stair_fields();
    // The Renovation Status (#319) is no field of the stair but of every kind.
    let (status, parameters): (Vec<_>, Vec<_>) = stair
        .parameters
        .iter()
        .cloned()
        .partition(|setting| setting.key == RENOVATION_STATUS);
    for setting in &parameters {
        schema.check(setting)?;
    }
    let mut ids = IdAssignment::new(snapshot);
    let id = ids.next_id("stair");
    let mut json = json!({
        "id": id,
        "recordSchemaVersion": RECORD_SCHEMA_VERSION,
        "type": "stair",
        "role": ComponentRole::Block.record_text(),
        "name": ComponentKind::Stair.display_name(),
    });
    if let Some(layer) = wall_layer(snapshot) {
        json["layerRef"] = json!(layer);
    }
    json["references"] = json!({});
    json["placement"] = json!({
        "coordinateFrame": "project",
        "walkingLine": stair.walking_line,
    });
    json["parameters"] = json!({});
    let storeys = [
        (BASE_STOREY, &stair.base_storey),
        (TOP_STOREY, &stair.top_storey),
    ]
    .map(|(key, storey)| ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Text(storey.clone())),
    });
    let mut settings = schema.initial_values(snapshot);
    for setting in parameters.iter().chain(&storeys) {
        match settings.iter_mut().find(|other| other.key == setting.key) {
            Some(other) => *other = setting.clone(),
            None => settings.push(setting.clone()),
        }
    }
    for setting in schema.in_field_order(&settings) {
        // A computed value has no place in the record.
        if schema
            .definition(&setting.key)
            .is_some_and(|definition| !definition.read_only)
        {
            schema.write(&mut json, setting);
        }
    }
    let list = schema.parameter_list();
    let values: Vec<ParameterSetting> = list
        .iter()
        .map(|definition| ParameterSetting {
            key: definition.key.clone(),
            value: schema.read(&json, &definition.key),
        })
        .collect();
    for setting in parameters.iter().filter(|setting| setting.value.is_some()) {
        check_condition(&list, &values, &id, &setting.key)?;
    }
    if let Some(setting) = status.last() {
        check_setting(&[renovation::definition()], setting, "a stair")?;
        if let Some(ParameterValue::Text(text)) = &setting.value {
            renovation::put(
                &mut json,
                (text != renovation::NEW).then_some(text.as_str()),
            );
        }
    }
    let mut records = vec![ChangedRecord::new(
        snapshot,
        block_record_path(&id),
        Some(format_project_record(&json)),
    )];
    records.extend(ids.changed_record());
    Ok((vec![id], records))
}
