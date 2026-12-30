//! The migration of the old Freeforms when a project is opened (#553). Until M5.3 a Freeform was a
//! 3D Object `genericObject` with `parameters.kind` `primitive`; it is a kind of its own since.
//!
//! It works like the migration of the ID system (`id_migration.rs`, #465) and after it: each
//! local branch whose last commit has an old Freeform gets a commit „Freiform umgestellt“
//! ([`project_kernel::migrate_freeforms`]) without a checkout, a project without one gets none,
//! and the current branch with Working Changes waits for the same question
//! ([`crate::ProjectState::id_migration_pending`]). A branch still from before the ID system
//! waits for that migration first, because what exists only there gets a Branch ID in it.
//!
//! The new IDs are made over the states of all branches and their Upstreams together
//! ([`project_kernel::freeform_ids`]), `main` first, so that a Freeform several branches have
//! gets the same one in each, also in a branch that waits or comes later: every commit carries
//! the whole mapping. `main` gives out the numbers, so it gets the counter and the mapping also
//! if only another branch has an old Freeform with a Main ID; and if `main` waits, all branches
//! do.
//!
//! A folder without a commit, such as a copy without its repository, has no branch to commit to:
//! its records are migrated in place and show as Working Changes. An old Freeform that comes into
//! the project folder after the opening, by a checkout or a Pull, is migrated as in #465 once the
//! project is loaded again.

use std::collections::BTreeMap;
use std::path::Path;

use project_kernel::{
    ComponentKind, IdForm, ProjectKernelError, ProjectSnapshot, ValidationReport, component_module,
    format_project_record_path, freeform_ids, has_old_freeforms, is_old_freeform,
    migrate_freeforms, migrate_freeforms_in_folder, read_merge_logs, renamed_id_line,
    with_migrated_freeforms,
};

use crate::branches::MAIN;
use crate::calendar::rfc3339_utc;
use crate::model_commit::version_control_error;
use crate::take_over::short_id;
use crate::{Orchestrator, OrchestratorError};

/// Title of the commits of the migration.
const MIGRATED: &str = "Freiform umgestellt";

/// A branch and the state of its last commit.
struct BranchState {
    name: String,
    snapshot: ProjectSnapshot,
}

impl Orchestrator {
    /// Migrates the old Freeforms of every local branch in the repository of `folder` (see the
    /// module), but the current one if it has Working Changes; returns its name then.
    pub(crate) fn migrate_freeforms(
        &self,
        folder: &Path,
    ) -> Result<Option<String>, OrchestratorError> {
        let version_control = self.version_control.as_ref();
        let mut tips: Vec<(String, String)> = version_control
            .branches(folder)
            .map_err(version_control_error)?
            .into_iter()
            .filter_map(|branch| Some((branch.name, branch.commit_id?)))
            .collect();
        let unknown = self.unknown_tips(folder, &tips.iter().cloned().collect());
        if !self.have_old_freeforms(folder, &unknown)? {
            return Ok(None);
        }
        let waiting_for_ids = self.branches_from_before(folder)?;
        tips.retain(|(name, _)| !waiting_for_ids.contains(name));
        let current = version_control
            .current_branch(folder)
            .map_err(version_control_error)?;
        let waits = match &current {
            Some(_) => self.has_blocking_working_changes(folder)?,
            None => false,
        };
        if let Some(current) = current.as_ref().filter(|_| waits)
            && self.only_waits(folder, &tips, &unknown, current)?
        {
            return Ok(Some(current.clone()));
        }

        // `main` first, then by name: the order in which the numbers are given out.
        tips.sort_by(|(left, _), (right, _)| (left != MAIN, left).cmp(&(right != MAIN, right)));
        let mut branches = Vec::new();
        let mut upstreams = Vec::new();
        for (name, tip) in &tips {
            branches.push(BranchState {
                name: name.clone(),
                snapshot: self.commit_records(folder, tip)?,
            });
            let upstream = version_control
                .upstream_commit(folder, name)
                .map_err(version_control_error)?
                .filter(|upstream| upstream != tip);
            if let Some(upstream) = upstream {
                upstreams.push(self.commit_records(folder, &upstream)?);
            }
        }
        let states: Vec<&ProjectSnapshot> = branches
            .iter()
            .map(|branch| &branch.snapshot)
            .chain(&upstreams)
            .collect();
        let ids = freeform_ids(&states);

        let mut to_migrate: Vec<&BranchState> = branches
            .iter()
            .filter(|branch| {
                has_old_freeforms(&branch.snapshot)
                    || (branch.name == MAIN && lacks_a_number(&branch.snapshot, &ids))
            })
            .collect();
        let mut pending = None;
        if let Some(current) = current.filter(|_| waits)
            && to_migrate.iter().any(|branch| branch.name == current)
        {
            if current == MAIN {
                return Ok(Some(current));
            }
            to_migrate.retain(|branch| branch.name != current);
            pending = Some(current);
        }

        let time = rfc3339_utc(self.merge_now());
        let short_id = short_id(&time);
        for branch in to_migrate {
            let (renamed, records) = migrate_freeforms(&branch.snapshot, &ids, &time, &short_id);
            let files: Vec<(String, Option<String>)> = records
                .iter()
                .map(|record| {
                    (
                        format_project_record_path(record.path()),
                        record.after().map(str::to_string),
                    )
                })
                .collect();
            let mut message = format!("{MIGRATED}\n");
            if !renamed.is_empty() {
                message.push('\n');
                for (old, new) in &renamed {
                    message.push_str(&renamed_id_line(old, new));
                }
            }
            version_control
                .commit_files_to_branch(folder, &branch.name, &message, &files)
                .map_err(version_control_error)?;
        }
        Ok(pending)
    }

