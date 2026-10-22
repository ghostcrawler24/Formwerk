//! Applying a change: the one writing operation on an existing project.
//!
//! A change becomes a new project state in memory, built like a loaded project, and is
//! validated there. Only a state without Validation Error is written, all of its records or
//! none; a blocked change leaves every file unchanged. An already invalid project therefore
//! accepts no change until its errors are fixed. Validation Warnings never block.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::cad_attribute_change::{CadAttributeEdit, change_cad_attributes};
use crate::cad_attributes::{complete_cad_attributes, wall_layer};
use crate::change_summary::{ChangeEntry, change_summary};
use crate::connection::{RecordEdits, WallConnections, WallEndRef};
use crate::corner_join::join_corners;
use crate::corner_move::{CornerMove, move_corner};
use crate::deletion::delete_objects;
use crate::id_counters::IdAssignment;
use crate::moving::move_objects;
use crate::object_parameters::{ParameterSetting, change_object_parameters, write_new_wall};
use crate::project_settings::change_project_settings;
use crate::reference_side_switch::switch_reference_sides;
use crate::representation::block_record_path;
use crate::restoration::{restore_records, undo_and_redo};
use crate::storey_change::{StoreyEntry, change_storeys};
use crate::storey_move::move_to_storeys;
use crate::transform::{ObjectTransform, transform_objects};
use crate::validation::RECORD_SCHEMA_VERSION;
use crate::wall_split::{WallSplit, split_wall};
use crate::writing::write_changed_records;
use crate::{
    ProjectKernelError, ProjectSnapshot, RecordRestoration, Storey, ValidationDiagnostic,
    ValidationReport, ValidationSeverity, load_project, validate_project,
};

