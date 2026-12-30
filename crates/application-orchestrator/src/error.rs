//! Errors of the orchestrator's operations, each with a message for the UI (German, like
//! the UI; messages of the Project Kernel pass on in its wording).

use std::error::Error;
use std::fmt;
use std::path::PathBuf;

use serde::Serialize;

/// Why an operation of the orchestrator did not take place. Nothing was changed unless a
/// variant says so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OrchestratorError {
    /// The folder does not exist (any more). A recently used project in it is no longer
    /// listed.
    FolderMissing { folder: PathBuf },
    /// A new project needs an empty folder; nothing was written.
    FolderNotEmpty { folder: PathBuf },
    /// The folder lacks Project Records every Formwerk project has, so it was left as it
    /// is, without a repository.
    NotAFormwerkProject {
        folder: PathBuf,
        /// The missing Project Records, e.g. `project.json`.
        missing_records: Vec<String>,
    },
    /// The operation needs an open project.
    NoOpenProject,
    /// The state asked for has no Storey `storey_id`: the open project, or with `branch` the
    /// state of the last commit of that Model Branch.
    StoreyMissing {
        storey_id: String,
        branch: Option<String>,
    },
    /// The floor plan of the Saved View `id` is missing: the project has no such View or no
    /// Storey of it (#583).
    ViewMissing { id: String },
    /// The Project Kernel could not read or write the project folder.
    ProjectKernel { message: String },
    /// Version control failed. A project created before stays on disk, but is not open; a
    /// Model Commit was not made.
    VersionControl { message: String },
    /// A file of the project folder the orchestrator handles itself, e.g. a Provenance Log
    /// kept over „Verwerfen“, could not be read or written; `message` says which.
    ProjectFile { message: String },
    /// A Model Commit needs a title; an empty one or one of only spaces was given.
    EmptyCommitMessage,
    /// The project has Validation Errors, so no Model Commit was made.
    CommitBlocked {
        /// Number of Validation Errors.
        error_count: usize,
    },
    /// Nothing changed since the last Model Commit, so no empty commit was made.
    NoChanges,
    /// The Git configuration names no author, so no Model Commit was made.
    CommitAuthorMissing {
        /// The missing settings, e.g. `user.name` and `user.email`.
        missing_settings: Vec<String>,
    },
    /// The Git configuration names no author (`user.name`) for an entry written into the
    /// project, e.g. a comment (#383); nothing was written.
    AuthorNameMissing,
    /// Rückgängig without an Undo Step to take back.
    NothingToUndo,
    /// Wiederholen without an Undo Step to apply again.
    NothingToRedo,
    /// The tool has no parameter list, so there are no settings to show.
    NoParameterList { tool: String },
    /// The Werkzeug-Voreinstellungen could not be written to the user-local folder.
    ToolPresetsNotSaved { message: String },
    /// „Multiplizieren“ with no copies, which would transform the components themselves;
    /// nothing was written.
    NoCopies,
    /// „Einfügen“ (#325) with nothing in the Zwischenablage; nothing was written.
    EmptyClipboard,
    /// An operation of the AI, e.g. on the accounts of the providers (#218), did not take
    /// place; `message` says why.
    Ai { message: String },
    /// A merge of Model Branches (#363) did not start, take the answer or finish; `message`
    /// says why. Nothing was written.
    Merge { message: String },
    /// A call to GitHub, e.g. on the account (#409), did not take place; `message` says why.
    Github { message: String },
    /// A Branch Code (#455) was refused: of the wrong form, another branch has it, or the
    /// branch cannot have or change one; `message` says why. Nothing was written.
    BranchCode { message: String },
    /// GitHub no longer takes the token of the account (HTTP 401): expired or withdrawn, for a
    /// call to GitHub or to a Remote on it (Push, Fetch, Pull, cloning); `message` says so. The
    /// account read last is forgotten, so that *Konten* offers the sign-in again.
    GithubAccessExpired { message: String },
}

