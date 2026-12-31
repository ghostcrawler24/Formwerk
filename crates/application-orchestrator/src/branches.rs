//! Model Branches of the open project (#360): the list of branches, creating one from the
//! current state and switching to another one. Version control checks the name and writes
//! the state of the other branch into the project folder; the orchestrator then loads the
//! project again (see [`Orchestrator::reload_after_checkout`]).

use std::path::Path;

use serde::{Deserialize, Serialize};
use version_control::{
    BranchInfo, ChangedFile, CommitInfo, Upstream, VersionControl, VersionControlError,
};

use crate::agent_guide::{GUIDE_FILE, SCHEMA_FOLDER};
use crate::ai::Lapse;
use crate::branch_codes::branch_code_at;
use crate::id_migration::PendingMigration;
use crate::model_commit::version_control_error;
use crate::{Orchestrator, OrchestratorError, ProgressAction, ProjectState};

/// Folder of the Provenance Logs in the project folder.
const PROVENANCE_FOLDER: &str = "provenance/";

/// The record of the ID counters, which the Project Kernel writes with every new ID.
const ID_COUNTERS_FILE: &str = "id-counters.json";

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
    /// Names of the remote-tracking branches that point at this commit, sorted, e.g.
    /// `origin/main` (#405); the history draws them apart from the local ones. Left out while
    /// there are none.
    // `default` last: it makes the field optional for specta, which takes the test of
    // `skip_serializing_if` as optional only for `Option::is_none`.
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub remote_branches: Vec<String>,
}
/// The branch of a new project, which is never deleted and has no Branch Code: the one into
/// which an object arrives with its Main ID (ADR 0019).
pub(crate) const MAIN: &str = "main";

/// The local branch `name` in `folder`; `None` if there is none.
pub(crate) fn local_branch(
    version_control: &dyn VersionControl,
    folder: &Path,
    name: &str,
) -> Result<Option<BranchInfo>, OrchestratorError> {
    Ok(version_control
        .branches(folder)
        .map_err(version_control_error)?
        .into_iter()
        .find(|branch| branch.name == name))
}

/// The last commit of the local branch `name` in `folder`; `None` without the branch or
/// without a commit.
pub(crate) fn branch_tip(
    version_control: &dyn VersionControl,
    folder: &Path,
    name: &str,
) -> Result<Option<String>, OrchestratorError> {
    Ok(local_branch(version_control, folder, name)?.and_then(|branch| branch.commit_id))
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
    /// Its counterpart in the Remote with ahead and behind (#405); `None` without one, e.g.
    /// before the first Push, and then left out.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub upstream: Option<BranchUpstream>,
    /// Whether it exists only in the Remote (#407): no local branch of that name yet. The
    /// list of the branch button marks it; „Wechseln“ makes it a local branch with its
    /// Upstream. Left out for a local branch.
    // `default` last, as with `remote_branches`: it makes the field optional for specta.
    #[serde(skip_serializing_if = "std::ops::Not::not", default)]
    pub remote_only: bool,
    /// Its Branch Code (#455), e.g. `DV`, from `branch-codes.json` at its last commit; the list
    /// of the branch button shows it grey behind the name. Left out for `main` and for a
    /// branch without an entry.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub branch_code: Option<String>,
}

/// The Upstream of a Model Branch (#405), as of the last Fetch or Push.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct BranchUpstream {
    /// Name of the remote-tracking branch, e.g. `origin/main`.
    pub name: String,
    /// How many commits of the branch the Remote does not have: ↑ at the branch button.
    pub ahead: u32,
    /// How many commits of the Remote the branch does not have: ↓ at the branch button.
    pub behind: u32,
}

/// What „Wechseln“ does with Working Changes (#361), chosen in the dialog „Du hast Änderungen,
/// die nicht committet sind“ (the third way, „Abbrechen“, is no call).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, specta::Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SwitchChoice {
    /// „Erst committen“: makes a Model Commit with this title and description on the branch
    /// the changes were made on, then switches.
    Commit {
        /// Title of the Model Commit.
        title: String,
        /// Description of the Model Commit; may be empty.
        description: String,
    },
    /// „Verwerfen und wechseln“: puts the project folder back to the last commit, new files
    /// included, then switches.
    Discard,
}

