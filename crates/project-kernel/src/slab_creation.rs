//! „Decke anlegen“ (#303): a new slab with its outline standing on a Storey. The method of the
//! slab tool (Polygon, Rechteck, gedrehtes Rechteck) is not stored, only the outline.

use serde::Serialize;

use crate::cad_attributes::wall_layer;
use crate::component::renovation::{self, RENOVATION_STATUS};
use crate::component::slab::outline::OutlinePoint;
use crate::component::slab::write_new_slab;
use crate::component_kind::{ComponentKind, ComponentRole};
use crate::id_counters::IdAssignment;
use crate::object_parameters::{ParameterValue, check_setting};
use crate::representation::block_record_path;
use crate::validation::RECORD_SCHEMA_VERSION;
use crate::writing::format_project_record;
use crate::{ChangedRecord, NewSlab, ProjectKernelError, ProjectSnapshot};

/// „Decke anlegen“: the ID of the new slab, its object record and `id-counters.json` with the
/// counter of the ID. The outline goes into `placement.outline` as it is, the parameters into
/// the record as [`NewSlab::parameters`] says; without `layerRef` the slab goes on the Layer
/// „Wand“, else on the first Layer. An outline the slab may not have, e.g. one that crosses
/// itself, and an unknown Base Storey are Validation Errors that block it.
pub(crate) fn create_slab(
    snapshot: &ProjectSnapshot,
    slab: &NewSlab,
) -> Result<(Vec<String>, Vec<ChangedRecord>), ProjectKernelError> {
    let mut ids = IdAssignment::new(snapshot);
    let id = ids.next_id("slab");
    let mut json = serde_json::to_value(SlabRecordJson {
        id: &id,
        record_schema_version: RECORD_SCHEMA_VERSION,
        record_type: "slab",
        role: ComponentRole::Block.record_text(),
        name: ComponentKind::Slab.display_name(),
        layer_ref: wall_layer(snapshot),
        references: SlabReferencesJson {
            base_storey: &slab.base_storey,
        },
        placement: SlabPlacementJson {
            coordinate_frame: "project",
            outline: &slab.outline,
        },
        parameters: serde_json::Map::new(),
    })
    .expect("the slab record struct serializes to JSON");
    // The Renovation Status (#319) is no field of the slab module but of every kind.
    let (status, parameters): (Vec<_>, Vec<_>) = slab
        .parameters
        .iter()
        .cloned()
        .partition(|setting| setting.key == RENOVATION_STATUS);
    write_new_slab(snapshot, &mut json, &id, &parameters)?;
    if let Some(setting) = status.last() {
        check_setting(&[renovation::definition()], setting, "a slab")?;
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SlabRecordJson<'a> {
    id: &'a str,
    record_schema_version: i64,
    #[serde(rename = "type")]
    record_type: &'static str,
    role: &'static str,
    name: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    layer_ref: Option<String>,
    references: SlabReferencesJson<'a>,
    placement: SlabPlacementJson<'a>,
    parameters: serde_json::Map<String, serde_json::Value>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SlabReferencesJson<'a> {
    base_storey: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SlabPlacementJson<'a> {
    coordinate_frame: &'static str,
    outline: &'a [OutlinePoint],
}
