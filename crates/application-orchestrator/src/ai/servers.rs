//! The settings of a local server (#219): the address and the model name the user types in
//! for a provider that is an [`ai_provider::AiProvider::local_server`], e.g. Ollama or
//! LM Studio.
//!
//! They are no secret, but the user's, not the project's: they lie in `servers.json` of the
//! user-local store of the AI (`ai/`, [`super::store`]), one entry per provider, and never in
//! the project. The API key of the
//! server, if it has one, lies in the keychain like every other ([`super::accounts`]).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::{Orchestrator, OrchestratorError};

/// The file of the settings in the store.
const AI_SERVERS_FILE: &str = "servers.json";

/// Where a local server runs and which model it answers with, as the user typed it. Empty
/// text: not set, the provider's standard address and the server's own model.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AiServer {
    /// The base address, e.g. `http://localhost:11434/v1`.
    pub address: String,
    /// The name of the model on the server, e.g. `llama3.1`.
    pub model: String,
}

impl AiServer {
    /// The address, if one is set.
    pub(crate) fn address(&self) -> Option<&str> {
        Some(self.address.as_str()).filter(|address| !address.is_empty())
    }

    /// The model name, if one is set.
    pub(crate) fn model(&self) -> Option<&str> {
        Some(self.model.as_str()).filter(|model| !model.is_empty())
    }
}

impl Orchestrator {
    /// The settings of the local server `provider`; not set (empty) without a file, for an
    /// unreadable file and for a provider the file does not know.
    pub(crate) fn ai_server(&self, provider: &str) -> AiServer {
        let mut servers: BTreeMap<String, AiServer> = self.ai_store().read(AI_SERVERS_FILE);
        servers.remove(provider).unwrap_or_default()
    }

    /// The settings of `known` if it is a local server, else `None`.
    pub(super) fn local_server_of(&self, known: &super::state::KnownProvider) -> Option<AiServer> {
        known
            .provider
            .local_server()
            .then(|| self.ai_server(&known.id))
    }

    /// Sets the address and the model name of the local server `provider` (without spaces
    /// around them) and returns its account. An empty address or model name is not set. An
    /// error for an unknown provider or one with a fixed address, for an address that does
    /// not start with `http://` or `https://`, or if the file cannot be written.
    pub fn set_ai_server(
        &mut self,
        provider: &str,
        address: &str,
        model: &str,
    ) -> Result<super::AiAccount, OrchestratorError> {
        let known = self
            .ai
            .provider(Some(provider))
            .ok_or_else(|| ai_error(&format!("Den KI-Anbieter „{provider}“ gibt es nicht.")))?;
        if !known.provider.local_server() {
            return Err(ai_error(&format!(
                "Für „{provider}“ lassen sich Adresse und Modell nicht einstellen."
            )));
        }
        let address = address.trim();
        if !address.is_empty()
            && !address.starts_with("http://")
            && !address.starts_with("https://")
        {
            return Err(ai_error(
                "Die Adresse muss mit http:// oder https:// beginnen.",
            ));
        }
        let store = self.ai_store();
        let mut servers: BTreeMap<String, AiServer> = store.read(AI_SERVERS_FILE);
        servers.insert(
            provider.to_string(),
            AiServer {
                address: address.to_string(),
                model: model.trim().to_string(),
            },
        );
        store.write(AI_SERVERS_FILE, &servers)?;
        self.ai_account(&known)
    }
}

fn ai_error(message: &str) -> OrchestratorError {
    OrchestratorError::Ai {
        message: message.to_string(),
    }
}
