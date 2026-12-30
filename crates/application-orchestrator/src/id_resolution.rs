//! Showing the current ID for an old one (#461, ADR 0019). Texts are never rewritten when an
//! object gets its Main ID, so wherever Formwerk shows an ID it resolves the one it has: the
//! open state lists, for each entity with a Branch ID of its own history, the Main ID and
//! whether the records of the open branch have it yet (`ProjectState::id_aliases`). The merge
//! logs of `main` give the Main IDs a branch that is not updated yet does not have in its own
//! records; they come from the state of the last commit of `main` (and of `origin/main`), made in
//! memory once per commit.

use std::collections::BTreeMap;

use project_kernel::{
    IdAlias, MergeLog, ProjectSnapshot, id_aliases, is_branch_id, read_merge_logs,
};

use crate::branches::{MAIN, branch_tip};
use crate::{Orchestrator, OrchestratorError};

/// What an ID the open state shows or is told resolves to: the one to show, where it was
/// earlier, and the one the records of the open state have. Also for the KI tools (#462).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdResolution {
    /// The ID to show: the Main ID once the object has one, else the ID given.
    pub current: String,
    /// The Branch ID the object had before, if it got a Main ID.
    pub earlier: Option<String>,
    /// The ID the records of the open state have: `current`, but the Branch ID in a branch that
    /// is not updated since the object arrived in `main`.
    pub record: String,
}

impl Orchestrator {
    /// What `id` resolves to in the open project: either form of an ID of an entity with a Main
    /// ID gives the same answer; any other ID (also one the project does not have) stands for
    /// itself.
    pub fn resolve_id(&self, id: &str) -> Result<IdResolution, OrchestratorError> {
        let aliases = &self.current_project()?.id_aliases;
        Ok(match IdAlias::find(aliases, id) {
            Some(alias) => IdResolution {
                current: alias.current().to_string(),
                earlier: Some(alias.earlier().to_string()),
                record: alias.record_id().to_string(),
            },
            None => IdResolution {
                current: id.to_string(),
                earlier: None,
                record: id.to_string(),
            },
        })
    }

    /// The aliases of `snapshot` (see [`project_kernel::id_aliases`]), with the merge logs of
    /// `main` where `snapshot` is a branch that has Branch IDs left. A branch that cannot be read
    /// counts as one (#678), so that it keeps its aliases.
    pub(crate) fn aliases_of(&mut self, snapshot: &ProjectSnapshot) -> Vec<IdAlias> {
        let folder = snapshot.root();
        let current = self.version_control.current_branch(folder);
        if current.ok().flatten().as_deref() == Some(MAIN) {
            return id_aliases(snapshot, &[]);
        }
        self.aliases_in_branch(snapshot)
    }

    /// [`Self::aliases_of`] for the state `snapshot` of any branch, also one that is not the
    /// current one.
    pub(crate) fn aliases_in_branch(&mut self, snapshot: &ProjectSnapshot) -> Vec<IdAlias> {
        let has_branch_ids = snapshot
            .index()
            .entities()
            .any(|entry| is_branch_id(entry.id()));
        let main_logs = if has_branch_ids {
            self.main_logs(snapshot)
        } else {
            Vec::new()
        };
        id_aliases(snapshot, &main_logs)
    }

    /// The merge logs of the last commit of `main` and of its Upstream in the project of
    /// `snapshot`; none where they cannot be read.
    fn main_logs(&mut self, snapshot: &ProjectSnapshot) -> Vec<MergeLog> {
        let folder = snapshot.root().to_path_buf();
        let vc = self.version_control.clone();
        let tips = [
            branch_tip(vc.as_ref(), &folder, MAIN).ok().flatten(),
            vc.upstream_commit(&folder, MAIN).ok().flatten(),
        ];
        let mut logs = Vec::new();
        for commit in tips.into_iter().flatten() {
            if !self.main_logs.contains_key(&commit) {
                let read = self
                    .commit_state_like(&folder, &commit, snapshot)
                    .map(|state| read_merge_logs(&state))
                    .unwrap_or_default();
                self.main_logs.insert(commit.clone(), read);
            }
            logs.extend(self.main_logs[&commit].iter().cloned());
        }
        logs
    }
}

/// The merge logs read from the state of a commit of `main`, by commit.
pub(crate) type MainLogs = BTreeMap<String, Vec<MergeLog>>;
