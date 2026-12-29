//! Working Changes of the open project: the Change Summary of the Project Kernel from the
//! last commit of the current branch to the project folder as it is now, one entry per
//! component with its changed parameters. Before the first commit, the folder is compared
//! with an empty project. Version control writes the state of a commit once to
//! `.cache/commits/<id>/`, from where the kernel loads it.

use std::fs;
use std::path::Path;

use project_kernel::{
    CadAttributeKind, EntityKind, ProjectSnapshot, ValidationStatus, load_project,
    summarize_project_change, validate_project,
};
use serde::{Deserialize, Serialize};

use crate::model_commit::{commit_blocked, version_control_error};
use crate::parameter_names::{ParameterOwner, parameter_name};
use crate::projects::kernel_error;
use crate::{ChangeOperation, Orchestrator, OrchestratorError, ParameterKind};

/// Folder below the project folder with the state of each commit read so far, one folder
/// per commit ID; `.cache/` is never committed.
const COMMITS_FOLDER: &str = ".cache/commits";

/// The Working Changes of the open project, in the kernel's order (updated, then created,
/// then deleted, each by record path).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct WorkingChanges {
    pub entries: Vec<WorkingChange>,
    /// Why no Model Commit can be made of the project as it is, e.g. „Kein Model Commit
    /// möglich: Das Projekt hat 1 Fehler.“, the message of the commit refused; left out while
    /// one can.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub commit_blocked: Option<String>,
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
    /// A Comment Thread under `comments/` (#383).
    CommentThread,
    /// A Note under `notes/` (#384).
    Note,
}

/// One changed parameter: its path below the record, joined with `.` (e.g.
/// `parameters.height`), with its value before and after.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ParameterChange {
    pub path: String,
    /// The label of its field in the kernel's parameter list, e.g. „Höhe“ (#354); left out for
    /// a path that is no field, e.g. the axis of a wall.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub label: Option<String>,
    /// The kind of that field, e.g. `length`, for showing its values; left out with the label.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub kind: Option<ParameterKind>,
    pub before: ParameterState,
    pub after: ParameterState,
}

/// A parameter on one side of a change: missing from the record (the value of the type,
/// ADR 0015) is a state of its own, not the same as `null`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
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
            commit_blocked: commit_blocked(&validate_project(&current))
                .map(|blocked| blocked.to_string()),
        })
    }

    /// The project state of the last commit of the current branch, written once to
    /// [`COMMITS_FOLDER`]; an empty project before the first commit.
    fn last_commit_state(&self, folder: &Path) -> Result<ProjectSnapshot, OrchestratorError> {
        match self
            .version_control
            .head_commit(folder)
            .map_err(version_control_error)?
        {
            Some(commit_id) => self.commit_state(folder, &commit_id),
            None => Ok(ProjectSnapshot::empty(folder)),
        }
    }

    /// The project state of the commit `commit_id`, written once to [`COMMITS_FOLDER`] and
    /// loaded from there, e.g. the common state of a merge (#363).
    pub(crate) fn commit_state(
        &self,
        folder: &Path,
        commit_id: &str,
    ) -> Result<ProjectSnapshot, OrchestratorError> {
        let commits = folder.join(COMMITS_FOLDER);
        let state = commits.join(commit_id);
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
                .write_commit_to(folder, commit_id, &partial)
                .map_err(version_control_error)?;
            fs::rename(&partial, &state).map_err(io_error)?;
        }
        load_project(&state).map_err(|error| kernel_error(&state, error))
    }
}

