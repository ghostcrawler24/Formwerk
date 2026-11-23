//! Creating, opening and closing a project, and the state of the open one.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use project_kernel::{ChangeSource, ProjectChange, ProjectKernelError, ProjectSnapshot};

use crate::{Orchestrator, OrchestratorError, ProjectState, RenovationFilter, agent_guide};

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
        Ok(self.open(snapshot, None, None))
    }

    /// Opens the project in `folder`, also one with Validation Errors, so the user sees
    /// what is wrong. A folder without `project.json` or `storeys.json` is no Formwerk
    /// project and stays unchanged; otherwise version control makes sure the folder is a
    /// repository, and the project becomes the open one and the first recently used
    /// project. A folder that no longer exists also leaves the recently used projects.
    /// A project from before the ID system of ADR 0019 is migrated first (#465, see
    /// `id_migration.rs`). A project from M1 or M2 gets its CAD Attributes and Layers first (see
    /// [`Self::complete_cad_attributes`]), and the Agent-Doku an earlier Formwerk wrote into the
    /// folder goes (see [`agent_guide`]).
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
        // A migration that fails leaves the project as it is; the next opening tries again.
        let pending = self.migrate_id_system(&folder).unwrap_or_default();
        self.complete_cad_attributes(&folder);
        let failure = agent_guide::remove(&folder).err();
        let snapshot =
            project_kernel::load_project(&folder).map_err(|error| kernel_error(&folder, error))?;
        Ok(self.open(snapshot, failure, pending))
    }

    /// Closes the open project, if there is one, and forgets the display meshes of its
    /// walls and of its other states drawn, its Undo Steps, the Zwischenablage and the choices of the session (Pen Sets,
    /// Umbau-Filter); its open AI Change Set lapses, a running order ends without a change,
    /// and a running merge is aborted.
    pub fn close_project(&mut self) {
        // While the project is still open: an open AI Change Set lapses into its log.
        self.leave_ai_project();
        self.open_project = None;
        self.merge = None;
        self.forget_into_main();
        self.mesh_cache.clear();
        self.kept_states.clear();
        self.history.clear();
        self.plan_pen_sets.clear();
        self.renovation_filter = RenovationFilter::default();
        self.clipboard = None;
    }

    /// The state of the open project.
    pub fn project_state(&self) -> Result<ProjectState, OrchestratorError> {
        self.current_project()
            .map(|project| ProjectState::of(project, &self.history, self.renovation_filter))
    }

    fn ensure_repository(&self, folder: &Path) -> Result<(), OrchestratorError> {
        self.version_control
            .ensure_repository(folder)
            .map(|_| ())
            .map_err(|error| OrchestratorError::VersionControl {
                message: error.to_string(),
            })
    }

    /// Makes the loaded project the open one, validated by the kernel, with its scenes and
    /// without Undo Steps, and the most recently used. `agent_guide_failure` is why the
    /// Agent-Doku could not be removed, if it could not (see [`agent_guide`]);
    /// `id_migration_pending` the current branch whose migration waits for the question
    /// (#465).
    fn open(
        &mut self,
        snapshot: ProjectSnapshot,
        agent_guide_failure: Option<String>,
        id_migration_pending: Option<String>,
    ) -> ProjectState {
        self.leave_ai_project();
        self.merge = None;
        self.forget_into_main();
        self.kept_states.clear();
        self.history.clear();
        self.plan_pen_sets.clear();
        self.renovation_filter = RenovationFilter::default();
        self.clipboard = None;
        let mut project = self.load(snapshot);
        project.agent_guide_failure = agent_guide_failure;
        project.id_migration_pending = id_migration_pending;
        let state = ProjectState::of(&project, &self.history, self.renovation_filter);
        self.remember_project(&state.folder, &state.name);
        self.open_project = Some(project);
        state
    }

    /// Loads the open project again after version control wrote another state of it into
    /// the project folder (a switch of Model Branch, later the end of a merge), as opening
    /// it does: validated by the kernel, with its scenes and without Undo Steps. Unlike
    /// opening, the Zwischenablage and the choices of the session (Pen Sets, Umbau-Filter)
    /// stay, and no missing CAD Attributes are written. As on opening, the Agent-Doku an
    /// earlier Formwerk wrote goes, also when the other state has it committed (#403). The
    /// caller lets the open AI Change Set lapse first, with its own reason
    /// ([`Orchestrator::leave_ai_state`]).
    pub(crate) fn reload_after_checkout(&mut self) -> Result<ProjectState, OrchestratorError> {
        let folder = self.current_project()?.snapshot.root().to_path_buf();
        let failure = agent_guide::remove(&folder).err();
        let snapshot =
            project_kernel::load_project(&folder).map_err(|error| kernel_error(&folder, error))?;
        self.history.clear();
        let mut project = self.load(snapshot);
        project.agent_guide_failure = failure;
        project.id_migration_pending = None;
        self.open_project = Some(project);
        self.project_state()
    }
}

impl Orchestrator {
    /// Completes a project from M1 or M2 through the Project Kernel: without `cad/` it gets
    /// the standard set of CAD Attributes, with IDs after the ID-Schema of its branch, and
    /// every 3D Object without `layerRef` the Layer „Wand“. This is no Undo Step; the written
    /// records show as Working Changes until the next Model Commit. A project that has both
    /// stays unchanged. Other Validation Errors of the project do not stop it; they stay and
    /// its state shows them. Only if the kernel cannot read or write the project, or the
    /// completion would add an error, the project opens as it is.
    fn complete_cad_attributes(&self, folder: &Path) {
        let _ = self.apply_kernel_change(
            folder,
            &ProjectChange::CompleteCadAttributes,
            &ChangeSource::User,
        );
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
