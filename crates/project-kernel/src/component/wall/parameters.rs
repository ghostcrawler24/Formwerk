//! „Einstellungen ändern“ and „Wand anlegen“ of walls: the settings written into their
//! records through the fields of the wall (`fields.rs`), the reference line moved with the
//! axis (moved from `object_parameters.rs` in #261; the fields a table in #263).

use serde_json::{Map, Value};

use super::super::contour::{CUT_CONTOUR_LINE_TYPE_REF, CUT_CONTOUR_PEN};
use super::Wall;
use super::fields::{
    BASE_OFFSET, STRUCTURE, TOP_OFFSET, standard_values, value_of, wall_fields, write,
};
use crate::connection::RecordEdits;
use crate::derivation::{ReferenceSide, WallLayer, wall_layers};
use crate::numerical_interpretation::{reference_side, resolved_wall_height, wall_top_storey};
use crate::object_parameters::{
    ParameterKind, ParameterSetting, ParameterValue, check_condition, component, json_value,
    values_of,
};
use crate::reference_side_switch::move_reference_lines;
use crate::storey_move::{TOP_STOREY, check_top_storey, new_base_storey, put_on_storey};
use crate::{ChangedRecord, ProjectKernelError, ProjectSnapshot};

/// The keys that together give where the reference line lies.
const REFERENCE_LINE: [&str; 3] = ["referenceSide", "referenceLayerBoundary", "referenceOffset"];

/// „Einstellungen ändern“ of the walls `entity_ids`, whose settings fit the list: their
/// records with the parameters of `settings` set and every other field as it was. A new
/// Reference Side, layer boundary or free offset keeps the body where it is, its axis moves
/// across to the new reference line, as with „Bezugsseite umschalten“, and its L corners and
/// T joints follow the new reference line (see `reference_side_switch.rs`); the boundary or
/// offset of another Reference Side is removed. `layer` without a boundary and `free`
/// without an offset are an invalid change; a boundary or offset outside the wall is
/// written with the axis where it was, and validation blocks it. A thickness, or
/// `structure` `thickness`, removes the Assembly; an Assembly, or `structure` `assembly`,
/// removes thickness and Building Material.
pub(super) fn write_settings(
    snapshot: &ProjectSnapshot,
    entity_ids: &[String],
    settings: &[ParameterSetting],
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    let mut edits = RecordEdits::new(snapshot);
    if settings
        .iter()
        .any(|setting| REFERENCE_LINE.contains(&setting.key.as_str()))
    {
        move_reference_lines(snapshot, &mut edits, entity_ids, |wall| {
            let (_, _, json) = component(snapshot, wall.entity_id())?;
            reference_line_after(snapshot, json, settings)
        })?;
    }
    if let Some(storey) = new_base_storey(settings) {
        put_on_storey(snapshot, &mut edits, entity_ids, storey)?;
    }
    for id in entity_ids {
        let (_, list, before) = component(snapshot, id)?;
        let height = resolved_wall_height(snapshot, before);
        let json = edits
            .object_mut(id)
            .expect("a component with a readable record can be edited");
        let resets = offsets_reset_by_binding(json, settings);
        for setting in resets.iter().chain(settings) {
            write(json, setting, height);
        }
        check_top_storey(snapshot, id, json, settings)?;
        let values = values_of(&Wall, snapshot, &list, json);
        // Emptying a field never conflicts, e.g. the last side of a wall, which turns
        // „Seiten einzeln“ off (#196).
        for setting in settings.iter().filter(|setting| setting.value.is_some()) {
            check_condition(&list, &values, id, &setting.key)?;
        }
    }
    let mut records = edits.into_changed_records();
    records.retain(|record| record.before() != record.after());
    Ok(records)
}

/// A change of the Top Storey of the wall `json` from none or another Storey to a Storey (#323)
/// takes `baseOffset` and `topOffset` back to 0, so the wall runs from its Base Storey to the
/// Top Storey; the ones `settings` name themselves, and offsets that already are 0, are left
/// out. They come first, so a setting of the change wins.
fn offsets_reset_by_binding(json: &Value, settings: &[ParameterSetting]) -> Vec<ParameterSetting> {
    let Some(Some(ParameterValue::Text(storey))) = settings
        .iter()
        .find(|setting| setting.key == TOP_STOREY)
        .map(|setting| &setting.value)
    else {
        return Vec::new();
    };
    if wall_top_storey(json) == Some(storey.as_str()) {
        return Vec::new();
    }
    let nonzero = |key: &str| {
        json.get("parameters")
            .and_then(|parameters| parameters.get(key))
            .and_then(Value::as_f64)
            .is_some_and(|offset| offset != 0.0)
    };
    [BASE_OFFSET, TOP_OFFSET]
        .into_iter()
        .filter(|key| nonzero(key) && !settings.iter().any(|set| set.key == *key))
        .map(|key| ParameterSetting {
            key: key.to_string(),
            value: Some(ParameterValue::Number(0.0)),
        })
        .collect()
}

