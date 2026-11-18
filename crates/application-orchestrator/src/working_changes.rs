//! Working Changes of the open project: the Change Summary of the Project Kernel from the
//! last commit of the current branch to the project folder as it is now, one entry per
//! component with its changed parameters. Before the first commit, the folder is compared
//! with an empty project. Version control writes the state of a commit once to
//! `.cache/commits/<id>/`, from where the kernel loads it.

use std::fs;
use std::path::Path;

use project_kernel::{
    EntityKind, ProjectSnapshot, ValidationStatus, load_project, summarize_project_change,
};
use serde::Serialize;

use crate::model_commit::version_control_error;
use crate::projects::kernel_error;
use crate::{ChangeOperation, Orchestrator, OrchestratorError};

/// Folder below the project folder with the state of each commit read so far, one folder
/// per commit ID; `.cache/` is never committed.
const COMMITS_FOLDER: &str = ".cache/commits";

/// The Working Changes of the open project, in the kernel's order (updated, then created,
/// then deleted, each by record path).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct WorkingChanges {
    pub entries: Vec<WorkingChange>,
}

/// One Change Entry of the Working Changes: a component (or Storey, CAD Attribute …) that
/// was created, updated or deleted since the last commit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct WorkingChange {
    /// ID of the Project Entity, e.g. `wall-001`.
    pub entity_id: String,
    /// What kind of Project Entity it is; only a 3D Object can be selected in a View.
    pub entity_kind: ChangedEntityKind,
    /// What the UI calls it, e.g. „Wand“, „Fenster“, „Geschoss“.
    pub name: String,
    pub operation: ChangeOperation,
    /// ID of the host of a subblock, e.g. `wall-001` for a window in it.
    pub host_id: Option<String>,
    /// IDs of the subblocks deleted with a deleted host („Wand wall-003 mit window-004
    /// gelöscht“).
    pub deleted_subblocks: Vec<String>,
    /// The changed parameters of an updated entity; empty for a created or deleted one.
    pub parameters: Vec<ParameterChange>,
    /// The kernel's check of the entity after the change, of a deleted one before it.
    pub validation: ChangeValidation,
}

/// The kind of Project Entity of a [`WorkingChange`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum ChangedEntityKind {
    Project,
    // Spelled out: serde and specta would turn the name into `object3d` and `object3D`.
    #[serde(rename = "object3d")]
    Object3d,
    Storey,
    Asset,
    View,
    AnnotationObject,
    ViewOverride,
    CadAttribute,
}

/// One changed parameter: its path below the record, joined with `.` (e.g.
/// `parameters.height`), with its value before and after.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ParameterChange {
    pub path: String,
    pub before: ParameterState,
    pub after: ParameterState,
}

/// A parameter on one side of a change: missing from the record (the value of the type,
/// ADR 0015) is a state of its own, not the same as `null`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum ParameterState {
    Missing,
    Set { value: serde_json::Value },
}

/// The kernel's check of a [`WorkingChange`]: valid, valid with a Validation Warning, or
/// with a Validation Error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum ChangeValidation {
    Valid,
    Warning,
    Error,
}

impl Orchestrator {
    /// The Working Changes of the open project: what changed in the project folder since the
    /// last commit of the current branch, also by hand outside Formwerk, as the kernel's
    /// Change Summary; before the first commit everything is created. An error means there
    /// is no open project, or the folder or the last commit could not be read.
    pub fn working_changes(&self) -> Result<WorkingChanges, OrchestratorError> {
        let folder = self.current_project()?.snapshot.root();
        let current = load_project(folder).map_err(|error| kernel_error(folder, error))?;
        let committed = self.last_commit_state(folder)?;
        let summary = summarize_project_change(&committed, &current);
        Ok(WorkingChanges {
            entries: summary.entries().iter().map(WorkingChange::from).collect(),
        })
    }

    /// The project state of the last commit of the current branch, written once to
    /// [`COMMITS_FOLDER`]; an empty project before the first commit.
    fn last_commit_state(&self, folder: &Path) -> Result<ProjectSnapshot, OrchestratorError> {
        let Some(commit_id) = self
            .version_control
            .head_commit(folder)
            .map_err(version_control_error)?
        else {
            return Ok(ProjectSnapshot::empty(folder));
        };
        let commits = folder.join(COMMITS_FOLDER);
        let state = commits.join(&commit_id);
        if !state.is_dir() {
            // Written beside it first, so that a folder of a commit is always complete.
            let partial = commits.join(format!("{commit_id}.partial"));
            let io_error = |error: std::io::Error| OrchestratorError::VersionControl {
                message: format!(
                    "Der Stand des Commits {commit_id} ließ sich nicht nach „{}“ schreiben: {error}",
                    state.display()
                ),
            };
            if partial.exists() {
                fs::remove_dir_all(&partial).map_err(io_error)?;
            }
            self.version_control
                .write_commit_to(folder, &commit_id, &partial)
                .map_err(version_control_error)?;
            fs::rename(&partial, &state).map_err(io_error)?;
        }
        load_project(&state).map_err(|error| kernel_error(&state, error))
    }
}

impl From<&project_kernel::ChangeEntry> for WorkingChange {
    fn from(entry: &project_kernel::ChangeEntry) -> Self {
        let (entity_kind, name) = match entry.entity_kind() {
            EntityKind::Object3d => (
                ChangedEntityKind::Object3d,
                entry
                    .component_kind()
                    .map_or("Bauteil", |kind| kind.display_name()),
            ),
            EntityKind::Storey => (ChangedEntityKind::Storey, "Geschoss"),
            EntityKind::Asset => (ChangedEntityKind::Asset, "Asset"),
            EntityKind::View => (ChangedEntityKind::View, "View"),
            EntityKind::AnnotationObject => (ChangedEntityKind::AnnotationObject, "Beschriftung"),
            EntityKind::ViewOverride => (ChangedEntityKind::ViewOverride, "View Override"),
            EntityKind::CadAttribute(kind) => (ChangedEntityKind::CadAttribute, kind.label()),
            EntityKind::Project => (ChangedEntityKind::Project, "Projekt"),
        };
        let validation = match entry.validation_status() {
            ValidationStatus::Invalid => ChangeValidation::Error,
            ValidationStatus::Valid if !entry.warning_references().is_empty() => {
                ChangeValidation::Warning
            }
            ValidationStatus::Valid => ChangeValidation::Valid,
        };
        Self {
            entity_id: entry.entity_id().to_string(),
            entity_kind,
            name: name.to_string(),
            operation: match entry.operation() {
                project_kernel::ChangeOperation::Created => ChangeOperation::Created,
                project_kernel::ChangeOperation::Updated => ChangeOperation::Updated,
                project_kernel::ChangeOperation::Deleted => ChangeOperation::Deleted,
            },
            host_id: entry.host_id().map(str::to_string),
            deleted_subblocks: entry.deleted_subblocks().to_vec(),
            parameters: entry
                .parameter_changes()
                .iter()
                .map(|change| ParameterChange {
                    path: change.path().to_string(),
                    before: change.before().into(),
                    after: change.after().into(),
                })
                .collect(),
            validation,
        }
    }
}

impl From<&project_kernel::ParameterState> for ParameterState {
    fn from(state: &project_kernel::ParameterState) -> Self {
        match state {
            project_kernel::ParameterState::Missing => Self::Missing,
            project_kernel::ParameterState::Set(value) => Self::Set {
                value: value.clone(),
            },
        }
    }
}
