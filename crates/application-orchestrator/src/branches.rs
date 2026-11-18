//! Model Branches of the open project (#360): the list of branches, creating one from the
//! current state and switching to another one. Version control checks the name and writes
//! the state of the other branch into the project folder; the orchestrator then loads the
//! project again (see [`Orchestrator::reload_after_checkout`]).

use serde::Serialize;
use version_control::{BranchInfo, CommitInfo, VersionControlError};

use crate::ai::Lapse;
use crate::model_commit::version_control_error;
use crate::{Orchestrator, OrchestratorError, ProjectState};

/// One Model Commit in the history of the open project.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct HistoryCommit {
    /// ID of the commit, as [`Orchestrator::model_commit`] returns it.
    pub id: String,
    /// IDs of its parents: none for the first commit, two for a merge commit.
    pub parents: Vec<String>,
    /// Title of the Model Commit.
    pub title: String,
    /// Its description; empty if it has none.
    pub description: String,
    /// The Validation Warnings the commit was made with, one entry each.
    pub warnings: Vec<String>,
    /// Name of the author.
    pub author: String,
    /// When it was made, in seconds since 1 January 1970 (UTC).
    pub time: f64,
    /// Names of the branches that point at this commit, sorted.
    pub branches: Vec<String>,
}

/// One Model Branch of the open project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ModelBranch {
    /// Name of the branch, e.g. `main` or `variante`.
    pub name: String,
    /// ID of its last commit; `None` for `main` before the first Model Commit.
    pub commit_id: Option<String>,
    /// Whether it is the current branch, the one the project folder shows.
    pub current: bool,
}

impl Orchestrator {
    /// The Model Branches of the open project, sorted by name, the current one marked.
    pub fn branches(&self) -> Result<Vec<ModelBranch>, OrchestratorError> {
        let folder = self.current_project()?.snapshot.root();
        Ok(self
            .version_control
            .branches(folder)
            .map_err(version_control_error)?
            .into_iter()
            .map(ModelBranch::from)
            .collect())
    }

    /// „Neuer Branch“: creates the branch `name` at the last commit of the current branch
    /// and makes it the current one. The project folder stays as it is, so the Working
    /// Changes and the Undo Steps come along. Returns the Model Branches after it. Nothing
    /// is created if the name breaks a rule of Git or a branch of that name exists (the
    /// error says which), or before the first Model Commit.
    pub fn create_branch(&mut self, name: &str) -> Result<Vec<ModelBranch>, OrchestratorError> {
        let folder = self.current_project()?.snapshot.root();
        self.version_control
            .create_branch(folder, name, None)
            .map_err(version_control_error)?;
        self.version_control
            .switch_branch(folder, name)
            .map_err(version_control_error)?;
        self.branches()
    }

    /// „Branch hier anlegen“ (#362): creates the branch `name` at the commit `commit_id` of
    /// the history. The current branch and the project folder stay as they are; „Wechseln“
    /// makes it the current one. Returns the Model Branches after it. Nothing is created if
    /// the name breaks a rule of Git or exists already (the error says which).
    pub fn create_branch_at(
        &mut self,
        name: &str,
        commit_id: &str,
    ) -> Result<Vec<ModelBranch>, OrchestratorError> {
        let folder = self.current_project()?.snapshot.root();
        self.version_control
            .create_branch(folder, name, Some(commit_id))
            .map_err(version_control_error)?;
        self.branches()
    }

    /// The history of the open project: the Model Commits of every branch in topological
    /// order (a commit before its parents, newer ones first), `limit` of them after the first
    /// `offset`. Empty before the first Model Commit and after the last page. It changes
    /// nothing.
    pub fn history(
        &self,
        offset: u32,
        limit: u32,
    ) -> Result<Vec<HistoryCommit>, OrchestratorError> {
        let folder = self.current_project()?.snapshot.root();
        Ok(self
            .version_control
            .history(folder, offset as usize, limit as usize)
            .map_err(version_control_error)?
            .into_iter()
            .map(HistoryCommit::from)
            .collect())
    }

    /// „Wechseln“: makes `name` the current branch and loads the project again from the
    /// state of its last commit, as opening it does: the Undo Steps are empty, an open AI
    /// Change Set lapses with „Branch gewechselt“, and the Zwischenablage and the choices of
    /// the session stay. Working Changes block it; nothing else changes then.
    ///
    /// The AI Change Set lapses first, so its Provenance Log is written on the branch it was
    /// made on: that file is a Working Change and blocks the switch like any other.
    /// Switching to the current branch changes nothing.
    pub fn switch_branch(&mut self, name: &str) -> Result<ProjectState, OrchestratorError> {
        let folder = self.current_project()?.snapshot.root().to_path_buf();
        let branches = self
            .version_control
            .branches(&folder)
            .map_err(version_control_error)?;
        match branches.iter().find(|branch| branch.name == name) {
            None => {
                return Err(version_control_error(VersionControlError::BranchMissing {
                    name: name.to_string(),
                }));
            }
            Some(branch) if branch.is_current => return self.project_state(),
            Some(_) => {}
        }
        self.leave_ai_state(Lapse::BranchSwitched);
        if self
            .version_control
            .has_working_changes(&folder)
            .map_err(version_control_error)?
        {
            return Err(version_control_error(
                VersionControlError::WorkingChangesBlockSwitch {
                    branch: name.to_string(),
                },
            ));
        }
        self.version_control
            .switch_branch(&folder, name)
            .map_err(version_control_error)?;
        self.reload_after_checkout()
    }
}

impl From<BranchInfo> for ModelBranch {
    fn from(branch: BranchInfo) -> Self {
        Self {
            name: branch.name,
            commit_id: branch.commit_id,
            current: branch.is_current,
        }
    }
}

impl From<CommitInfo> for HistoryCommit {
    fn from(commit: CommitInfo) -> Self {
        Self {
            id: commit.id,
            parents: commit.parents,
            title: commit.title,
            description: commit.description,
            warnings: commit.warnings,
            author: commit.author,
            time: commit.time as f64,
            branches: commit.branches,
        }
    }
}
