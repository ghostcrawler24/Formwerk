//! Applying a change: the one writing operation on an existing project.
//!
//! A change becomes a new project state in memory, built like a loaded project, and is
//! validated there. Only a state without Validation Error is written, all of its records or
//! none; a blocked change leaves every file unchanged. An already invalid project therefore
//! accepts no change until its errors are fixed. Validation Warnings never block.
//!
//! Checking a change (Prüfen ohne Anwenden) is the same up to writing: it works on a state in
//! memory and gives the state after it, on which the next change can be checked.

use std::path::{Path, PathBuf};

use crate::ai_access::{AiAccess, LockedForAi, change_ai_access, locked_for_ai};
use crate::cad_attribute_change::{CadAttributeEdit, change_cad_attributes};
use crate::cad_attributes::complete_cad_attributes;
use crate::change_summary::{ChangeEntry, change_summary};
use crate::connection::WallConnections;
use crate::corner_join::join_corners;
use crate::corner_move::{CornerMove, move_corner};
use crate::deletion::delete_objects;
use crate::layer_lock::locked_object_error;
use crate::moving::move_objects;
use crate::object_parameters::{ParameterSetting, change_object_parameters};
use crate::project_settings::change_project_settings;
use crate::reference_side_switch::switch_reference_sides;
use crate::restoration::{restore_records, undo_and_redo};
use crate::split_objects::split_objects;
use crate::storey_change::{StoreyEntry, change_storeys};
use crate::storey_move::move_to_storeys;
use crate::transform::{ObjectTransform, transform_objects};
use crate::wall_adjust::{WallAdjust, adjust_walls};
use crate::wall_creation::{WallChain, create_wall, create_walls};
use crate::wall_curve::{WallCurve, curve_wall};
use crate::wall_offset::offset_wall;
use crate::wall_split::{WallSplit, split_wall};
use crate::wall_trim::{WallTrim, trim_wall};
use crate::writing::write_changed_records;
use crate::{
    ProjectKernelError, ProjectSnapshot, RecordRestoration, ValidationDiagnostic, ValidationReport,
    ValidationSeverity, load_project, validate_project,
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
    /// „Schnittpunkt“: the two walls with these IDs, whose axes are not parallel in plan,
    /// are lengthened or shortened up to the intersection of their axes, each at its end
    /// nearer to it, and connected there. Not exactly two walls, an ID that is no wall,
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
    /// „Versetzen“: the wall `wall_id` goes `distance` metres across its axis, positive to
    /// its left (seen from its start to its end), in parallel or, on an arc, concentrically
    /// with the same arc angle; z and the thickness stay. Straight neighbours connected at
    /// its corners that are not parallel follow to the new intersection and stay connected;
    /// other connections whose ends part and T joints whose end leaves the reference line
    /// dissolve. A distance of 0 changes nothing. A distance that is not finite, an ID that
    /// is no wall, an axis of length zero and an arc offset onto its centre are an invalid
    /// change.
    OffsetWall { wall_id: String, distance: f64 },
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
    /// transformation in plan, e.g. „Drehen“ about a centre by an angle in degrees
    /// counter-clockwise (see [`crate::Transformation`]). As with „Verschieben“, only x and y
    /// of their axes change, rounded to 1e-9 m, the arc angle stays, their Subblocks go
    /// along unchanged, and a connection to a wall not transformed dissolves in both walls.
    /// A rotation by a multiple of 360° changes no record. With `copies` ≥ 1 the components
    /// stay and that many copies are written, copy `i` transformed `i` times, with new IDs
    /// and connected among themselves like the originals (see `transform.rs`). A Subblock
    /// alone, a component without an axis, an unknown ID and more than one mirrored copy
    /// are an invalid change.
    TransformObjects(ObjectTransform),
    /// „Stutzen“: the part of a straight wall around a point on it is cut off, between the
    /// nearest crossings of its reference line with the reference lines of other straight
    /// walls of its Base Storey, or from the nearest crossing up to its end (see
    /// `wall_trim.rs`). A middle piece leaves two walls, the second with a new ID, which
    /// takes over the connections of the old end and the windows and doors beyond it. A new
    /// end strictly between the ends of the crossing wall is connected to it as a T, one on
    /// an end of it as a corner. An ID that is no wall, an arc wall (comes later), a point
    /// not between the ends and no crossing wall are an invalid change; a window or door in
    /// the part cut off is blocked.
    TrimWall(WallTrim),
    /// „Teilen“: each wall of `entity_ids` (at least one) whose reference line the infinite
    /// line through the two points `line` (`[[x, y]; 2]` in metres) crosses, strictly
    /// between its ends, is split at each crossing; an arc wall where the line crosses its
    /// arc, each part with its share of the arc angle. The wall keeps its ID up to the first
    /// cut, each further part is a new wall with the same record. The rules at each cut are
    /// those of [`ProjectChange::SplitWall`]: the parts are connected there, the connections
    /// of the old end go over to the last part, windows and doors go into the part in which
    /// their centre lies. A wall the line does not cross stays. No ID, an ID that is no wall,
    /// a line of two same points and a line that crosses none of the walls are an invalid
    /// change; an opening that no longer fits into its part is blocked.
    SplitObjects {
        entity_ids: Vec<String>,
        line: [[f64; 2]; 2],
    },
    /// „Kante krümmen“: the wall runs on the arc through the two points of its axis and the
    /// point the change names; `placement.arcAngle` follows from the three, and a point on
    /// the chord makes the wall straight (the field goes). The axis points and the
    /// connections at its ends stay; a T joint on its body whose end no longer lies on the
    /// reference line dissolves. An ID that is no wall, an axis of length zero and a point on
    /// the line of the axis outside its ends are an invalid change; an opening that no longer
    /// fits is blocked.
    CurveWall(WallCurve),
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
    /// „Wände anlegen“: the new straight walls `walls` (at least one) in one change, in
    /// their order, each as with „Wand anlegen“ and with the connections it names. In an
    /// [`WallChain::Open`] or [`WallChain::Closed`] chain each wall's end is connected to the
    /// next one's start, closed the last one's end to the first one's start as well; ends
    /// that do not meet are a Validation Error. A closed chain of fewer than three walls is
    /// an invalid change. The method that drew them (Polywand, Rechteck) is not stored.
    CreateWalls {
        walls: Vec<NewWall>,
        chain: WallChain,
    },
    /// „Anpassen“: the straight walls `wall_ids` (at least one) are lengthened or shortened
    /// up to the line through the reference line of the straight wall `target_wall`, each at
    /// its end nearer to it, which is connected to the target as a T strictly between its
    /// ends, as a corner on one of its ends, else not at all (see `wall_adjust.rs`). A moved
    /// end leaves its connections. Walls parallel to the target stay as they are
    /// ([`crate::parallel_to_target`] names them). No wall, the target among them, an ID that
    /// is no wall and an arc wall (comes later) are an invalid change.
    AdjustWalls(WallAdjust),
    /// „AI Access ändern“ (#225): the 3D Objects `entity_ids` (at least one) get the AI
    /// Access `access`; see `ai_access.rs`. The AI cannot propose it.
    ChangeAiAccess {
        entity_ids: Vec<String>,
        access: AiAccess,
    },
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
    locked_for_ai: Vec<LockedForAi>,
}

