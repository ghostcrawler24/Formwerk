//! Creating, opening and closing a project, and the state of the open one.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use project_kernel::{ProjectKernelError, ProjectSnapshot, complete_loaded_project};

use crate::arrival_in_main::Arrival;
use crate::id_migration::PendingMigration;
use crate::working_changes::FolderState;
use crate::{
    CheckedSnapshot, Orchestrator, OrchestratorError, ProgressAction, ProjectState, agent_guide,
};

impl Orchestrator {
    /// Creates a new project in the empty folder `folder`: the Project Kernel writes its
    /// records, version control makes the folder a repository, and the project becomes the
    /// open one and the first recently used project.
    pub fn create_project(&mut self, folder: &Path) -> Result<ProjectState, OrchestratorError> {
        let folder = absolute(folder);
        let snapshot = project_kernel::create_project(&folder).map_err(|error| match error {
            ProjectKernelError::DirectoryNotEmpty { .. } => OrchestratorError::FolderNotEmpty {
                folder: folder.clone(),
            },
            error => kernel_error(&folder, error),
        })?;
        self.ensure_repository(&folder)?;
        let checked = self.checked(snapshot);
        Ok(self.open(checked, None, None, Arrival::default()))
    }

    /// Opens the project in `folder`, also one with Validation Errors, so the user sees
    /// what is wrong. A folder without `project.json` or `storeys.json` is no Formwerk
    /// project and stays unchanged; otherwise version control makes sure the folder is a
    /// repository, and the project becomes the open one and the first recently used
    /// project. A folder that no longer exists also leaves the recently used projects.
    /// A project from before the ID system of ADR 0019, with old Freeforms or without Views is
    /// migrated first (#465, #553, #579, see `id_migration.rs`). A project from M1 or M2 gets its
    /// CAD Attributes and Layers first (see [`Self::complete_cad_attributes`]), and the Agent-Doku
    /// an earlier Formwerk wrote into the folder goes (see [`agent_guide`]). Branch IDs in a `main`
    /// without a commit, e.g. in a copy of the folder of a branch, get Main IDs last (#544, see
    /// `arrival_in_main.rs`). After the migration the project is loaded once, and a project that
    /// lacks nothing is validated once (#498). If the current branch cannot be read, the project
    /// does not open (#678).
    pub fn open_project(&mut self, folder: &Path) -> Result<ProjectState, OrchestratorError> {
        let folder = absolute(folder);
        let missing_records = match project_kernel::missing_required_records(&folder) {
            Ok(missing_records) => missing_records,
            Err(error) => {
                let error = kernel_error(&folder, error);
                if let OrchestratorError::FolderMissing { folder } = &error {
                    self.forget_project(folder);
                }
                return Err(error);
            }
        };
        if !missing_records.is_empty() {
            return Err(OrchestratorError::NotAFormwerkProject {
                folder,
                missing_records: missing_records.into_iter().map(String::from).collect(),
            });
        }

        self.ensure_repository(&folder)?;
        // Once and before anything is written or committed (#678).
        let branch = self.branch_for_ids(&folder)?;
        let branch = branch.as_deref();
        let left = self.migrate_from_before(&folder, branch);
        let failure = agent_guide::remove(&folder).err();
        let snapshot = self
            .load_snapshot(&folder)
            .map_err(|error| kernel_error(&folder, error))?;
        let scheme = self.id_scheme_in(branch, &snapshot);
        let checked = self
            .migrate_freeforms_without_commit(snapshot)
            .map(|snapshot| snapshot.with_optional_id_scheme(scheme))
            .and_then(|snapshot| self.complete_cad_attributes(snapshot))
            .map_err(|error| kernel_error(&folder, error))?;
        let checked = self.migrate_views_without_commit(checked);
        let (checked, arrival) = self.arrive_in_main(checked);
        let pending = self.pending_migration(left, branch, &checked.snapshot);
        Ok(self.open(checked, failure, pending, arrival))
    }

    /// Closes the open project, if there is one, and forgets the display meshes of its
    /// walls and of its other states drawn, its Undo Steps, the Zwischenablage and the choices of
    /// the session (Pen Sets, Umbau-Filter, what is unsaved of the Saved Views); its open AI Change Set lapses, a running order
    /// ends without a change, and a running merge is aborted.
    pub fn close_project(&mut self) {
        self.leave_project();
        self.open_project = None;
        self.mesh_cache.clear();
        self.scene_tools.mesh_store.clear();
        self.record_files.borrow_mut().forget();
    }

    /// Forgets what belongs to the open project beside it and its display meshes, before it is
    /// closed or another one becomes the open one. While it is still open, because its open AI
    /// Change Set lapses into its log.
    fn leave_project(&mut self) {
        self.leave_ai_project();
        self.merge = None;
        self.forget_into_main();
        self.kept_states.clear();
        self.scene_tools.mesh_store.forget_other_states();
        self.forget_last_commit();
        self.history.clear();
        self.renovation_filter = None;
        self.view_sessions.clear();
        self.later_drawing.forget_shown();
        self.clipboard = None;
    }

    /// The state of the open project. Its Working Changes are those of the project folder now, so
    /// also what was edited there by hand shows in them.
    pub fn project_state(&self) -> Result<ProjectState, OrchestratorError> {
        let project = self.current_project()?;
        Ok(self.state_of(project, self.folder_state(&project.snapshot)))
    }

    fn ensure_repository(&self, folder: &Path) -> Result<(), OrchestratorError> {
        self.version_control
            .ensure_repository(folder)
            .map(|_| ())
            .map_err(|error| OrchestratorError::VersionControl {
                message: error.to_string(),
            })
    }

