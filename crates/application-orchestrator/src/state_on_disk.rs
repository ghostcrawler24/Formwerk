//! The state on disk that changes go on, and how the open project takes over the state after
//! them (#499).
//!
//! Every change is made on the project as it is on disk now, so before the first one the
//! folder is loaded once ([`Orchestrator::load_for_change`]). That is how edits by hand in the
//! folder get into the open project: the kernel checks the change on the loaded state and
//! builds the state after it from the same one, with the edits. Once it wrote the change, this
//! state in memory is the one on disk, already validated, and
//! [`adopt`](Orchestrator::adopt) makes the open project of it without loading or validating
//! anything again. Several changes in a row (an AI Change Set) each go on the state after the
//! one before.
//!
//! A blocked change leaves the state it was checked on. If that is the open project, it stays
//! as it is; if the folder was edited by hand, the loaded state becomes the open one. Only
//! after a write that failed, when nobody knows for sure what is on disk, is the folder loaded
//! again. Where version control or a plain file write changed the folder, not the kernel (a
//! switch of Model Branch, the end of a merge, a Pull, `branch-codes.json`), the project is
//! loaded as before.

use std::path::Path;
use std::sync::Arc;

use project_kernel::{
    ChangeOutcome, ChangeSource, IdRandom, IdScheme, ProjectChange, ProjectKernelError,
    ProjectSnapshot, ProvenanceEntry, ValidationReport, apply_change_to, write_ai_provenance_to,
};

use crate::id_scheme::{replaying, same_id_scheme};
use crate::projects::kernel_error;
use crate::{
    CheckedSnapshot, OpenProject, Orchestrator, OrchestratorError, ProgressAction, ProjectState,
};

/// What [`Orchestrator::set_after_change`] is told: the open state and its validation.
pub(crate) type AfterChange = Arc<dyn Fn(&ProjectSnapshot, &ValidationReport) + Send + Sync>;

/// The project as it is on disk: loaded, or after a change the kernel wrote.
pub(crate) struct StateOnDisk {
    /// The state, with the ID-Schema the changes on it use.
    snapshot: ProjectSnapshot,
    /// The kernel's validation of `snapshot` if a change made it; `None` for a state nobody
    /// validated yet.
    report: Option<ValidationReport>,
    /// The source of the random parts of the Branch IDs in the ID-Schema of `snapshot`, which
    /// gives those of an entry of an AI Change Set again; `None` without Branch IDs.
    random: Option<IdRandom>,
    /// Whether the last write failed: `snapshot` may not be what is on disk then.
    write_failed: bool,
}

impl StateOnDisk {
    /// The state `snapshot`, just loaded, for changes with the ID-Schema `scheme`.
    fn loaded(snapshot: ProjectSnapshot, scheme: Option<IdScheme>) -> Self {
        let (scheme, random) = match scheme.as_ref().and_then(replaying) {
            Some((scheme, random)) => (Some(scheme), Some(random)),
            None => (scheme, None),
        };
        Self {
            snapshot: snapshot.with_optional_id_scheme(scheme),
            report: None,
            random,
            write_failed: false,
        }
    }

    /// Writes `entry` as the Provenance Log `file_stem` of the AI; the state has it then.
    pub(crate) fn write_ai_provenance(
        &mut self,
        file_stem: &str,
        entry: &ProvenanceEntry,
    ) -> Result<(), ProjectKernelError> {
        let written = write_ai_provenance_to(&self.snapshot, file_stem, entry);
        self.snapshot = self.noting_failure(written)?;
        self.report = None;
        Ok(())
    }

    /// `result` of a write; keeps in mind whether it failed on disk.
    fn noting_failure<T>(
        &mut self,
        result: Result<T, ProjectKernelError>,
    ) -> Result<T, ProjectKernelError> {
        self.write_failed = matches!(result, Err(ProjectKernelError::WritePath { .. }));
        result
    }
}

impl Orchestrator {
    /// Calls `hook` with the open state and its validation each time a change left one, also a
    /// blocked one: in tests (Seam B) it compares them with the project folder.
    pub fn set_after_change(&mut self, hook: AfterChange) {
        self.after_change = Some(hook);
    }

    /// Loads the project in `folder` as it is on disk now for changes with the ID-Schema of
    /// the open state; an error if the branch cannot be read (#678).
    pub(crate) fn load_for_change(&self, folder: &Path) -> Result<StateOnDisk, OrchestratorError> {
        self.load_on_disk(folder, |state| self.id_scheme_of(state))
    }

    /// [`Self::load_for_change`] for a Provenance Log: it gives out no ID, so it is written also
    /// if the branch cannot be read.
    pub(crate) fn load_for_log(&self, folder: &Path) -> Result<StateOnDisk, OrchestratorError> {
        self.load_on_disk(folder, |state| Ok(self.id_scheme_or_kept(state)))
    }

    /// Loads the project in `folder` with the ID-Schema `scheme_of` gives for the open state, or
    /// for the loaded one if another project is open.
    fn load_on_disk(
        &self,
        folder: &Path,
        scheme_of: impl Fn(&ProjectSnapshot) -> Result<Option<IdScheme>, OrchestratorError>,
    ) -> Result<StateOnDisk, OrchestratorError> {
        let snapshot = self
            .load_snapshot(folder)
            .map_err(|error| kernel_error(folder, error))?;
        let scheme = match &self.open_project {
            Some(project) if project.snapshot.root() == folder => scheme_of(&project.snapshot),
            _ => scheme_of(&snapshot),
        }?;
        Ok(StateOnDisk::loaded(snapshot, scheme))
    }

