//! The ID-Schema of the open state (#456, ADR 0019): on `main` new IDs are Main IDs, in a
//! branch with a Branch Code in `branch-codes.json` they are Branch IDs with that code. The
//! orchestrator sets it when it loads the open project (opening, after every change and every
//! switch of branch) and gives it to every change of the kernel; a merge result and the states
//! of other commits stay without one. Git beside Formwerk may make another branch the current one
//! without changing a record; [`Orchestrator::rechecked`] notices that. The random parts of
//! Branch IDs come from the source [`Orchestrator::set_id_random`] gives, real ones by default.
//!
//! Where the branch cannot be read, e.g. because another program locks a file in `.git`, nobody
//! knows which IDs apply (#678): a change, opening and the AI stop with the error before they
//! write. What is written already or only checked keeps the ID-Schema it has.

use std::path::Path;
use std::sync::Arc;

use project_kernel::{IdRandom, IdScheme, ProjectKernelError, ProjectSnapshot, branch_code_of};
use version_control::VersionControlError;

use crate::branches::MAIN;
use crate::model_commit::version_control_error;
use crate::{CheckedSnapshot, OpenProject, Orchestrator, OrchestratorError};

impl Orchestrator {
    /// Gives the random parts of the Branch IDs from `random` from now on: a fixed sequence in
    /// tests (Seam B, parity), so the IDs are the same from run to run.
    pub fn set_id_random(&mut self, random: IdRandom) {
        self.id_random = random;
    }

    /// The ID-Schema of the state `snapshot` in its project folder: *Main* on `main`, *Branch
    /// mit Code* in a branch with an entry in its `branch-codes.json`. `None` without a branch
    /// and for a branch without an entry (one from before #455 until it is migrated, #465):
    /// it gives out Main IDs as before, but is no `main`. A branch that cannot be read is an
    /// error and not `None`, which would give out Main IDs in a branch.
    pub(crate) fn id_scheme_of(
        &self,
        snapshot: &ProjectSnapshot,
    ) -> Result<Option<IdScheme>, OrchestratorError> {
        let branch = self.branch_for_ids(snapshot.root())?;
        Ok(self.id_scheme_in(branch.as_deref(), snapshot))
    }

    /// The current branch of `folder`, on which its IDs depend: `None` without one, an error if it
    /// cannot be read.
    pub(crate) fn branch_for_ids(
        &self,
        folder: &Path,
    ) -> Result<Option<String>, OrchestratorError> {
        self.version_control
            .current_branch(folder)
            .map_err(branch_unreadable)
    }

    /// [`Self::id_scheme_of`] where it is known that `branch` is the current one.
    pub(crate) fn id_scheme_in(
        &self,
        branch: Option<&str>,
        snapshot: &ProjectSnapshot,
    ) -> Option<IdScheme> {
        let branch = branch?;
        if branch == MAIN {
            return Some(IdScheme::Main);
        }
        IdScheme::branch(branch_code_of(snapshot, branch)?, self.id_random.clone())
    }

    /// `snapshot` with its ID-Schema and no other it had, see [`Self::id_scheme_of`].
    pub(crate) fn with_id_scheme(
        &self,
        snapshot: ProjectSnapshot,
    ) -> Result<ProjectSnapshot, OrchestratorError> {
        let scheme = self.id_scheme_of(&snapshot)?;
        Ok(snapshot.with_optional_id_scheme(scheme))
    }

    /// [`Self::id_scheme_of`] for a state that is written already or only checked: where the
    /// branch cannot be read, the ID-Schema `snapshot` has. A state just loaded has none; the
    /// next change on it asks again.
    pub(crate) fn id_scheme_or_kept(&self, snapshot: &ProjectSnapshot) -> Option<IdScheme> {
        self.id_scheme_of(snapshot)
            .unwrap_or_else(|_| self.kept_id_scheme(snapshot))
    }

