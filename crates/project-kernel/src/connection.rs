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
//! At a T joint the end of a wall meets the body of another wall, the through wall: the
//! butting end names its partner with `end: "body"`, and the through wall lists the butting
//! end under `body`:
//!
//! ```json
//! "connections": { "end": [{ "wallRef": "wall-001", "end": "body" }] }
//! "connections": { "body": [{ "wallRef": "wall-002", "end": "end" }] }
//! ```
//!
//! The end lies on the reference line of the through wall, strictly between its ends
//! ([`on_reference_line`]). An end without connections has no list, a wall without any has
//! no `connections`; under an end the connections to ends come before those to bodies.
//! Changes edit connections through [`RecordEdits`], which keeps both walls in step.

use std::collections::BTreeSet;
use std::path::PathBuf;

use serde_json::{Map, Value};

use crate::axis_arc::AxisArc;
use crate::component::component_module;
use crate::component::placement::CoordinateFrame;
use crate::component::slab::outline::write_old_outline;
use crate::component_kind::ComponentKind;
use crate::host_chain::with_hosted;
use crate::numerical_interpretation::{json_number, round_coordinate, wall_arc_angle, wall_axis};
use crate::representation::{block_folder_path, block_record_path, subblock_file_name};
use crate::validation::CONNECTION_TOLERANCE;
use crate::writing::format_project_record;
use crate::{ChangedRecord, Object3d, ProjectKernelError, ProjectSnapshot};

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

impl WallEndRef {
    /// The end `end` of the wall `wall_id`.
    pub(crate) fn new(wall_id: &str, end: WallEnd) -> Self {
        Self {
            wall_id: wall_id.to_string(),
            end,
        }
    }
}

/// The wall ends each end of one wall is connected to (L), the walls on whose body each of
/// its ends lies (T, as the butting wall) and the wall ends on its own body (T, as the
/// through wall).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WallConnections {
    pub start: Vec<WallEndRef>,
    pub end: Vec<WallEndRef>,
    /// IDs of the walls whose body the start butts against.
    pub start_on_body: Vec<String>,
    /// IDs of the walls whose body the end butts against.
    pub end_on_body: Vec<String>,
    /// The ends of other walls that butt against the body of this one.
    pub body: Vec<WallEndRef>,
}

impl WallConnections {
    /// The wall ends `end` is connected to.
    pub fn at(&self, end: WallEnd) -> &[WallEndRef] {
        match end {
            WallEnd::Start => &self.start,
            WallEnd::End => &self.end,
        }
    }

    pub(crate) fn at_mut(&mut self, end: WallEnd) -> &mut Vec<WallEndRef> {
        match end {
            WallEnd::Start => &mut self.start,
            WallEnd::End => &mut self.end,
        }
    }

    /// IDs of the walls whose body `end` butts against.
    pub fn on_body(&self, end: WallEnd) -> &[String] {
        match end {
            WallEnd::Start => &self.start_on_body,
            WallEnd::End => &self.end_on_body,
        }
    }

    pub(crate) fn on_body_mut(&mut self, end: WallEnd) -> &mut Vec<String> {
        match end {
            WallEnd::Start => &mut self.start_on_body,
            WallEnd::End => &mut self.end_on_body,
        }
    }

    /// Every connection of an end to an end as (own end, partner end), start first.
    pub fn iter(&self) -> impl Iterator<Item = (WallEnd, &WallEndRef)> {
        WallEnd::BOTH
            .into_iter()
            .flat_map(move |end| self.at(end).iter().map(move |partner| (end, partner)))
    }

    /// Every connection of an end to the body of another wall as (own end, ID of that
    /// wall), start first.
    pub fn on_bodies(&self) -> impl Iterator<Item = (WallEnd, &str)> {
        WallEnd::BOTH.into_iter().flat_map(move |end| {
            self.on_body(end)
                .iter()
                .map(move |through| (end, through.as_str()))
        })
    }