/// A change to a project, one variant per kind of change.
#[derive(Debug, Clone, PartialEq)]
pub enum ProjectChange {
    /// „Wand anlegen“: a new straight wall standing on a Storey.
    CreateWall(NewWall),
    /// „Verschieben“: the 3D Objects `entity_ids` (at least one) move by `offset`, `[dx, dy]`
    /// in metres in plan. Movable are components with an axis in the project's coordinate
    /// frame, i.e. walls; their Subblocks move with them, unchanged. A Subblock alone, a
    /// component without an axis or an unknown ID is an invalid change.
    MoveObjects {
        entity_ids: Vec<String>,
        offset: [f64; 2],
    },
    /// „Ecke verschieben“ (Strecken): one end of a wall's axis goes to a target point in
    /// plan, the other end and z stay; windows and doors keep their distance from the start
    /// of the axis. The wall ends connected to the moved end go along and stay connected; at
    /// the target the moved ends are connected to the wall ends the change names. An ID that
    /// is no wall is an invalid change; a wall of length zero, an opening that no longer fits
    /// or a wall end to connect to that does not lie at the target is blocked.
    MoveCorner(CornerMove),
    /// „Wand teilen“: a new point on the axis of a wall, at a distance from its start between
    /// its ends, goes to a target point beside the line of the axis. The wall keeps its ID
    /// and runs from its start to the target; a new wall with the same record runs from the
    /// target to the old end. Both are connected at the target, the connections of the old
    /// end go over to the new wall, and at the target both are connected to the wall ends
    /// the change names. Windows and doors whose centre lies beyond the new point go into
    /// the new wall. An ID that is no wall, an arc wall (comes later), a distance not between
    /// the ends and a target on the line of the axis (no new corner) are an invalid change; an opening that no
    /// longer fits into its half or a wall end to connect to that does not lie at the
    /// target is blocked.
    SplitWall(WallSplit),
    /// „Löschen“: the 3D Objects with these IDs, together with every 3D Object that sits
    /// in one of them through `references.hostRef`, at any depth.
    DeleteObjects(Vec<String>),
    /// „Einstellungen ändern“: the components `entity_ids` (at least one) get the values of
    /// `settings` for those parameters of their Main Node's parameter list (see
    /// [`crate::parameter_list`]) and keep every other field, unknown ones and their order
    /// included. A new Reference Side keeps the body where it is: the axis moves across to
    /// the new reference line, as with „Bezugsseite umschalten“. A thickness or an Assembly
    /// replaces the other; a new thickness keeps the axis, and so the Subblocks stay. A value
    /// the project may not have (e.g. a thickness of zero) is a Validation Error; an unknown
    /// ID, a component without a parameter list, an unknown key, a value of the wrong kind
    /// and a parameter whose condition does not hold afterwards are an invalid change.
    ChangeObjectParameters {
        entity_ids: Vec<String>,
        settings: Vec<ParameterSetting>,
    },
    /// „Projekt-Einstellungen ändern“: `project.json` gets the values of these parameters of
    /// the Project Settings (see [`crate::project_settings_parameter_list`]) and keeps every
    /// other field. No component record changes, whatever the units. A value the project
    /// may not have (e.g. 9 decimals) is a Validation Error; an unknown key, a value of the
    /// wrong kind or an option the list does not have, and an empty project name are an
    /// invalid change.
    ChangeProjectSettings(Vec<ParameterSetting>),
    /// „Attribute ändern“: the edits, in their order, of entries of the CAD Attributes under
    /// `cad/`, of any kinds, as one change over every file it touches (see
    /// [`crate::cad_attribute_parameter_list`]). A new entry gets the next ID of its kind,
    /// in [`ChangeOutcome::new_entity_ids`]. Deleting an entry that is still used is
    /// blocked by the reference that no longer resolves. An unknown ID, an unknown key and
    /// a value of the wrong kind are an invalid change.
    ChangeCadAttributes(Vec<CadAttributeEdit>),
    /// „Ecken zusammenfügen“: the two walls with these IDs, whose axes are not parallel in
    /// plan, are lengthened or shortened up to the intersection of their axes, each at its
    /// end nearer to it, and connected there. Not exactly two walls, an ID that is no wall,
    /// an arc wall (comes later) and parallel axes are an invalid change.
    JoinCorners(Vec<String>),
    /// „Geschosse ändern“: the complete new list of Storeys, in any order. An entry without
    /// ID is a new Storey, a Storey missing from the list is deleted; the 3D Objects on a
    /// Storey with a new elevation follow it.
    ChangeStoreys(Vec<StoreyEntry>),
    /// „Bezugsseite umschalten“: each of these walls (at least one) goes to the next
    /// Reference Side, `left`, `center`, `right`, then `left` again, and its axis to the new
    /// reference line, so that its body stays where it is. Its L corners and T joints stay:
    /// the connected ends go along their axes to where the reference lines cross now. An ID that is no wall, or a wall
    /// without readable parameters or with an axis of length zero, is an invalid change.
    SwitchReferenceSides(Vec<String>),
    /// „Auf Geschoss verschieben“ (`copy` false) of the 3D Objects `entity_ids` (at least
    /// one) to the one Storey in `storeys`, or „Auf Geschoss kopieren“ (`copy` true) to each
    /// Storey in `storeys` (at least one). The plan stays; `references.baseStorey` names the
    /// new Storey, the z of the axis is its elevation plus `parameters.baseOffset`, and a
    /// `references.topStorey` goes up or down by as many Storeys in the order of
    /// `storeys.json`. Subblocks go with their host. Moving dissolves the connections to
    /// walls that do not go along, and a component on that Storey already stays as it is.
    /// Copies get new IDs, in [`ChangeOutcome::new_entity_ids`], and the copies on one Storey
    /// are connected among themselves as their originals are. An unknown ID or Storey, a
    /// Subblock without its host, not exactly one Storey to move to and a Top Storey that
    /// has no Storey to go to are an invalid change.
    MoveToStoreys {
        entity_ids: Vec<String>,
        storeys: Vec<String>,
        copy: bool,
    },
    /// „Transformieren“: the 3D Objects `entity_ids` (at least one) go through one
    /// transformation in plan, for now „Drehen“ about a centre by an angle in degrees
    /// counter-clockwise (see [`crate::Transformation`]). As with „Verschieben“, only x and y
    /// of their axes change, rounded to 1e-9 m, the arc angle stays, their Subblocks go
    /// along unchanged, and a connection to a wall not transformed dissolves in both walls.
    /// A rotation by a multiple of 360° changes no record. A Subblock alone, a component
    /// without an axis, an unknown ID and copies (which come later) are an invalid change.
    TransformObjects(ObjectTransform),
    /// „Wiederherstellen“, for Rückgängig and Wiederholen: each record gets its target text
    /// back, once every file on disk has the expected text. Every accepted change comes with
    /// both of its own ([`ChangeOutcome::undo`], [`ChangeOutcome::redo`]).
    RestoreRecords(Vec<RecordRestoration>),
    /// „CAD-Attribute ergänzen“ for a project from M1 or M2: without any file under `cad/`
    /// it gets the standard set of a new project, and every 3D Object without `layerRef`
    /// gets the Layer „Wand“ (else the first Layer). A project that has both stays as it is.
    /// It mends errors and makes none: other Validation Errors the project has already do
    /// not block it, only one it would add.
    CompleteCadAttributes,
}