impl Orchestrator {
    /// The Model Branches of the open project, sorted by name, the current one marked, each
    /// with its Upstream (#405).
    pub fn branches(&self) -> Result<Vec<ModelBranch>, OrchestratorError> {
        let folder = self.current_project()?.snapshot.root();
        model_branches(self.version_control.as_ref(), folder)
    }

    /// „Neuer Branch“: creates the branch `name` at the last commit of the current branch
    /// and makes it the current one, with the Branch Code `code` (the suggestion for `name`
    /// without one, #455). The project folder stays as it is, so the Working Changes and the
    /// Undo Steps come along. The branch gets a first commit „Branch <Name> angelegt (Kürzel
    /// <Code>)“ that adds its entry to `branch-codes.json` and nothing else. Made from a branch
    /// whose migration to the ID system still waits for the question (#465), it waits in its
    /// place, with its code listed on `main` until then. Returns the Model Branches after it. Nothing is created if the name breaks a rule of Git or a branch of
    /// that name exists, or the code is of the wrong form or another branch has it (the error
    /// says which), or before the first Model Commit.
    pub fn create_branch(
        &mut self,
        name: &str,
        code: Option<&str>,
    ) -> Result<Vec<ModelBranch>, OrchestratorError> {
        let folder = self.current_project()?.snapshot.root().to_path_buf();
        self.refuse_switch_while_merging()?;
        let code = self.code_for_new_branch(name, code)?;
        let previous = self
            .version_control
            .current_branch(&folder)
            .map_err(version_control_error)?;
        let from_before = match &previous {
            Some(previous) => self.branches_from_before(&folder)?.contains(previous),
            None => false,
        };
        self.version_control
            .create_branch(&folder, name, None)
            .map_err(version_control_error)?;
        self.version_control
            .switch_branch(&folder, name)
            .map_err(version_control_error)?;
        let coded = if from_before {
            // A code of its own would make it count as migrated, with the Main IDs of before.
            self.list_code_on_main(&folder, name, &code)
        } else {
            self.commit_branch_code(&folder, name, &code, &created_title(name, &code))
        };
        coded
            .and_then(|()| self.load_branch_code(&folder, Some(ProgressAction::CreateBranch)))
            .inspect_err(|_| self.withdraw_new_branch(&folder, previous.as_deref(), name))?;
        let project = self.current_project()?;
        let asked = project.id_migration_pending.clone();
        let failed = asked.as_ref().and_then(|asked| asked.failure.clone());
        let question = |failure: Option<String>| {
            Some(PendingMigration {
                branch: name.to_string(),
                failure,
            })
        };
        let pending = if from_before {
            question(failed)
        } else if asked.is_some() {
            // The Working Changes came along: the question is about the new branch now, also if
            // version control cannot say whether they still wait or the migration failed (#678).
            let waits = self
                .freeforms_waiting_in_working_changes(&project.snapshot)
                .and_then(|waits| Ok(waits || self.views_waiting(&folder, name)?));
            match waits {
                Ok(true) => question(None),
                Ok(false)
                    if failed.is_some() && self.is_from_before(&project.snapshot, Some(name)) =>
                {
                    question(failed)
                }
                Ok(false) => None,
                Err(error) => question(Some(error.to_string())),
            }
        } else {
            None
        };
        if let Some(project) = &mut self.open_project {
            project.id_migration_pending = pending;
        }
        self.branches()
    }