    /// IDs of every wall connected to this one, in any way, each as often as it is named.
    pub fn partner_ids(&self) -> impl Iterator<Item = &str> {
        self.iter()
            .map(|(_, partner)| partner.wall_id.as_str())
            .chain(self.on_bodies().map(|(_, through)| through))
            .chain(self.body.iter().map(|partner| partner.wall_id.as_str()))
    }

    pub fn is_empty(&self) -> bool {
        self.start.is_empty()
            && self.end.is_empty()
            && self.start_on_body.is_empty()
            && self.end_on_body.is_empty()
            && self.body.is_empty()
    }
}

/// The stored connections of the wall record `json`; none without `references.connections`.
/// `Err` if they are not an object of the lists `start`, `end` and `body`, each of entries
/// with a `wallRef` and an `end` of `start` or `end`, or `body` under `start` and `end`.
pub(crate) fn wall_connections(json: &Value) -> Result<WallConnections, ()> {
    let Some(connections) = json.pointer("/references/connections") else {
        return Ok(WallConnections::default());
    };
    let connections = connections.as_object().ok_or(())?;
    let mut parsed = WallConnections::default();
    for (key, entries) in connections {
        let own = match key.as_str() {
            "body" => None,
            key => Some(WallEnd::parse(key).ok_or(())?),
        };
        for entry in entries.as_array().ok_or(())? {
            let wall_id = entry
                .get("wallRef")
                .and_then(Value::as_str)
                .ok_or(())?
                .to_string();
            let partner_end = entry.get("end").and_then(Value::as_str).ok_or(())?;
            match (own, partner_end) {
                (Some(own), "body") => parsed.on_body_mut(own).push(wall_id),
                (own, partner_end) => {
                    let partner = WallEndRef {
                        wall_id,
                        end: WallEnd::parse(partner_end).ok_or(())?,
                    };
                    match own {
                        Some(own) => parsed.at_mut(own).push(partner),
                        None => parsed.body.push(partner),
                    }
                }
            }
        }
    }
    Ok(parsed)
}

/// Whether `point` (plan, metres) lies on the reference line (the axis) of the wall record
/// `through`, strictly between its ends, within [`CONNECTION_TOLERANCE`]: where the end of a
/// wall at a T joint must lie. On an arc wall the reference line is the arc.
pub(crate) fn on_reference_line(point: [f64; 2], through: &Value) -> bool {
    let Some([[start_x, start_y, _], [end_x, end_y, _]]) = wall_axis(through) else {
        return false;
    };
    let (start, end) = ([start_x, start_y], [end_x, end_y]);
    let (along, across, length) =
        match AxisArc::new(start, end, wall_arc_angle(through).unwrap_or(0.0)) {
            Some(arc) => {
                let (along, across) = arc.locate(point);
                (along, across, arc.length())
            }
            None => {
                let length = (end[0] - start[0]).hypot(end[1] - start[1]);
                if length == 0.0 {
                    return false;
                }
                let direction = [(end[0] - start[0]) / length, (end[1] - start[1]) / length];
                let offset = [point[0] - start[0], point[1] - start[1]];
                (
                    offset[0] * direction[0] + offset[1] * direction[1],
                    direction[0] * offset[1] - direction[1] * offset[0],
                    length,
                )
            }
        };
    round_coordinate(across.abs()) <= CONNECTION_TOLERANCE
        && round_coordinate(along) > CONNECTION_TOLERANCE
        && round_coordinate(length - along) > CONNECTION_TOLERANCE
}

/// The record `object` without `references.connections`.
pub(crate) fn without_connections(object: &Value) -> Value {
    let mut object = object.clone();
    if let Some(references) = object.get_mut("references").and_then(Value::as_object_mut) {
        references.shift_remove("connections");
    }
    object
}

/// Whether the 3D Object `json` is of a kind whose components can be connected to one
/// another ([`ComponentModule::has_connections`](crate::component::ComponentModule::has_connections)).
pub(crate) fn has_connections(json: &Value) -> bool {
    component_module(&ComponentKind::of_record(json)).is_some_and(|module| module.has_connections())
}

