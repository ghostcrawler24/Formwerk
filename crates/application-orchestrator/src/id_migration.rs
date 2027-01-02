//! The migration of a project from before the ID system of ADR 0019 when it is opened (#465).
//!
//! A local branch besides `main` without an entry of its own in `branch-codes.json` of its
//! last commit is from before. Opening migrates each such branch: it gets a Branch Code (the
//! one `main` lists for it, else the suggestion for its name), `main` gets a commit „ID-System
//! umgestellt“ that adds the codes to `branch-codes.json`, and the branch gets one in which
//! what exists only there has a Branch ID ([`project_kernel::migrate_to_branch_ids`]) and its
//! own code is in `branch-codes.json`. Nothing is checked out: the commits go onto the
//! branches directly, so Working Changes on `main` stay as they are and the branch that was
//! open stays open. A project with `main` alone, or whose branches all have their codes, is in
//! the new format and stays as it is, without a commit. The check by branch is stricter than
//! „`main` has no `branch-codes.json`“: projects of M9.2 and earlier with `main` alone have
//! none either, and branches made since #455 have their code only on the branch.
//!
//! The current branch with Working Changes (beyond the new Provenance Logs) waits: opening
//! migrates the others, and the state names it so the UI asks as before a switch; the answer
//! goes to [`Orchestrator::migrate_current_branch`]. A state from before that comes into the
//! project folder later is migrated in the same way, or asked about, once it is loaded
//! ([`Orchestrator::reload_after_checkout`]): a branch of the Remote at its first checkout, one
//! whose question was aborted when it is switched to again, and what a Pull brings. A new branch
//! at a commit from before gets its code first and then its Branch IDs
//! ([`Orchestrator::create_branch_at`]). One made from a branch that waits for the question
//! takes the Working Changes along and waits as well ([`Orchestrator::create_branch`]). A merge into
//! `main` and a take-over into it from a branch from before migrate it first
//! ([`Orchestrator::migrate_branch_to_merge`]), and so does a merge of `main` into one, as with
//! „Branch aktualisieren“ ([`Orchestrator::migrate_target_branch`]).
//!
//! After it the old Freeforms are migrated (`freeform_migration.rs`, #553) and then the Views
//! (`view_migration.rs`, #579), each in commits of their own.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use project_kernel::{
    BRANCH_CODES_RECORD, IdScheme, ProjectSnapshot, branch_code_of, format_project_record_path,
    has_old_freeforms, is_branch_code, migrate_to_branch_ids, needs_view_migration,
    parse_branch_codes, renamed_id_line, suggest_branch_code,
};

use crate::ai::Lapse;
use crate::branch_codes::{
    branch_code_at, branch_code_error, codes_of_branches, codes_text_with, invalid_code,
};
use crate::branches::{MAIN, branch_tip};
use crate::model_commit::version_control_error;
use crate::{Orchestrator, OrchestratorError, ProgressAction, ProjectState, SwitchChoice};

/// Title of the commits of the migration.
const MIGRATED: &str = "ID-System umgestellt";

/// The question about the current branch from before, as long as its migration waits (#465, #553,
/// #579).
#[derive(Clone)]
pub(crate) struct PendingMigration {
    /// The current branch.
    pub(crate) branch: String,
    /// Why the migration failed (#678), e.g. without an author in the Git configuration; `None`
    /// while it waits for the Working Changes alone.
    pub(crate) failure: Option<String>,
}

/// What [`Orchestrator::migrate_from_before`] did not migrate.
#[derive(Default)]
pub(crate) struct NotMigrated {
    /// Whether the current branch waits because of its Working Changes.
    waits: bool,
    /// The first failure that kept the current branch from being migrated (see
    /// [`none_of_the_current`]).
    failure: Option<OrchestratorError>,
}

