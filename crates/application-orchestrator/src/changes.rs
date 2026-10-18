//! Changes to the open project: „Wand anlegen“. The Project Kernel applies each change
//! („Änderung anwenden“), validates it and decides whether it is written or blocked; the
//! orchestrator passes the input on and reloads the project through the kernel afterwards.

use project_kernel::{
    ChangeOutcome, ProjectChange, ValidationSeverity, load_project, validate_project,
};
use serde::{Deserialize, Serialize};

use crate::projects::kernel_error;
use crate::{OpenProject, Orchestrator, OrchestratorError, ProjectDiagnostic, ProjectState};

/// Input of „Wand anlegen“, as the UI sends it; lengths in metres.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewWall {
    /// ID of the Base Storey, e.g. `storey-ground`.
    pub base_storey: String,
    /// Start point of the axis in plan, `[x, y]`.
    pub start: [f64; 2],
    /// End point of the axis in plan, `[x, y]`.
    pub end: [f64; 2],
    /// Thickness of the wall.
    pub thickness: f64,
    /// Height of the wall above its Base Storey.
    pub height: f64,
}

/// Whether a change reached the project folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ChangeStatus {
    /// The project with the change has no Validation Error, and the change was written.
    Accepted,
    /// The project with the change would have a Validation Error; no file was changed.
    Blocked,
}

/// Result of a change to the open project.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeResult {
    pub status: ChangeStatus,
    /// Validation Errors and Warnings of the project with the change, in the kernel's
    /// order, whether it was written or blocked.
    pub report: Vec<ProjectDiagnostic>,
    /// Text for the UI when the change is blocked: the kernel's Validation Errors.
    pub message: Option<String>,
    /// State of the open project after the change, reloaded through the kernel; for a
    /// blocked change the state before it.
    pub state: ProjectState,
}

impl Orchestrator {
    /// Creates a straight wall in the open project through „Änderung anwenden“ of the
    /// Project Kernel, then reloads the project through the kernel.
    ///
    /// A wall the kernel blocks is a result with [`ChangeStatus::Blocked`], not an error.
    /// An error means there is no open project or the kernel could not read or write the
    /// project folder; if the reload fails, the open project stays as it was before.
    pub fn create_wall(&mut self, wall: &NewWall) -> Result<ChangeResult, OrchestratorError> {
        let folder = self
            .open_project
            .as_ref()
            .ok_or(OrchestratorError::NoOpenProject)?
            .snapshot
            .root()
            .to_path_buf();
        let change = ProjectChange::CreateWall(project_kernel::NewWall {
            base_storey: wall.base_storey.clone(),
            start: wall.start,
            end: wall.end,
            thickness: wall.thickness,
            height: wall.height,
        });
        let outcome = project_kernel::apply_change(&folder, &change)
            .map_err(|error| kernel_error(&folder, error))?;

        let snapshot = load_project(&folder).map_err(|error| kernel_error(&folder, error))?;
        let project = OpenProject {
            report: validate_project(&snapshot),
            snapshot,
        };
        let state = ProjectState::of(&project);
        self.open_project = Some(project);

        let status = match outcome.status() {
            project_kernel::ChangeStatus::Accepted => ChangeStatus::Accepted,
            project_kernel::ChangeStatus::Blocked => ChangeStatus::Blocked,
        };
        Ok(ChangeResult {
            status,
            report: outcome
                .report()
                .diagnostics()
                .iter()
                .map(ProjectDiagnostic::from)
                .collect(),
            message: (status == ChangeStatus::Blocked)
                .then(|| blocked_message("Die Wand wurde nicht angelegt", &outcome)),
            state,
        })
    }
}

/// `prefix`, then the Validation Errors that blocked the change, in the kernel's wording.
fn blocked_message(prefix: &str, outcome: &ChangeOutcome) -> String {
    let errors = outcome
        .report()
        .diagnostics()
        .iter()
        .filter(|diagnostic| diagnostic.severity() == ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message())
        .collect::<Vec<_>>();
    format!("{prefix}: {}.", errors.join("; "))
}
