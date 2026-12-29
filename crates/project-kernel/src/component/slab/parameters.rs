//! „Decke anlegen“ and „Einstellungen ändern“ of slabs: the settings written into their
//! records through the fields of the slab (`fields.rs`, #305 for the changes).

use serde_json::Value;

use super::super::contour::{CUT_CONTOUR_LINE_TYPE_REF, CUT_CONTOUR_PEN};
use super::Slab;
use super::fields::{BASE_OFFSET, slab_fields, standard_values, write};
use super::reference::{slab_reference_offset, slab_reference_side};
use crate::connection::RecordEdits;
use crate::numerical_interpretation::round_coordinate;
use crate::object_parameters::{
    ParameterSetting, ParameterValue, check_condition, component, values_of,
};
use crate::storey_move::{new_base_storey, put_on_storey};
use crate::{ChangedRecord, ProjectKernelError, ProjectSnapshot};

/// The keys that together give which line of the slab lies on its height.
const REFERENCE_LINE: [&str; 3] = ["referenceSide", "referenceLayerBoundary", "referenceOffset"];

/// „Einstellungen ändern“ of the slabs `entity_ids`, whose settings fit the list: their
/// records with the parameters of `settings` set and every other field as it was. A new
/// Reference Side, layer boundary or free offset keeps the body where it is: the
/// `baseOffset` moves by the difference of the distances of the old and the new reference
/// line from the top, unless the same change sets the `baseOffset`; the boundary or offset of
/// another Reference Side is removed. `layer` without a boundary and `free` without an offset
/// are an invalid change; a boundary or offset outside the slab is written with the
/// `baseOffset` where it was, and validation blocks it. A thickness, or `structure`
/// `thickness`, removes the Assembly; an Assembly, or `structure` `assembly`, removes
/// thickness and Building Material.
pub(super) fn write_settings(
    snapshot: &ProjectSnapshot,
    entity_ids: &[String],
    settings: &[ParameterSetting],
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    let mut edits = RecordEdits::new(snapshot);
    let moves_reference_line = settings
        .iter()
        .any(|setting| REFERENCE_LINE.contains(&setting.key.as_str()));
    let sets_base_offset = settings.iter().any(|setting| setting.key == BASE_OFFSET);
    if let Some(storey) = new_base_storey(settings) {
        put_on_storey(snapshot, &mut edits, entity_ids, storey)?;
    }
    for id in entity_ids {
        let (_, list, before) = component(snapshot, id)?;
        let offset_before = slab_reference_offset(snapshot, before);
        let base_offset = base_offset_of(before);
        let json = edits
            .object_mut(id)
            .expect("a component with a readable record can be edited");
        for setting in settings {
            write(json, setting);
        }
        let values = values_of(&Slab, snapshot, &list, json);
        for setting in settings.iter().filter(|setting| setting.value.is_some()) {
            check_condition(&list, &values, id, &setting.key)?;
        }
        if !moves_reference_line {
            continue;
        }
        if slab_reference_side(json).is_none() {
            let needed = if values.iter().any(|setting| {
                setting.key == "referenceSide"
                    && setting.value == Some(ParameterValue::Text("layer".to_string()))
            }) {
                "referenceSide layer needs a referenceLayerBoundary from 1"
            } else {
                "referenceSide free needs a referenceOffset"
            };
            return Err(ProjectKernelError::invalid_change(needed.to_string()));
        }
        // The fields of another Reference Side go.
        let side = slab_side_key(json).to_string();
        for (key, its_side) in [
            ("referenceLayerBoundary", "layer"),
            ("referenceOffset", "free"),
        ] {
            if side != its_side {
                write(
                    json,
                    &ParameterSetting {
                        key: key.to_string(),
                        value: None,
                    },
                );
            }
        }
        // The body stays: the reference line moves by what its distance from the top changed.
        if let (false, Some(before), Some(after)) = (
            sets_base_offset,
            offset_before,
            slab_reference_offset(snapshot, json),
        ) {
            write(
                json,
                &ParameterSetting::number(
                    BASE_OFFSET,
                    round_coordinate(base_offset + before - after),
                ),
            );
        }
    }
    let mut records = edits.into_changed_records();
    records.retain(|record| record.before() != record.after());
    Ok(records)
}

/// `parameters.baseOffset` of the slab `json`, 0 without one.
fn base_offset_of(json: &Value) -> f64 {
    json.pointer("/parameters/baseOffset")
        .and_then(Value::as_f64)
        .unwrap_or(0.0)
}

/// `parameters.referenceSide` of the slab `json`; `top` without one.
fn slab_side_key(json: &Value) -> &str {
    json.pointer("/parameters/referenceSide")
        .and_then(Value::as_str)
        .unwrap_or("top")
}

/// „Decke anlegen“: writes `settings` into `json`, the record of the new slab `id`, in their
/// order. Each setting must be one of the slab's list with a value of its kind and apply
/// with the values written, otherwise it is an invalid change. Pen and Line Type of the
/// contour the settings leave out are the standard values, as for a new wall (#210, #471).
pub(crate) fn write_new_slab(
    snapshot: &ProjectSnapshot,
    json: &mut Value,
    id: &str,
    settings: &[ParameterSetting],
) -> Result<(), ProjectKernelError> {
    let fields = slab_fields();
    for setting in settings {
        fields.check(setting)?;
    }
    let defaults = standard_values(snapshot).into_iter().filter(|standard| {
        [CUT_CONTOUR_PEN, CUT_CONTOUR_LINE_TYPE_REF].contains(&standard.key.as_str())
            && standard.value.is_some()
            && !settings.iter().any(|setting| setting.key == standard.key)
    });
    for setting in settings.iter().cloned().chain(defaults) {
        write(json, &setting);
    }
    let list = fields.parameter_list();
    let values = values_of(&Slab, snapshot, &list, json);
    // An empty field never conflicts, as in a change: „Seiten einzeln“ without a Surface for
    // any side is off again (#478).
    for setting in settings.iter().filter(|setting| setting.value.is_some()) {
        check_condition(&list, &values, id, &setting.key)?;
    }
    Ok(())
}