/// Renames the walls the wall record `json` is connected to, for a copy: each connection to
/// a wall for which `renamed` gives a new ID names that one instead, every other connection
/// is removed. Nothing if the kind of `json` has no connections or they are unreadable.
pub(crate) fn rename_connections(json: &mut Value, renamed: impl Fn(&str) -> Option<String>) {
    if !has_connections(json) {
        return;
    }
    let Ok(connections) = wall_connections(json) else {
        return;
    };
    let ends = |ends: &[WallEndRef]| {
        ends.iter()
            .filter_map(|partner| {
                Some(WallEndRef {
                    wall_id: renamed(&partner.wall_id)?,
                    end: partner.end,
                })
            })
            .collect::<Vec<_>>()
    };
    let walls = |walls: &[String]| {
        walls
            .iter()
            .filter_map(|wall_id| renamed(wall_id))
            .collect::<Vec<_>>()
    };
    let copied = WallConnections {
        start: ends(&connections.start),
        end: ends(&connections.end),
        start_on_body: walls(&connections.start_on_body),
        end_on_body: walls(&connections.end_on_body),
        body: ends(&connections.body),
    };
    if copied != connections {
        set_wall_connections(json, &copied);
    }
}

/// Writes `connections` into the wall record `json`: `references.connections` in its
/// place, or added at the end of `references`; removed when there are none. A record
/// without a `references` object stays as it is.
pub(crate) fn set_wall_connections(json: &mut Value, connections: &WallConnections) {
    let Some(references) = json.get_mut("references").and_then(Value::as_object_mut) else {
        return;
    };
    if connections.is_empty() {
        references.remove("connections");
        return;
    }
    let entry = |wall_ref: &str, end: &str| {
        let mut entry = Map::new();
        entry.insert("wallRef".into(), Value::from(wall_ref));
        entry.insert("end".into(), Value::from(end));
        Value::Object(entry)
    };
    let mut stored = Map::new();
    for end in WallEnd::BOTH {
        let entries: Vec<Value> = connections
            .at(end)
            .iter()
            .map(|partner| entry(&partner.wall_id, partner.end.key()))
            .chain(
                connections
                    .on_body(end)
                    .iter()
                    .map(|through| entry(through, "body")),
            )
            .collect();
        if !entries.is_empty() {
            stored.insert(end.key().into(), Value::Array(entries));
        }
    }
    if !connections.body.is_empty() {
        let entries = connections
            .body
            .iter()
            .map(|partner| entry(&partner.wall_id, partner.end.key()))
            .collect();
        stored.insert("body".into(), Value::Array(entries));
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
    /// Where the record was before [`RecordEdits::move_chain`] moved it.
    moved_from: Option<PathBuf>,
    json: Value,
}

impl<'a> RecordEdits<'a> {
    pub(crate) fn new(snapshot: &'a ProjectSnapshot) -> Self {
        Self {
            snapshot,
            edited: Vec::new(),
        }
    }

    /// The project state whose records are edited.
    pub(crate) fn snapshot(&self) -> &'a ProjectSnapshot {
        self.snapshot
    }

    /// Adds the record `json` of the new 3D Object `entity_id` at `path`; a slab in the old
    /// format is written as an outline (US 78).
    pub(crate) fn add(&mut self, entity_id: &str, path: impl Into<PathBuf>, mut json: Value) {
        write_old_outline(&mut json);
        self.edited.push(EditedRecord {
            entity_id: entity_id.to_string(),
            path: path.into(),
            moved_from: None,
            json,
        });
    }

    /// Puts the record of the Subblock `object` and those of all that sits in it, at any depth,
    /// into the folder of the Block `block_id`, where every Subblock of a Block lies flat
    /// (ADR 0022), each under its file name, one that was a Block itself (`object.json`) under
    /// its ID; their old files are deleted. Nothing in the records changes: `role` and
    /// `references` of `object` are up to the caller. A record in that folder already is left
    /// alone. The one way a change takes a chain of hosts to another Block.
    pub(crate) fn move_into_folder_of(&mut self, object: &Object3d, block_id: &str) {
        self.move_chain(object, |object| {
            block_folder_path(
                block_id,
                &subblock_file_name(object.id(), object.record_path()),
            )
        });
    }

    /// Like [`RecordEdits::move_into_folder_of`], but `object` becomes the Block (#642): its
    /// record is the `object.json` of its own folder, with all that sits in it beside it.
    pub(crate) fn move_into_own_folder(&mut self, object: &Object3d) {
        let block_id = object.id();
        self.move_chain(object, |object| {
            if object.id() == block_id {
                block_record_path(block_id)
            } else {
                block_folder_path(
                    block_id,
                    &subblock_file_name(object.id(), object.record_path()),
                )
            }
        });
    }

    /// Moves the records of `object` and of all that sits in it to the path `path_of` gives.
    fn move_chain(&mut self, object: &Object3d, path_of: impl Fn(&Object3d) -> PathBuf) {
        for object in with_hosted(self.snapshot, object) {
            let old_path = object.record_path();
            let path = path_of(object);
            if path == old_path || self.object_mut(object.id()).is_none() {
                continue;
            }
            if let Some(index) = self.position(object.id()) {
                let record = &mut self.edited[index];
                record.path = path;
                record.moved_from = Some(old_path.to_path_buf());
            }
        }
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

    /// The record of the slab `slab_id` for editing, for the changes on a slab („Aussparung
    /// anlegen“, „Umriss bearbeiten“, „Gefälle“); an ID that is no slab is a
    /// [`ProjectKernelError::InvalidChange`] „<ID> is no slab“.
    pub(crate) fn slab_mut(&mut self, slab_id: &str) -> Result<&mut Value, ProjectKernelError> {
        if self
            .snapshot
            .first_object(slab_id)
            .is_none_or(|object| object.kind() != &ComponentKind::Slab)
        {
            return Err(ProjectKernelError::invalid_change(format!(
                "{slab_id} is no slab"
            )));
        }
        Ok(self
            .object_mut(slab_id)
            .expect("a slab of the snapshot has a JSON record"))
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

    /// Connects the wall end `end` to the body of the wall `through` (T), in both walls. A
    /// side that is no wall stays as it is, so validation reports the other side's
    /// connection to a missing wall.
    pub(crate) fn connect_to_body(&mut self, end: &WallEndRef, through: &str) {
        self.edit_on_body(end, |throughs| {
            if !throughs.iter().any(|other| other == through) {
                throughs.push(through.to_string());
            }
        });
        self.edit_body(through, |ends| {
            if !ends.contains(end) {
                ends.push(end.clone());
            }
        });
    }

    /// Dissolves the T joint of the wall end `end` and the body of `through`, in both walls.
    pub(crate) fn disconnect_from_body(&mut self, end: &WallEndRef, through: &str) {
        self.edit_on_body(end, |throughs| throughs.retain(|other| other != through));
        self.edit_body(through, |ends| ends.retain(|other| other != end));
    }

    /// Dissolves, in both walls, each T joint of the walls `wall_ids`, as the butting or the
    /// through wall, as edited so far for which `dissolves(butting end, through wall)`
    /// holds, e.g. one whose partner does not move along.
    pub(crate) fn dissolve_tees<'id>(
        &mut self,
        wall_ids: impl IntoIterator<Item = &'id str>,
        dissolves: impl Fn(&WallEndRef, &str) -> bool,
    ) {
        for (end, through) in self.tees_of(wall_ids) {
            if dissolves(&end, &through) {
                self.disconnect_from_body(&end, &through);
            }
        }
    }

    /// Dissolves, in both walls, each T joint of the walls `wall_ids` as edited so far
    /// whose end no longer lies on the reference line of the through wall between its
    /// ends, e.g. because one of them has moved.
    pub(crate) fn dissolve_detached_tees<'id>(
        &mut self,
        wall_ids: impl IntoIterator<Item = &'id str>,
    ) {
        for (end, through) in self.tees_of(wall_ids) {
            let point = self
                .wall_json(&end.wall_id)
                .and_then(wall_axis)
                .map(|axis| axis[end.end.index()]);
            let attached = match (point, self.wall_json(&through)) {
                (Some([x, y, _]), Some(through_json)) => on_reference_line([x, y], through_json),
                // A missing side is up to validation.
                _ => true,
            };
            if !attached {
                self.disconnect_from_body(&end, &through);
            }
        }
    }

    /// Hands every connection of the wall end `from` over to the wall end `to`, in both
    /// walls: each partner names `to` in the place where it named `from`, and `to` gets the
    /// partners of `from` after its own, which keeps none. The same goes for the bodies
    /// `from` butts against.
    pub(crate) fn transfer_connections(&mut self, from: &WallEndRef, to: &WallEndRef) {
        let throughs = self.connections(&from.wall_id).on_body(from.end).to_vec();
        for through in &throughs {
            self.edit_body(through, |ends| {
                for end in ends.iter_mut().filter(|end| *end == from) {
                    *end = to.clone();
                }
            });
        }
        self.edit_on_body(from, Vec::clear);
        self.edit_on_body(to, |ends| {
            for through in throughs {
                if !ends.contains(&through) {
                    ends.push(through);
                }
            }
        });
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

    /// Swaps the roles of start and end of the walls `wall_ids` in every connection, in both
    /// walls, e.g. because their axes were reversed: each of them keeps under `start` what
    /// it kept under `end` and the other way round, at an end and at a T joint alike, and
    /// every partner, among them or not, names the other end of theirs where it named one.
    pub(crate) fn swap_ends(&mut self, wall_ids: &BTreeSet<&str>) {
        let swapped = |end: &mut WallEndRef| {
            if wall_ids.contains(end.wall_id.as_str()) {
                end.end = match end.end {
                    WallEnd::Start => WallEnd::End,
                    WallEnd::End => WallEnd::Start,
                };
            }
        };
        let mut partners = BTreeSet::<String>::new();
        for wall_id in wall_ids {
            partners.extend(self.connections(wall_id).partner_ids().map(str::to_string));
        }
        for wall_id in wall_ids {
            partners.remove(*wall_id);
            self.edit_wall_connections(wall_id, |connections| {
                std::mem::swap(&mut connections.start, &mut connections.end);
                std::mem::swap(&mut connections.start_on_body, &mut connections.end_on_body);
                for end in connections
                    .start
                    .iter_mut()
                    .chain(&mut connections.end)
                    .chain(&mut connections.body)
                {
                    swapped(end);
                }
            });
        }
        for partner in &partners {
            self.edit_wall_connections(partner, |connections| {
                for end in connections
                    .start
                    .iter_mut()
                    .chain(&mut connections.end)
                    .chain(&mut connections.body)
                {
                    swapped(end);
                }
            });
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
        for (end, through) in self.tees_of(wall_ids.iter().copied()) {
            if !wall_ids.contains(end.wall_id.as_str()) {
                self.edit_on_body(&end, |throughs| throughs.retain(|other| *other != through));
            }
            if !wall_ids.contains(through.as_str()) {
                self.edit_body(&through, |ends| ends.retain(|other| *other != end));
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
        let frame = CoordinateFrame::of(json);
        let [[start_x, start_y, _], [end_x, end_y, _]] = wall_axis(json)
            .filter(|_| frame == Some(CoordinateFrame::Project))
            .ok_or_else(|| {
                ProjectKernelError::invalid_change(format!("{wall_id} has no axis in plan"))
            })?;
        Ok([[start_x, start_y], [end_x, end_y]])
    }

    /// `placement.arcAngle` of the wall `wall_id` as edited so far, 0 for a straight wall;
    /// `None` if it is no wall or the angle is unreadable.
    pub(crate) fn arc_angle(&self, wall_id: &str) -> Option<f64> {
        self.wall_json(wall_id).and_then(wall_arc_angle)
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

    /// The edited records, in the order they were first edited, then the old files of those that
    /// moved, deleted.
    pub(crate) fn into_changed_records(self) -> Vec<ChangedRecord> {
        let snapshot = self.snapshot;
        let mut deleted = Vec::new();
        let mut records = Vec::new();
        for record in self.edited {
            records.push(ChangedRecord::new(
                snapshot,
                record.path,
                Some(format_project_record(&record.json)),
            ));
            if let Some(old_path) = record.moved_from {
                deleted.push(ChangedRecord::new(snapshot, old_path, None));
            }
        }
        records.extend(deleted);
        records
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

    /// Every T joint of the walls `wall_ids`, as the butting or the through wall, as edited
    /// so far, as (butting end, ID of the through wall), each once, in the order found.
    fn tees_of<'id>(
        &self,
        wall_ids: impl IntoIterator<Item = &'id str>,
    ) -> Vec<(WallEndRef, String)> {
        let mut tees: Vec<(WallEndRef, String)> = Vec::new();
        for wall_id in wall_ids {
            let connections = self.connections(wall_id);
            let found = connections
                .on_bodies()
                .map(|(end, through)| {
                    let end = WallEndRef {
                        wall_id: wall_id.to_string(),
                        end,
                    };
                    (end, through.to_string())
                })
                .chain(
                    connections
                        .body
                        .iter()
                        .map(|end| (end.clone(), wall_id.to_string())),
                );
            for tee in found {
                if !tees.contains(&tee) {
                    tees.push(tee);
                }
            }
        }
        tees
    }

    /// Changes the list of wall ends `at` is connected to with `edit`; nothing if `at`'s
    /// wall is no wall, its connections are unreadable or `edit` changes nothing.
    fn edit_connections(&mut self, at: &WallEndRef, edit: impl FnOnce(&mut Vec<WallEndRef>)) {
        self.edit_wall_connections(&at.wall_id, |connections| edit(connections.at_mut(at.end)));
    }

    /// Changes the list of walls whose body `at` butts against with `edit`.
    fn edit_on_body(&mut self, at: &WallEndRef, edit: impl FnOnce(&mut Vec<String>)) {
        self.edit_wall_connections(&at.wall_id, |connections| {
            edit(connections.on_body_mut(at.end));
        });
    }

    /// Changes the list of wall ends on the body of the wall `wall_id` with `edit`.
    fn edit_body(&mut self, wall_id: &str, edit: impl FnOnce(&mut Vec<WallEndRef>)) {
        self.edit_wall_connections(wall_id, |connections| edit(&mut connections.body));
    }

    /// Changes the connections of the wall `wall_id` with `edit`; nothing if it is no wall,
    /// its connections are unreadable or `edit` changes nothing.
    fn edit_wall_connections(&mut self, wall_id: &str, edit: impl FnOnce(&mut WallConnections)) {
        let Some(json) = self.wall_json(wall_id) else {
            return;
        };
        let Ok(mut connections) = wall_connections(json) else {
            return;
        };
        let before = connections.clone();
        edit(&mut connections);
        if connections == before {
            return;
        }
        if let Some(json) = self.object_mut(wall_id) {
            set_wall_connections(json, &connections);
        }
    }

    /// The record of the wall `wall_id` as edited so far, `None` if it is no wall.
    /// The record of the 3D Object `entity_id` as edited so far, e.g. to copy it as a
    /// transformation leaves it; `None` if there is no such object or its record is no JSON.
    pub(crate) fn object(&self, entity_id: &str) -> Option<&Value> {
        match self.position(entity_id) {
            Some(index) => Some(&self.edited[index].json),
            None => {
                let object = self.snapshot.first_object(entity_id)?;
                self.snapshot.record(object.record_path())?.json()
            }
        }
    }

    fn wall_json(&self, wall_id: &str) -> Option<&Value> {
        self.object(wall_id)
            .filter(|json| ComponentKind::of_record(json) == ComponentKind::Wall)
    }

    fn position(&self, entity_id: &str) -> Option<usize> {
        self.edited
            .iter()
            .position(|record| record.entity_id == entity_id)
    }
}
