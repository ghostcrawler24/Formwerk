//! „Teilen“: like in ArchiCAD, the selection is split at a line through two points. Every wall
//! whose reference line (the axis) the infinite line crosses strictly between its ends falls
//! apart at each crossing, an arc wall at both where the line crosses its arc twice. The wall
//! keeps its ID up to the first cut; each further part is a new wall `wall-NNN` (see
//! `id_counters.rs`), a copy of its record with every field in its order, in the order of the
//! parts along the axis. Only x and y of the axis points at the cuts change, rounded to
//! 1e-9 m; an arc wall gives each part the share of its arc angle that the part has of its
//! length, so that the arc stays the same.
//!
//! The rules at each cut are those of „Wand teilen“ (`wall_split.rs`): the parts are
//! connected there, the connections of the old end go over to the end of the last part, in
//! the partners as well, a wall end on the body goes to the part it lies on, and windows and
//! doors go into the part in which their centre lies, with their distance from where it
//! begins. Validation blocks an opening that no longer fits into its part.

use std::collections::BTreeSet;

use serde_json::Value;

use crate::axis_arc::AxisArc;
use crate::connection::{RecordEdits, WallEnd, WallEndRef};
use crate::corner_join::PARALLEL_SINE;
use crate::id_counters::IdAssignment;
use crate::numerical_interpretation::{json_number, round_coordinate, wall_axis_arc};
use crate::representation::block_record_path;
use crate::validation::CONNECTION_TOLERANCE;
use crate::wall_split::move_openings_into_parts;
use crate::{ChangedRecord, ProjectKernelError, ProjectRecord, ProjectSnapshot};

/// The IDs of the new walls and the records of „Teilen“ of the walls `entity_ids` at the
/// line through the two points `line`: each split wall and its new parts, the walls whose
/// connection goes over to a new part, the openings in a new part at their new place, their
/// old files (deleted), and `id-counters.json` with the counters of the new IDs. A wall the
/// line does not cross stays as it is.
///
/// No ID, an ID that is no wall with an axis in plan, a line whose two points are the same and
/// a line that crosses none of the walls are a [`ProjectKernelError::InvalidChange`].
pub(crate) fn split_objects(
    snapshot: &ProjectSnapshot,
    entity_ids: &[String],
    line: [[f64; 2]; 2],
) -> Result<(Vec<String>, Vec<ChangedRecord>), ProjectKernelError> {
    let [[from_x, from_y], [to_x, to_y]] = line;
    if entity_ids.is_empty() {
        return Err(ProjectKernelError::invalid_change(
            "splitting needs at least one wall",
        ));
    }
    let direction = [to_x - from_x, to_y - from_y];
    let length = direction[0].hypot(direction[1]);
    if !(length > 0.0 && length.is_finite()) {
        return Err(ProjectKernelError::invalid_change(format!(
            "the line through ({from_x}, {from_y}) and ({to_x}, {to_y}) needs two different points"
        )));
    }
    let line = Line {
        point: [from_x, from_y],
        unit: [direction[0] / length, direction[1] / length],
    };

    let mut edits = RecordEdits::new(snapshot);
    let mut ids = IdAssignment::new(snapshot);
    let mut new_ids = Vec::new();
    let mut moved_files = Vec::new();
    let mut seen = BTreeSet::new();
    for wall_id in entity_ids {
        if !seen.insert(wall_id.as_str()) {
            continue;
        }
        let axis = edits.plan_axis(wall_id)?;
        let geometry = WallGeometry::of(snapshot, wall_id, axis);
        let cuts = geometry.cuts(&line);
        if cuts.is_empty() {
            continue;
        }
        let parts = cuts
            .iter()
            .map(|_| ids.next_id("wall"))
            .collect::<Vec<_>>();
        split_at(&mut edits, wall_id, &geometry, &cuts, &parts)?;
        let starts = cuts
            .iter()
            .zip(&parts)
            .map(|(cut, part)| (cut.along, part.as_str()))
            .collect::<Vec<_>>();
        moved_files.extend(move_openings_into_parts(
            snapshot, &mut edits, wall_id, &starts,
        ));
        new_ids.extend(parts);
    }
    if new_ids.is_empty() {
        return Err(ProjectKernelError::invalid_change(format!(
            "the line through ({from_x}, {from_y}) and ({to_x}, {to_y}) crosses none of the \
             walls {} between the ends of its reference line",
            entity_ids.join(", ")
        )));
    }

    let mut records = edits.into_changed_records();
    records.extend(moved_files);
    records.extend(ids.changed_record());
    Ok((new_ids, records))
}