/// Input of „Wand anlegen“, in metres.
#[derive(Debug, Clone, PartialEq)]
pub struct NewWall {
    /// ID of the Base Storey. Its elevation is the z coordinate of both axis points.
    pub base_storey: String,
    /// Start point of the axis in plan, `[x, y]`.
    pub start: [f64; 2],
    /// End point of the axis in plan, `[x, y]`.
    pub end: [f64; 2],
    /// The parameters of the wall's Main Node, by the keys of its parameter list (see
    /// [`crate::parameter_list`]), written in this order, e.g. `height` and `thickness`, or
    /// `structure` `assembly` with `assemblyRef`. Without `referenceSide` the axis is the
    /// centre line; without `layerRef` the wall goes on the Layer „Wand“, else on the first.
    /// An unknown key, a value of the wrong kind or a parameter whose condition does not
    /// hold is an invalid change; a value the project may not have is blocked.
    pub parameters: Vec<ParameterSetting>,
    /// The wall ends the new wall is connected to at its start and at its end, and the walls
    /// on whose body its ends lie (T). The kernel writes each connection into both walls; an
    /// end that does not meet its partner in plan, or does not lie on the reference line of
    /// the through wall between its ends, or a partner that is no wall, is a Validation
    /// Error.
    pub connections: WallConnections,
}

/// Whether a change reached the project folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeStatus {
    /// The new state has no Validation Error and was written.
    Accepted,
    /// The new state has a Validation Error; no file was changed.
    Blocked,
}

/// A Project Record that a change creates, replaces or deletes, with its text before and
/// after the change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedRecord {
    path: PathBuf,
    before: Option<String>,
    after: Option<String>,
}

impl ChangedRecord {
    /// The record at `path` (relative to the project folder, joined with `/`) that a change
    /// gives the text `after`, `None` to delete it; its text before is the one on
    /// `snapshot`, `None` if it has no such record.
    pub(crate) fn new(
        snapshot: &ProjectSnapshot,
        path: impl Into<PathBuf>,
        after: Option<String>,
    ) -> Self {
        let path = path.into();
        Self {
            before: snapshot
                .record(&path)
                .map(|record| record.text().to_string()),
            path,
            after,
        }
    }

    /// Path relative to the project folder, joined with `/`.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Text before the change; `None` for a new record.
    pub fn before(&self) -> Option<&str> {
        self.before.as_deref()
    }

    /// Text after the change; `None` for a deleted record.
    pub fn after(&self) -> Option<&str> {
        self.after.as_deref()
    }
}

/// Result of [`apply_change`].
#[derive(Debug, Clone, PartialEq)]
pub struct ChangeOutcome {
    status: ChangeStatus,
    report: ValidationReport,
    changed_records: Vec<ChangedRecord>,
    new_entity_ids: Vec<String>,
    entries: Vec<ChangeEntry>,
    undo: Option<ProjectChange>,
    redo: Option<ProjectChange>,
}

