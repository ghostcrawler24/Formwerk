//! Interface of the Git Integration: what the Application Orchestrator asks of version
//! control, in neutral types.
//!
//! [`VersionControl`] is the replaceable part; this crate holds no implementation and no
//! native code (ADR 0003). `GitVersionControl` in the crate `version-control-git` implements
//! it for a local Git repository with libgit2; web and iPad later get an implementation
//! over a provider like GitHub, without a local repository. Messages are written for the
//! UI.

use std::error::Error;
use std::fmt;
use std::path::{Path, PathBuf};

/// Replaceable version control of a project folder.
pub trait VersionControl {
    /// Makes sure the project folder itself is a repository. If it is none, a new one is
    /// set up with the default branch `main` and a `.gitignore` that excludes `.cache/`,
    /// without a commit. Folders above the project folder are never searched, so a project
    /// inside another repository gets its own and leaves the other one unchanged.
    fn ensure_repository(
        &self,
        project_folder: &Path,
    ) -> Result<RepositorySetup, VersionControlError>;

    /// Whether the project folder has Working Changes: since the last commit, something that
    /// `.gitignore` does not exclude was added, changed or deleted. Before the first commit,
    /// every such file is a change.
    fn has_working_changes(&self, project_folder: &Path) -> Result<bool, VersionControlError>;

    /// Records everything in the project folder that `.gitignore` does not exclude, also
    /// deleted files, as a new commit after the last one of the current branch, with
    /// `message` word for word. The author comes from the configuration of version control
    /// (for Git `user.name` and `user.email`); if it is missing, nothing is recorded and the
    /// error names the missing settings. Returns the ID of the new commit.
    fn commit(&self, project_folder: &Path, message: &str) -> Result<String, VersionControlError>;

    /// ID of the last commit of the current branch, as [`VersionControl::commit`] returns
    /// it; `None` before the first commit.
    fn head_commit(&self, project_folder: &Path) -> Result<Option<String>, VersionControlError>;

    /// Writes every file of the commit `commit_id` into `target_folder`, created if it is
    /// missing, without a checkout: the project folder, its index and the current branch stay
    /// as they are. A commit never changes, so callers write it once, e.g. to
    /// `.cache/commits/<id>/`, and load it from there with the Project Kernel.
    fn write_commit_to(
        &self,
        project_folder: &Path,
        commit_id: &str,
        target_folder: &Path,
    ) -> Result<(), VersionControlError>;
}

/// What [`VersionControl::ensure_repository`] found or did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepositorySetup {
    /// The project folder was already a repository and stays as it is.
    Existing,
    /// A new repository was set up in the project folder.
    Created,
}

/// Error of version control, for every implementation alike; it carries no types of a Git
/// library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VersionControlError {
    /// The repository of the project folder could not be opened or set up.
    Repository {
        /// The project folder.
        folder: PathBuf,
        /// What went wrong, as the implementation reports it.
        message: String,
    },
    /// Whether the project folder has Working Changes could not be determined.
    WorkingChanges {
        /// The project folder.
        folder: PathBuf,
        /// What went wrong, as the implementation reports it.
        message: String,
    },
    /// The configuration of version control names no author, so nothing was committed.
    AuthorMissing {
        /// The missing settings, e.g. `user.name` and `user.email`.
        missing_settings: Vec<String>,
    },
    /// The commit could not be made.
    Commit {
        /// The project folder.
        folder: PathBuf,
        /// What went wrong, as the implementation reports it.
        message: String,
    },
    /// The state of a commit could not be read or written to a folder.
    CommitState {
        /// ID of the commit.
        commit_id: String,
        /// What went wrong, as the implementation reports it.
        message: String,
    },
}

impl fmt::Display for VersionControlError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Repository { folder, message } => write!(
                formatter,
                "Das Git-Repository in „{}“ ließ sich nicht öffnen oder anlegen: {message}",
                folder.display()
            ),
            Self::WorkingChanges { folder, message } => write!(
                formatter,
                "Die Working Changes in „{}“ ließen sich nicht ermitteln: {message}",
                folder.display()
            ),
            Self::AuthorMissing { missing_settings } => write!(
                formatter,
                "Der Autor des Commits fehlt in der Git-Konfiguration: {}.",
                missing_settings.join(", ")
            ),
            Self::Commit { folder, message } => write!(
                formatter,
                "Der Commit in „{}“ ist fehlgeschlagen: {message}",
                folder.display()
            ),
            Self::CommitState { commit_id, message } => write!(
                formatter,
                "Der Stand des Commits {commit_id} ließ sich nicht lesen: {message}"
            ),
        }
    }
}

impl Error for VersionControlError {}