    /// The ID-Schema `snapshot` has, with the source of the open state for the random parts.
    pub(crate) fn kept_id_scheme(&self, snapshot: &ProjectSnapshot) -> Option<IdScheme> {
        match code_of(snapshot.id_scheme()) {
            Some(code) => IdScheme::branch(code, self.id_random.clone()),
            None => snapshot.is_explicitly_main().then_some(IdScheme::Main),
        }
    }

    /// The folder of `before` as it is on disk now, loaded and checked, see
    /// [`Self::id_scheme_or_kept`]: the ID-Schema of `before` is the one kept.
    pub(crate) fn checked_again(
        &self,
        before: &ProjectSnapshot,
    ) -> Result<CheckedSnapshot, ProjectKernelError> {
        let snapshot = self.load_snapshot(before.root())?;
        Ok(self.checked(snapshot.with_optional_id_scheme(self.kept_id_scheme(before))))
    }

    /// The open project `open` as the branch sees it that is the current one now, if its
    /// ID-Schema is not the one `open` was validated with: after e.g. `git switch main` beside
    /// Formwerk the records may be the same, but a Branch ID is an error then (#544). Nothing is
    /// loaded, and only the first call after it validates. `None` as long as the validation of
    /// `open` holds, also while the branch cannot be read; whoever shows or relies on it asks
    /// here first.
    pub(crate) fn rechecked(&self, open: &OpenProject) -> Option<Arc<CheckedSnapshot>> {
        let scheme = self.id_scheme_of(&open.snapshot).ok()?;
        if has_id_scheme(&open.snapshot, scheme.as_ref()) {
            return None;
        }
        let mut kept = open.rechecked.borrow_mut();
        let holds = |kept: &Arc<CheckedSnapshot>| has_id_scheme(&kept.snapshot, scheme.as_ref());
        if !kept.as_ref().is_some_and(holds) {
            let snapshot = open.snapshot.clone().with_optional_id_scheme(scheme);
            let report = self.validated(&snapshot);
            *kept = Some(Arc::new(CheckedSnapshot { snapshot, report }));
        }
        kept.clone()
    }
}

/// The error of an operation that needs the current branch for its IDs, but could not read it.
fn branch_unreadable(error: VersionControlError) -> OrchestratorError {
    match version_control_error(error) {
        OrchestratorError::VersionControl { message } => OrchestratorError::VersionControl {
            message: format!(
                "{message}. Ohne den Branch steht nicht fest, welche IDs gelten. Bitte noch einmal versuchen; hilft das nicht, das Projekt neu öffnen."
            ),
        },
        error => error,
    }
}

/// Whether `one` and `other` give out IDs by the same ID-Schema and are both *Main* or both not,
/// which decides whether a Branch ID is an error; where random parts come from does not count.
pub(crate) fn same_id_scheme(one: &ProjectSnapshot, other: &ProjectSnapshot) -> bool {
    one.is_explicitly_main() == other.is_explicitly_main()
        && code_of(one.id_scheme()) == code_of(other.id_scheme())
}

/// Whether `scheme` is the ID-Schema of `snapshot`, compared as [`same_id_scheme`] does.
fn has_id_scheme(snapshot: &ProjectSnapshot, scheme: Option<&IdScheme>) -> bool {
    snapshot.is_explicitly_main() == matches!(scheme, Some(IdScheme::Main))
        && code_of(snapshot.id_scheme()) == scheme.and_then(code_of)
}

/// The Branch Code of `scheme`; `None` for *Main*.
fn code_of(scheme: &IdScheme) -> Option<&str> {
    match scheme {
        IdScheme::Main => None,
        IdScheme::Branch { code, .. } => Some(code),
    }
}

/// *Branch mit Code* `scheme` with a source that gives its random parts again when told
/// ([`IdRandom::replaying`]), and that source; `None` for *Main*, which draws none.
pub(crate) fn replaying(scheme: &IdScheme) -> Option<(IdScheme, IdRandom)> {
    match scheme {
        IdScheme::Branch { code, random } => {
            let replaying = IdRandom::replaying(random.clone());
            let scheme = IdScheme::Branch {
                code: code.clone(),
                random: replaying.clone(),
            };
            Some((scheme, replaying))
        }
        IdScheme::Main => None,
    }
}