    /// The state of the project `disk` the next change goes on; after a write that failed the
    /// folder is loaded again, with the ID-Schema the changes before had.
    pub(crate) fn state_of_disk<'d>(
        &self,
        disk: &'d mut StateOnDisk,
    ) -> Result<&'d ProjectSnapshot, ProjectKernelError> {
        if disk.write_failed {
            let snapshot = self.load_snapshot(disk.snapshot.root())?;
            *disk = StateOnDisk::loaded(snapshot, self.kept_id_scheme(&disk.snapshot));
        }
        Ok(&disk.snapshot)
    }

    /// Applies `change` with the Herkunft `source` to the project `disk`, which has the state
    /// after it then; blocked or refused, it stays as it was. Its Branch IDs take the random
    /// parts `parts` first, in their order: those its check drew, so an entry of an AI Change
    /// Set creates the IDs its check told the AI and the user (#462).
    pub(crate) fn apply_to_disk(
        &self,
        disk: &mut StateOnDisk,
        change: &ProjectChange,
        source: &ChangeSource,
        parts: &[String],
    ) -> Result<ChangeOutcome, ProjectKernelError> {
        self.state_of_disk(disk)?;
        if let Some(random) = &disk.random {
            random.replay(parts);
        }
        let applied = apply_change_to(&disk.snapshot, change, source);
        let check = disk.noting_failure(applied)?;
        self.profiler.validated(check.validations());
        let (outcome, after) = check.into_parts();
        if let Some(after) = after {
            disk.snapshot = after;
            disk.report = Some(outcome.report().clone());
        }
        Ok(outcome)
    }

    /// Makes `disk` the open project and gives its state. The ID-Schema is the one of this
    /// state, whose `branch-codes.json` may be another than before; if the branch cannot be read,
    /// the one of the changes stays, because they are written. A state that is the open
    /// one already changes nothing; one no change made is validated, and after a write that
    /// failed the folder is loaded again.
    pub(crate) fn adopt(&mut self, disk: StateOnDisk) -> Result<ProjectState, OrchestratorError> {
        self.adopt_reporting(disk, None)
    }

    /// [`Self::adopt`], with the components of a new state as the progress of `action`, if it is
    /// one (#503).
    pub(crate) fn adopt_reporting(
        &mut self,
        disk: StateOnDisk,
        action: Option<ProgressAction>,
    ) -> Result<ProjectState, OrchestratorError> {
        if disk.write_failed {
            return self.reload(&disk.snapshot);
        }
        let scheme = self.id_scheme_or_kept(&disk.snapshot);
        let snapshot = disk.snapshot.with_optional_id_scheme(scheme);
        if let Some(open) = self
            .open_project
            .take_if(|open| is_state_of(open, &snapshot))
        {
            return Ok(self.keep_open(open));
        }
        let report = disk.report.unwrap_or_else(|| self.validated(&snapshot));
        Ok(self.make_open(CheckedSnapshot { snapshot, report }, action))
    }

    /// The error of a change to `disk` the kernel refused or could not write, for the UI. After
    /// a write that failed the open project is loaded again, as far as it can be.
    pub(crate) fn change_failed(
        &mut self,
        disk: StateOnDisk,
        error: ProjectKernelError,
    ) -> OrchestratorError {
        let error = kernel_error(disk.snapshot.root(), error);
        if disk.write_failed {
            // The error of the change is the one to report.
            let _ = self.adopt(disk);
        }
        error
    }

    /// Reloads the open project from the folder of `before` through the kernel and gives its
    /// state; if that fails, the open project stays as it was.
    fn reload(&mut self, before: &ProjectSnapshot) -> Result<ProjectState, OrchestratorError> {
        let checked = self
            .checked_again(before)
            .map_err(|error| kernel_error(before.root(), error))?;
        Ok(self.make_open(checked, None))
    }

    /// Makes the open project of `checked` after a change and gives its state; the open AI
    /// Change Set is checked on it again. Its components are the progress of `action`, if it is
    /// one.
    fn make_open(
        &mut self,
        checked: CheckedSnapshot,
        action: Option<ProgressAction>,
    ) -> ProjectState {
        let project = self.load_checked(checked, action);
        let state = self.state_of(&project);
        self.changed(&project);
        let before = self.open_project.replace(project);
        // A merge beside the app gives new IDs too; any other change costs no look at the file.
        let aliases = |open: &OpenProject| open.id_aliases.clone();
        if before.as_ref().map(aliases) != self.open_project.as_ref().map(aliases) {
            self.move_view_branches_to_views();
        }
        self.recheck_ai_set();
        state
    }

    /// Keeps `open` as the open project after a change that left its state, and gives this
    /// state. Only its ID aliases are looked up again: they also depend on the last commit of
    /// `main`, which a Fetch may have moved. An Override-Regel may name an object by them, so its
    /// scenes follow them.
    fn keep_open(&mut self, mut open: OpenProject) -> ProjectState {
        let id_aliases = self.aliases_of(&open.snapshot);
        if id_aliases != open.id_aliases {
            open.id_aliases = id_aliases;
            if self.view_sessions.uses_rules(&open.snapshot) {
                open.scenes = self.drawn(&open);
            }
        }
        let state = self.state_of(&open);
        self.changed(&open);
        self.open_project = Some(open);
        state
    }

    /// Tells the hook of [`Self::set_after_change`] about `project`.
    fn changed(&self, project: &OpenProject) {
        if let Some(hook) = &self.after_change {
            hook(&project.snapshot, &project.report);
        }
    }
}

/// Whether `snapshot` is the state of the open project `open`, with the same ID-Schema.
fn is_state_of(open: &OpenProject, snapshot: &ProjectSnapshot) -> bool {
    open.snapshot.root() == snapshot.root()
        && same_id_scheme(&open.snapshot, snapshot)
        && open.snapshot.has_records_of(snapshot)
}
