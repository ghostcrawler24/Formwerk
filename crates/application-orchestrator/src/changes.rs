//! Changes to the open project: „Wand anlegen“, „Verschieben“, „Ecke verschieben“, „Wand teilen“,
//! „Dicke ändern“, „Löschen“, „Ecken zusammenfügen“, „Bezugsseite umschalten“, Rückgängig
//! and Wiederholen. The Project Kernel applies each change („Änderung anwenden“), validates
//! it and decides whether it is written or blocked; the orchestrator passes the input on,
//! keeps the Undo Steps and reloads the project through the kernel afterwards.
//!
//! Every change takes the same path, [`Orchestrator::apply`]: through the kernel; once
//! accepted, an Undo Step with the change's name and the kernel's Rückgängig and Wiederholen
//! goes on top, and Wiederholen is emptied; then the reload and the [`ChangeResult`]. A new
//! kind of change is one operation here that builds the kernel's change and names its step
//! and the start of its message when blocked. Only a change with input types and rules of
//! its own gets a module of its own, like „Geschosse ändern“ in `storey_change.rs`.

use std::path::{Path, PathBuf};

use project_kernel::{
    ChangeOutcome, ProjectChange, ProjectKernelError, ValidationSeverity,
    format_project_record_path, load_project,
};
use serde::{Deserialize, Serialize};

use crate::history::Direction;
use crate::projects::kernel_error;
use crate::{
    Orchestrator, OrchestratorError, ProjectDiagnostic, ProjectState, ReferenceSide,
    WallConnections, WallEndRef,
};

/// Input of „Wand anlegen“, as the UI sends it; lengths in metres.
#[derive(Debug, Clone, PartialEq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct NewWall {
    /// ID of the Base Storey, e.g. `storey-ground`.
    pub base_storey: String,
    /// Start point of the axis in plan, `[x, y]`.
    pub start: [f64; 2],
    /// End point of the axis in plan, `[x, y]`.
    pub end: [f64; 2],
    /// Thickness of the wall.
    pub thickness: f64,
    /// Height of the wall above its Base Storey.
    pub height: f64,
    /// Where the axis lies on the wall, e.g. as set in the infobox of the wall tool;
    /// `center` if left out.
    #[serde(default)]
    pub reference_side: ReferenceSide,
    /// The wall ends the new wall is connected to at its start and its end (Verknüpfung),
    /// e.g. the end the wall tool snapped to; none if left out. The kernel writes each
    /// connection into both walls.
    #[serde(default)]
    pub connections: WallConnections,
}

/// Input of „Ecke verschieben“ (Strecken), as the UI sends it; in metres.
#[derive(Debug, Clone, PartialEq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CornerMove {
    /// The wall end that moves: a wall and the end of its axis.
    pub corner: WallEndRef,
    /// Where it goes in plan, `[x, y]`.
    pub target: [f64; 2],
    /// The wall ends at the target the corner is connected to (Verknüpfung), e.g. the end
    /// the pointer snapped to and the ends connected to it; none if left out.
    #[serde(default)]
    pub connections: Vec<WallEndRef>,
}

/// Input of „Wand teilen“, as the UI sends it; in metres.
#[derive(Debug, Clone, PartialEq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct WallSplit {
    /// ID of the wall that is split.
    pub wall_id: String,
    /// Where the new point lies on the axis: its distance from the start of the axis in
    /// plan, between the two ends.
    pub distance: f64,
    /// Where the new point goes in plan, `[x, y]`, beside the line of the axis.
    pub target: [f64; 2],
    /// The wall ends at the target both walls are connected to (Verknüpfung), e.g. the end
    /// the pointer snapped to and the ends connected to it; none if left out.
    #[serde(default)]
    pub connections: Vec<WallEndRef>,
}

/// Whether a change reached the project folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum ChangeStatus {
    /// The project with the change has no Validation Error, and the change was written.
    Accepted,
    /// The project with the change would have a Validation Error, or a file that Rückgängig
    /// or Wiederholen would restore was changed outside Formwerk; no file was changed.
    Blocked,
}