/// The infinite line of „Teilen“: a point on it and its direction, of length 1.
struct Line {
    point: [f64; 2],
    unit: [f64; 2],
}

/// A place where the line crosses the axis of a wall: how far along the axis from its start
/// (along the arc of an arc wall), and the point in plan, rounded to 1e-9 m.
struct Cut {
    along: f64,
    point: [f64; 2],
}

/// The axis of a wall in plan before the split, straight or on an arc.
struct WallGeometry {
    start: [f64; 2],
    end: [f64; 2],
    /// The arc and its angle in degrees; `None` for a straight wall.
    arc: Option<(AxisArc, f64)>,
}

impl WallGeometry {
    /// The axis `axis` of the wall `wall_id` with its arc angle on `snapshot`; straight if
    /// the angle is unreadable, which validation reports.
    fn of(snapshot: &ProjectSnapshot, wall_id: &str, axis: [[f64; 2]; 2]) -> Self {
        let arc_angle = snapshot
            .first_object(wall_id)
            .and_then(|object| snapshot.record(object.record_path()))
            .and_then(ProjectRecord::json)
            .and_then(|json| {
                let arc = wall_axis_arc(json).flatten()?;
                let angle = json.pointer("/placement/arcAngle")?.as_f64()?;
                Some((arc, angle))
            });
        Self {
            start: axis[0],
            end: axis[1],
            arc: arc_angle,
        }
    }

    fn length(&self) -> f64 {
        match &self.arc {
            Some((arc, _)) => arc.length(),
            None => (self.end[0] - self.start[0]).hypot(self.end[1] - self.start[1]),
        }
    }

    /// The point of the axis `along` from its start.
    fn point(&self, along: f64) -> [f64; 2] {
        match &self.arc {
            Some((arc, _)) => arc.point(along, 0.0),
            None => {
                let share = along / self.length();
                [
                    self.start[0] + share * (self.end[0] - self.start[0]),
                    self.start[1] + share * (self.end[1] - self.start[1]),
                ]
            }
        }
    }

    /// How far along the axis from its start `point` lies, projected onto it.
    fn along(&self, point: [f64; 2]) -> f64 {
        match &self.arc {
            Some((arc, _)) => arc.locate(point).0,
            None => {
                let length = self.length();
                ((point[0] - self.start[0]) * (self.end[0] - self.start[0])
                    + (point[1] - self.start[1]) * (self.end[1] - self.start[1]))
                    / length
            }
        }
    }

    /// Where `line` crosses the axis strictly between its ends, more than
    /// [`CONNECTION_TOLERANCE`] from each end and from each other, in order along it. A line
    /// parallel to a straight axis (by [`PARALLEL_SINE`]) or touching an arc crosses nowhere.
    fn cuts(&self, line: &Line) -> Vec<Cut> {
        let length = self.length();
        let alongs = match &self.arc {
            Some((arc, _)) => arc.line_crossings(line.point, line.unit),
            None => {
                let wall = [
                    (self.end[0] - self.start[0]) / length,
                    (self.end[1] - self.start[1]) / length,
                ];
                let sine = line.unit[0] * wall[1] - line.unit[1] * wall[0];
                if sine.abs() <= PARALLEL_SINE {
                    Vec::new()
                } else {
                    let offset = [
                        line.point[0] - self.start[0],
                        line.point[1] - self.start[1],
                    ];
                    vec![(line.unit[0] * offset[1] - line.unit[1] * offset[0]) / sine]
                }
            }
        };
        let mut cuts: Vec<Cut> = Vec::new();
        for along in alongs {
            let inside = round_coordinate(along) > CONNECTION_TOLERANCE
                && round_coordinate(length - along) > CONNECTION_TOLERANCE;
            let apart = cuts
                .last()
                .is_none_or(|last| round_coordinate(along - last.along) > CONNECTION_TOLERANCE);
            if inside && apart {
                cuts.push(Cut {
                    along,
                    point: self.point(along).map(round_coordinate),
                });
            }
        }
        cuts
    }

