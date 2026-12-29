//! Model Commit of the open project: the Project Kernel decides whether the project folder
//! may be committed and which warnings the message names; version control records the
//! folder. Creating or opening a project does not commit the user's work; the first Model Commit
//! is the first commit, unless Branch IDs arrive in `main` on opening (`arrival_in_main.rs`).

use project_kernel::{ValidationReport, ValidationSeverity};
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
    /// Makes a Model Commit of the open project with the user's `title` and `description`,
    /// both trimmed; the description may be empty: it records everything in the project folder that `.gitignore` does not exclude, with the
    /// author from the Git configuration. Nothing is committed if the title is empty, the
    /// project has Validation Errors, nothing changed since the last Model Commit („Keine
    /// Änderungen“) or the author is missing; the error says which.
    pub fn model_commit(
        &self,
        title: &str,
        description: &str,
    ) -> Result<ModelCommit, OrchestratorError> {
        let project = self.current_project()?;
        let title = title.trim();
        let description = description.trim();
        if title.is_empty() {
            return Err(OrchestratorError::EmptyCommitMessage);
        }
        let folder = project.snapshot.root();
        // The commit records the folder as it is now, also after edits by hand since the
        // project was opened, and no state with a Validation Error may reach the history. So
        // every record is read and compared with the open state; only if they are the same
        // is its validation the one of the folder, else the kernel checks the folder again,
        // with the ID-Schema of the current branch: a Branch ID on `main` is an error (#544).
        let (report, for_commit) = if self.is_on_disk_read_anew(&project.snapshot) {
            let report = project.report.clone();
            let for_commit = self.report_for_commit(&project.snapshot, &report)?;
            (report, for_commit)
        } else {
            let snapshot = self
                .load_snapshot(folder)
                .map_err(|error| kernel_error(folder, error))?;
            let checked = self.checked(snapshot);
            let for_commit = self.report_for_commit(&checked.snapshot, &checked.report)?;
            (checked.report, for_commit)
        };
        if let Some(blocked) = commit_blocked(&for_commit) {
            return Err(blocked);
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
            .commit(folder, &commit_message(title, description, &report))
            .map_err(version_control_error)?;
        Ok(ModelCommit { commit_id })
    }
}

/// The text of the commit: the title as the first line. With a description, an empty line
/// and the description follow. With Validation Warnings, an empty line and the section
/// `Warnungen:` follow, one line per warning with the ID of its Project Entity, if the kernel
/// knows it, and the kernel's message. The text ends with a line break, as with `git commit`.
pub(crate) fn commit_message(title: &str, description: &str, report: &ValidationReport) -> String {
    let warnings = report
        .diagnostics_of(ValidationSeverity::Warning)
        .map(|warning| match warning.project_entity_id() {
            Some(entity_id) => format!(
                "- {entity_id}: {}
",
                warning.message()
            ),
            None => format!(
                "- {}
",
                warning.message()
            ),
        })
        .collect::<String>();
    let mut message = format!(
        "{title}
"
    );
    if !description.is_empty() {
        message.push_str(&format!(
            "
{description}
"
        ));
    }
    if !warnings.is_empty() {
        message.push_str(&format!(
            "
Warnungen:
{warnings}"
        ));
    }
    message
}

/// Why the project with the Validation Report `report` cannot be committed: its Validation
/// Errors; `None` if it has none.
pub(crate) fn commit_blocked(report: &ValidationReport) -> Option<OrchestratorError> {
    let error_count = report.diagnostics_of(ValidationSeverity::Error).count();
    (error_count > 0).then_some(OrchestratorError::CommitBlocked { error_count })
}

pub(crate) fn version_control_error(error: VersionControlError) -> OrchestratorError {
    match error {
        VersionControlError::AuthorMissing { missing_settings } => {
            OrchestratorError::CommitAuthorMissing { missing_settings }
        }
        VersionControlError::AccessExpired => OrchestratorError::GithubAccessExpired {
            message: VersionControlError::AccessExpired.to_string(),
        },
        error => OrchestratorError::VersionControl {
            message: error.to_string(),
        },
    }
}