impl ChangeOutcome {
    /// A blocked change with the validation `report`: nothing written, no Undo Step.
    fn blocked(report: ValidationReport) -> Self {
        Self {
            status: ChangeStatus::Blocked,
            report,
            changed_records: Vec::new(),
            new_entity_ids: Vec::new(),
            entries: Vec::new(),
            undo: None,
            redo: None,
            locked_for_ai: Vec::new(),
        }
    }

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

    /// The 3D Objects a change of the AI would change though they are locked for it (AI
    /// Access `locked` or a locked Layer, #225), in the order of its Change Entries: the
    /// kind of error that blocked it, each also an error of the report. Empty for an
    /// accepted change, a change of the user and a change of the AI blocked otherwise.
    pub fn locked_for_ai(&self) -> &[LockedForAi] {
        &self.locked_for_ai
    }
}

/// Applies `change` to the project in the folder `project`, as it is on disk now, as a change
/// of the user ([`ChangeSource::User`]).
///
/// The returned report always describes the project state with the change. An `Err` means the
/// project could not be read, the change is invalid (and was not validated) or could not be
/// written, not that it was blocked.
pub fn apply_change(
    project: impl AsRef<Path>,
    change: &ProjectChange,
) -> Result<ChangeOutcome, ProjectKernelError> {
    apply_change_from(project, change, &ChangeSource::User)
}

