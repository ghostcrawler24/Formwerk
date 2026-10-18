//! Model Commit of the open project: the Project Kernel decides whether the project folder
//! may be committed and which warnings the message names; version control records the
//! folder. Creating or opening a project never commits; the user's first Model Commit is
//! the first commit.

use project_kernel::{ValidationReport, ValidationSeverity, validate_project_path};
use serde::Serialize;
use version_control::VersionControlError;

use crate::projects::kernel_error;
use crate::{Orchestrator, OrchestratorError};

/// A Model Commit that was made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ModelCommit {
    /// ID of the commit; for Git the SHA-1 in hexadecimal, as `git log` shows it.
    pub commit_id: String,
}

impl Orchestrator {
    /// Makes a Model Commit of the open project with the user's `message`, trimmed: it
    /// records everything in the project folder that `.gitignore` does not exclude, with the
    /// author from the Git configuration. Nothing is committed if the message is empty, the
    /// project has Validation Errors, nothing changed since the last Model Commit („Keine
    /// Änderungen“) or the author is missing; the error says which.
    pub fn model_commit(&self, message: &str) -> Result<ModelCommit, OrchestratorError> {
        let project = self
            .open_project
            .as_ref()
            .ok_or(OrchestratorError::NoOpenProject)?;
        let message = message.trim();
        if message.is_empty() {
            return Err(OrchestratorError::EmptyCommitMessage);
        }
        let folder = project.snapshot.root();
        // The commit records the folder as it is now, also after edits by hand since the
        // project was opened, so the kernel checks the folder again: no state with a
        // Validation Error may reach the history.
        let report = validate_project_path(folder).map_err(|error| kernel_error(folder, error))?;
        let error_count = report
            .diagnostics()
            .iter()
            .filter(|diagnostic| diagnostic.severity() == ValidationSeverity::Error)
            .count();
        if error_count > 0 {
            return Err(OrchestratorError::CommitBlocked { error_count });
        }
        if !self
            .version_control
            .has_working_changes(folder)
            .map_err(version_control_error)?
        {
            return Err(OrchestratorError::NoChanges);
        }
        let commit_id = self
            .version_control
            .commit(folder, &commit_message(message, &report))
            .map_err(version_control_error)?;
        Ok(ModelCommit { commit_id })
    }
}

/// The text of the commit: the user's message as the first line. With Validation Warnings,
/// an empty line and the section `Warnungen:` follow, one line per warning with the ID of
/// its Project Entity, if the kernel knows it, and the kernel's message. Every line ends
/// with a line break, as with `git commit`.
fn commit_message(message: &str, report: &ValidationReport) -> String {
    let warnings = report
        .diagnostics()
        .iter()
        .filter(|diagnostic| diagnostic.severity() == ValidationSeverity::Warning)
        .map(|warning| match warning.project_entity_id() {
            Some(entity_id) => format!("- {entity_id}: {}\n", warning.message()),
            None => format!("- {}\n", warning.message()),
        })
        .collect::<String>();
    if warnings.is_empty() {
        format!("{message}\n")
    } else {
        format!("{message}\n\nWarnungen:\n{warnings}")
    }
}

fn version_control_error(error: VersionControlError) -> OrchestratorError {
    match error {
        VersionControlError::AuthorMissing { missing_settings } => {
            OrchestratorError::CommitAuthorMissing { missing_settings }
        }
        error => OrchestratorError::VersionControl {
            message: error.to_string(),
        },
    }
}