impl ChangeOutcome {
    pub fn status(&self) -> ChangeStatus {
        self.status
    }

    /// Validation of the project state with the change, whether accepted or blocked.
    pub fn report(&self) -> &ValidationReport {
        &self.report
    }

    /// Every Project Record the change created, replaced or deleted, with its text before
    /// and after; for „Wand anlegen“ the object record, then the records of the walls it is
    /// connected to, then `id-counters.json`; for „Wand teilen“ the wall, the new wall, the
    /// walls connected to them anew, the openings at their new place, their old records,
    /// then `id-counters.json`; for
    /// „Löschen“ the deleted records by path, then `id-counters.json` if a counter goes up.
    /// Empty when blocked.
    pub fn changed_records(&self) -> &[ChangedRecord] {
        &self.changed_records
    }

    /// IDs assigned to new Project Entities. Empty when blocked, because nothing was created.
    pub fn new_entity_ids(&self) -> &[String] {
        &self.new_entity_ids
    }

    /// Change Entries of an accepted change, as [`crate::summarize_project_change`] gives
    /// them for the project before and after it: one entry per Project Entity it created,
    /// updated or deleted, also for Rückgängig and Wiederholen. Empty when blocked.
    pub fn entries(&self) -> &[ChangeEntry] {
        &self.entries
    }

    /// Rückgängig of an accepted change: [`ProjectChange::RestoreRecords`], which expects
    /// every changed record with its text after the change and gives it its text from
    /// before, except `id-counters.json`, so no ID counter goes back. `None` when blocked.
    pub fn undo(&self) -> Option<&ProjectChange> {
        self.undo.as_ref()
    }

    /// Wiederholen of an accepted change after [`Self::undo`]: [`ProjectChange::RestoreRecords`]
    /// the other way round. `None` when blocked.
    pub fn redo(&self) -> Option<&ProjectChange> {
        self.redo.as_ref()
    }
}

/// Applies `change` to the project in the folder `project`, as it is on disk now.
///
/// The returned report always describes the project state with the change. An `Err` means the
/// project could not be read, the change is invalid (and was not validated) or could not be
/// written, not that it was blocked.
pub fn apply_change(
    project: impl AsRef<Path>,
    change: &ProjectChange,
) -> Result<ChangeOutcome, ProjectKernelError> {
    let snapshot = load_project(project)?;
    let (new_entity_ids, changed_records) = match change {
        ProjectChange::CreateWall(wall) => create_wall(&snapshot, wall),
        ProjectChange::MoveObjects { entity_ids, offset } => {
            move_objects(&snapshot, entity_ids, *offset).map(|records| (Vec::new(), records))
        }
        ProjectChange::MoveCorner(corner_move) => {
            move_corner(&snapshot, corner_move).map(|records| (Vec::new(), records))
        }
        ProjectChange::SplitWall(split) => split_wall(&snapshot, split),
        ProjectChange::DeleteObjects(ids) => {
            delete_objects(&snapshot, ids).map(|records| (Vec::new(), records))
        }
        ProjectChange::ChangeObjectParameters {
            entity_ids,
            settings,
        } => change_object_parameters(&snapshot, entity_ids, settings)
            .map(|records| (Vec::new(), records)),
        ProjectChange::ChangeProjectSettings(settings) => {
            change_project_settings(&snapshot, settings).map(|records| (Vec::new(), records))
        }
        ProjectChange::ChangeCadAttributes(edits) => change_cad_attributes(&snapshot, edits),
        ProjectChange::JoinCorners(wall_ids) => {
            join_corners(&snapshot, wall_ids).map(|records| (Vec::new(), records))
        }
        ProjectChange::ChangeStoreys(storeys) => change_storeys(&snapshot, storeys),
        ProjectChange::SwitchReferenceSides(wall_ids) => {
            switch_reference_sides(&snapshot, wall_ids).map(|records| (Vec::new(), records))
        }
        ProjectChange::MoveToStoreys {
            entity_ids,
            storeys,
            copy,
        } => move_to_storeys(&snapshot, entity_ids, storeys, *copy),
        ProjectChange::TransformObjects(transform) => transform_objects(&snapshot, transform),
        ProjectChange::RestoreRecords(restorations) => {
            restore_records(&snapshot, restorations).map(|records| (Vec::new(), records))
        }
        ProjectChange::CompleteCadAttributes => {
            Ok((Vec::new(), complete_cad_attributes(&snapshot)))
        }
    }?;

    let after = snapshot.with_changes(&changed_records);
    let report = validate_project(&after);
    let blocked = match change {
        ProjectChange::CompleteCadAttributes => adds_errors(&validate_project(&snapshot), &report),
        _ => !report.is_success(),
    };
    if blocked {
        return Ok(ChangeOutcome {
            status: ChangeStatus::Blocked,
            report,
            changed_records: Vec::new(),
            new_entity_ids: Vec::new(),
            entries: Vec::new(),
            undo: None,
            redo: None,
        });
    }

    let entries = change_summary(&snapshot, &after, &report).into_entries();
    write_changed_records(snapshot.root(), &changed_records)?;
    let (undo, redo) = undo_and_redo(&changed_records);
    Ok(ChangeOutcome {
        status: ChangeStatus::Accepted,
        report,
        changed_records,
        new_entity_ids,
        entries,
        undo: Some(undo),
        redo: Some(redo),
    })
}