    /// Makes the loaded and validated project the open one, with its scenes and
    /// without Undo Steps, and the most recently used. `agent_guide_failure` is why the
    /// Agent-Doku could not be removed, if it could not (see [`agent_guide`]);
    /// `id_migration_pending` the question about the current branch whose migration waits
    /// (#465, #553, #579); `arrival` what became of Branch IDs in a `main` without a commit (#544).
    fn open(
        &mut self,
        checked: CheckedSnapshot,
        agent_guide_failure: Option<String>,
        id_migration_pending: Option<PendingMigration>,
        arrival: Arrival,
    ) -> ProjectState {
        self.leave_project();
        let mut project = self.load_checked(checked, Some(ProgressAction::OpenProject));
        project.agent_guide_failure = agent_guide_failure;
        project.id_migration_pending = id_migration_pending;
        project.arrival = arrival;
        let state = self.state_of(&project, FolderState::AsOpen);
        self.remember_project(&state.folder, &state.name);
        self.open_project = Some(project);
        self.move_view_branches_to_views();
        state
    }

    /// Loads the open project again after version control wrote another state of it into the
    /// project folder (a switch of Model Branch, later the end of a merge), as opening it does.
    /// The caller knows `branch`, the current one, so it is not read again: the migration, the
    /// question and the ID-Schema do not depend on whether it can be (#678). It is validated by the
    /// kernel, with its scenes and without Undo Steps. Unlike opening, the Zwischenablage and the choices of the session (Pen Sets, Umbau-Filter, what is
    /// unsaved of the Saved Views the other state has too) stay, and no missing CAD Attributes
    /// are written. As on opening, the Agent-Doku an earlier Formwerk wrote goes, also when the
    /// other state has it committed (#403), and a state from before the ID system, with an old
    /// Freeform or without Views is migrated, or the question about its Working Changes waits
    /// again (#465, #553, #579); any other state costs no look at the other branches for it. The
    /// caller lets the open AI Change Set lapse first, with its own reason
    /// ([`Orchestrator::leave_ai_state`]). The components loaded are the progress of `action`
    /// (#503), once and after the migration; `None` if that action reported them already.
    pub(crate) fn reload_after_checkout(
        &mut self,
        branch: Option<&str>,
        action: Option<ProgressAction>,
    ) -> Result<ProjectState, OrchestratorError> {
        let folder = self.current_project()?.snapshot.root().to_path_buf();
        let load = |orchestrator: &Self| {
            orchestrator
                .load_snapshot(&folder)
                .map_err(|error| kernel_error(&folder, error))
        };
        let mut failure = agent_guide::remove(&folder).err();
        let mut snapshot = load(self)?;
        let mut pending = None;
        if self.is_from_before(&snapshot, branch) {
            let left = self.migrate_from_before(&folder, branch);
            // The look for Working Changes puts files Formwerk wrote itself back.
            failure = agent_guide::remove(&folder).err();
            snapshot = load(self)?;
            pending = self.pending_migration(left, branch, &snapshot);
        }
        self.history.clear();
        let scheme = self.id_scheme_in(branch, &snapshot);
        let mut project = self.load(snapshot.with_optional_id_scheme(scheme), action);
        project.agent_guide_failure = failure;
        project.id_migration_pending = pending;
        project.arrival = Arrival::default();
        let state = self.state_of(&project, FolderState::AsOpen);
        self.open_project = Some(project);
        self.move_view_branches_to_views();
        Ok(state)
    }
}

impl Orchestrator {
    /// Completes the loaded project `snapshot`, which has its ID-Schema, from M1 or M2 through the
    /// Project Kernel, and gives the state the project has then, without loading it again: without
    /// `cad/` it gets the standard set of CAD Attributes, with IDs after the ID-Schema of its
    /// branch, and every 3D Object without `layerRef` the Layer „Wand“. This is no Undo Step; the
    /// written records show as Working Changes until the next Model Commit. A project that has both
    /// stays unchanged. Other Validation Errors of the project do not stop it; they stay and its
    /// state shows them. If the completion would add an error, the project opens as it is, and if
    /// the kernel cannot write it, as it is on disk then.
    fn complete_cad_attributes(
        &self,
        snapshot: ProjectSnapshot,
    ) -> Result<CheckedSnapshot, ProjectKernelError> {
        let completion = match complete_loaded_project(&snapshot) {
            Ok(completion) => completion,
            Err(_) => return self.checked_again(&snapshot),
        };
        let Some(completion) = completion else {
            return Ok(self.checked(snapshot));
        };
        self.profiler.validated(completion.validations());
        let (outcome, after) = completion.into_parts();
        Ok(match after {
            Some(snapshot) => CheckedSnapshot {
                snapshot,
                report: outcome.report().clone(),
            },
            None => self.checked(snapshot),
        })
    }
}

/// `folder` as an absolute path, so every project is listed under one path. The file
/// system is not asked, so a missing folder stays missing.
fn absolute(folder: &Path) -> PathBuf {
    std::path::absolute(folder).unwrap_or_else(|_| folder.to_path_buf())
}

pub(crate) fn kernel_error(folder: &Path, error: ProjectKernelError) -> OrchestratorError {
    match error {
        ProjectKernelError::ReadPath { path, source }
            if path == folder && source.kind() == ErrorKind::NotFound =>
        {
            OrchestratorError::FolderMissing { folder: path }
        }
        error => OrchestratorError::ProjectKernel {
            message: error.to_string(),
        },
    }
}
