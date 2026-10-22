//! „Wand teilen“: like in ArchiCAD, a new point on the axis of a wall, its reference line,
//! goes to a target point in plan, and the wall becomes two walls with a corner there. The
//! wall keeps its ID and runs from its start to the target; a new wall `wall-NNN` (see
//! `id_counters.rs`), a copy of its record with every field in its order, runs from the
//! target to the old end. Only x and y of the moved axis points change, rounded to 1e-9 m.
//!
//! Both walls are connected at the target (Verknüpfung, see `connection.rs`); the connections
//! of the old end go over to the end of the new wall, in the partners as well, and at the
//! target both can be connected to further wall ends, e.g. the one the pointer snapped to.
//! Windows and doors go into the half in which their centre lies: those beyond the new point
//! get the new wall as host and their distance from the new point, and their files move into
//! its folder, with those of everything that sits in them at any depth (Flache Ablage).
//! Validation blocks an opening that no longer fits into its half.

use std::collections::BTreeSet;

use serde_json::Value;

use crate::connection::{RecordEdits, WallEnd, WallEndRef};
use crate::id_counters::IdAssignment;
use crate::numerical_interpretation::{json_number, round_coordinate};
use crate::representation::{block_folder_path, block_record_path};
use crate::{ChangedRecord, Object3d, ProjectKernelError, ProjectRecord, ProjectSnapshot};

/// A target closer than this to the line through the axis, in metres, makes no corner, so the
/// split is no change. The UI takes it for the target of „Wand teilen“ only as the least of
/// its strip around the reference line, and the mock of the backend checks by the same rule
/// (`COLLINEAR_TOLERANCE` in `app/src/plan/WallPlan.ts`); change both together.
const COLLINEAR_TOLERANCE: f64 = 1e-9;

/// Input of „Wand teilen“, in metres.
#[derive(Debug, Clone, PartialEq)]
pub struct WallSplit {
    /// ID of the wall that is split.
    pub wall_id: String,
    /// Where the new point lies on the axis: its distance from the start of the axis in
    /// plan, between the two ends.
    pub distance: f64,
    /// Where the new point goes in plan, `[x, y]`; beside the line of the axis, so that a
    /// corner comes about.
    pub target: [f64; 2],
    /// The wall ends at the target both walls are connected to, e.g. the end snapped to and
    /// the ends connected to it; none to connect to nothing more.
    pub connections: Vec<WallEndRef>,
}

/// The ID of the new wall and the records of „Wand teilen“ `split`: the wall, the new wall,
/// the walls whose connection goes over to the new wall or that are connected at the target,
/// the openings in the new wall at their new place, their old files (deleted), and
/// `id-counters.json` with the counter of the new ID.
///
/// An ID that is no wall with an axis in plan, a distance that does not lie strictly between
/// the ends of the axis and a target on the line through the axis (within
/// [`COLLINEAR_TOLERANCE`]), which
/// makes no corner, are a [`ProjectKernelError::InvalidChange`]. A target coordinate that is
/// not finite is written as `null`, which validation blocks.
pub(crate) fn split_wall(
    snapshot: &ProjectSnapshot,
    split: &WallSplit,
) -> Result<(Vec<String>, Vec<ChangedRecord>), ProjectKernelError> {
    let WallSplit {
        wall_id,
        distance,
        target,
        connections,
    } = split;
    let mut edits = RecordEdits::new(snapshot);
    let [[start_x, start_y], [end_x, end_y]] = edits.plan_axis(wall_id)?;
    edits.refuse_arc(wall_id, &format!("splitting {wall_id}"))?;
    let length = (end_x - start_x).hypot(end_y - start_y);
    if !(*distance > 0.0 && *distance < length) {
        return Err(ProjectKernelError::invalid_change(format!(
            "the split point of {wall_id} must lie between the ends of its axis, \
             more than 0 and less than {length} from its start, not {distance}"
        )));
    }
    let target = target.map(round_coordinate);
    let across = ((end_x - start_x) * (target[1] - start_y)
        - (end_y - start_y) * (target[0] - start_x))
        / length;
    if across.abs() <= COLLINEAR_TOLERANCE {
        return Err(ProjectKernelError::invalid_change(format!(
            "the target ({}, {}) lies on the line of the axis of {wall_id}, \
             so splitting it makes no new corner",
            target[0], target[1]
        )));
    }

    let mut ids = IdAssignment::new(snapshot);
    let new_id = ids.next_id("wall");
    let end_of = |wall_id: &str, end| WallEndRef {
        wall_id: wall_id.to_string(),
        end,
    };
    let (old_end, new_start, new_end) = (
        end_of(wall_id, WallEnd::End),
        end_of(&new_id, WallEnd::Start),
        end_of(&new_id, WallEnd::End),
    );

    let mut copy = edits
        .object_mut(wall_id)
        .ok_or_else(|| {
            ProjectKernelError::invalid_change(format!("{wall_id} is no wall of the project"))
        })?
        .clone();
    copy["id"] = Value::from(new_id.as_str());
    if let Some(references) = copy.get_mut("references").and_then(Value::as_object_mut) {
        references.remove("connections");
    }
    edits.add(&new_id, block_record_path(&new_id), copy);
    edits.set_plan_point(&old_end, target);
    edits.set_plan_point(&new_start, target);
    edits.transfer_connections(&old_end, &new_end);
    // The ends on the body beyond the new point go over to the new wall.
    let direction = [(end_x - start_x) / length, (end_y - start_y) / length];
    for butting in edits.connections(wall_id).body {
        let Some(point) = edits.plan_axis(&butting.wall_id).ok() else {
            continue;
        };
        let [x, y] = point[butting.end.index()];
        let along = (x - start_x) * direction[0] + (y - start_y) * direction[1];
        if along > *distance {
            edits.disconnect_from_body(&butting, wall_id);
            edits.connect_to_body(&butting, &new_id);
        }
    }
    edits.connect(&old_end, &new_start);
    for partner in connections {
        edits.connect(&old_end, partner);
        edits.connect(&new_start, partner);
    }

    edits.dissolve_detached_tees([wall_id.as_str(), new_id.as_str()]);

    let moved_files = move_openings_beyond(snapshot, &mut edits, wall_id, *distance, &new_id);
    let mut records = edits.into_changed_records();
    records.extend(moved_files);
    records.extend(ids.changed_record());
    Ok((vec![new_id], records))
}

