//! The ID-Schema of the open state (#456, ADR 0019): on `main` new IDs are Main IDs, in a
//! branch with a Branch Code in `branch-codes.json` they are Branch IDs with that code. The
//! orchestrator sets it when it loads the open project (opening, after every change and every
//! switch of branch) and gives it to every change of the kernel; a merge result and the states
//! of other commits stay without one. The random parts of Branch IDs come from the source
//! [`Orchestrator::set_id_random`] gives, real ones by default.

use project_kernel::{IdRandom, IdScheme, ProjectSnapshot, branch_code_of};

use crate::Orchestrator;
use crate::branches::MAIN;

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

    /// `snapshot` with its ID-Schema and no other it had, see [`Self::id_scheme_of`].
    pub(crate) fn with_id_scheme(&self, snapshot: ProjectSnapshot) -> ProjectSnapshot {
        let scheme = self.id_scheme_of(&snapshot);
        snapshot.with_optional_id_scheme(scheme)
    }
}

/// Whether `one` and `other` give out IDs by the same ID-Schema and are both *Main* or both not,
/// which decides whether a Branch ID is an error; where random parts come from does not count.
pub(crate) fn same_id_scheme(one: &ProjectSnapshot, other: &ProjectSnapshot) -> bool {
    let code = |snapshot: &ProjectSnapshot| match snapshot.id_scheme() {
        IdScheme::Main => None,
        IdScheme::Branch { code, .. } => Some(code.clone()),
    };
    one.is_explicitly_main() == other.is_explicitly_main() && code(one) == code(other)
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