/// Result of a change to the open project.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ChangeResult {
    /// Whether the change was written or blocked.
    pub status: ChangeStatus,
    /// Validation Errors and Warnings of the project with the change, in the kernel's
    /// order, whether it was written or blocked; empty if a file to restore was changed
    /// outside Formwerk, because then nothing was validated.
    pub report: Vec<ProjectDiagnostic>,
    /// Text for the UI when the change is blocked: the kernel's Validation Errors, or the
    /// file changed outside Formwerk.
    pub message: Option<String>,
    /// State of the open project after the change, reloaded through the kernel; for a
    /// blocked change the state before it.
    pub state: ProjectState,
}

impl Orchestrator {
    /// Creates a straight wall in the open project through „Änderung anwenden“ of the
    /// Project Kernel, then reloads the project through the kernel. An accepted wall is the
    /// Undo Step „Wand anlegen“.
    ///
    /// A wall the kernel blocks is a result with [`ChangeStatus::Blocked`], not an error.
    /// An error means there is no open project or the kernel could not read or write the
    /// project folder; if the reload fails, the open project stays as it was before.
    pub fn create_wall(&mut self, wall: &NewWall) -> Result<ChangeResult, OrchestratorError> {
        let change = ProjectChange::CreateWall(project_kernel::NewWall {
            base_storey: wall.base_storey.clone(),
            start: wall.start,
            end: wall.end,
            thickness: wall.thickness,
            height: wall.height,
            reference_side: wall.reference_side.into(),
            connections: (&wall.connections).into(),
        });
        self.apply(&change, "Wand anlegen", "Die Wand wurde nicht angelegt")
    }

    /// Moves the 3D Objects `entity_ids` of the open project by `offset`, `[dx, dy]` in
    /// metres in plan, through „Änderung anwenden“ of the Project Kernel; their Subblocks
    /// move with them. An accepted move is the Undo Step „Verschieben“.
    ///
    /// A move the kernel blocks is a result with [`ChangeStatus::Blocked`] („Die Bauteile
    /// wurden nicht verschoben: …“). An error means there is no open project, the kernel
    /// cannot move what `entity_ids` names (none, an unknown ID, a Subblock without its
    /// host, a component without an axis), or it could not read or write the project folder.
    pub fn move_objects(
        &mut self,
        entity_ids: &[String],
        offset: [f64; 2],
    ) -> Result<ChangeResult, OrchestratorError> {
        let change = ProjectChange::MoveObjects {
            entity_ids: entity_ids.to_vec(),
            offset,
        };
        self.apply(
            &change,
            "Verschieben",
            "Die Bauteile wurden nicht verschoben",
        )
    }

    /// „Ecke verschieben“ (Strecken): moves the end `corner_move.corner` of a wall's axis to
    /// `corner_move.target` in plan through „Änderung anwenden“ of the Project Kernel; the
    /// other end and z stay, windows and doors keep their distance from the start of the
    /// axis. The wall ends connected to the corner go along and stay connected, and at the
    /// target it is connected to `corner_move.connections`. An accepted move is the Undo
    /// Step „Ecke verschieben“; only the changed walls go to the engine again.
    ///
    /// A move the kernel blocks (e.g. length zero, an opening that no longer fits, a wall end
    /// to connect to that does not lie at the target) is a result with
    /// [`ChangeStatus::Blocked`] („Die Ecke wurde nicht verschoben: …“). An error means
    /// there is no open project, the ID names no wall, or the kernel could not read or write
    /// the project folder.
    pub fn move_corner(
        &mut self,
        corner_move: &CornerMove,
    ) -> Result<ChangeResult, OrchestratorError> {
        let change = ProjectChange::MoveCorner(project_kernel::CornerMove {
            corner: (&corner_move.corner).into(),
            target: corner_move.target,
            connections: corner_move.connections.iter().map(Into::into).collect(),
        });
        self.apply(
            &change,
            "Ecke verschieben",
            "Die Ecke wurde nicht verschoben",
        )
    }

