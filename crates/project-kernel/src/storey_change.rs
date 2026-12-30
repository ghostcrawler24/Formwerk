//! „Geschosse ändern“: the complete new list of Storeys. A Storey with an ID keeps every
//! field but its name, elevation and height (written also where it had none, as in
//! projects from before Storey heights), one without gets a new ID, and one that is missing
//! from the list is deleted. `storeys.json` is written by ascending elevation. The 3D
//! Objects on a Storey follow its new elevation (Storey Reference). The floor plan View of a
//! Storey (#577) comes and goes with it and takes its new name, unless it has one of its own.
//! Everything else, such as a deleted Storey that a 3D Object still references, is up to
//! validation.

use serde_json::{Map, Value};

use crate::floor_plan_view::{
    deleted_floor_plan_view, new_floor_plan_view, renamed_floor_plan_view,
};
use crate::id_counters::IdAssignment;
use crate::numerical_interpretation::round_coordinate;
use crate::representation::{STOREYS_RECORD, string_field};
use crate::writing::format_project_record;
use crate::{ChangedRecord, ProjectKernelError, ProjectRecord, ProjectSnapshot};

/// One Storey in the new list of [`crate::ProjectChange::ChangeStoreys`].
#[derive(Debug, Clone, PartialEq)]
pub struct StoreyEntry {
    /// ID of an existing Storey; `None` for a new one, which the kernel gives an ID.
    pub id: Option<String>,
    pub name: String,
    /// Elevation in metres.
    pub elevation: f64,
    /// Storey height in metres: the distance to the next Storey above, free for the top one
    /// (validation checks it).
    pub height: f64,
}

/// „Geschosse ändern“ to the list `entries`: the IDs of the new Storeys, in the order of
/// `entries`, and the changed records: `storeys.json`, every 3D Object whose Base Storey
/// gets a new elevation, the floor plan View of every new, renamed and deleted Storey, and
/// `id-counters.json` for the new IDs and for a deleted Storey whose number is above its
/// counter, so that its ID never comes back. A record that would
/// keep its content is left out, so a list without a difference changes no file. An entry
/// with an ID that names no Storey is a [`ProjectKernelError::InvalidChange`].
///
/// Without a Storey collection to rewrite, the project is invalid already and the change
/// changes nothing; validation then blocks it.
pub(crate) fn change_storeys(
    snapshot: &ProjectSnapshot,
    entries: &[StoreyEntry],
) -> Result<(Vec<String>, Vec<ChangedRecord>), ProjectKernelError> {
    let Some(collection) = snapshot
        .record(STOREYS_RECORD)
        .and_then(ProjectRecord::json)
    else {
        return Ok((Vec::new(), Vec::new()));
    };
    let Some(existing) = collection.get("storeys").and_then(Value::as_array) else {
        return Ok((Vec::new(), Vec::new()));
    };

    let mut ids = IdAssignment::new(snapshot);
    let mut new_entity_ids = Vec::new();
    let mut views = Vec::new();
    // The elevation difference of each Storey that stays and moves, by its ID.
    let mut moves = Vec::<(&str, f64)>::new();
    let mut storeys = Vec::with_capacity(entries.len());
    for entry in entries {
        let storey = match &entry.id {
            Some(id) => {
                let Some(before) = existing
                    .iter()
                    .find(|storey| string_field(storey, "id") == Some(id))
                else {
                    return Err(ProjectKernelError::InvalidChange {
                        reason: format!("there is no Storey {id}"),
                    });
                };
                if let Some(elevation) = before.get("elevation").and_then(Value::as_f64) {
                    let difference = entry.elevation - elevation;
                    if difference != 0.0 {
                        moves.push((id, difference));
                    }
                }
                if let Some(name) = string_field(before, "name") {
                    views.extend(renamed_floor_plan_view(snapshot, id, name, &entry.name));
                }
                let mut storey = before.clone();
                if let Some(fields) = storey.as_object_mut() {
                    fields.insert("name".to_string(), Value::from(entry.name.as_str()));
                    fields.insert("elevation".to_string(), Value::from(entry.elevation));
                    fields.insert("height".to_string(), Value::from(entry.height));
                }
                storey
            }
            None => {
                let id = ids.next_id("storey");
                let mut storey = Map::new();
                storey.insert("id".to_string(), Value::from(id.as_str()));
                storey.insert("name".to_string(), Value::from(entry.name.as_str()));
                storey.insert("elevation".to_string(), Value::from(entry.elevation));
                storey.insert("height".to_string(), Value::from(entry.height));
                new_entity_ids.push(id);
                Value::Object(storey)
            }
        };
        storeys.push((entry.elevation, storey));
    }
    storeys.sort_by(|(left, _), (right, _)| left.total_cmp(right));
    // The ID of a deleted Storey never comes back, also where its counter is behind it.
    let deleted = existing
        .iter()
        .filter_map(|storey| string_field(storey, "id"))
        .filter(|id| !entries.iter().any(|entry| entry.id.as_deref() == Some(id)));
    for id in deleted {
        ids.retire(id);
        views.extend(deleted_floor_plan_view(snapshot, &mut ids, id));
    }
    let new_entries = entries.iter().filter(|entry| entry.id.is_none());
    for (id, entry) in new_entity_ids.iter().zip(new_entries) {
        views.push(new_floor_plan_view(snapshot, &mut ids, id, &entry.name));
    }

    let mut records = Vec::new();
    let mut changed_collection = collection.clone();
    if let Some(fields) = changed_collection.as_object_mut() {
        fields.insert(
            "storeys".to_string(),
            Value::Array(storeys.into_iter().map(|(_, storey)| storey).collect()),
        );
    }
    if changed_collection != *collection {
        records.push(ChangedRecord::new(
            snapshot,
            STOREYS_RECORD,
            Some(format_project_record(&changed_collection)),
        ));
    }
    records.extend(snapshot.object_records().filter_map(|record| {
        let text = moved_with_base_storey(record, &moves)?;
        Some(ChangedRecord::new(
            snapshot,
            record.relative_path(),
            Some(text),
        ))
    }));
    records.extend(views);
    records.extend(ids.changed_record());
    Ok((new_entity_ids, records))
}

/// The text of the 3D Object `record` with the z of every point of its `placement.axis`
/// moved by the elevation difference of its Base Storey in `moves`, rounded to 1e-9 m;
/// `None` if it has no such Storey or axis, or no point moves.
fn moved_with_base_storey(record: &ProjectRecord, moves: &[(&str, f64)]) -> Option<String> {
    let mut json = record.json()?.clone();
    let base_storey = json
        .get("references")
        .and_then(|references| string_field(references, "baseStorey"))?;
    let difference = moves
        .iter()
        .find(|(storey, _)| *storey == base_storey)
        .map(|(_, difference)| *difference)?;
    let axis = json
        .get_mut("placement")
        .and_then(|placement| placement.get_mut("axis"))
        .and_then(Value::as_array_mut)?;
    let mut moved = false;
    for z in axis.iter_mut().filter_map(|point| point.get_mut(2)) {
        if let Some(before) = z.as_f64() {
            let after = round_coordinate(before + difference);
            if after != before {
                *z = Value::from(after);
                moved = true;
            }
        }
    }
    moved.then(|| format_project_record(&json))
}