/// Gives the windows and doors of the wall `wall_id` whose centre lies `distance` or more from
/// the start of its axis to the new wall `new_id` (see [`move_openings_into_parts`]).
pub(crate) fn move_openings_beyond(
    snapshot: &ProjectSnapshot,
    edits: &mut RecordEdits,
    wall_id: &str,
    distance: f64,
    new_id: &str,
) -> Vec<ChangedRecord> {
    move_openings_into_parts(snapshot, edits, wall_id, &[(distance, new_id)])
}

/// Gives the windows and doors of the wall `wall_id` to the new walls of `parts`, each
/// `(distance, new ID)` with the distance from the start of the axis at which that part
/// begins, in increasing order: an opening whose centre lies at the distance of a part or
/// beyond, up to the next one, goes into it. `references.hostRef` names it,
/// `parameters.opening.centerDistanceAlongHost` counts from where the part begins, rounded to
/// 1e-9 m, and the record goes into its folder under the same file name; everything else in
/// it stays. What sits in such an opening through `references.hostRef`, at any depth, goes
/// into that folder as well, unchanged, since every Subblock of a Block lies flat in its folder.
/// Returns their old records, deleted. An opening before the first part or without a readable
/// centre stays where it is, and validation reports it as before.
pub(crate) fn move_openings_into_parts(
    snapshot: &ProjectSnapshot,
    edits: &mut RecordEdits,
    wall_id: &str,
    parts: &[(f64, &str)],
) -> Vec<ChangedRecord> {
    let mut deleted = Vec::new();
    let mut relocate = |object: &Object3d, json: Value, new_id: &str| {
        let path = object.record_path();
        let file_name = path.file_name().map_or_else(
            || format!("{}.json", object.id()),
            |name| name.to_string_lossy().into_owned(),
        );
        edits.add(object.id(), block_folder_path(new_id, &file_name), json);
        deleted.push(ChangedRecord::new(snapshot, path, None));
    };
    let record_of = |object: &Object3d| {
        snapshot
            .record(object.record_path())
            .and_then(ProjectRecord::json)
            .cloned()
    };

    // The wall and what has moved; whatever sits in one of the moved goes along, into the
    // same part.
    let mut moved = BTreeSet::from([wall_id]);
    let mut level: Vec<(&str, &str)> = Vec::new();
    for object in snapshot
        .objects()
        .iter()
        .filter(|object| object.host_reference() == Some(wall_id))
    {
        let Some(mut opening) = record_of(object) else {
            continue;
        };
        let Some((center, (distance, new_id))) = opening
            .pointer("/parameters/opening/centerDistanceAlongHost")
            .and_then(Value::as_f64)
            .and_then(|center| {
                parts
                    .iter()
                    .rev()
                    .find(|(distance, _)| center >= *distance)
                    .map(|part| (center, *part))
            })
        else {
            continue;
        };
        if let Some(host) = opening.pointer_mut("/references/hostRef") {
            *host = Value::from(new_id);
        }
        if let Some(center_distance) =
            opening.pointer_mut("/parameters/opening/centerDistanceAlongHost")
        {
            *center_distance = json_number(round_coordinate(center - distance));
        }
        relocate(object, opening, new_id);
        moved.insert(object.id());
        level.push((object.id(), new_id));
    }
    while !level.is_empty() {
        let hosted = snapshot
            .objects()
            .iter()
            .filter(|object| !moved.contains(object.id()))
            .filter_map(|object| {
                let host = object.host_reference()?;
                let (_, new_id) = level.iter().find(|(id, _)| *id == host)?;
                Some((object, *new_id))
            })
            .collect::<Vec<_>>();
        level = hosted
            .iter()
            .map(|(object, new_id)| (object.id(), *new_id))
            .collect();
        for (object, new_id) in hosted {
            if let Some(json) = record_of(object) {
                relocate(object, json, new_id);
            }
            moved.insert(object.id());
        }
    }
    deleted
}
