//! Showing the current ID for an old one (#461, ADR 0019). Texts are never rewritten when an
//! object gets its Main ID, so wherever Formwerk shows an ID it resolves the one it has: the
//! open state lists, for each entity with a Branch ID of its own history, the Main ID and
//! whether the records of the open branch have it yet (`ProjectState::id_aliases`). The merge
//! logs of `main` give the Main IDs a branch that is not updated yet does not have in its own
//! records; they come from the state of the last commit of `main` (and of `origin/main`) in
//! `.cache/commits/`, read once per commit.

use std::collections::BTreeMap;

use project_kernel::{IdAlias, IdForm, MergeLog, ProjectSnapshot, id_aliases, read_merge_logs};

use crate::{Orchestrator, OrchestratorError};

/// The branch whose Provenance files give the Main IDs.
const MAIN: &str = "main";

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
    /// `main` where `snapshot` is a branch that has Branch IDs left.
    pub(crate) fn aliases_of(&mut self, snapshot: &ProjectSnapshot) -> Vec<IdAlias> {
        let has_branch_ids = snapshot
            .index()
            .entities()
            .any(|entry| matches!(IdForm::of(entry.id()), Some(IdForm::Branch { .. })));
        let main_logs = if has_branch_ids {
            self.main_logs(snapshot)
        } else {
            Vec::new()
        };
        id_aliases(snapshot, &main_logs)
    }

    /// The merge logs of the last commit of `main` and of its Upstream, if the project in
    /// `snapshot` is in another branch; none on `main` and where they cannot be read.
    fn main_logs(&mut self, snapshot: &ProjectSnapshot) -> Vec<MergeLog> {
        let folder = snapshot.root().to_path_buf();
        let vc = self.version_control.clone();
        if vc.current_branch(&folder).ok().flatten().as_deref() == Some(MAIN) {
            return Vec::new();
        }
        let tips = [
            vc.branches(&folder).ok().and_then(|branches| {
                branches
                    .into_iter()
                    .find(|branch| branch.name == MAIN)
                    .and_then(|branch| branch.commit_id)
            }),
            vc.upstream_commit(&folder, MAIN).ok().flatten(),
        ];
        let mut logs = Vec::new();
        for commit in tips.into_iter().flatten() {
            if !self.main_logs.contains_key(&commit) {
                let read = self
                    .commit_state(&folder, &commit)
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
