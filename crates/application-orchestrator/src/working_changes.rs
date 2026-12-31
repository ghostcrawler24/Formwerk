//! Working Changes of the open project: the Change Summary of the Project Kernel from the
//! last commit of the current branch to the project folder as it is now, one entry per
//! component with its changed parameters. Before the first commit, the folder is compared
//! with an empty project.
//!
//! Every state of the project carries them (#629, [`crate::ProjectState::working_changes`]). Only
//! the records that are not the same in both states are compared, so after a change they cost what
//! changed since the last commit, not the whole project; nothing is remembered from the Working
//! Changes before.
//!
//! Both states are in memory (#500): the last commit as [`LastCommit`], made the first time it
//! is needed after `HEAD` moved, and the project folder as the open project with its
//! validation, as long as the folder holds its records ([`RecordFiles`]). Only after an edit by
//! hand is the folder loaded and validated; the open project takes the edit in with the next
//! change (`state_on_disk.rs`). If Git beside Formwerk made another branch the current one and
//! left the records, the open project is validated again with the ID-Schema of that branch, not
//! loaded ([`Orchestrator::state_in_folder`]).
//!
//! The state of the last commit is taken from the project folder's, which after a Model Commit,
//! a switch, a merge or a Pull has the same records ([`Orchestrator::commit_state_like`]).
//! Version control says which records of the commit are others, by what is in the commit and not
//! by what Formwerk did last; only those are read. Where the files of a commit are needed in a
//! folder, e.g. for a merge, they are written to `.cache/commits/<id>/`
//! ([`Orchestrator::commit_state`]).
//!
//! [`RecordFiles`]: project_kernel::RecordFiles

use std::cell::{OnceCell, Ref};
use std::fs;
use std::path::{Path, PathBuf};
use std::string::FromUtf8Error;
use std::sync::Arc;

use project_kernel::{
    CadAttributeKind, EntityKind, ProjectSnapshot, ValidationReport, ValidationStatus,
    format_project_record_path, is_project_record, summarize_checked_change,
};
use serde::{Deserialize, Serialize};

use crate::model_commit::{commit_blocked, version_control_error};
use crate::parameter_names::{ParameterOwner, parameter_name};
use crate::projects::kernel_error;
use crate::{
    ChangeOperation, CheckedSnapshot, OpenProject, Orchestrator, OrchestratorError, ParameterKind,
    Stage,
};

/// Folder below the project folder with the state of each commit written so far, one folder
/// per commit ID; `.cache/` is never committed.
const COMMITS_FOLDER: &str = ".cache/commits";

/// What [`Orchestrator::set_after_working_changes`] is told: the project folder and its Working
/// Changes.
pub(crate) type AfterWorkingChanges = Arc<dyn Fn(&Path, &WorkingChanges) + Send + Sync>;

/// The state of the last commit of the current branch in memory, against which the Working
/// Changes compare; at most one. It holds for its commit, whose state never changes, so
/// nobody has to renew it: a Model Commit, a switch, a merge, a Pull or `git` itself moves
/// `HEAD`, and [`Orchestrator::last_commit`] sees another commit there.
pub(crate) struct LastCommit {
    /// `None` before the first commit, with an empty project.
    commit_id: Option<String>,
    snapshot: Arc<ProjectSnapshot>,
    /// The kernel's validation of `snapshot`, once a deleted component needs it; made from that of
    /// the project folder (#632).
    report: OnceCell<ValidationReport>,
}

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
    /// A Saved View under `saved-views/` (#578).
    SavedView,
}

/// One changed parameter: its path below the record, joined with `.` (e.g.
/// `parameters.height`), with its value before and after.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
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

/// What the project folder holds beside the open state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FolderState {
    /// The records of the open state, as after every change of Formwerk; nobody has to look at
    /// the folder then.
    AsOpen,
    /// Others, e.g. after an edit by hand.
    Edited,
}

impl Orchestrator {
    /// Calls `hook` with the project folder and the Working Changes each time they are asked
    /// for: in tests (Seam B) it compares them with those of the folder and the commit loaded
    /// anew.
    pub fn set_after_working_changes(&mut self, hook: AfterWorkingChanges) {
        self.after_working_changes = Some(hook);
    }