    /// Whether of the branches with the last commits `tips` only `current`, which waits for the
    /// question, has an old Freeform, and `main` lists the numbers of those already, so that there
    /// is nothing to do: it loads only the states of these two. `unknown` are the last commits that
    /// may have one.
    fn only_waits(
        &self,
        folder: &Path,
        tips: &[(String, String)],
        unknown: &[(String, String)],
        current: &str,
    ) -> Result<bool, OrchestratorError> {
        let (of_current, others): (Vec<_>, Vec<_>) = tips
            .iter()
            .filter(|tip| unknown.contains(tip))
            .cloned()
            .partition(|(name, _)| name == current);
        if current == MAIN
            || self.have_old_freeforms(folder, &others)?
            || !self.have_old_freeforms(folder, &of_current)?
        {
            return Ok(false);
        }
        let Some((_, main)) = tips.iter().find(|(name, _)| name == MAIN) else {
            return Ok(true);
        };
        let main = self.commit_records(folder, main)?;
        let waiting = self.commit_records(folder, &of_current[0].1)?;
        let ids = freeform_ids(&[&main, &waiting]);
        Ok(!lacks_a_number(&main, &ids))
    }

    /// Whether a last commit of `tips` has an old Freeform. Most projects have none, so it loads
    /// no state and reads only the records of the Objects.
    pub(crate) fn have_old_freeforms(
        &self,
        folder: &Path,
        tips: &[(String, String)],
    ) -> Result<bool, OrchestratorError> {
        let commits: Vec<String> = tips.iter().map(|(_, tip)| tip.clone()).collect();
        let prefix = component_module(&ComponentKind::GenericObject)
            .expect("the Object has a module")
            .id_prefix();
        Ok(self
            .version_control
            .files_in_folders(folder, &commits, "objects", prefix)
            .map_err(version_control_error)?
            .iter()
            .filter_map(|content| std::str::from_utf8(content).ok())
            .any(is_old_freeform))
    }

    /// `snapshot`, the project folder being opened, with its old Freeforms migrated in place if
    /// it has no commit yet; otherwise it stays as it is.
    pub(crate) fn migrate_freeforms_without_commit(
        &self,
        snapshot: ProjectSnapshot,
    ) -> Result<ProjectSnapshot, ProjectKernelError> {
        if !has_old_freeforms(&snapshot)
            || !matches!(self.version_control.head_commit(snapshot.root()), Ok(None))
        {
            return Ok(snapshot);
        }
        let time = rfc3339_utc(self.merge_now());
        Ok(migrate_freeforms_in_folder(&snapshot, &time, &short_id(&time))?.unwrap_or(snapshot))
    }

    /// The current branch if only its Working Changes have an old Freeform: it waits for the
    /// question as well. `snapshot` is the project folder being opened. An error if version
    /// control cannot say whether it waits (#678).
    pub(crate) fn freeforms_waiting_in_working_changes(
        &self,
        snapshot: &ProjectSnapshot,
    ) -> Result<Option<String>, OrchestratorError> {
        let folder = snapshot.root();
        if !has_old_freeforms(snapshot) || !self.has_blocking_working_changes(folder)? {
            return Ok(None);
        }
        self.version_control
            .current_branch(folder)
            .map_err(version_control_error)
    }

    /// The Validation Report that says whether `snapshot`, whose own report is `report`, may be
    /// committed. While the current branch waits for the migration, an old Freeform in it is no
    /// reason against „Erst committen…“: the state counts as the migration will leave it.
    pub(crate) fn report_for_commit(
        &self,
        snapshot: &ProjectSnapshot,
        report: &ValidationReport,
    ) -> Result<ValidationReport, OrchestratorError> {
        if self.current_project()?.id_migration_pending.is_none() || !has_old_freeforms(snapshot) {
            return Ok(report.clone());
        }
        Ok(self.validated(&with_migrated_freeforms(snapshot)))
    }
}

/// Whether `main` does not list a number of `ids` yet that an old Freeform gets.
fn lacks_a_number(main: &ProjectSnapshot, ids: &BTreeMap<String, String>) -> bool {
    let logs = read_merge_logs(main);
    ids.iter()
        .filter(|(_, new)| matches!(IdForm::of(new), Some(IdForm::Main { .. })))
        .any(|(old, _)| {
            !logs
                .iter()
                .flat_map(|log| log.main_ids())
                .any(|listed| listed.earlier_id() == old)
        })
}