/// `result` of the migration of the branch `name` while `current` is the current one: the failure of
/// another branch is none of the current one, whose migration goes on, and the next opening tries
/// that branch again (#682). The other branches need `main`, and without an author the current one
/// cannot be migrated either, so these failures count.
pub(crate) fn none_of_the_current<T>(
    result: Result<T, OrchestratorError>,
    name: &str,
    current: Option<&str>,
) -> Result<(), OrchestratorError> {
    match result {
        Err(error)
            if name == MAIN
                || current.is_none_or(|current| current == name)
                || matches!(error, OrchestratorError::CommitAuthorMissing { .. }) =>
        {
            Err(error)
        }
        _ => Ok(()),
    }
}

impl Orchestrator {
    /// The answer to the question about the Working Changes of the current branch from before,
    /// also with an old Freeform (#553) or without Views (#579; see
    /// [`crate::ProjectState::id_migration_pending`]): `Commit` makes a Model Commit first,
    /// `Discard` puts the folder back to the last commit (new Provenance Logs stay), as before a
    /// switch; then the branch is migrated, first to the ID system, then its Freeforms and its
    /// Views, and the project loads again. Without `choice`, Working Changes block it (the error of
    /// a blocked switch), unless the migration failed before (#678): then it is tried again as on
    /// opening, and the state has the question that is left. A branch that is no longer from before
    /// changes nothing.
    pub fn migrate_current_branch(
        &mut self,
        choice: Option<SwitchChoice>,
    ) -> Result<ProjectState, OrchestratorError> {
        let folder = self.current_project()?.snapshot.root().to_path_buf();
        self.refuse_switch_while_merging()?;
        let Some(name) = self
            .version_control
            .current_branch(&folder)
            .map_err(version_control_error)?
        else {
            return self.project_state();
        };
        let failed = self
            .current_project()?
            .id_migration_pending
            .as_ref()
            .is_some_and(|pending| pending.failure.is_some());
        if failed && choice.is_none() {
            self.leave_ai_state(Lapse::BranchSwitched);
            return self.reload_after_checkout(Some(&name), Some(ProgressAction::MigrateBranch));
        }
        // Before the Working Changes are settled for nothing.
        if self.branches_from_before(&folder)?.contains(&name) {
            self.refuse_behind_upstream(&folder, &name)?;
        }
        if self.settle_working_changes(&folder, choice)? {
            return Err(version_control_error(
                version_control::VersionControlError::WorkingChangesBlockSwitch { branch: name },
            ));
        }
        self.migrate_branch_from_before(&folder, &name)?;
        self.migrate_freeforms(&folder, Some(&name))?;
        self.migrate_views(&folder, Some(&name))?;
        self.leave_ai_state(Lapse::BranchSwitched);
        self.reload_after_checkout(Some(&name), Some(ProgressAction::MigrateBranch))
    }

    /// Migrates what is from before in the repository of `folder`, in this order: the branches to
    /// the ID system, so that what exists only in one has its Branch ID as a Freeform too and its
    /// Storeys give it to their Views, then the Freeforms (#553), then the Views (#579). `current`
    /// is the current branch, which the caller knows, so that no migration reads it again and
    /// fails there without a word (#678). A migration that fails leaves the project as it is, and
    /// the next opening or checkout tries again; [`Self::pending_migration`] makes the question of
    /// what is returned.
    ///
    /// A branch an earlier opening found in the new format is not read again
    /// (`migrated_branches.rs`), also while the current one waits: a project whose branches all
    /// are costs only the list of them.
    pub(crate) fn migrate_from_before(&self, folder: &Path, current: Option<&str>) -> NotMigrated {
        let tips = match self.branch_tips(folder) {
            Ok(tips) => tips,
            Err(error) => {
                return NotMigrated {
                    waits: false,
                    failure: Some(error),
                };
            }
        };
        let unknown = self.unknown_tips(folder, &tips);
        if unknown.is_empty() {
            return NotMigrated::default();
        }
        // One that fails leaves the Working Changes as they are.
        let finished = self.finish_interrupted_migration(folder);
        if finished.is_ok() {
            let migrated = self.migrated_tips(folder, &unknown).unwrap_or_default();
            let is_old = |name: &String| {
                !migrated.contains_key(name) && unknown.iter().any(|(old, _)| old == name)
            };
            if !migrated.is_empty() {
                let mut tips = tips;
                tips.retain(|name, _| !is_old(name));
                self.remember_migrated_branches(folder, tips);
            }
            if migrated.len() == unknown.len() {
                return NotMigrated::default();
            }
        }
        let mut left = NotMigrated {
            waits: false,
            failure: finished.err(),
        };
        // Each one also after one that failed.
        for migration in [
            Self::migrate_id_system,
            Self::migrate_freeforms,
            Self::migrate_views,
        ] {
            match migration(self, folder, current) {
                Ok(pending) => left.waits |= pending.is_some(),
                Err(error) => left.failure = left.failure.or(Some(error)),
            }
        }
        left
    }