    /// „Wand teilen“: splits the wall `wall_split.wall_id` of the open project at the new
    /// point `wall_split.distance` from the start of its axis, which goes to
    /// `wall_split.target`, through „Änderung anwenden“ of the Project Kernel. The wall keeps
    /// its ID up to the target, a new wall with its parameters runs from there to the old
    /// end; both are connected there and to `wall_split.connections`, the connections of the
    /// old end go over to the new wall, and windows and doors go into the half in which their
    /// centre lies. An accepted split is the Undo Step „Wand teilen“; only the changed walls
    /// go to the engine again.
    ///
    /// A split the kernel blocks (e.g. an opening that no longer fits into its half, a wall
    /// end to connect to that does not lie at the target) is a result with
    /// [`ChangeStatus::Blocked`] („Die Wand wurde nicht geteilt: …“). An error means there is
    /// no open project, the ID names no wall, the split point does not lie between the ends,
    /// the target lies on the line of the axis (no new corner), or the kernel could not read
    /// or write the project folder.
    pub fn split_wall(
        &mut self,
        wall_split: &WallSplit,
    ) -> Result<ChangeResult, OrchestratorError> {
        let change = ProjectChange::SplitWall(project_kernel::WallSplit {
            wall_id: wall_split.wall_id.clone(),
            distance: wall_split.distance,
            target: wall_split.target,
            connections: wall_split.connections.iter().map(Into::into).collect(),
        });
        self.apply(&change, "Wand teilen", "Die Wand wurde nicht geteilt")
    }

    /// „Dicke ändern“: gives the wall `wall_id` of the open project the total thickness
    /// `thickness`, in metres, through „Änderung anwenden“ of the Project Kernel; its axis,
    /// the reference line, stays. An accepted change is the Undo Step „Dicke ändern“, and
    /// only that wall goes to the engine again.
    ///
    /// A thickness the kernel blocks (zero or less) is a result with
    /// [`ChangeStatus::Blocked`] („Die Dicke wurde nicht geändert: …“). An error means there
    /// is no open project, `wall_id` names no wall, or the kernel could not read or write
    /// the project folder.
    ///
    /// The floor plan no longer offers it (*Kante versetzen* is gone in the UI); it stays for
    /// the settings dialog of M3, where the thickness is changed.
    pub fn change_thickness(
        &mut self,
        wall_id: &str,
        thickness: f64,
    ) -> Result<ChangeResult, OrchestratorError> {
        let change = ProjectChange::ChangeThickness {
            wall_id: wall_id.to_string(),
            thickness,
        };
        self.apply(&change, "Dicke ändern", "Die Dicke wurde nicht geändert")
    }

    /// „Höhe ändern“: gives the wall `wall_id` of the open project the height `height`, in
    /// metres, through „Änderung anwenden“ of the Project Kernel. An accepted change is the
    /// Undo Step „Höhe ändern“. A height the kernel blocks (zero or less) is a result with
    /// [`ChangeStatus::Blocked`] („Die Höhe wurde nicht geändert: …“). An error means there
    /// is no open project, `wall_id` names no wall, or the kernel could not read or write
    /// the project folder.
    pub fn change_height(
        &mut self,
        wall_id: &str,
        height: f64,
    ) -> Result<ChangeResult, OrchestratorError> {
        let change = ProjectChange::ChangeHeight {
            wall_id: wall_id.to_string(),
            height,
        };
        self.apply(&change, "Höhe ändern", "Die Höhe wurde nicht geändert")
    }

    /// Rückgängig: takes back the latest Undo Step through the kernel, which restores the
    /// Project Records it changed; accepted, the step is next for Wiederholen. Blocked, the
    /// step stays, and the message („Rückgängig ist nicht möglich: …“) names the kernel's
    /// Validation Errors. If a file to restore was changed outside Formwerk, the result is
    /// blocked as well, without a report, its message names the file, and both stacks are
    /// emptied. Without a step, the error „Es gibt nichts rückgängig zu machen.“
    pub fn undo(&mut self) -> Result<ChangeResult, OrchestratorError> {
        self.step(Direction::Undo)
    }

