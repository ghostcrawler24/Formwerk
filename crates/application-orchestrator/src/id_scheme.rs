//! The ID-Schema of the open state (#456, ADR 0019): on `main` new IDs are Main IDs, in a
//! branch with a Branch Code in `branch-codes.json` they are Branch IDs with that code. The
//! orchestrator sets it when it loads the open project (opening, after every change and every
//! switch of branch) and gives it to every change of the kernel; a merge result and the states
//! of other commits stay without one. The random parts of Branch IDs come from the source
//! [`Orchestrator::set_id_random`] gives, real ones by default.

use std::path::Path;

use project_kernel::{
    ChangeOutcome, ChangeSource, IdRandom, IdScheme, ProjectChange, ProjectKernelError,
    ProjectSnapshot, apply_change_from, apply_change_with_scheme, branch_code_of, load_project,
};

use crate::Orchestrator;

/// The branch whose state has Main IDs.
const MAIN: &str = "main";

impl Orchestrator {
    /// Gives the random parts of the Branch IDs from `random` from now on: a fixed sequence in
    /// tests (Seam B, parity), so the IDs are the same from run to run.
    pub fn set_id_random(&mut self, random: IdRandom) {
        self.id_random = random;
    }

    /// The ID-Schema of the state `snapshot` in its project folder: *Main* on `main`, *Branch
    /// mit Code* in a branch with an entry in its `branch-codes.json`. `None` without a branch
    /// and for a branch without an entry (one from before #455 until it is migrated, #465):
    /// it gives out Main IDs as before, but is no `main`.
    pub(crate) fn id_scheme_of(&self, snapshot: &ProjectSnapshot) -> Option<IdScheme> {
        let branch = self
            .version_control
            .current_branch(snapshot.root())
            .ok()
            .flatten()?;
        if branch == MAIN {
            return Some(IdScheme::Main);
        }
        IdScheme::branch(branch_code_of(snapshot, &branch)?, self.id_random.clone())
    }

    /// `snapshot` with its ID-Schema, see [`Self::id_scheme_of`].
    pub(crate) fn with_id_scheme(&self, snapshot: ProjectSnapshot) -> ProjectSnapshot {
        match self.id_scheme_of(&snapshot) {
            Some(scheme) => snapshot.with_id_scheme(scheme),
            None => snapshot,
        }
    }

    /// Applies `change` with the Herkunft `source` to the project in `folder` as it is on disk
    /// now, with the ID-Schema of the open state.
    pub(crate) fn apply_kernel_change(
        &self,
        folder: &Path,
        change: &ProjectChange,
        source: &ChangeSource,
    ) -> Result<ChangeOutcome, ProjectKernelError> {
        self.apply_kernel_change_replaying(folder, change, source, &[])
    }

    /// Applies `change` as [`Self::apply_kernel_change`] does, but its Branch IDs take the
    /// random parts `parts` first, in their order: those its check drew, so an entry of an AI
    /// Change Set creates the IDs its check told the AI and the user (#462).
    pub(crate) fn apply_kernel_change_replaying(
        &self,
        folder: &Path,
        change: &ProjectChange,
        source: &ChangeSource,
        parts: &[String],
    ) -> Result<ChangeOutcome, ProjectKernelError> {
        let scheme = match &self.open_project {
            Some(project) if project.snapshot.root() == folder => {
                self.id_scheme_of(&project.snapshot)
            }
            _ => self.id_scheme_of(&load_project(folder)?),
        };
        match scheme {
            Some(scheme) => {
                let scheme = match replaying(&scheme) {
                    Some((scheme, random)) => {
                        random.replay(parts);
                        scheme
                    }
                    None => scheme,
                };
                apply_change_with_scheme(folder, change, source, &scheme)
            }
            None => apply_change_from(folder, change, source),
        }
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