impl fmt::Display for OrchestratorError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FolderMissing { folder } => {
                write!(
                    formatter,
                    "Der Ordner „{}“ existiert nicht.",
                    folder.display()
                )
            }
            Self::FolderNotEmpty { folder } => write!(
                formatter,
                "Der Ordner „{}“ ist nicht leer. Ein neues Projekt braucht einen leeren Ordner.",
                folder.display()
            ),
            Self::NotAFormwerkProject {
                folder,
                missing_records,
            } => write!(
                formatter,
                "„{}“ ist kein Formwerk-Projekt: {} {}.",
                folder.display(),
                missing_records.join(" und "),
                missing_verb(missing_records)
            ),
            Self::NoOpenProject => formatter.write_str("Es ist kein Projekt geöffnet."),
            Self::StoreyMissing {
                storey_id,
                branch: None,
            } => write!(formatter, "Einen Storey „{storey_id}“ gibt es nicht."),
            Self::StoreyMissing {
                storey_id,
                branch: Some(branch),
            } => write!(
                formatter,
                "Auf dem Branch „{branch}“ gibt es keinen Storey „{storey_id}“."
            ),
            Self::ViewMissing { id } => write!(
                formatter,
                "Den Grundriss der Saved View „{id}“ gibt es nicht."
            ),
            Self::ProjectKernel { message }
            | Self::VersionControl { message }
            | Self::ProjectFile { message } => formatter.write_str(message),
            Self::EmptyCommitMessage => {
                formatter.write_str("Ein Model Commit braucht einen Titel.")
            }
            Self::CommitBlocked { error_count } => write!(
                formatter,
                "Kein Model Commit möglich: Das Projekt hat {error_count} Fehler."
            ),
            Self::NoChanges => formatter.write_str("Keine Änderungen"),
            Self::CommitAuthorMissing { missing_settings } => write!(
                formatter,
                "Für den Autor des Model Commits {} in der Git-Konfiguration {}.",
                missing_verb(missing_settings),
                missing_settings.join(" und ")
            ),
            Self::AuthorNameMissing => {
                formatter.write_str("Für den Autor fehlt in der Git-Konfiguration user.name.")
            }
            Self::NothingToUndo => formatter.write_str("Es gibt nichts rückgängig zu machen."),
            Self::NothingToRedo => formatter.write_str("Es gibt nichts zu wiederholen."),
            Self::NoParameterList { tool } => {
                write!(formatter, "Das Werkzeug „{tool}“ hat keine Einstellungen.")
            }
            Self::ToolPresetsNotSaved { message } => write!(
                formatter,
                "Die Werkzeug-Voreinstellungen wurden nicht gespeichert: {message}"
            ),
            Self::NoCopies => formatter.write_str("Multiplizieren braucht mindestens eine Kopie."),
            Self::EmptyClipboard => formatter.write_str("Die Zwischenablage ist leer."),
            Self::Ai { message }
            | Self::Merge { message }
            | Self::Github { message }
            | Self::BranchCode { message }
            | Self::GithubAccessExpired { message } => formatter.write_str(message),
        }
    }
}

/// „fehlt“ for one missing thing, „fehlen“ for several.
fn missing_verb(missing: &[String]) -> &'static str {
    if missing.len() == 1 {
        "fehlt"
    } else {
        "fehlen"
    }
}

impl Error for OrchestratorError {}

/// Why an operation did not take place, as the UI gets it: the UI shows the message and
/// needs nothing else of the error.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct ErrorMessage {
    /// Message for the user, in German; messages of the Project Kernel in its wording.
    pub message: String,
}

/// The message of an [`OrchestratorError`] is its text (`Display`).
impl From<OrchestratorError> for ErrorMessage {
    fn from(error: OrchestratorError) -> Self {
        Self {
            message: error.to_string(),
        }
    }
}