impl From<&project_kernel::ChangeEntry> for WorkingChange {
    fn from(entry: &project_kernel::ChangeEntry) -> Self {
        let owner = match (entry.entity_kind(), entry.component_kind()) {
            (EntityKind::Object3d, Some(kind)) => ParameterOwner::Component(kind),
            (EntityKind::CadAttribute(kind), _) => ParameterOwner::CadAttribute {
                kind,
                pen: entry.pen().is_some(),
            },
            (EntityKind::Project, _) => ParameterOwner::ProjectSettings,
            _ => ParameterOwner::None,
        };
        let (entity_kind, name) = match entry.entity_kind() {
            EntityKind::Object3d => (
                ChangedEntityKind::Object3d,
                entry
                    .component_kind()
                    .map_or("Bauteil", |kind| kind.display_name())
                    .to_string(),
            ),
            EntityKind::Storey => (ChangedEntityKind::Storey, "Geschoss".to_string()),
            EntityKind::Asset => (ChangedEntityKind::Asset, "Asset".to_string()),
            EntityKind::View => (ChangedEntityKind::View, "View".to_string()),
            EntityKind::AnnotationObject => (
                ChangedEntityKind::AnnotationObject,
                "Beschriftung".to_string(),
            ),
            EntityKind::ViewOverride => {
                (ChangedEntityKind::ViewOverride, "View Override".to_string())
            }
            EntityKind::CadAttribute(kind) => (
                ChangedEntityKind::CadAttribute,
                cad_attribute_name(kind, entry),
            ),
            EntityKind::Project => (ChangedEntityKind::Project, "Projekt".to_string()),
            EntityKind::CommentThread => (
                ChangedEntityKind::CommentThread,
                record_without_host_label(EntityKind::CommentThread).to_string(),
            ),
            EntityKind::Note => (
                ChangedEntityKind::Note,
                record_without_host_label(EntityKind::Note).to_string(),
            ),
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
            name,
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
                .map(|change| ParameterChange::named(change, owner))
                .collect(),
            validation,
        }
    }
}

/// What the UI calls an entry of a CAD Attribute: after the entry („Layer Wand“, „Stiftset
/// Standard“), a pen of a Pen Set after its number and its set („Stift 3 von Stiftset
/// Standard“); an entry without a name by its ID.
fn cad_attribute_name(kind: CadAttributeKind, entry: &project_kernel::ChangeEntry) -> String {
    let label = cad_attribute_label(kind);
    let id = entry.entity_id().split('/').next().unwrap_or_default();
    let name = entry
        .attribute_name()
        .filter(|name| !name.is_empty())
        .unwrap_or(id);
    match entry.pen() {
        Some(pen) => format!("Stift {pen} von {label} {name}"),
        None => format!("{label} {name}"),
    }
}

/// What the UI calls a Project Record without host of `kind` (#383, #384), in the Working
/// Changes and in the list of a merge: „Kommentar“, „Notiz“; another kind by its label.
pub(crate) fn record_without_host_label(kind: EntityKind) -> &'static str {
    match kind {
        EntityKind::CommentThread => "Kommentar",
        EntityKind::Note => "Notiz",
        other => other.label(),
    }
}

/// What the UI calls a CAD Attribute of `kind`, e.g. „Layer“, „Stiftset“.
pub(crate) fn cad_attribute_label(kind: CadAttributeKind) -> &'static str {
    match kind {
        CadAttributeKind::Layer => "Layer",
        CadAttributeKind::PenSet => "Stiftset",
        CadAttributeKind::HatchPattern => "Schraffur",
        CadAttributeKind::Surface => "Oberfläche",
        CadAttributeKind::BuildingMaterial => "Baustoff",
        CadAttributeKind::Assembly => "Aufbau",
        CadAttributeKind::LineType => "Linientyp",
        CadAttributeKind::CriteriaSet => "Criteria Set",
        CadAttributeKind::LayerCombination => "Layer-Kombination",
        CadAttributeKind::WindowType => "Fenstertyp",
        CadAttributeKind::DoorType => "Türtyp",
    }
}

impl ParameterChange {
    /// `change` named like its field of `owner` (see [`parameter_name`]).
    pub(crate) fn named(
        change: &project_kernel::ParameterChange,
        owner: ParameterOwner<'_>,
    ) -> Self {
        let (label, kind) = parameter_name(owner, change.path()).unzip();
        Self {
            path: change.path().to_string(),
            label,
            kind,
            before: change.before().into(),
            after: change.after().into(),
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