/// [`apply_change`] with the Herkunft `source` of the change: checks it like
/// [`check_change`] on the project as it is on disk now and writes the state after it only
/// when it is accepted.
pub fn apply_change_from(
    project: impl AsRef<Path>,
    change: &ProjectChange,
    source: &ChangeSource,
) -> Result<ChangeOutcome, ProjectKernelError> {
    let snapshot = load_project(project)?;
    let (outcome, _) = check_change(&snapshot, change, source)?.into_parts();
    if outcome.status == ChangeStatus::Accepted {
        write_changed_records(snapshot.root(), &outcome.changed_records)?;
    }
    Ok(outcome)
}

/// Where a change comes from: the Herkunft, which [`apply_change_from`] and [`check_change`]
/// take.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChangeSource {
    /// The user, through the UI or any other way than the AI.
    User,
    /// The AI, with the IDs of the Project Entities the user allowed it to change once
    /// („einmalig erlauben“): neither their AI Access nor their locked Layer blocks it
    /// (`ai_access.rs`, #225).
    Ai { allowed_once: Vec<String> },
}

/// Result of [`check_change`]: the outcome [`apply_change`] would give, and the project
/// state after the change in memory when it is accepted.
#[derive(Debug, Clone)]
pub struct ChangeCheck {
    outcome: ChangeOutcome,
    after: Option<ProjectSnapshot>,
}

impl ChangeCheck {
    /// A blocked change with the validation `report`, without a state after it.
    fn blocked(report: ValidationReport) -> Self {
        Self {
            outcome: ChangeOutcome::blocked(report),
            after: None,
        }
    }

    /// The same [`ChangeOutcome`] as [`apply_change`] on a project folder with this state,
    /// with status, report, changed records, Change Entries and Undo/Redo.
    pub fn outcome(&self) -> &ChangeOutcome {
        &self.outcome
    }

    /// The project state with the change, built in memory as if it had been loaded after
    /// applying it; `None` when blocked. The next change of a sequence is checked on it, a
    /// blocked one leaves the state before.
    pub fn after(&self) -> Option<&ProjectSnapshot> {
        self.after.as_ref()
    }

    pub fn into_parts(self) -> (ChangeOutcome, Option<ProjectSnapshot>) {
        (self.outcome, self.after)
    }
}

