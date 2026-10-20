//! Verknüpfung of walls: which wall ends are connected is stored, the shape of the corner is
//! derived (clean L, T and X corners come with M3). A wall keeps its connections in
//! `references.connections`, per end of its axis a list of the wall ends it is connected
//! to, and every connection stands in both walls:
//!
//! ```json
//! "references": {
//!   "baseStorey": "storey-ground",
//!   "connections": {
//!     "end": [{ "wallRef": "wall-002", "end": "start" }]
//!   }
//! }
//! ```
//!
//! An end without connections has no list, a wall without any has no `connections`.
//! Changes edit connections through [`RecordEdits`], which keeps both walls in step.

use std::collections::BTreeSet;
use std::path::PathBuf;

use serde_json::{Map, Value};

use crate::numerical_interpretation::{json_number, wall_arc_angle, wall_axis};
use crate::writing::format_project_record;
use crate::{ChangedRecord, ProjectKernelError, ProjectSnapshot};

/// One end of a wall's axis: its first or its last point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WallEnd {
    Start,
    End,
}

impl WallEnd {
    /// Both ends, start first.
    pub const BOTH: [WallEnd; 2] = [WallEnd::Start, WallEnd::End];

    /// Its name in the record, `start` or `end`.
    pub fn key(self) -> &'static str {
        match self {
            WallEnd::Start => "start",
            WallEnd::End => "end",
        }
    }

    /// Index of its point in `placement.axis`.
    pub fn index(self) -> usize {
        match self {
            WallEnd::Start => 0,
            WallEnd::End => 1,
        }
    }

    fn parse(key: &str) -> Option<Self> {
        match key {
            "start" => Some(WallEnd::Start),
            "end" => Some(WallEnd::End),
            _ => None,
        }
    }
}

/// An end of a wall, as a connection names it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WallEndRef {
    /// ID of the wall.
    pub wall_id: String,
    pub end: WallEnd,
}

/// The wall ends each end of one wall is connected to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WallConnections {
    pub start: Vec<WallEndRef>,
    pub end: Vec<WallEndRef>,
}

impl WallConnections {
    /// The wall ends `end` is connected to.
    pub fn at(&self, end: WallEnd) -> &[WallEndRef] {
        match end {
            WallEnd::Start => &self.start,
            WallEnd::End => &self.end,
        }
    }

    fn at_mut(&mut self, end: WallEnd) -> &mut Vec<WallEndRef> {
        match end {
            WallEnd::Start => &mut self.start,
            WallEnd::End => &mut self.end,
        }
    }

    /// Every connection as (own end, partner end), start first.
    pub fn iter(&self) -> impl Iterator<Item = (WallEnd, &WallEndRef)> {
        WallEnd::BOTH
            .into_iter()
            .flat_map(move |end| self.at(end).iter().map(move |partner| (end, partner)))
    }

    pub fn is_empty(&self) -> bool {
        self.start.is_empty() && self.end.is_empty()
    }
}

/// The stored connections of the wall record `json`; none without `references.connections`.
/// `Err` if they are not an object of the lists `start` and `end`, each of entries with a
/// `wallRef` and an `end` of `start` or `end`.
pub(crate) fn wall_connections(json: &Value) -> Result<WallConnections, ()> {
    let Some(connections) = json.pointer("/references/connections") else {
        return Ok(WallConnections::default());
    };
    let connections = connections.as_object().ok_or(())?;
    let mut parsed = WallConnections::default();
    for (key, entries) in connections {
        let end = WallEnd::parse(key).ok_or(())?;
        for entry in entries.as_array().ok_or(())? {
            let wall_id = entry.get("wallRef").and_then(Value::as_str).ok_or(())?;
            let partner_end = entry
                .get("end")
                .and_then(Value::as_str)
                .and_then(WallEnd::parse)
                .ok_or(())?;
            parsed.at_mut(end).push(WallEndRef {
                wall_id: wall_id.to_string(),
                end: partner_end,
            });
        }
    }
    Ok(parsed)
}

/// Writes `connections` into the wall record `json`: `references.connections` in its
/// place, or added at the end of `references`; removed when there are none. A record
/// without a `references` object stays as it is.
fn set_wall_connections(json: &mut Value, connections: &WallConnections) {
    let Some(references) = json.get_mut("references").and_then(Value::as_object_mut) else {
        return;
    };
    if connections.is_empty() {
        references.remove("connections");
        return;
    }
    let mut stored = Map::new();
    for end in WallEnd::BOTH {
        let partners = connections.at(end);
        if !partners.is_empty() {
            let entries = partners
                .iter()
                .map(|partner| {
                    let mut entry = Map::new();
                    entry.insert("wallRef".into(), Value::from(partner.wall_id.as_str()));
                    entry.insert("end".into(), Value::from(partner.end.key()));
                    Value::Object(entry)
                })
                .collect();
            stored.insert(end.key().into(), Value::Array(entries));
        }
    }
    references.insert("connections".into(), Value::Object(stored));
}