/// Whether the report `after` has an error that the report `before` lacks, compared by path
/// and message.
fn adds_errors(before: &ValidationReport, after: &ValidationReport) -> bool {
    let key = |diagnostic: &ValidationDiagnostic| {
        (
            diagnostic.path().map(Path::to_path_buf),
            diagnostic.message().to_string(),
        )
    };
    let known = before
        .diagnostics_of(ValidationSeverity::Error)
        .map(key)
        .collect::<std::collections::BTreeSet<_>>();
    after
        .diagnostics_of(ValidationSeverity::Error)
        .any(|diagnostic| !known.contains(&key(diagnostic)))
}

/// „Wand anlegen“: the ID of the new wall, its object record, the records of the walls it
/// is connected to, each with the connection back, and `id-counters.json` with the counter
/// of the ID. An unknown Base Storey gives z = 0.0; validation then blocks the wall for its
/// missing Storey. Numbers that are not finite are written as `null`, which validation
/// blocks as well. The parameters go into the record as [`NewWall::parameters`] says; without
/// `layerRef` the wall goes on the Layer „Wand“, else on the first Layer, and without any
/// Layer it has no `layerRef`, which validation blocks.
fn create_wall(
    snapshot: &ProjectSnapshot,
    wall: &NewWall,
) -> Result<(Vec<String>, Vec<ChangedRecord>), ProjectKernelError> {
    let mut ids = IdAssignment::new(snapshot);
    let id = ids.next_id("wall");
    let z = snapshot
        .first_storey(&wall.base_storey)
        .map_or(0.0, Storey::elevation);
    let [start_x, start_y] = wall.start;
    let [end_x, end_y] = wall.end;

    let mut json = serde_json::to_value(WallRecordJson {
        id: &id,
        record_schema_version: RECORD_SCHEMA_VERSION,
        record_type: "wall",
        role: "block",
        name: "Wand",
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
    write_new_wall(snapshot, &mut json, &id, &wall.parameters)?;
    let mut edits = RecordEdits::new(snapshot);
    edits.add(&id, block_record_path(&id), json);
    for (end, partner) in wall.connections.iter() {
        let own = WallEndRef {
            wall_id: id.clone(),
            end,
        };
        edits.connect(&own, partner);
    }
    for (end, through) in wall.connections.on_bodies() {
        let own = WallEndRef {
            wall_id: id.clone(),
            end,
        };
        edits.connect_to_body(&own, through);
    }
    for butting in &wall.connections.body {
        edits.connect_to_body(butting, &id);
    }
    let mut records = edits.into_changed_records();
    records.extend(ids.changed_record());
    Ok((vec![id], records))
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