    /// The question about `branch`, the current one, whose state in the project folder is
    /// `snapshot`, after the migration left `left`: none if nothing is from before any more. A
    /// failure comes before the Working Changes, because committing or discarding them would not
    /// help (#678); one of another branch alone is none of the current one.
    pub(crate) fn pending_migration(
        &self,
        left: NotMigrated,
        branch: Option<&str>,
        snapshot: &ProjectSnapshot,
    ) -> Option<PendingMigration> {
        let branch = branch?;
        let failure = left
            .failure
            .filter(|_| self.is_from_before(snapshot, Some(branch)));
        let failure = match failure {
            None if !left.waits => match self.freeforms_waiting_in_working_changes(snapshot) {
                Ok(false) => return None,
                Ok(true) => None,
                Err(error) => Some(error),
            },
            failure => failure,
        };
        Some(PendingMigration {
            branch: branch.to_string(),
            failure: failure.map(|error| error.to_string()),
        })
    }

    /// Whether `snapshot`, the project folder after a checkout of `branch`, may be from before: it
    /// has an old Freeform or lacks Views or supplied entries (#579), or the branch besides `main`
    /// has no Branch Code.
    pub(crate) fn is_from_before(&self, snapshot: &ProjectSnapshot, branch: Option<&str>) -> bool {
        has_old_freeforms(snapshot)
            || needs_view_migration(snapshot)
            || branch.is_some_and(|name| name != MAIN && branch_code_of(snapshot, name).is_none())
    }

    /// Migrates every local branch from before in the repository of `folder` (see the module),
    /// but `current`, the current one, if it has Working Changes; returns its name then.
    pub(crate) fn migrate_id_system(
        &self,
        folder: &Path,
        current: Option<&str>,
    ) -> Result<Option<String>, OrchestratorError> {
        let mut old = self.branches_from_before(folder)?;
        let mut pending = None;
        if let Some(current) = current.filter(|current| old.iter().any(|name| name == current))
            && self.has_blocking_working_changes(folder)?
        {
            old.retain(|name| name != current);
            pending = Some(current.to_string());
        }
        self.migrate_branches(folder, &old, pending.as_deref(), current)?;
        Ok(pending)
    }

    /// Migrates the branch `name` if it is from before.
    pub(crate) fn migrate_branch_from_before(
        &self,
        folder: &Path,
        name: &str,
    ) -> Result<(), OrchestratorError> {
        let old = self.branches_from_before(folder)?;
        if old.iter().any(|old| old == name) {
            self.migrate_branches(folder, &[name.to_string()], None, Some(name))?;
        }
        Ok(())
    }