    /// The arc angle of the part of the axis from `from` to `to` along it; `None` for a
    /// straight wall.
    fn arc_angle_between(&self, from: f64, to: f64) -> Option<f64> {
        self.arc
            .as_ref()
            .map(|(_, angle)| round_coordinate(angle * (to - from) / self.length()))
    }
}

/// Splits the wall `wall_id`, with the axis `geometry`, at `cuts` into itself and the new
/// walls `parts`, one per cut, in order: the axis points, the arc angles and the connections.
fn split_at(
    edits: &mut RecordEdits,
    wall_id: &str,
    geometry: &WallGeometry,
    cuts: &[Cut],
    parts: &[String],
) -> Result<(), ProjectKernelError> {
    let end_of = |wall_id: &str, end| WallEndRef {
        wall_id: wall_id.to_string(),
        end,
    };
    let mut copy = edits
        .object_mut(wall_id)
        .ok_or_else(|| {
            ProjectKernelError::invalid_change(format!("{wall_id} is no wall of the project"))
        })?
        .clone();
    if let Some(references) = copy.get_mut("references").and_then(Value::as_object_mut) {
        references.remove("connections");
    }
    // The wall itself is the first part, from its start to the first cut.
    let walls = std::iter::once(wall_id)
        .chain(parts.iter().map(String::as_str))
        .collect::<Vec<_>>();
    for part in &walls[1..] {
        let mut json = copy.clone();
        json["id"] = Value::from(*part);
        edits.add(part, block_record_path(part), json);
    }
    let boundaries = std::iter::once(0.0)
        .chain(cuts.iter().map(|cut| cut.along))
        .chain(std::iter::once(geometry.length()))
        .collect::<Vec<_>>();
    for (index, part) in walls.iter().enumerate() {
        if index > 0 {
            edits.set_plan_point(&end_of(part, WallEnd::Start), cuts[index - 1].point);
        }
        if let Some(cut) = cuts.get(index) {
            edits.set_plan_point(&end_of(part, WallEnd::End), cut.point);
        }
        if let Some(angle) = geometry.arc_angle_between(boundaries[index], boundaries[index + 1])
            && let Some(arc_angle) = edits
                .object_mut(part)
                .and_then(|json| json.pointer_mut("/placement/arcAngle"))
        {
            *arc_angle = json_number(angle);
        }
    }

    let last = walls[walls.len() - 1];
    edits.transfer_connections(&end_of(wall_id, WallEnd::End), &end_of(last, WallEnd::End));
    // The ends on the body go to the part they lie on.
    for butting in edits.connections(wall_id).body {
        let Ok(axis) = edits.plan_axis(&butting.wall_id) else {
            continue;
        };
        let along = geometry.along(axis[butting.end.index()]);
        let index = cuts.iter().filter(|cut| cut.along < along).count();
        if index > 0 {
            edits.disconnect_from_body(&butting, wall_id);
            edits.connect_to_body(&butting, walls[index]);
        }
    }
    for pair in walls.windows(2) {
        edits.connect(&end_of(pair[0], WallEnd::End), &end_of(pair[1], WallEnd::Start));
    }
    edits.dissolve_detached_tees(walls.iter().copied());
    Ok(())
}