/// The records of 3D Objects one change edits, as JSON, in the order they were first
/// edited. Each starts out as the record on the snapshot, or as the record of a new object
/// the change adds. Connections are edited here so that both walls stay in step.
pub(crate) struct RecordEdits<'a> {
    snapshot: &'a ProjectSnapshot,
    edited: Vec<EditedRecord>,
}

struct EditedRecord {
    entity_id: String,
    path: PathBuf,
    json: Value,
}

impl<'a> RecordEdits<'a> {
    pub(crate) fn new(snapshot: &'a ProjectSnapshot) -> Self {
        Self {
            snapshot,
            edited: Vec::new(),
        }
    }

    /// Adds the record `json` of the new 3D Object `entity_id` at `path`.
    pub(crate) fn add(&mut self, entity_id: &str, path: impl Into<PathBuf>, json: Value) {
        self.edited.push(EditedRecord {
            entity_id: entity_id.to_string(),
            path: path.into(),
            json,
        });
    }

    /// The record of the 3D Object `entity_id` for editing; `None` if there is no such
    /// object or its record is no JSON.
    pub(crate) fn object_mut(&mut self, entity_id: &str) -> Option<&mut Value> {
        let index = match self.position(entity_id) {
            Some(index) => index,
            None => {
                let object = self.snapshot.first_object(entity_id)?;
                let json = self.snapshot.record(object.record_path())?.json()?.clone();
                self.add(entity_id, object.record_path(), json);
                self.edited.len() - 1
            }
        };
        Some(&mut self.edited[index].json)
    }

    /// The connections of the wall `wall_id` as edited so far; none if it is no wall or
    /// they are unreadable.
    pub(crate) fn connections(&self, wall_id: &str) -> WallConnections {
        self.wall_json(wall_id)
            .and_then(|json| wall_connections(json).ok())
            .unwrap_or_default()
    }

    /// Connects the wall ends `a` and `b`, in both walls. A side that is no wall stays as
    /// it is, so validation reports the other side's connection to a missing wall.
    pub(crate) fn connect(&mut self, a: &WallEndRef, b: &WallEndRef) {
        self.edit_connections(a, |partners| {
            if !partners.contains(b) {
                partners.push(b.clone());
            }
        });
        self.edit_connections(b, |partners| {
            if !partners.contains(a) {
                partners.push(a.clone());
            }
        });
    }

    /// Dissolves the connection of the wall ends `a` and `b`, in both walls.
    pub(crate) fn disconnect(&mut self, a: &WallEndRef, b: &WallEndRef) {
        self.edit_connections(a, |partners| partners.retain(|other| other != b));
        self.edit_connections(b, |partners| partners.retain(|other| other != a));
    }

    /// Hands every connection of the wall end `from` over to the wall end `to`, in both
    /// walls: each partner names `to` in the place where it named `from`, and `to` gets the
    /// partners of `from` after its own, which keeps none.
    pub(crate) fn transfer_connections(&mut self, from: &WallEndRef, to: &WallEndRef) {
        let partners = self.connections(&from.wall_id).at(from.end).to_vec();
        for partner in &partners {
            self.edit_connections(partner, |ends| {
                for end in ends.iter_mut().filter(|end| *end == from) {
                    *end = to.clone();
                }
            });
        }
        self.edit_connections(from, Vec::clear);
        self.edit_connections(to, |ends| {
            for partner in partners {
                if !ends.contains(&partner) {
                    ends.push(partner);
                }
            }
        });
    }