    /// „Branch hier anlegen“ (#362): creates the branch `name` at the commit `commit_id` of
    /// the history and makes it the current one, like „Neuer Branch“ (#354): the project loads
    /// from that commit as with [`Orchestrator::switch_branch`], whose rules for Working
    /// Changes and `choice` apply (#361). The branch has the Branch Code `code` (the suggestion
    /// without one) in a first commit of its own, as with [`Orchestrator::create_branch`]; the
    /// state of a commit from before the ID system, with an old Freeform or without Views is
    /// migrated after it (#465, #553, #579). Nothing is created if the name breaks a rule of Git or
    /// exists already or the code does not fit (the error says which), and nothing stays created if
    /// the switch does not take place. The project loads once, after those commits.
    pub fn create_branch_at(
        &mut self,
        name: &str,
        code: Option<&str>,
        commit_id: &str,
        choice: Option<SwitchChoice>,
    ) -> Result<ProjectState, OrchestratorError> {
        let folder = self.current_project()?.snapshot.root().to_path_buf();
        self.refuse_switch_while_merging()?;
        let code = self.code_for_new_branch(name, code)?;
        let previous = self
            .version_control
            .current_branch(&folder)
            .map_err(version_control_error)?;
        self.version_control
            .create_branch(&folder, name, Some(commit_id))
            .map_err(version_control_error)?;
        self.check_out(&folder, name, choice).inspect_err(|_| {
            let _ = self.version_control.delete_branch(&folder, name);
        })?;
        // The code before the project loads: without one the branch counts as from before.
        let coded = self
            .commit_branch_code(&folder, name, &code, &created_title(name, &code))
            .and_then(|()| self.migrate_new_branch(&folder, name, &code, commit_id));
        let current = match &coded {
            Ok(()) => Some(name),
            Err(_) => {
                self.withdraw_new_branch(&folder, previous.as_deref(), name);
                previous.as_deref()
            }
        };
        let state = self.reload_after_checkout(current, Some(ProgressAction::CreateBranch));
        coded.and(state)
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
    /// the session stay.
    ///
    /// Working Changes block it, unless `choice` says what to do with them (#361): `Commit`
    /// makes a Model Commit first, with the checks of every Model Commit; if it fails, its
    /// error is the answer and nothing is switched. `Discard` puts the folder back to the
    /// last commit first. Without Working Changes, `choice` does nothing. A branch from before
    /// the ID system of ADR 0019, with an old Freeform or without Views, e.g. one that existed
    /// only in the Remote, is migrated once it is checked out (#465, #553, #579).
    ///
    /// The AI Change Set lapses only once the switch is made (Story 23: as on closing the
    /// project): a refused switch keeps it open (Story 20, „Abbrechen“), and its Provenance
    /// Log neither blocks the switch nor goes into the commit of `Commit` or away with
    /// `Discard`. Like after closing, the log stays in the project folder, a Working Change
    /// that comes along into the other branch. There, as every new file under `provenance/`,
    /// it blocks no further switch (Story 74): it comes along until a Model Commit takes it.
    /// Beside other Working Changes it is one of them. Switching to the current branch
    /// changes nothing.
    pub fn switch_branch(
        &mut self,
        name: &str,
        choice: Option<SwitchChoice>,
    ) -> Result<ProjectState, OrchestratorError> {
        let folder = self.current_project()?.snapshot.root().to_path_buf();
        self.refuse_switch_while_merging()?;
        if !self.check_out(&folder, name, choice)? {
            return self.project_state();
        }
        self.reload_after_checkout(Some(name), Some(ProgressAction::SwitchBranch))
    }

    /// The switch of [`Self::switch_branch`] to `name` in the project folder `folder`, with
    /// `choice` for the Working Changes; the project has to load again then. `false`, and nothing
    /// done, if it is the current branch.
    fn check_out(
        &mut self,
        folder: &Path,
        name: &str,
        choice: Option<SwitchChoice>,
    ) -> Result<bool, OrchestratorError> {
        let branches = self
            .version_control
            .branches(folder)
            .map_err(version_control_error)?;
        match branches.iter().find(|branch| branch.name == name) {
            None if self.is_remote_only(folder, name)? => {}
            None => {
                return Err(version_control_error(VersionControlError::BranchMissing {
                    name: name.to_string(),
                }));
            }
            Some(branch) if branch.is_current => return Ok(false),
            Some(_) => {}
        }
        let changed = self.changed_files_beyond_formwerks_own(folder)?;
        if !changed.is_empty() {
            match choice {
                None if changed.iter().all(comes_along) => {}
                None => {
                    return Err(version_control_error(
                        VersionControlError::WorkingChangesBlockSwitch {
                            branch: name.to_string(),
                        },
                    ));
                }
                Some(SwitchChoice::Commit { title, description }) => {
                    self.model_commit(&title, &description)?;
                }
                Some(SwitchChoice::Discard) => self.discard_working_changes(folder, &changed)?,
            }
        }
        self.version_control
            .switch_branch(folder, name)
            .map_err(version_control_error)?;
        self.leave_ai_state(Lapse::BranchSwitched);
        Ok(true)
    }

    /// Whether `name` is a branch that exists only in the Remote (#407).
    fn is_remote_only(&self, folder: &Path, name: &str) -> Result<bool, OrchestratorError> {
        Ok(self
            .version_control
            .remote_only_branches(folder)
            .map_err(version_control_error)?
            .iter()
            .any(|branch| branch.name == name))
    }

    /// „Löschen“ of a branch (#361): deletes the branch `name`, which is neither the current
    /// one nor `main`. Its commits are lost unless another branch holds them
    /// ([`Orchestrator::unmerged_commits`] counts them, for the question before). Returns the
    /// Model Branches after it.
    pub fn delete_branch(&mut self, name: &str) -> Result<Vec<ModelBranch>, OrchestratorError> {
        let folder = self.current_project()?.snapshot.root();
        if name == MAIN {
            return Err(OrchestratorError::VersionControl {
                message: format!("Der Branch „{name}“ lässt sich nicht löschen."),
            });
        }
        self.version_control
            .delete_branch(folder, name)
            .map_err(version_control_error)?;
        self.forget_branch_of_views(name);
        self.branches()
    }

    /// How many commits of the branch `name` stand in no other branch: the ones that are
    /// lost with it if it is deleted (#361). `0` for a branch merged elsewhere.
    pub fn unmerged_commits(&self, name: &str) -> Result<u32, OrchestratorError> {
        let folder = self.current_project()?.snapshot.root();
        self.version_control
            .unmerged_commits(folder, name)
            .map(|count| u32::try_from(count).unwrap_or(u32::MAX))
            .map_err(version_control_error)
    }
}

impl Orchestrator {
    /// Whether the project folder has Working Changes beyond the new Provenance Logs
    /// ([`comes_along`]): those a merge refuses to start or finish with. Files Formwerk
    /// writes itself go back to the last commit first if nothing else changed
    /// ([`Orchestrator::changed_files_beyond_formwerks_own`]).
    pub(crate) fn has_blocking_working_changes(
        &self,
        folder: &Path,
    ) -> Result<bool, OrchestratorError> {
        let changed = self.changed_files_beyond_formwerks_own(folder)?;
        Ok(!changed.iter().all(comes_along))
    }