    /// Rückgängig of the latest `count` Undo Steps, one after the other, each as
    /// [`Self::undo`]; beyond the steps there are, it stops at the oldest. The first step
    /// that is not accepted stops the rest: the result is then its own, blocked, with its
    /// message and the state after the last step taken back. Otherwise the result is the
    /// last step's. `count` 0 counts as 1. Without a step, the error of [`Self::undo`].
    pub fn undo_many(&mut self, count: usize) -> Result<ChangeResult, OrchestratorError> {
        let mut result = self.undo()?;
        for _ in 1..count {
            if result.status != ChangeStatus::Accepted
                || self.history.next(Direction::Undo).is_none()
            {
                break;
            }
            result = self.undo()?;
        }
        Ok(result)
    }

    /// Wiederholen: applies the latest Undo Step taken back again, like [`Self::undo`] the
    /// other way round („Wiederholen ist nicht möglich: …“, „Es gibt nichts zu
    /// wiederholen.“).
    pub fn redo(&mut self) -> Result<ChangeResult, OrchestratorError> {
        self.step(Direction::Redo)
    }

    /// „Löschen“: deletes the 3D Objects `entity_ids` of the open project, together with
    /// everything that sits in them through `hostRef`, in one change through the Project
    /// Kernel, then reloads the project. Accepted, it is the Undo Step „Löschen“; blocked,
    /// the message is „Die Bauteile wurden nicht gelöscht: …“. No ID, an unknown one or one
    /// that is no 3D Object is an error with the kernel's text, and nothing is written.
    pub fn delete_objects(
        &mut self,
        entity_ids: &[String],
    ) -> Result<ChangeResult, OrchestratorError> {
        let change = ProjectChange::DeleteObjects(entity_ids.to_vec());
        self.apply(&change, "Löschen", "Die Bauteile wurden nicht gelöscht")
    }

    /// „Ecken zusammenfügen“: lengthens or shortens the two walls `wall_ids` of the open
    /// project up to the intersection of their axes, each at its nearer end, and connects
    /// them there, in one change through the Project Kernel, then reloads the project.
    /// Accepted, it is the Undo Step „Ecken zusammenfügen“; blocked (a wall without length,
    /// an opening that no longer fits), the message is „Die Ecken wurden nicht
    /// zusammengefügt: …“. Not exactly two walls, an ID that is no wall and parallel axes are
    /// an error with the kernel's text, and nothing is written.
    pub fn join_corners(&mut self, wall_ids: &[String]) -> Result<ChangeResult, OrchestratorError> {
        let change = ProjectChange::JoinCorners(wall_ids.to_vec());
        self.apply(
            &change,
            "Ecken zusammenfügen",
            "Die Ecken wurden nicht zusammengefügt",
        )
    }

    /// „Bezugsseite umschalten“: gives each of the walls `wall_ids` of the open project the
    /// next Reference Side (`left`, `center`, `right`, then `left` again) through „Änderung
    /// anwenden“ of the Project Kernel, then reloads the project. The body of each wall stays
    /// where it is; its axis jumps to the new reference line. An accepted change is one Undo
    /// Step „Bezugsseite ändern“ for all of them.
    ///
    /// A change the kernel blocks is a result with [`ChangeStatus::Blocked`] and the message
    /// „Die Bezugsseite wurde nicht geändert: …“. An error means there is no open project, no
    /// ID, an ID that names no wall with readable parameters, or the kernel could not read or
    /// write the project folder.
    pub fn switch_reference_sides(
        &mut self,
        wall_ids: &[String],
    ) -> Result<ChangeResult, OrchestratorError> {
        let change = ProjectChange::SwitchReferenceSides(wall_ids.to_vec());
        self.apply(
            &change,
            "Bezugsseite ändern",
            "Die Bezugsseite wurde nicht geändert",
        )
    }

