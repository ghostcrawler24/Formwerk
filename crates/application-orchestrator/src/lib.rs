//! Application Orchestrator: coordinates the Project Kernel, the geometry and version
//! control, and is the Rust side of `BackendClient`.
//!
//! It gets a [`GeometryEngine`], a [`VersionControl`] and the folder for user-local data
//! from outside and knows no implementation of either trait (ADR 0003); the app picks them
//! at start. It interprets no project data itself: what a valid project is, its name and
//! its Storeys come from the Project Kernel. It holds at most one open project.
//!
//! Every operation returns plain data or an [`OrchestratorError`] with a message for the
//! UI, never a panic. Each group of operations has its own module with an `impl
//! Orchestrator` block: `projects.rs` (create, open, close, project state),
//! `recent_projects.rs` (the list of recently used projects), `changes.rs` (changes to
//! the open project, like „Wand anlegen“) and `model_commit.rs` (the Model Commit).
//!
//! Data types that the app hands to the UI derive `specta::Type`: the app generates the
//! TypeScript types of `BackendClient` from them, documentation included.

use std::path::PathBuf;

use geometry::GeometryEngine;
use project_kernel::{ProjectSnapshot, ValidationReport};
use version_control::VersionControl;

mod changes;
mod error;
mod model_commit;
mod projects;
mod recent_projects;
mod state;

pub use changes::{ChangeResult, ChangeStatus, NewWall};
pub use error::OrchestratorError;
pub use model_commit::ModelCommit;
pub use recent_projects::RecentProject;
pub use state::{DiagnosticSeverity, ProjectDiagnostic, ProjectState, ProjectStorey};

/// The Application Orchestrator with at most one open project.
///
/// It is `Send`, so the app can keep it behind a mutex.
pub struct Orchestrator {
    #[expect(
        dead_code,
        reason = "the scene of a Storey (#26) builds its display meshes with the engine"
    )]
    geometry_engine: Box<dyn GeometryEngine + Send>,
    version_control: Box<dyn VersionControl + Send>,
    user_data_folder: PathBuf,
    open_project: Option<OpenProject>,
}

/// The open project as the Project Kernel loaded and validated it.
struct OpenProject {
    snapshot: ProjectSnapshot,
    report: ValidationReport,
}

impl Orchestrator {
    /// An orchestrator without an open project. `user_data_folder` holds what belongs to
    /// the user and not to a project, like the list of recently used projects; it is
    /// created when it is first written to.
    pub fn new(
        geometry_engine: Box<dyn GeometryEngine + Send>,
        version_control: Box<dyn VersionControl + Send>,
        user_data_folder: impl Into<PathBuf>,
    ) -> Self {
        Self {
            geometry_engine,
            version_control,
            user_data_folder: user_data_folder.into(),
            open_project: None,
        }
    }
}
