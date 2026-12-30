//! „Wand anlegen“ and „Wände anlegen“: new straight walls standing on a Storey, one or
//! several in one change. Several walls of one chain (Polywand, Rechteck of the wall tool)
//! are connected end to start; the method of the wall tool is not stored, only the walls.

use serde::Serialize;

use crate::cad_attributes::wall_layer;
use crate::component::renovation::{self, RENOVATION_STATUS};
use crate::component::wall::write_new_wall;
use crate::component_kind::{ComponentKind, ComponentRole};
use crate::connection::{RecordEdits, WallEnd, WallEndRef};
use crate::id_counters::IdAssignment;
use crate::object_parameters::{ParameterValue, check_setting};
use crate::representation::block_record_path;
use crate::validation::RECORD_SCHEMA_VERSION;
use crate::{ChangedRecord, NewWall, ProjectKernelError, ProjectSnapshot, Storey};

/// How the walls of „Wände anlegen“ hang together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WallChain {
    /// A row: each wall's end is connected to the start of the next one (Polywand).
    Open,
    /// A ring of at least three walls: as [`WallChain::Open`], and the last wall's end is
    /// connected to the first one's start (Polywand closed on its first point, Rechteck).
    Closed,
    /// Each wall on its own, connected only as it names.
    Unchained,
}

/// „Wände anlegen“: the IDs of the new walls in their order, their object records, the
/// records of the walls they are connected to, each with the connection back, and
/// `id-counters.json`. Each wall goes in as with „Wand anlegen“ ([`create_wall`]), with
/// the connections it names; then the chain connects them. No wall, or a closed chain of
/// fewer than three walls, is an invalid change.
pub(crate) fn create_walls(
    snapshot: &ProjectSnapshot,
    walls: &[NewWall],
    chain: WallChain,
) -> Result<(Vec<String>, Vec<ChangedRecord>), ProjectKernelError> {
    if walls.is_empty() {
        return Err(ProjectKernelError::invalid_change(
            "creating walls needs at least one wall",
        ));
    }
    if chain == WallChain::Closed && walls.len() < 3 {
        return Err(ProjectKernelError::invalid_change(format!(
            "a closed chain needs at least three walls, not {}",
            walls.len()
        )));
    }
    let mut ids = IdAssignment::new(snapshot);
    let mut edits = RecordEdits::new(snapshot);
    let mut new_ids = Vec::with_capacity(walls.len());
    for wall in walls {
        let id = ids.next_id("wall");
        let json = new_wall_record(snapshot, &id, wall)?;
        edits.add(&id, block_record_path(&id), json);
        new_ids.push(id);
    }
    for (id, wall) in new_ids.iter().zip(walls) {
        connect_as_named(&mut edits, id, wall);
    }
    let links = match chain {
        WallChain::Unchained => 0,
        WallChain::Open => new_ids.len() - 1,
        WallChain::Closed => new_ids.len(),
    };
    for index in 0..links {
        let next = (index + 1) % new_ids.len();
        edits.connect(
            &WallEndRef::new(&new_ids[index], WallEnd::End),
            &WallEndRef::new(&new_ids[next], WallEnd::Start),
        );
    }
    let mut records = edits.into_changed_records();
    records.extend(ids.changed_record());
    Ok((new_ids, records))
}

/// „Wand anlegen“: the ID of the new wall, its object record, the records of the walls it
/// is connected to, each with the connection back, and `id-counters.json` with the counter
/// of the ID. An unknown Base Storey gives z = 0.0; validation then blocks the wall for its
/// missing Storey. Numbers that are not finite are written as `null`, which validation
/// blocks as well. The parameters go into the record as [`NewWall::parameters`] says; without
/// `layerRef` the wall goes on the Layer „Wand“, else on the first Layer, and without any
/// Layer it has no `layerRef`, which validation blocks.
pub(crate) fn create_wall(
    snapshot: &ProjectSnapshot,
    wall: &NewWall,
) -> Result<(Vec<String>, Vec<ChangedRecord>), ProjectKernelError> {
    create_walls(snapshot, std::slice::from_ref(wall), WallChain::Unchained)
}

/// The object record of the new wall `id`.
fn new_wall_record(
    snapshot: &ProjectSnapshot,
    id: &str,
    wall: &NewWall,
) -> Result<serde_json::Value, ProjectKernelError> {
    let z = snapshot
        .first_storey(&wall.base_storey)
        .map_or(0.0, Storey::elevation);
    let [start_x, start_y] = wall.start;
    let [end_x, end_y] = wall.end;
    let mut json = serde_json::to_value(WallRecordJson {
        id,
        record_schema_version: RECORD_SCHEMA_VERSION,
        record_type: "wall",
        role: ComponentRole::Block.record_text(),
        name: ComponentKind::Wall.display_name(),
        layer_ref: wall_layer(snapshot),
        references: WallReferencesJson {
            base_storey: &wall.base_storey,
        },
        placement: WallPlacementJson {
            coordinate_frame: "project",
            axis: [[start_x, start_y, z], [end_x, end_y, z]],
        },
        parameters: serde_json::Map::new(),
    })
    .expect("the wall record struct serializes to JSON");
    // The Renovation Status (#319) is no field of the wall module but of every kind.
    let (status, parameters): (Vec<_>, Vec<_>) = wall
        .parameters
        .iter()
        .cloned()
        .partition(|setting| setting.key == RENOVATION_STATUS);
    write_new_wall(snapshot, &mut json, id, &parameters)?;
    if let Some(setting) = status.last() {
        check_setting(&[renovation::definition()], setting, "a wall")?;
        if let Some(ParameterValue::Text(text)) = &setting.value {
            renovation::put(
                &mut json,
                (text != renovation::NEW).then_some(text.as_str()),
            );
        }
    }
    Ok(json)
}

/// Writes the connections the new wall `id` names, [`NewWall::connections`], into both walls.
fn connect_as_named(edits: &mut RecordEdits<'_>, id: &str, wall: &NewWall) {
    for (end, partner) in wall.connections.iter() {
        edits.connect(&WallEndRef::new(id, end), partner);
    }
    for (end, through) in wall.connections.on_bodies() {
        edits.connect_to_body(&WallEndRef::new(id, end), through);
    }
    for butting in &wall.connections.body {
        edits.connect_to_body(butting, id);
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WallRecordJson<'a> {
    id: &'a str,
    record_schema_version: i64,
    #[serde(rename = "type")]
    record_type: &'static str,
    role: &'static str,
    name: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    layer_ref: Option<String>,
    references: WallReferencesJson<'a>,
    placement: WallPlacementJson,
    parameters: serde_json::Map<String, serde_json::Value>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WallReferencesJson<'a> {
    base_storey: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WallPlacementJson {
    coordinate_frame: &'static str,
    axis: [[f64; 3]; 2],
}