    /// The common path of every change to the open project: the kernel applies `change`;
    /// once accepted, it becomes the Undo Step `step_name` and Wiederholen is emptied. An
    /// accepted change that changed no file is no Undo Step and keeps Wiederholen. Then
    /// the project is reloaded. The message of a blocked change starts with `not_done`.
    pub(crate) fn apply(
        &mut self,
        change: &ProjectChange,
        step_name: &'static str,
        not_done: &str,
    ) -> Result<ChangeResult, OrchestratorError> {
        let folder = self.open_folder()?;
        let outcome = project_kernel::apply_change(&folder, change)
            .map_err(|error| kernel_error(&folder, error))?;
        if let (Some(undo), Some(redo)) = (outcome.undo(), outcome.redo())
            && !outcome.changed_records().is_empty()
        {
            self.history.record(step_name, undo.clone(), redo.clone());
        }
        self.reloaded(&folder, &outcome, not_done)
    }

    /// Rückgängig or Wiederholen of the next Undo Step in `direction`.
    fn step(&mut self, direction: Direction) -> Result<ChangeResult, OrchestratorError> {
        let folder = self.open_folder()?;
        let not_possible = direction.pick(
            "Rückgängig ist nicht möglich",
            "Wiederholen ist nicht möglich",
        );
        let nothing = direction.pick(
            OrchestratorError::NothingToUndo,
            OrchestratorError::NothingToRedo,
        );
        let step = self.history.next(direction).ok_or(nothing)?;
        let outcome = match project_kernel::apply_change(&folder, step.change(direction)) {
            Ok(outcome) => outcome,
            Err(ProjectKernelError::RestoreConflict { path }) => {
                // Changed outside Formwerk: no step is sure to fit the files any more.
                self.history.clear();
                return Ok(ChangeResult {
                    status: ChangeStatus::Blocked,
                    report: Vec::new(),
                    message: Some(format!(
                        "{not_possible}: {} wurde außerhalb von Formwerk geändert.",
                        format_project_record_path(&path)
                    )),
                    state: self.reload(&folder)?,
                });
            }
            Err(error) => return Err(kernel_error(&folder, error)),
        };
        if outcome.status() == project_kernel::ChangeStatus::Accepted {
            self.history.stepped(direction);
        }
        self.reloaded(&folder, &outcome, not_possible)
    }

    /// The folder of the open project.
    fn open_folder(&self) -> Result<PathBuf, OrchestratorError> {
        Ok(self.current_project()?.snapshot.root().to_path_buf())
    }

    /// Reloads the project in `folder` after the change with `outcome` and gives its result;
    /// the message of a blocked change starts with `not_done`.
    fn reloaded(
        &mut self,
        folder: &Path,
        outcome: &ChangeOutcome,
        not_done: &str,
    ) -> Result<ChangeResult, OrchestratorError> {
        let state = self.reload(folder)?;
        let status = match outcome.status() {
            project_kernel::ChangeStatus::Accepted => ChangeStatus::Accepted,
            project_kernel::ChangeStatus::Blocked => ChangeStatus::Blocked,
        };
        Ok(ChangeResult {
            status,
            report: outcome
                .report()
                .diagnostics()
                .iter()
                .map(ProjectDiagnostic::from)
                .collect(),
            message: (status == ChangeStatus::Blocked).then(|| blocked_message(not_done, outcome)),
            state,
        })
    }

    /// Reloads the open project from `folder` through the kernel and gives its state; if
    /// that fails, the open project stays as it was.
    fn reload(&mut self, folder: &Path) -> Result<ProjectState, OrchestratorError> {
        let snapshot = load_project(folder).map_err(|error| kernel_error(folder, error))?;
        let project = self.load(snapshot);
        let state = ProjectState::of(&project, &self.history);
        self.open_project = Some(project);
        Ok(state)
    }
}

/// `prefix`, then the Validation Errors that blocked the change, in the kernel's wording.
fn blocked_message(prefix: &str, outcome: &ChangeOutcome) -> String {
    let errors = outcome
        .report()
        .diagnostics_of(ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message())
        .collect::<Vec<_>>();
    format!("{prefix}: {}.", errors.join("; "))
}
