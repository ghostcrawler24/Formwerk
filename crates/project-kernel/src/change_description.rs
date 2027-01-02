//! Befehls-Beschreibung (#264): what the kernel knows of each command of [`ProjectChange`],
//! in one place. Its title (the name of its Undo Step, e.g. „Wand anlegen“), the start of
//! its message when blocked („Die Wand wurde nicht angelegt“), its check (the new IDs and
//! the changed records on a project state), which Validation Errors block it, and whether
//! the locks leave it alone (gesperrter Layer `layer_lock.rs`, AI Access `ai_access.rs`).
//!
//! „Änderung prüfen“ ([`crate::check_change`]), the locks, the orchestrator and the AI's
//! proposals read it; a new command is one arm of [`ProjectChange::describe`], and the
//! `match` there has no wildcard, so the compiler asks for it.

use std::collections::BTreeSet;
use std::path::Path;

use crate::ai_access::{AiAccess, change_ai_access};
use crate::block_move::move_into_block;
use crate::cad_attribute_change::{change_cad_attributes, change_opening_types};
use crate::cad_attributes::complete_cad_attributes;
use crate::clipboard::paste;
use crate::comment_thread::{
    create_comment, link_comment_to_issue, reply_to_comment, resolve_comment,
};
use crate::corner_join::join_corners;
use crate::corner_move::move_corner;
use crate::deletion::delete_objects;
use crate::door_creation::create_door;
use crate::floor_plan_view::create_floor_plan_view;
use crate::merge::take_over_from_branch;
use crate::moving::move_objects;
use crate::note::{change_note, create_note, delete_note};
use crate::object_parameters::change_object_parameters;
use crate::opening_fit::fit_openings;
use crate::opening_flip::{OpeningFlipKind, flip_openings};
use crate::opening_move::move_openings;
use crate::opening_multiply::multiply_opening;
use crate::opening_rehost::rehost_opening;
use crate::opening_type_values::{reset_to_type, save_as_type, take_into_type};
use crate::part_promotion::{demote_part, promote_part};
use crate::project_settings::change_project_settings;
use crate::record_replacement::replace_records;
use crate::reference_side_switch::switch_reference_sides;
use crate::restoration::restore_records;
use crate::saved_view::{
    change_saved_view, create_saved_view, delete_saved_view, duplicate_saved_view,
    rename_saved_view, save_as_combination,
};
use crate::slab_creation::create_slab;
use crate::slab_cutout::create_slab_cutout;
use crate::slab_edit::edit_slab_outline;
use crate::slab_from_walls::create_slab_from_walls;
use crate::slab_slope::edit_slab_slope;
use crate::split_objects::split_objects;
use crate::stair_creation::create_stair;
use crate::storey_change::change_storeys;
use crate::storey_move::move_to_storeys;
use crate::transform::{Transformation, transform_objects};
use crate::view_override::{reset_view_overrides, set_view_override};
use crate::walking_line_edit::edit_walking_line;
use crate::wall_adjust::adjust_walls;
use crate::wall_creation::{create_wall, create_walls};
use crate::wall_curve::curve_wall;
use crate::wall_offset::offset_wall;
use crate::wall_split::split_wall;
use crate::wall_trim::trim_wall;
use crate::window_creation::create_window;
use crate::{
    ChangedRecord, ProjectChange, ProjectKernelError, ProjectSnapshot, ValidationDiagnostic,
    ValidationReport, ValidationRuns, ValidationSeverity,
};

/// The description of one change, as [`ProjectChange::describe`] gives it.
pub struct ChangeDescription<'c> {
    title: &'static str,
    proposal_title: Option<&'static str>,
    failure: &'static str,
    exempt_from_locks: bool,
    receiving_host: Option<&'c str>,
    moved: &'c [String],
    blocking: Blocking,
    check: Box<Check<'c>>,
}

/// The check of a change on a project state, bound to the data of its variant.
type Check<'c> = dyn Fn(&ProjectSnapshot) -> Result<ChangeWork, ProjectKernelError> + 'c;