    /// Gives what only the new branch `name` with the Branch Code `code` has a Branch ID, if the
    /// commit `commit_id` it was made at is from before: its `branch-codes.json` lists no branch,
    /// while in the new ID system every branch besides `main` lists at least its own code.
    pub(crate) fn migrate_new_branch(
        &self,
        folder: &Path,
        name: &str,
        code: &str,
        commit_id: &str,
    ) -> Result<(), OrchestratorError> {
        let version_control = self.version_control.as_ref();
        let codes = version_control
            .file_at_commit(folder, commit_id, BRANCH_CODES_RECORD)
            .map_err(version_control_error)?;
        if codes.is_some_and(|text| !parse_branch_codes(&text).is_empty()) {
            return Ok(());
        }
        match branch_tip(version_control, folder, MAIN)? {
            Some(main_tip) => self
                .migrate_branch_to_code(folder, name, code, &main_tip)
                .map(|_| ()),
            None => Ok(()),
        }
    }

    /// Migrates the local branch `source` to the ID system before something of it comes into the
    /// current branch (#682), if it has no Branch Code: a new object of it has a Main ID that
    /// another one of `main` may have meanwhile, which would move up or be refused then. For the
    /// current branch itself see [`Self::migrate_target_branch`]. `target_commit` is the commit
    /// it comes to and `main_commit` that of `main`. The caller migrates only if one of the two
    /// sides is `main`: another branch may have merged `source` with its Main IDs before, and new
    /// IDs would make a deleted and a new object of each. One commit on `source` and nothing else,
    /// so that nothing is written if it fails, as while it is behind its Upstream; `main` gets the
    /// code with what comes. The error says that it failed and why. Returns old ID → Branch ID. A
    /// branch that has nothing `target_commit` lacks stays as it is, and so does every branch
    /// without a commit on `main`, as on opening.
    pub(crate) fn migrate_branch_to_merge(
        &self,
        folder: &Path,
        source: &str,
        target_commit: Option<&str>,
        main_commit: Option<&str>,
    ) -> Result<BTreeMap<String, String>, OrchestratorError> {
        let version_control = self.version_control.as_ref();
        let (Some(target), Some(main)) = (target_commit, main_commit) else {
            return Ok(BTreeMap::new());
        };
        if source == MAIN {
            return Ok(BTreeMap::new());
        }
        let Some(tip) = branch_tip(version_control, folder, source)? else {
            return Ok(BTreeMap::new());
        };
        if branch_code_at(version_control, folder, Some(&tip), source)?.is_some() {
            return Ok(BTreeMap::new());
        }
        let common = version_control
            .merge_base(folder, target, &tip)
            .map_err(version_control_error)?;
        if common.is_none_or(|common| common == tip) {
            return Ok(BTreeMap::new());
        }
        let migrate = || {
            let main_text = version_control
                .file_at_commit(folder, main, BRANCH_CODES_RECORD)
                .map_err(version_control_error)?;
            let codes = self.codes_for(folder, &[source.to_string()], main_text.as_deref())?;
            self.migrate_branch_to_code(folder, source, &codes[source], main)
        };
        migrate().map_err(|error| OrchestratorError::VersionControl {
            message: format!(
                "Der Branch „{source}“ ist noch im alten Format und ließ sich nicht umstellen: {error}"
            ),
        })
    }

    /// Migrates the current branch `branch` before `main` at `main_commit` is merged into it (#682),
    /// by the rules of [`Self::migrate_branch_to_merge`]: a new object on both sides with the same
    /// Main ID would refuse the merge. The caller has made sure that no Working Changes are open.
    /// If the branch moved, the project loads again, without its Undo Steps, as after
    /// [`Self::migrate_current_branch`].
    pub(crate) fn migrate_target_branch(
        &mut self,
        folder: &Path,
        branch: &str,
        main_commit: Option<&str>,
    ) -> Result<(), OrchestratorError> {
        let before = branch_tip(self.version_control.as_ref(), folder, branch)?;
        self.migrate_branch_to_merge(folder, branch, main_commit, main_commit)?;
        if branch_tip(self.version_control.as_ref(), folder, branch)? != before {
            self.leave_ai_state(Lapse::BranchSwitched);
            self.reload_after_checkout(Some(branch), None)?;
        }
        Ok(())
    }

