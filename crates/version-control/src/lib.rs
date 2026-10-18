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
}

impl fmt::Display for VersionControlError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Repository { folder, message } => write!(
                formatter,
                "Das Git-Repository in „{}“ ließ sich nicht öffnen oder anlegen: {message}",
                folder.display()
            ),
        }
    }
}

impl Error for VersionControlError {}