    /// Dissolves, in both walls, each connection of the walls `wall_ids` (own end, partner
    /// end) as edited so far for which `dissolves` holds, e.g. to a partner that does not
    /// move along.
    pub(crate) fn dissolve_connections<'id>(
        &mut self,
        wall_ids: impl IntoIterator<Item = &'id str>,
        dissolves: impl Fn(&WallEndRef, &WallEndRef) -> bool,
    ) {
        for (own, partner) in self.connections_of(wall_ids) {
            if dissolves(&own, &partner) {
                self.disconnect(&own, &partner);
            }
        }
    }

    /// Removes every connection to the walls `wall_ids` from their partners outside
    /// `wall_ids`, which stay connected to nothing there; the records of `wall_ids`
    /// themselves stay as they are, e.g. because they are deleted.
    pub(crate) fn remove_connections_to(&mut self, wall_ids: &BTreeSet<&str>) {
        for (own, partner) in self.connections_of(wall_ids.iter().copied()) {
            if !wall_ids.contains(partner.wall_id.as_str()) {
                self.edit_connections(&partner, |partners| partners.retain(|other| *other != own));
            }
        }
    }

    /// A [`ProjectKernelError::InvalidChange`] „`what` comes later for arc walls“ if the
    /// wall `wall_id` runs on an arc (`placement.arcAngle` other than 0); `what` names the
    /// edit, e.g. „splitting wall-001“.
    pub(crate) fn refuse_arc(&self, wall_id: &str, what: &str) -> Result<(), ProjectKernelError> {
        let arc = self
            .wall_json(wall_id)
            .and_then(wall_arc_angle)
            .is_none_or(|angle| angle != 0.0);
        if arc && self.wall_json(wall_id).is_some() {
            return Err(ProjectKernelError::invalid_change(format!(
                "{what} comes later for arc walls"
            )));
        }
        Ok(())
    }

    /// The axis in plan of the wall `wall_id` as edited so far, `[[x, y]; 2]`. One that is
    /// no wall, or whose axis is unreadable or not in the project's coordinate frame, is a
    /// [`ProjectKernelError::InvalidChange`] naming it.
    pub(crate) fn plan_axis(&self, wall_id: &str) -> Result<[[f64; 2]; 2], ProjectKernelError> {
        let json = self.wall_json(wall_id).ok_or_else(|| {
            ProjectKernelError::invalid_change(format!("{wall_id} is no wall of the project"))
        })?;
        let frame = json
            .pointer("/placement/coordinateFrame")
            .and_then(Value::as_str);
        let [[start_x, start_y, _], [end_x, end_y, _]] = wall_axis(json)
            .filter(|_| frame == Some("project"))
            .ok_or_else(|| {
                ProjectKernelError::invalid_change(format!("{wall_id} has no axis in plan"))
            })?;
        Ok([[start_x, start_y], [end_x, end_y]])
    }

    /// Gives the axis point of the wall end `at` the plan position `point`; z stays. Nothing
    /// if the wall has no such axis point.
    pub(crate) fn set_plan_point(&mut self, at: &WallEndRef, point: [f64; 2]) {
        let Some(coordinates) = self
            .object_mut(&at.wall_id)
            .and_then(|json| json.pointer_mut("/placement/axis"))
            .and_then(Value::as_array_mut)
            .and_then(|axis| axis.get_mut(at.end.index()))
            .and_then(Value::as_array_mut)
        else {
            return;
        };
        for (coordinate, value) in coordinates.iter_mut().zip(point) {
            *coordinate = json_number(value);
        }
    }

    /// The edited records, in the order they were first edited.
    pub(crate) fn into_changed_records(self) -> Vec<ChangedRecord> {
        let snapshot = self.snapshot;
        self.edited
            .into_iter()
            .map(|record| {
                ChangedRecord::new(
                    snapshot,
                    record.path,
                    Some(format_project_record(&record.json)),
                )
            })
            .collect()
    }

    /// Every connection of the walls `wall_ids` as edited so far, as (own end, partner end),
    /// wall by wall, start first.
    fn connections_of<'id>(
        &self,
        wall_ids: impl IntoIterator<Item = &'id str>,
    ) -> Vec<(WallEndRef, WallEndRef)> {
        wall_ids
            .into_iter()
            .flat_map(|wall_id| {
                self.connections(wall_id)
                    .iter()
                    .map(|(end, partner)| {
                        let own = WallEndRef {
                            wall_id: wall_id.to_string(),
                            end,
                        };
                        (own, partner.clone())
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    /// Changes the list of wall ends `at` is connected to with `edit`; nothing if `at`'s
    /// wall is no wall, its connections are unreadable or `edit` changes nothing.
    fn edit_connections(&mut self, at: &WallEndRef, edit: impl FnOnce(&mut Vec<WallEndRef>)) {
        let Some(json) = self.wall_json(&at.wall_id) else {
            return;
        };
        let Ok(mut connections) = wall_connections(json) else {
            return;
        };
        let before = connections.clone();
        edit(connections.at_mut(at.end));
        if connections == before {
            return;
        }
        if let Some(json) = self.object_mut(&at.wall_id) {
            set_wall_connections(json, &connections);
        }
    }

    /// The record of the wall `wall_id` as edited so far, `None` if it is no wall.
    fn wall_json(&self, wall_id: &str) -> Option<&Value> {
        let json = match self.position(wall_id) {
            Some(index) => &self.edited[index].json,
            None => {
                let object = self.snapshot.first_object(wall_id)?;
                self.snapshot.record(object.record_path())?.json()?
            }
        };
        (json.get("type").and_then(Value::as_str) == Some("wall")).then_some(json)
    }

    fn position(&self, entity_id: &str) -> Option<usize> {
        self.edited
            .iter()
            .position(|record| record.entity_id == entity_id)
    }
}