/// What a change does on a project state before it is validated: the IDs it gives new
/// Project Entities, in [`crate::ChangeOutcome::new_entity_ids`], and the records it creates,
/// replaces or deletes.
pub(crate) struct ChangeWork {
    pub(crate) new_entity_ids: Vec<String>,
    pub(crate) changed_records: Vec<ChangedRecord>,
}

impl From<Vec<ChangedRecord>> for ChangeWork {
    /// A change that gives no new IDs.
    fn from(changed_records: Vec<ChangedRecord>) -> Self {
        Self {
            new_entity_ids: Vec::new(),
            changed_records,
        }
    }
}

impl From<(Vec<String>, Vec<ChangedRecord>)> for ChangeWork {
    fn from((new_entity_ids, changed_records): (Vec<String>, Vec<ChangedRecord>)) -> Self {
        Self {
            new_entity_ids,
            changed_records,
        }
    }
}

/// Which Validation Errors of the state after a change block it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Blocking {
    /// Any of them.
    AnyError,
    /// Only one the state before lacks: a change that mends errors and makes none.
    NewError,
}

impl<'c> ChangeDescription<'c> {
    /// The command `title` with the start of its message `failure`, which `check` does on a
    /// project state; blocked by any Validation Error, and the locks apply.
    fn new<W: Into<ChangeWork>>(
        title: &'static str,
        failure: &'static str,
        check: impl Fn(&ProjectSnapshot) -> Result<W, ProjectKernelError> + 'c,
    ) -> Self {
        Self {
            title,
            proposal_title: None,
            failure,
            exempt_from_locks: false,
            receiving_host: None,
            moved: &[],
            blocking: Blocking::AnyError,
            check: Box::new(move |snapshot| check(snapshot).map(Into::into)),
        }
    }

    /// The same, but it puts the 3D Objects `moved` into the 3D Object `host`, without one out
    /// of theirs: the locks hold for that one too, though its record stays (#642), and those
    /// for the AI also for the hosts they leave.
    fn into_host(mut self, moved: &'c [String], host: Option<&'c str>) -> Self {
        self.moved = moved;
        self.receiving_host = host;
        self
    }

    /// The same, but the locks leave it alone: it changes no 3D Object in the model.
    fn exempt(mut self) -> Self {
        self.exempt_from_locks = true;
        self
    }

    /// The same, but an entry of an AI Change Set for it is named `title`, not like its
    /// command.
    fn proposed_as(mut self, title: &'static str) -> Self {
        self.proposal_title = Some(title);
        self
    }

    /// The same, but only a Validation Error the project lacks before blocks it.
    fn blocked_by_new_errors(mut self) -> Self {
        self.blocking = Blocking::NewError;
        self
    }

    /// The name of its command and of its Undo Step, e.g. „Wand anlegen“.
    pub fn title(&self) -> &'static str {
        self.title
    }

    /// The name of an entry of an AI Change Set for it, in the chat, the result for the AI
    /// and the Provenance Log: its title, but „Transformieren“ for a transformation without
    /// copies and „Saved View ändern“ for new settings of a Saved View.
    pub fn proposal_title(&self) -> &'static str {
        self.proposal_title.unwrap_or(self.title)
    }

    /// The start of its message when blocked, before the Validation Errors, e.g. „Die Wand
    /// wurde nicht angelegt“.
    pub fn failure(&self) -> &'static str {
        self.failure
    }

    /// Whether the locks leave it alone, a locked Layer (#171) and AI Access (#225):
    /// Wiederherstellen, CAD-Attribute ergänzen, Attribute ändern, AI Access ändern and
    /// Kommentar anlegen, which change no 3D Object in the model.
    pub fn exempt_from_locks(&self) -> bool {
        self.exempt_from_locks
    }

    /// The 3D Object it puts components into (see [`ChangeDescription::into_host`]).
    pub(crate) fn receiving_host(&self) -> Option<&str> {
        self.receiving_host
    }

    /// The 3D Objects it puts into that one or out of theirs.
    pub(crate) fn moved(&self) -> &[String] {
        self.moved
    }

    /// Its check on the project state `snapshot`: its new IDs and changed records. An `Err`
    /// means the change is invalid.
    pub(crate) fn check(
        &self,
        snapshot: &ProjectSnapshot,
    ) -> Result<ChangeWork, ProjectKernelError> {
        (self.check)(snapshot)
    }

    /// Whether the validation `report` of the state after it blocks it on `before`, which is
    /// one of `runs` if it has to be validated for that.
    pub(crate) fn blocks(
        &self,
        before: &ProjectSnapshot,
        report: &ValidationReport,
        runs: &mut ValidationRuns,
    ) -> bool {
        match self.blocking {
            Blocking::AnyError => !report.is_success(),
            Blocking::NewError => adds_errors(&runs.validate(before, Some(report)), report),
        }
    }
}