    /// Before a Pull (#406): what to do with the Working Changes that would block it, as on a
    /// switch ([`Orchestrator::switch_branch`]): `Commit` makes a Model Commit first, `Discard`
    /// puts the folder back to the last commit (new Provenance Logs stay). Returns whether
    /// Working Changes still block, which they do without `choice`.
    pub(crate) fn settle_working_changes(
        &self,
        folder: &Path,
        choice: Option<SwitchChoice>,
    ) -> Result<bool, OrchestratorError> {
        let changed = self.changed_files_beyond_formwerks_own(folder)?;
        if changed.iter().all(comes_along) {
            return Ok(false);
        }
        match choice {
            None => return Ok(true),
            Some(SwitchChoice::Commit { title, description }) => {
                self.model_commit(&title, &description)?;
            }
            Some(SwitchChoice::Discard) => self.discard_working_changes(folder, &changed)?,
        }
        Ok(false)
    }

    /// The changed files of the project folder (#402). If beside the new Provenance Logs
    /// only files Formwerk writes itself changed ([`written_by_formwerk`]), they carry no
    /// Working Change the panel shows: they go back to the last commit first, so that they
    /// block neither a switch nor a merge. Beside a real Working Change they stay and go
    /// with it into a Model Commit or away with „Verwerfen“.
    fn changed_files_beyond_formwerks_own(
        &self,
        folder: &Path,
    ) -> Result<Vec<ChangedFile>, OrchestratorError> {
        let changed = self
            .version_control
            .changed_files(folder)
            .map_err(version_control_error)?;
        let only_formwerks_own = changed.iter().any(written_by_formwerk)
            && changed
                .iter()
                .all(|file| comes_along(file) || written_by_formwerk(file));
        if !only_formwerks_own {
            return Ok(changed);
        }
        self.discard_working_changes(folder, &changed)?;
        self.version_control
            .changed_files(folder)
            .map_err(version_control_error)
    }