    /// The Working Changes of the open project: what changed in the project folder since the
    /// last commit of the current branch, also by hand outside Formwerk, as the kernel's
    /// Change Summary; before the first commit everything is created. An error means there
    /// is no open project, or the folder or the last commit could not be read.
    pub fn working_changes(&self) -> Result<WorkingChanges, OrchestratorError> {
        let open = self.current_project()?;
        self.working_changes_of(open, self.folder_state(&open.snapshot))
    }

    /// The [`Self::working_changes`] of `open`, the open project or about to be, for its state
    /// (#629), whose project folder holds what `folder_state` says.
    pub(crate) fn working_changes_of(
        &self,
        open: &OpenProject,
        folder_state: FolderState,
    ) -> Result<WorkingChanges, OrchestratorError> {
        let folder = open.snapshot.root();
        let other = self.state_in_folder(open, folder_state)?;
        let (current, report) = open.state_or(other.as_deref());
        let committed = self.last_commit(folder, current)?;
        let summary = self.profiler.compared(|| {
            summarize_checked_change(&committed.snapshot, &committed.report, current, report)
        });
        let changes = WorkingChanges {
            entries: summary.entries().iter().map(WorkingChange::from).collect(),
            commit_blocked: commit_blocked(&self.report_for_commit(open, current, report))
                .map(|blocked| blocked.to_string()),
        };
        if let Some(hook) = &self.after_working_changes {
            hook(folder, &changes);
        }
        Ok(changes)
    }

    /// The state of the project folder with its validation, as the current branch sees it, where
    /// it is another one than that of `open`: where the folder holds the records of `open`, only
    /// if the ID-Schema of the branch is another one ([`Self::rechecked`]); otherwise the files
    /// that changed are loaded, and the state is validated.
    pub(crate) fn state_in_folder(
        &self,
        open: &OpenProject,
        folder_state: FolderState,
    ) -> Result<Option<Arc<CheckedSnapshot>>, OrchestratorError> {
        if folder_state == FolderState::AsOpen {
            return Ok(self.rechecked(open));
        }
        let snapshot = self
            .load_changed(&open.snapshot)
            .map_err(|error| kernel_error(open.snapshot.root(), error))?;
        let snapshot = snapshot.with_optional_id_scheme(self.kept_id_scheme(&open.snapshot));
        Ok(Some(Arc::new(self.checked(snapshot))))
    }

    /// Whether the project folder holds the records of the open state `snapshot`, see
    /// [`project_kernel::RecordFiles`].
    pub(crate) fn folder_state(&self, snapshot: &ProjectSnapshot) -> FolderState {
        if self.record_files.borrow_mut().hold(snapshot) {
            FolderState::AsOpen
        } else {
            FolderState::Edited
        }
    }

    /// [`Self::folder_state`], but every file is read, so also an edit by hand that left size and
    /// time of change of a file is noticed: for a Model Commit, which must record what was
    /// checked.
    pub(crate) fn folder_state_read_anew(&self, snapshot: &ProjectSnapshot) -> FolderState {
        self.record_files.borrow_mut().forget();
        self.folder_state(snapshot)
    }