impl ProjectChange {
    /// Its description: title, failure, check and how it is blocked (see the module).
    pub fn describe(&self) -> ChangeDescription<'_> {
        match self {
            Self::CreateWall(wall) => ChangeDescription::new(
                "Wand anlegen",
                "Die Wand wurde nicht angelegt",
                move |snapshot| create_wall(snapshot, wall),
            ),
            Self::MoveObjects { entity_ids, offset } => ChangeDescription::new(
                "Verschieben",
                "Die Bauteile wurden nicht verschoben",
                move |snapshot| move_objects(snapshot, entity_ids, *offset),
            ),
            Self::MoveCorner(corner_move) => ChangeDescription::new(
                "Ecke verschieben",
                "Die Ecke wurde nicht verschoben",
                move |snapshot| move_corner(snapshot, corner_move),
            ),
            Self::SplitWall(split) => ChangeDescription::new(
                "Wand teilen",
                "Die Wand wurde nicht geteilt",
                move |snapshot| split_wall(snapshot, split),
            ),
            Self::DeleteObjects(ids) => ChangeDescription::new(
                "Löschen",
                "Die Bauteile wurden nicht gelöscht",
                move |snapshot| delete_objects(snapshot, ids),
            )
            .blocked_by_new_errors(),
            Self::ChangeObjectParameters {
                entity_ids,
                settings,
            } => ChangeDescription::new(
                "Einstellungen ändern",
                "Die Einstellungen wurden nicht geändert",
                move |snapshot| change_object_parameters(snapshot, entity_ids, settings),
            ),
            Self::ChangeProjectSettings(settings) => ChangeDescription::new(
                "Projekt-Einstellungen ändern",
                "Die Projekt-Einstellungen wurden nicht geändert",
                move |snapshot| change_project_settings(snapshot, settings),
            ),
            Self::ChangeCadAttributes(edits) => ChangeDescription::new(
                "Attribute ändern",
                "Die Attribute wurden nicht geändert",
                move |snapshot| change_cad_attributes(snapshot, edits),
            )
            .exempt(),
            Self::JoinCorners(wall_ids) => ChangeDescription::new(
                "Schnittpunkt",
                "Die Wände wurden nicht zum Schnittpunkt geführt",
                move |snapshot| join_corners(snapshot, wall_ids),
            ),
            Self::ChangeStoreys(storeys) => ChangeDescription::new(
                "Geschosse ändern",
                "Die Geschosse wurden nicht geändert",
                move |snapshot| change_storeys(snapshot, storeys),
            ),
            Self::SwitchReferenceSides(wall_ids) => ChangeDescription::new(
                "Bezugsseite ändern",
                "Die Bezugsseite wurde nicht geändert",
                move |snapshot| switch_reference_sides(snapshot, wall_ids),
            ),
            Self::OffsetWall { wall_id, distance } => ChangeDescription::new(
                "Versetzen",
                "Die Wand wurde nicht versetzt",
                move |snapshot| offset_wall(snapshot, wall_id, *distance),
            ),
            Self::MoveToStoreys {
                entity_ids,
                storeys,
                copy,
            } => {
                let (title, failure) = if *copy {
                    (
                        "Auf Geschoss kopieren",
                        "Die Auswahl wurde nicht auf die Geschosse kopiert",
                    )
                } else {
                    (
                        "Auf Geschoss verschieben",
                        "Die Auswahl wurde nicht auf das Geschoss verschoben",
                    )
                };
                ChangeDescription::new(title, failure, move |snapshot| {
                    move_to_storeys(snapshot, entity_ids, storeys, *copy)
                })
            }
            Self::TransformObjects(transform) => {
                let (title, failure) = match transform.transformation {
                    _ if transform.copies > 0 => ("Kopieren", "Die Bauteile wurden nicht kopiert"),
                    Transformation::Move { .. } => {
                        ("Verschieben", "Die Bauteile wurden nicht verschoben")
                    }
                    Transformation::Rotate { .. } => {
                        ("Drehen", "Die Bauteile wurden nicht gedreht")
                    }
                    Transformation::Raise { .. } => ("Erhöhen", "Die Bauteile wurden nicht erhöht"),
                    Transformation::Mirror { .. } => {
                        ("Spiegeln", "Die Bauteile wurden nicht gespiegelt")
                    }
                };
                let description = ChangeDescription::new(title, failure, move |snapshot| {
                    transform_objects(snapshot, transform)
                });
                if transform.copies > 0 {
                    description
                } else {
                    description.proposed_as("Transformieren")
                }
            }
            Self::TrimWall(trim) => ChangeDescription::new(
                "Stutzen",
                "Die Wand wurde nicht gestutzt",
                move |snapshot| trim_wall(snapshot, trim),
            ),
            Self::SplitObjects { entity_ids, line } => ChangeDescription::new(
                "Teilen",
                "Die Bauteile wurden nicht geteilt",
                move |snapshot| split_objects(snapshot, entity_ids, *line),
            ),
            Self::CurveWall(curve) => ChangeDescription::new(
                "Kante krümmen",
                "Die Kante wurde nicht gekrümmt",
                move |snapshot| curve_wall(snapshot, curve),
            ),
            Self::RestoreRecords(restorations) => ChangeDescription::new(
                "Wiederherstellen",
                "Die Records wurden nicht wiederhergestellt",
                move |snapshot| restore_records(snapshot, restorations),
            )
            .exempt(),
            Self::CompleteCadAttributes => ChangeDescription::new(
                "CAD-Attribute ergänzen",
                "Die CAD-Attribute wurden nicht ergänzt",
                |snapshot| Ok::<_, ProjectKernelError>(complete_cad_attributes(snapshot)),
            )
            .exempt()
            .blocked_by_new_errors(),
            Self::CreateWalls { walls, chain } => ChangeDescription::new(
                "Wände anlegen",
                "Die Wände wurden nicht angelegt",
                move |snapshot| create_walls(snapshot, walls, *chain),
            ),
            Self::AdjustWalls(adjust) => ChangeDescription::new(
                "Anpassen",
                "Die Wände wurden nicht angepasst",
                move |snapshot| adjust_walls(snapshot, adjust),
            ),
            Self::ChangeAiAccess { entity_ids, access } => {
                let (title, failure) = match access {
                    AiAccess::Locked => (
                        "Für KI sperren",
                        "Die Bauteile wurden nicht für die KI gesperrt",
                    ),
                    AiAccess::Free => (
                        "Für KI freigeben",
                        "Die Bauteile wurden nicht für die KI freigegeben",
                    ),
                };
                ChangeDescription::new(title, failure, move |snapshot| {
                    change_ai_access(snapshot, entity_ids, *access)
                })
                .exempt()
            }
            Self::ReplaceRecords(replacements) => ChangeDescription::new(
                "Records ersetzen",
                "Die Records wurden nicht ersetzt",
                move |snapshot| replace_records(snapshot, replacements),
            )
            .blocked_by_new_errors(),
            Self::CreateSlab(slab) => ChangeDescription::new(
                "Decke anlegen",
                "Die Decke wurde nicht angelegt",
                move |snapshot| create_slab(snapshot, slab),
            ),
            Self::CreateSlabCutout(cutout) => ChangeDescription::new(
                "Aussparung anlegen",
                "Die Aussparung wurde nicht angelegt",
                move |snapshot| create_slab_cutout(snapshot, cutout),
            ),
            Self::EditSlabOutline(edit) => {
                let (title, failure) = edit.operation.title_and_failure();
                ChangeDescription::new(title, failure, move |snapshot| {
                    edit_slab_outline(snapshot, edit)
                })
            }
            Self::CreateSlabFromWalls(from_walls) => {
                let (title, failure) = if from_walls.slab_id.is_some() {
                    (
                        "Aussparung aus Wänden",
                        "Die Aussparung wurde nicht angelegt",
                    )
                } else {
                    ("Decke aus Wänden", "Die Decke wurde nicht angelegt")
                };
                ChangeDescription::new(title, failure, move |snapshot| {
                    create_slab_from_walls(snapshot, from_walls)
                })
            }
            Self::EditSlabSlope(edit) => {
                let (title, failure) = edit.operation.title_and_failure();
                ChangeDescription::new(title, failure, move |snapshot| {
                    edit_slab_slope(snapshot, edit)
                })
            }
            Self::Paste { clipboard, storey } => ChangeDescription::new(
                "Einfügen",
                "Die Bauteile wurden nicht eingefügt",
                move |snapshot| paste(snapshot, clipboard, storey),
            ),
            Self::CreateWindow(window) => ChangeDescription::new(
                "Fenster anlegen",
                "Das Fenster wurde nicht angelegt",
                move |snapshot| create_window(snapshot, window),
            ),
            Self::MoveOpenings(moves) => ChangeDescription::new(
                "Öffnung verschieben",
                "Die Öffnung wurde nicht verschoben",
                move |snapshot| move_openings(snapshot, moves),
            )
            .blocked_by_new_errors(),
            Self::MultiplyOpening(multiply) => ChangeDescription::new(
                "Öffnung multiplizieren",
                "Die Öffnung wurde nicht multipliziert",
                move |snapshot| multiply_opening(snapshot, multiply),
            ),
            Self::RehostOpening(rehost) => ChangeDescription::new(
                "Öffnung in andere Wand verschieben",
                "Die Öffnung wurde nicht in die andere Wand verschoben",
                move |snapshot| rehost_opening(snapshot, rehost),
            )
            .blocked_by_new_errors(),
            Self::CreateDoor(door) => ChangeDescription::new(
                "Tür anlegen",
                "Die Tür wurde nicht angelegt",
                move |snapshot| create_door(snapshot, door),
            ),
            Self::FitOpenings(ids) => ChangeDescription::new(
                "In Wand einpassen",
                "Die Öffnung wurde nicht in die Wand eingepasst",
                move |snapshot| fit_openings(snapshot, ids),
            )
            .blocked_by_new_errors(),
            Self::FlipOpenings(flip) => match flip.flip {
                OpeningFlipKind::Hinge => ChangeDescription::new(
                    "Links/rechts spiegeln",
                    "Die Öffnung wurde nicht gespiegelt",
                    move |snapshot| flip_openings(snapshot, flip),
                ),
                OpeningFlipKind::Swing => ChangeDescription::new(
                    "Aufschlag wechseln",
                    "Der Aufschlag wurde nicht gewechselt",
                    move |snapshot| flip_openings(snapshot, flip),
                ),
            },
            Self::ResetToType(value) => ChangeDescription::new(
                "Auf Typ zurücksetzen",
                "Der Wert wurde nicht auf den Typ zurückgesetzt",
                move |snapshot| reset_to_type(snapshot, value),
            ),
            Self::TakeIntoType(value) => ChangeDescription::new(
                "In Typ übernehmen",
                "Der Wert wurde nicht in den Typ übernommen",
                move |snapshot| take_into_type(snapshot, value),
            ),
            Self::SaveAsType(save) => ChangeDescription::new(
                "Als Typ speichern",
                "Der Typ wurde nicht gespeichert",
                move |snapshot| save_as_type(snapshot, save),
            ),
            Self::CreateComment(comment) => ChangeDescription::new(
                "Kommentar anlegen",
                "Der Kommentar wurde nicht angelegt",
                move |snapshot| create_comment(snapshot, comment),
            )
            .exempt()
            .blocked_by_new_errors(),
            Self::ReplyToComment(reply) => ChangeDescription::new(
                "Antworten",
                "Die Antwort wurde nicht gespeichert",
                move |snapshot| reply_to_comment(snapshot, reply),
            )
            .exempt()
            .blocked_by_new_errors(),
            Self::ResolveComment(resolution) => ChangeDescription::new(
                if resolution.resolved {
                    "Kommentar erledigen"
                } else {
                    "Kommentar wieder öffnen"
                },
                "Der Kommentar wurde nicht geändert",
                move |snapshot| resolve_comment(snapshot, resolution),
            )
            .exempt()
            .blocked_by_new_errors(),
            Self::LinkCommentToIssue(link) => ChangeDescription::new(
                if link.issue.is_some() {
                    "Mit Issue verknüpfen"
                } else {
                    "Verknüpfung lösen"
                },
                "Die Verknüpfung wurde nicht geändert",
                move |snapshot| link_comment_to_issue(snapshot, link),
            )
            .exempt()
            .blocked_by_new_errors(),
            Self::CreateNote(note) => ChangeDescription::new(
                "Notiz anlegen",
                "Die Notiz wurde nicht angelegt",
                move |snapshot| create_note(snapshot, note),
            )
            .exempt()
            .blocked_by_new_errors(),
            Self::ChangeNote(edit) => ChangeDescription::new(
                "Notiz ändern",
                "Die Notiz wurde nicht geändert",
                move |snapshot| change_note(snapshot, edit),
            )
            .exempt()
            .blocked_by_new_errors(),
            Self::DeleteNote(id) => ChangeDescription::new(
                "Notiz löschen",
                "Die Notiz wurde nicht gelöscht",
                move |snapshot| delete_note(snapshot, id),
            )
            .exempt()
            .blocked_by_new_errors(),
            Self::SetViewOverride(setting) => ChangeDescription::new(
                "Darstellung in View ändern",
                "Die Darstellung wurde nicht geändert",
                move |snapshot| set_view_override(snapshot, setting),
            ),
            Self::ResetViewOverrides(reset) => ChangeDescription::new(
                "Darstellung in View zurücksetzen",
                "Die Darstellung wurde nicht zurückgesetzt",
                move |snapshot| reset_view_overrides(snapshot, reset),
            )
            // So one of several invalid overrides can go by itself.
            .blocked_by_new_errors(),
            Self::TakeOverFromBranch(take_over) => ChangeDescription::new(
                "Aus Branch übernehmen",
                "Die Bauteile wurden nicht übernommen",
                move |snapshot| take_over_from_branch(snapshot, take_over),
            ),
            Self::ChangeOpeningTypes(edits) => ChangeDescription::new(
                "Attribute ändern",
                "Die Attribute wurden nicht geändert",
                move |snapshot| change_opening_types(snapshot, edits),
            ),
            Self::MoveIntoBlock(change) => {
                let (title, failure) = match change.host_ref {
                    Some(_) => (
                        "In Block aufnehmen",
                        "Die Bauteile wurden nicht aufgenommen",
                    ),
                    None => ("Aus Block lösen", "Die Bauteile wurden nicht gelöst"),
                };
                ChangeDescription::new(title, failure, move |snapshot| {
                    move_into_block(snapshot, change)
                })
                .into_host(&change.entity_ids, change.host_ref.as_deref())
                .blocked_by_new_errors()
            }
            Self::PromotePart(promotion) => ChangeDescription::new(
                "Detail fördern",
                "Das Detail wurde nicht gefördert",
                move |snapshot| promote_part(snapshot, promotion),
            ),
            Self::DemotePart(id) => ChangeDescription::new(
                "Detail zurücknehmen",
                "Das Detail wurde nicht zurückgenommen",
                move |snapshot| demote_part(snapshot, id),
            )
            .blocked_by_new_errors(),
            Self::CreateSavedView(saved_view) => ChangeDescription::new(
                "Saved View anlegen",
                "Die Saved View wurde nicht angelegt",
                move |snapshot| create_saved_view(snapshot, saved_view),
            )
            .exempt()
            .blocked_by_new_errors(),
            Self::ChangeSavedView(edit) => ChangeDescription::new(
                "Saved View speichern",
                "Die Saved View wurde nicht gespeichert",
                move |snapshot| change_saved_view(snapshot, edit),
            )
            .proposed_as("Saved View ändern")
            .exempt()
            .blocked_by_new_errors(),
            Self::SaveAsCombination(combination) => ChangeDescription::new(
                "Als Kombination speichern",
                "Die Kombination wurde nicht gespeichert",
                move |snapshot| save_as_combination(snapshot, combination),
            )
            .exempt()
            .blocked_by_new_errors(),
            Self::RenameSavedView { id, name } => ChangeDescription::new(
                "Saved View umbenennen",
                "Die Saved View wurde nicht umbenannt",
                move |snapshot| rename_saved_view(snapshot, id, name),
            )
            .exempt()
            .blocked_by_new_errors(),
            Self::DuplicateSavedView(id) => ChangeDescription::new(
                "Saved View duplizieren",
                "Die Saved View wurde nicht dupliziert",
                move |snapshot| duplicate_saved_view(snapshot, id),
            )
            .exempt()
            .blocked_by_new_errors(),
            Self::DeleteSavedView(id) => ChangeDescription::new(
                "Saved View löschen",
                "Die Saved View wurde nicht gelöscht",
                move |snapshot| delete_saved_view(snapshot, id),
            )
            .exempt()
            .blocked_by_new_errors(),
            Self::CreateFloorPlanView(storey_id) => ChangeDescription::new(
                "Grundriss-View anlegen",
                "Die Grundriss-View wurde nicht angelegt",
                move |snapshot| create_floor_plan_view(snapshot, storey_id),
            )
            .exempt()
            .blocked_by_new_errors(),
            Self::CreateStair(stair) => ChangeDescription::new(
                "Treppe anlegen",
                "Die Treppe wurde nicht angelegt",
                move |snapshot| create_stair(snapshot, stair),
            ),
            Self::EditWalkingLine(edit) => {
                let (title, failure) = edit.operation.title_and_failure();
                ChangeDescription::new(title, failure, move |snapshot| {
                    edit_walking_line(snapshot, edit)
                })
            }
        }
    }
}

/// Whether the report `after` has an error that the report `before` lacks (see
/// [`new_errors`]).
fn adds_errors(before: &ValidationReport, after: &ValidationReport) -> bool {
    !new_errors(before, after).is_empty()
}

/// The errors of the report `after` that the report `before` lacks, compared by path and
/// message, in the order of `after`: what blocks a change that is only blocked by new errors,
/// e.g. „Records ersetzen“.
pub fn new_errors<'a>(
    before: &ValidationReport,
    after: &'a ValidationReport,
) -> Vec<&'a ValidationDiagnostic> {
    let key = |diagnostic: &ValidationDiagnostic| {
        (
            diagnostic.path().map(Path::to_path_buf),
            diagnostic.message().to_string(),
        )
    };
    let known = before
        .diagnostics_of(ValidationSeverity::Error)
        .map(key)
        .collect::<BTreeSet<_>>();
    after
        .diagnostics_of(ValidationSeverity::Error)
        .filter(|diagnostic| !known.contains(&key(diagnostic)))
        .collect()
}