    /// The local branches besides `main` without an entry of their own in `branch-codes.json`
    /// of their last commit; none without a commit on `main`.
    pub(crate) fn branches_from_before(
        &self,
        folder: &Path,
    ) -> Result<Vec<String>, OrchestratorError> {
        let version_control = self.version_control.as_ref();
        let branches = version_control
            .branches(folder)
            .map_err(version_control_error)?;
        if !branches
            .iter()
            .any(|branch| branch.name == MAIN && branch.commit_id.is_some())
        {
            return Ok(Vec::new());
        }
        let mut old = Vec::new();
        for branch in branches {
            if branch.name == MAIN {
                continue;
            }
            let Some(tip) = branch.commit_id.as_deref() else {
                continue;
            };
            if branch_code_at(version_control, folder, Some(tip), &branch.name)?.is_none() {
                old.push(branch.name);
            }
        }
        Ok(old)
    }

    /// Migrates the branches `names` from before: their codes, and the code of `waiting` (a
    /// branch whose migration waits for the question), into `branch-codes.json` of `main` in
    /// one commit if it lacks one of them, then each branch of `names` in a commit of its own. The
    /// failure of another branch than `current` stops none (see [`none_of_the_current`]).
    fn migrate_branches(
        &self,
        folder: &Path,
        names: &[String],
        waiting: Option<&str>,
        current: Option<&str>,
    ) -> Result<(), OrchestratorError> {
        if names.is_empty() && waiting.is_none() {
            return Ok(());
        }
        let version_control = self.version_control.as_ref();
        let Some(main_tip) = branch_tip(version_control, folder, MAIN)? else {
            return Ok(());
        };
        let main_text = version_control
            .file_at_commit(folder, &main_tip, BRANCH_CODES_RECORD)
            .map_err(version_control_error)?;
        let all: Vec<String> = names
            .iter()
            .cloned()
            .chain(waiting.map(str::to_string))
            .collect();
        let codes = self.codes_for(folder, &all, main_text.as_deref())?;
        self.list_codes_on_main(folder, main_text, &codes)?;
        for (name, code) in codes.iter().filter(|(name, _)| names.contains(name)) {
            let migrated = self.migrate_branch_to_code(folder, name, code, &main_tip);
            none_of_the_current(migrated, name, current)?;
        }
        Ok(())
    }

    /// Lists the code `code` of the branch `name`, which is from before, in `branch-codes.json`
    /// of `main`: its migration takes it from there.
    pub(crate) fn list_code_on_main(
        &self,
        folder: &Path,
        name: &str,
        code: &str,
    ) -> Result<(), OrchestratorError> {
        let version_control = self.version_control.as_ref();
        let Some(main_tip) = branch_tip(version_control, folder, MAIN)? else {
            return Ok(());
        };
        let main_text = version_control
            .file_at_commit(folder, &main_tip, BRANCH_CODES_RECORD)
            .map_err(version_control_error)?;
        let codes = BTreeMap::from([(name.to_string(), code.to_string())]);
        self.list_codes_on_main(folder, main_text, &codes)
    }

    /// Adds `codes`, by branch, to `branch-codes.json` of `main`, whose text is `main_text`, in
    /// one commit; none if it lists them already.
    fn list_codes_on_main(
        &self,
        folder: &Path,
        main_text: Option<String>,
        codes: &BTreeMap<String, String>,
    ) -> Result<(), OrchestratorError> {
        let mut text = main_text.clone();
        for (name, code) in codes {
            text = Some(codes_text_with(text.as_deref(), name, code)?);
        }
        if text != main_text {
            self.version_control
                .commit_files_to_branch(
                    folder,
                    MAIN,
                    &format!("{MIGRATED}\n"),
                    &[(BRANCH_CODES_RECORD.to_string(), text)],
                )
                .map_err(version_control_error)?;
        }
        Ok(())
    }