    /// The state of the last commit of the current branch: the one in memory, or another one if
    /// `HEAD` moved since, shared with the state drawn of that commit (`state_scene.rs`) or
    /// made from `current`, the state of the project folder ([`Self::commit_state_like`]).
    fn last_commit(
        &self,
        folder: &Path,
        current: &ProjectSnapshot,
    ) -> Result<Ref<'_, LastCommit>, OrchestratorError> {
        let commit_id = self
            .version_control
            .head_commit(folder)
            .map_err(version_control_error)?;
        let is_head = |last: &LastCommit| last.commit_id == commit_id;
        if !self.last_commit.borrow().as_ref().is_some_and(is_head) {
            // Forgotten first, so that never two are in memory.
            self.last_commit.replace(None);
            let snapshot = match &commit_id {
                Some(commit_id) => match self.kept_states.commit(commit_id) {
                    Some(kept) => kept,
                    None => Arc::new(self.commit_state_like(folder, commit_id, current)?),
                },
                None => Arc::new(ProjectSnapshot::empty(folder)),
            };
            self.last_commit.replace(Some(LastCommit {
                commit_id,
                snapshot,
                report: OnceCell::new(),
            }));
        }
        Ok(Ref::map(self.last_commit.borrow(), |last| {
            last.as_ref().expect("just kept")
        }))
    }

    /// The state of the commit `commit_id`, if it is the last commit in memory.
    pub(crate) fn kept_last_commit(&self, commit_id: &str) -> Option<Arc<ProjectSnapshot>> {
        self.last_commit
            .borrow()
            .as_ref()
            .filter(|last| last.commit_id.as_deref() == Some(commit_id))
            .map(|last| Arc::clone(&last.snapshot))
    }

    /// Forgets the last commit, when a project is opened or closed. Not the files read of the
    /// project folder: opening has just read them.
    pub(crate) fn forget_last_commit(&mut self) {
        self.last_commit.replace(None);
    }

    /// The project state of the commit `commit_id`, as [`Self::commit_state`] gives it, but made
    /// in memory from the records of `like`, a state that has most or all of them; nothing is
    /// written. A run of [`Stage::Load`] only if the commit has other records. Its root is the
    /// folder [`Self::commit_state`] would write, which need not exist.
    pub(crate) fn commit_state_like(
        &self,
        folder: &Path,
        commit_id: &str,
        like: &ProjectSnapshot,
    ) -> Result<ProjectSnapshot, OrchestratorError> {
        let files: Vec<(String, &[u8])> = like
            .records()
            .iter()
            .map(|record| {
                let path = format_project_record_path(record.relative_path());
                (path, record.text().as_bytes())
            })
            .collect();
        let differences = self
            .version_control
            .differences_of_commit(folder, commit_id, &files, &is_project_record)
            .map_err(version_control_error)?;
        let texts: Result<Vec<_>, _> = differences
            .into_iter()
            .map(|file| {
                let text = file.content.map(String::from_utf8).transpose()?;
                Ok::<_, FromUtf8Error>((PathBuf::from(file.path), text))
            })
            .collect();
        let Ok(texts) = texts else {
            // A record that is no text: loading the commit gives the error that names it.
            return self.commit_state(folder, commit_id);
        };
        let state = || like.as_loaded_from(folder.join(COMMITS_FOLDER).join(commit_id), &texts);
        Ok(if texts.is_empty() {
            state()
        } else {
            self.profiler.time(Stage::Load, state)
        })
    }

    /// [`Self::commit_state_like`] without a state like it, for the migrations: opening a project
    /// writes no commit to its folder (#579). In a repository Formwerk did not set up,
    /// `.gitignore` need not exclude `.cache/`, and it would show as Working Changes.
    pub(crate) fn commit_records(
        &self,
        folder: &Path,
        commit_id: &str,
    ) -> Result<ProjectSnapshot, OrchestratorError> {
        self.commit_state_like(folder, commit_id, &ProjectSnapshot::empty(folder))
    }

    /// The project state of the commit `commit_id`, written once to [`COMMITS_FOLDER`] and
    /// loaded from there, e.g. the common state of a merge (#363), which also needs the files
    /// that are no Project Records.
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
        self.load_commit(&state)
            .map_err(|error| kernel_error(&state, error))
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
            (EntityKind::ViewOverride, _) => ParameterOwner::ViewOverride,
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
            EntityKind::ViewOverride => (
                ChangedEntityKind::ViewOverride,
                view_override_name(entry.record_name().unwrap_or_default()),
            ),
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
            EntityKind::SavedView => (
                ChangedEntityKind::SavedView,
                saved_view_name(entry.record_name().unwrap_or_default()),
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

/// What the UI calls the Saved View `name`: „Saved View Umbau 1:50“, without a name only
/// „Saved View“.
pub(crate) fn saved_view_name(name: &str) -> String {
    format!("{} {name}", EntityKind::SavedView.label())
        .trim_end()
        .to_string()
}

/// What the UI calls the View Override of the component `entity_id` (#591): „View Override
/// wall-001“, without a component only „View Override“.
pub(crate) fn view_override_name(entity_id: &str) -> String {
    format!("{} {entity_id}", EntityKind::ViewOverride.label())
        .trim_end()
        .to_string()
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
        CadAttributeKind::RenovationFilter => "Umbau-Filter",
        CadAttributeKind::ModelViewOptions => "Modellansichtsoptionen",
        CadAttributeKind::OverrideRule => "Override-Regel",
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