/// „Wand anlegen“: writes `settings` into `json`, the record of the new wall `id`, in their
/// order. The drawn axis is the reference line of the new wall, so the Reference Side, its
/// layer boundary and its offset are written as they are, `center` without a side. A
/// `baseOffset` raises the axis above the Base Storey. Each setting must be one of the wall's
/// list with a value of its kind and apply with the values written, otherwise it is an
/// invalid change.
pub(crate) fn write_new_wall(
    snapshot: &ProjectSnapshot,
    json: &mut Value,
    id: &str,
    settings: &[ParameterSetting],
) -> Result<(), ProjectKernelError> {
    let fields = wall_fields();
    for setting in settings {
        fields.check(setting)?;
    }
    let list = fields.parameter_list();
    // #210: what the settings leave out of material, contour pen and contour Line Type is the
    // standard value of the kernel; a Building Material only beside a direct thickness.
    let assembly = settings.iter().any(|setting| {
        setting.key == STRUCTURE
            && setting.value == Some(ParameterValue::Text("assembly".to_string()))
            || setting.key == "assemblyRef" && setting.value.is_some()
    });
    let defaults = standard_values(snapshot).into_iter().filter(|standard| {
        ["materialRef", CUT_CONTOUR_PEN, CUT_CONTOUR_LINE_TYPE_REF].contains(&standard.key.as_str())
            && standard.value.is_some()
            && !(assembly && standard.key == "materialRef")
            && !settings.iter().any(|setting| setting.key == standard.key)
    });
    let settings = &settings.iter().cloned().chain(defaults).collect::<Vec<_>>();
    for setting in settings {
        if REFERENCE_LINE.contains(&setting.key.as_str()) {
            let value = setting
                .value
                .as_ref()
                .map(|value| json_value(value, &ParameterKind::Number));
            if let Some(parameters) = json.get_mut("parameters").and_then(Value::as_object_mut) {
                put(parameters, &setting.key, value);
            }
        } else {
            write(json, setting, None);
        }
    }
    if let Some(parameters) = json.get_mut("parameters").and_then(Value::as_object_mut)
        && !parameters.contains_key("referenceSide")
    {
        parameters.insert(
            "referenceSide".to_string(),
            Value::String(ReferenceSide::Center.key().to_string()),
        );
    }
    let values = values_of(&Wall, snapshot, &list, json);
    // An empty field never conflicts, as in a change: „Seiten einzeln“ without a Surface for
    // any side is off again (#478).
    for setting in settings.iter().filter(|setting| setting.value.is_some()) {
        check_condition(&list, &values, id, &setting.key)?;
    }
    Ok(())
}

/// The Reference Side of the wall `json` after `settings`, with the distance of its axis from
/// the left face by the layers after `settings`; `None` for that distance if the boundary or
/// offset lies outside the wall. `layer` without a boundary and `free` without an offset
/// are an invalid change.
fn reference_line_after(
    snapshot: &ProjectSnapshot,
    json: &Value,
    settings: &[ParameterSetting],
) -> Result<(ReferenceSide, Option<f64>), ProjectKernelError> {
    let mut after = json.clone();
    for setting in settings {
        write(&mut after, setting, None);
    }
    let value = |key: &str| match settings.iter().find(|setting| setting.key == key) {
        Some(setting) => setting.value.clone(),
        None => value_of(snapshot, key, json),
    };
    let side = match value("referenceSide") {
        Some(ParameterValue::Text(side)) => side,
        _ => ReferenceSide::Center.key().to_string(),
    };
    let number = |key: &str| match value(key) {
        Some(ParameterValue::Number(number)) => Some(number),
        _ => None,
    };
    let side = reference_side(
        &side,
        number("referenceLayerBoundary"),
        number("referenceOffset"),
    )
    .ok_or_else(|| {
        let needed = if side == "layer" {
            "referenceSide layer needs a referenceLayerBoundary from 1"
        } else {
            "referenceSide free needs a referenceOffset"
        };
        ProjectKernelError::invalid_change(needed.to_string())
    })?;
    let offset = wall_layers(snapshot, &after).and_then(|layers| {
        side.offset_from_left_face(&layers.iter().map(WallLayer::thickness).collect::<Vec<_>>())
    });
    Ok((side, offset))
}

/// Sets `key` of `object` to `value` in its place, or at the end; `None` removes it.
fn put(object: &mut Map<String, Value>, key: &str, value: Option<Value>) {
    match value {
        Some(value) => {
            object.insert(key.to_string(), value);
        }
        None => {
            object.shift_remove(key);
        }
    }
}