    /// The code of each branch of `names`: the one `branch-codes.json` of `main` (`main_text`)
    /// lists for it, else the suggestion for its name, which no other branch has.
    fn codes_for(
        &self,
        folder: &Path,
        names: &[String],
        main_text: Option<&str>,
    ) -> Result<BTreeMap<String, String>, OrchestratorError> {
        let listed = main_text.map(parse_branch_codes).unwrap_or_default();
        let mut taken: BTreeSet<String> = listed.values().cloned().collect();
        for codes in codes_of_branches(self.version_control.as_ref(), folder)? {
            taken.extend(codes.into_values());
        }
        let mut codes = BTreeMap::new();
        for name in names {
            let code = match listed.get(name) {
                Some(code) if is_branch_code(code) => code.clone(),
                _ => suggest_branch_code(name, |code| taken.contains(code)),
            };
            taken.insert(code.clone());
            codes.insert(name.clone(), code);
        }
        Ok(codes)
    }

    /// Refuses the migration of the branch `name` while its Upstream, as of the last Fetch, has
    /// commits it lacks (#682): the branch may be migrated there already or go on in the old format,
    /// and with other random parts here the same object would exist twice after the Pull.
    fn refuse_behind_upstream(&self, folder: &Path, name: &str) -> Result<(), OrchestratorError> {
        let upstream = self
            .version_control
            .upstream(folder, name)
            .map_err(version_control_error)?;
        match upstream {
            Some(upstream) if upstream.behind > 0 => Err(OrchestratorError::VersionControl {
                message: format!(
                    "„{}“ hat Commits, die „{name}“ hier noch fehlen. Hol sie zuerst mit einem Pull auf „{name}“.",
                    upstream.name
                ),
            }),
            _ => Ok(()),
        }
    }

    /// Migrates the branch `name` to the code `code` in a commit „ID-System umgestellt“ that
    /// names every ID it changes; `main_tip` is the last commit of `main` before the migration.
    /// Refused while the branch is behind its Upstream ([`Self::refuse_behind_upstream`]).
    /// Returns old ID → Branch ID.
    /// No commit if the branch has the code already and nothing only it has a Main ID.
    fn migrate_branch_to_code(
        &self,
        folder: &Path,
        name: &str,
        code: &str,
        main_tip: &str,
    ) -> Result<BTreeMap<String, String>, OrchestratorError> {
        let Some(tip) = branch_tip(self.version_control.as_ref(), folder, name)? else {
            return Ok(BTreeMap::new());
        };
        self.refuse_behind_upstream(folder, name)?;
        let common = self
            .version_control
            .merge_base(folder, main_tip, &tip)
            .map_err(version_control_error)?
            .map(|common| self.commit_records(folder, &common))
            .transpose()?;
        let branch = self.commit_records(folder, &tip)?;
        let main = self.commit_records(folder, main_tip)?;
        let scheme = IdScheme::branch(code, self.id_random.clone())
            .ok_or_else(|| branch_code_error(invalid_code(code)))?;
        let (renamed, records) = migrate_to_branch_ids(&branch, common.as_ref(), &main, scheme);
        if renamed.is_empty() && branch_code_of(&branch, name).as_deref() == Some(code) {
            return Ok(renamed);
        }
        let mut files: Vec<(String, Option<String>)> = records
            .iter()
            .map(|record| {
                (
                    format_project_record_path(record.path()),
                    record.after().map(str::to_string),
                )
            })
            .collect();
        let codes = branch
            .record(BRANCH_CODES_RECORD)
            .map(|record| record.text());
        files.push((
            BRANCH_CODES_RECORD.to_string(),
            Some(codes_text_with(codes, name, code)?),
        ));
        let mut message = format!("{MIGRATED}\n");
        if !renamed.is_empty() {
            message.push('\n');
            for (old, new) in &renamed {
                message.push_str(&renamed_id_line(old, new));
            }
        }
        self.version_control
            .commit_files_to_branch(folder, name, &message, &files)
            .map_err(version_control_error)?;
        Ok(renamed)
    }
}