/// Prüfen ohne Anwenden: checks `change` with the Herkunft `source` on the project state
/// `snapshot` exactly as [`apply_change_from`] does, without writing anything.
///
/// An `Err` means the change is invalid (and was not validated), not that it was blocked.
pub fn check_change(
    snapshot: &ProjectSnapshot,
    change: &ProjectChange,
    source: &ChangeSource,
) -> Result<ChangeCheck, ProjectKernelError> {
    let (new_entity_ids, changed_records) = match change {
        ProjectChange::CreateWall(wall) => create_wall(snapshot, wall),
        ProjectChange::MoveObjects { entity_ids, offset } => {
            move_objects(snapshot, entity_ids, *offset).map(|records| (Vec::new(), records))
        }
        ProjectChange::MoveCorner(corner_move) => {
            move_corner(snapshot, corner_move).map(|records| (Vec::new(), records))
        }
        ProjectChange::SplitWall(split) => split_wall(snapshot, split),
        ProjectChange::DeleteObjects(ids) => {
            delete_objects(snapshot, ids).map(|records| (Vec::new(), records))
        }
        ProjectChange::ChangeObjectParameters {
            entity_ids,
            settings,
        } => change_object_parameters(snapshot, entity_ids, settings)
            .map(|records| (Vec::new(), records)),
        ProjectChange::ChangeProjectSettings(settings) => {
            change_project_settings(snapshot, settings).map(|records| (Vec::new(), records))
        }
        ProjectChange::ChangeCadAttributes(edits) => change_cad_attributes(snapshot, edits),
        ProjectChange::JoinCorners(wall_ids) => {
            join_corners(snapshot, wall_ids).map(|records| (Vec::new(), records))
        }
        ProjectChange::ChangeStoreys(storeys) => change_storeys(snapshot, storeys),
        ProjectChange::SwitchReferenceSides(wall_ids) => {
            switch_reference_sides(snapshot, wall_ids).map(|records| (Vec::new(), records))
        }
        ProjectChange::OffsetWall { wall_id, distance } => {
            offset_wall(snapshot, wall_id, *distance).map(|records| (Vec::new(), records))
        }
        ProjectChange::MoveToStoreys {
            entity_ids,
            storeys,
            copy,
        } => move_to_storeys(snapshot, entity_ids, storeys, *copy),
        ProjectChange::TransformObjects(transform) => transform_objects(snapshot, transform),
        ProjectChange::TrimWall(trim) => trim_wall(snapshot, trim),
        ProjectChange::SplitObjects { entity_ids, line } => {
            split_objects(snapshot, entity_ids, *line)
        }
        ProjectChange::CurveWall(curve) => {
            curve_wall(snapshot, curve).map(|records| (Vec::new(), records))
        }
        ProjectChange::RestoreRecords(restorations) => {
            restore_records(snapshot, restorations).map(|records| (Vec::new(), records))
        }
        ProjectChange::CompleteCadAttributes => Ok((Vec::new(), complete_cad_attributes(snapshot))),
        ProjectChange::CreateWalls { walls, chain } => create_walls(snapshot, walls, *chain),
        ProjectChange::AdjustWalls(adjust) => {
            adjust_walls(snapshot, adjust).map(|records| (Vec::new(), records))
        }
        ProjectChange::ChangeAiAccess { entity_ids, access } => {
            change_ai_access(snapshot, entity_ids, *access).map(|records| (Vec::new(), records))
        }
    }?;

    let after = snapshot.with_changes(&changed_records);
    let report = validate_project(&after);
    let blocked = match change {
        ProjectChange::CompleteCadAttributes => adds_errors(&validate_project(snapshot), &report),
        _ => !report.is_success(),
    };
    if blocked {
        return Ok(ChangeCheck::blocked(report));
    }

    let entries = change_summary(snapshot, &after, &report).into_entries();
    match source {
        ChangeSource::User => {
            if let Some(error) = locked_object_error(change, snapshot, &after, &entries) {
                return Ok(ChangeCheck::blocked(report.with_error(error)));
            }
        }
        ChangeSource::Ai { allowed_once } => {
            let locked = locked_for_ai(change, snapshot, &after, &entries, allowed_once);
            if !locked.is_empty() {
                let (locked, errors): (Vec<_>, Vec<_>) = locked.into_iter().unzip();
                let report = errors
                    .into_iter()
                    .fold(report, ValidationReport::with_error);
                let mut check = ChangeCheck::blocked(report);
                check.outcome.locked_for_ai = locked;
                return Ok(check);
            }
        }
    }
    let (undo, redo) = undo_and_redo(&changed_records);
    Ok(ChangeCheck {
        outcome: ChangeOutcome {
            status: ChangeStatus::Accepted,
            report,
            changed_records,
            new_entity_ids,
            entries,
            undo: Some(undo),
            redo: Some(redo),
            locked_for_ai: Vec::new(),
        },
        after: Some(after),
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