    /// Puts the project folder back to the last commit, but leaves the new files under
    /// `provenance/` where they are (Story 74), the same ones [`comes_along`] names. The
    /// version control removes every new file, so they are read first and written back.
    pub(crate) fn discard_working_changes(
        &self,
        folder: &Path,
        changed: &[ChangedFile],
    ) -> Result<(), OrchestratorError> {
        let kept = changed
            .iter()
            .filter(|file| comes_along(file))
            .map(|file| {
                let path = folder.join(&file.path);
                std::fs::read(&path).map(|bytes| (path, bytes))
            })
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| keep_error(folder, &error))?;
        self.version_control
            .discard_working_changes(folder)
            .map_err(version_control_error)?;
        for (path, bytes) in kept {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|error| keep_error(folder, &error))?;
            }
            std::fs::write(&path, bytes).map_err(|error| keep_error(folder, &error))?;
        }
        Ok(())
    }
}

/// The title of the first commit of a new branch.
fn created_title(name: &str, code: &str) -> String {
    format!("Branch {name} angelegt (Kürzel {code})")
}

fn keep_error(folder: &Path, error: &std::io::Error) -> OrchestratorError {
    OrchestratorError::ProjectFile {
        message: format!(
            "Die Provenance-Dateien in {} ließen sich nicht erhalten: {error}",
            folder.display()
        ),
    }
}

/// Whether `file` is no Working Change that blocks a switch or a merge: a new Provenance
/// Log, e.g. of an AI Change Set that lapsed on an earlier switch. It stays in the folder
/// until a Model Commit (or the merge commit) takes it, and „Verwerfen“ leaves it alone.
pub(crate) fn comes_along(file: &ChangedFile) -> bool {
    file.new && file.path.starts_with(PROVENANCE_FOLDER)
}

/// Whether Formwerk writes `file` itself, not the user (#402): the Agent-Doku (`AGENTS.md`
/// and `schema/`), which an earlier Formwerk wrote and opening or loading after a checkout
/// removes (#403), and the ID counters, which keep the number of a component or note
/// deleted again. The Change Summary names none of them.
fn written_by_formwerk(file: &ChangedFile) -> bool {
    file.path == GUIDE_FILE
        || file
            .path
            .strip_prefix(SCHEMA_FOLDER)
            .is_some_and(|rest| rest.starts_with('/'))
        || file.path == ID_COUNTERS_FILE
}

/// The Model Branches of the repository in `folder`, each with its Upstream; also outside
/// the lock, after a Push or Fetch (#405).
pub(crate) fn model_branches(
    version_control: &dyn VersionControl,
    folder: &Path,
) -> Result<Vec<ModelBranch>, OrchestratorError> {
    let mut branches = version_control
        .branches(folder)
        .map_err(version_control_error)?
        .into_iter()
        .map(|branch| {
            let upstream = version_control
                .upstream(folder, &branch.name)
                .map_err(version_control_error)?;
            let branch_code = branch_code_at(
                version_control,
                folder,
                branch.commit_id.as_deref(),
                &branch.name,
            )?;
            Ok(ModelBranch {
                branch_code,
                ..ModelBranch::from((branch, upstream))
            })
        })
        .collect::<Result<Vec<_>, OrchestratorError>>()?;
    for branch in version_control
        .remote_only_branches(folder)
        .map_err(version_control_error)?
    {
        let branch_code = branch_code_at(
            version_control,
            folder,
            branch.commit_id.as_deref(),
            &branch.name,
        )?;
        branches.push(ModelBranch {
            remote_only: true,
            branch_code,
            ..ModelBranch::from((branch, None))
        });
    }
    branches.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(branches)
}

impl From<(BranchInfo, Option<Upstream>)> for ModelBranch {
    fn from((branch, upstream): (BranchInfo, Option<Upstream>)) -> Self {
        let count = |count: usize| u32::try_from(count).unwrap_or(u32::MAX);
        Self {
            name: branch.name,
            commit_id: branch.commit_id,
            current: branch.is_current,
            upstream: upstream.map(|upstream| BranchUpstream {
                name: upstream.name,
                ahead: count(upstream.ahead),
                behind: count(upstream.behind),
            }),
            remote_only: false,
            branch_code: None,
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
            remote_branches: commit.remote_branches,
        }
    }
}
