//! The store of the AI in the user-local folder (#220): small JSON files below `ai/` in the
//! user data folder of the app, for what belongs to the user and not to a project, so it
//! never lands in Git. Today the settings (`settings.json`, #220) and the chat of each
//! project (`chats/<ID of the project>.json`, #220); usage and prices (#231) use the same
//! store.
//!
//! Reading is tolerant, as for the recently used projects: a missing or unreadable file is
//! the default of its type. Writing says why it failed, as the user expects what they set to
//! last.

use std::fs;
use std::path::{Path, PathBuf};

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

    /// Writes `value` as the file `name`, in place of the one before, and creates the
    /// folders it needs.
    pub(crate) fn write<T: Serialize>(
        &self,
        name: &str,
        value: &T,
    ) -> Result<(), OrchestratorError> {
        let file = self.root.join(name);
        let write = || -> Result<(), String> {
            let mut text =
                serde_json::to_string_pretty(value).map_err(|error| error.to_string())?;
            text.push('\n');
            if let Some(folder) = file.parent() {
                fs::create_dir_all(folder).map_err(|error| error.to_string())?;
            }
            fs::write(&file, text).map_err(|error| error.to_string())
        };
        write().map_err(|message| OrchestratorError::Ai {
            message: format!(
                "Die Einstellung konnte nicht gespeichert werden ({}): {message}",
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
