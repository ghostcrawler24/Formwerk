//! The chat history (#220): the chat of each project lies in the user-local store, per user
//! and project, and is there again after a restart. Never in the project: it would land in
//! Git and be shared with everyone who works on it.
//!
//! The UI owns the chat and hands it over whole after every change; the orchestrator keeps
//! the last one per project, keyed by the ID of the project (`project.json`), so a copy of
//! the folder under another name has the same chat.

use serde::{Deserialize, Serialize};

use super::AiChatLine;
use super::store::file_name;
use crate::{Orchestrator, OrchestratorError};

/// The chat of a project as it is saved: its lines and the choice of provider and model that
/// was current. The AI Interaction Mode is not kept: a chat from before starts in the
/// Approval Mode, so Full Access is never on by itself.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase", default)]
pub struct AiChatRecord {
    /// The ID of the provider chosen for the chat; left out: the first one.
    #[specta(optional)]
    pub provider: Option<String>,
    /// The model chosen for the chat; left out: the standard model of the provider.
    #[specta(optional)]
    pub model: Option<String>,
    /// The lines, the oldest first; none for a new chat.
    pub lines: Vec<AiChatLine>,
}

impl Orchestrator {
    /// The saved chat of the open project; an empty one if there is none or the file is no
    /// chat. An error without an open project.
    pub fn ai_chat(&self) -> Result<AiChatRecord, OrchestratorError> {
        Ok(self.ai_store().read(&self.chat_file()?))
    }

    /// Saves `chat` as the chat of the open project, in place of the one before; an empty
    /// one is *Neuer Chat*. An error without an open project or if the store cannot be
    /// written.
    pub fn save_ai_chat(&self, chat: &AiChatRecord) -> Result<(), OrchestratorError> {
        self.ai_store().write(&self.chat_file()?, chat)
    }

    /// The file of the chat of the open project in the store.
    fn chat_file(&self) -> Result<String, OrchestratorError> {
        let project = self.current_project()?;
        let id = project
            .snapshot
            .project_metadata()
            .map_or("project", |metadata| metadata.id());
        Ok(format!("chats/{}.json", file_name(id)))
    }
}
