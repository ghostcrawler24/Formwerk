//! The store of the AI in the user-local folder (#220): small JSON files below `ai/` in the
//! user data folder of the app, for what belongs to the user and not to a project, so it
//! never lands in Git. Today the settings (`settings.json`, #220) and the chat of each
//! project (`chats/<ID of the project>/<ID of the conversation>.json`, #220, #281); usage and
//! prices (#231) and the memory (`memory/`, #517) use the same store.
//!
//! Reading is tolerant, as for the recently used projects: a missing or unreadable file is
//! the default of its type. Writing says why it failed, as the user expects what they set to
//! last; it replaces a file as a whole or leaves it as it was.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process;
use std::time::SystemTime;

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::{Orchestrator, OrchestratorError};

/// Name of the folder below the user data folder.
const FOLDER: &str = "ai";

/// The files of the AI below `ai/` of the user data folder; `name` is a path with `/`
/// below it, e.g. `settings.json`.
pub(crate) struct UserStore {
    root: PathBuf,
}

impl UserStore {
    pub(crate) fn new(user_data_folder: &Path) -> Self {
        Self {
            root: user_data_folder.join(FOLDER),
        }
    }

    /// The file `name` as `T`; the default of `T` if it is missing or is no `T`.
    pub(crate) fn read<T: DeserializeOwned + Default>(&self, name: &str) -> T {
        fs::read_to_string(self.root.join(name))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    /// The text of the file `name`; `None` if it is missing or unreadable.
    pub(crate) fn read_text(&self, name: &str) -> Option<String> {
        fs::read_to_string(self.root.join(name)).ok()
    }

    /// The text of the file `name`, `None` if it is missing; an error if it is there and cannot
    /// be read, for a file that must not be taken for an empty one.
    pub(crate) fn read_existing(&self, name: &str) -> io::Result<Option<String>> {
        match fs::read_to_string(self.path(name)) {
            Ok(text) => Ok(Some(text)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// Where the file `name` lies.
    pub(crate) fn path(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    /// When the file `name` was changed last; `None` if it is missing.
    pub(crate) fn modified(&self, name: &str) -> Option<SystemTime> {
        fs::metadata(self.root.join(name)).ok()?.modified().ok()
    }

    /// The names of the files in the folder `name`; none if it is missing.
    pub(crate) fn list(&self, name: &str) -> Vec<String> {
        fs::read_dir(self.root.join(name))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| entry.path().is_file())
            .filter_map(|entry| entry.file_name().into_string().ok())
            .collect()
    }

    /// Whether the file `name` exists.
    pub(crate) fn exists(&self, name: &str) -> bool {
        self.root.join(name).exists()
    }

    /// Removes the file `name`; a missing one is no failure.
    pub(crate) fn remove(&self, name: &str) -> Result<(), OrchestratorError> {
        let file = self.root.join(name);
        match fs::remove_file(&file) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                Err(OrchestratorError::Ai {
                    message: format!(
                        "Die Datei konnte nicht gelöscht werden ({}): {error}",
                        file.display()
                    ),
                })
            }
            _ => Ok(()),
        }
    }

    /// Writes `value` as the file `name`, in place of the one before, and creates the
    /// folders it needs.
    pub(crate) fn write<T: Serialize>(
        &self,
        name: &str,
        value: &T,
    ) -> Result<(), OrchestratorError> {
        let mut text =
            serde_json::to_string_pretty(value).map_err(|error| OrchestratorError::Ai {
                message: format!("Die Datei konnte nicht gespeichert werden: {error}"),
            })?;
        text.push('\n');
        self.write_text(name, &text)
    }

    /// Writes `text` as the file `name`, in place of the one before, and creates the
    /// folders it needs. The text goes to a file beside it first, which then takes its name, so
    /// a failure or the end of the app meanwhile leaves the one before whole.
    pub(crate) fn write_text(&self, name: &str, text: &str) -> Result<(), OrchestratorError> {
        let file = self.root.join(name);
        let write = || -> Result<(), String> {
            if let Some(folder) = file.parent() {
                fs::create_dir_all(folder).map_err(|error| error.to_string())?;
            }
            let mut partial = file.clone().into_os_string();
            partial.push(format!(".{}.tmp", process::id()));
            let partial = PathBuf::from(partial);
            fs::write(&partial, text)
                .and_then(|()| fs::rename(&partial, &file))
                .map_err(|error| {
                    let _ = fs::remove_file(&partial);
                    error.to_string()
                })
        };
        write().map_err(|message| OrchestratorError::Ai {
            message: format!(
                "Die Datei konnte nicht gespeichert werden ({}): {message}",
                file.display()
            ),
        })
    }
}

impl Orchestrator {
    /// The store of the AI in the user data folder.
    pub(crate) fn ai_store(&self) -> UserStore {
        UserStore::new(&self.user_data_folder)
    }
}

/// `id` as the name of a file: letters, digits, `-` and `_` stay, anything else becomes `_`.
pub(crate) fn file_name(id: &str) -> String {
    let name: String = id
        .chars()
        .map(|character| {
            if character.is_alphanumeric() || character == '-' || character == '_' {
                character
            } else {
                '_'
            }
        })
        .collect();
    if name.is_empty() {
        "_".to_string()
    } else {
        name
    }
}
