//! Konten (#218): the API key of each provider that takes one, as the dialog
//! *Einstellungen › Konten* shows and changes it.
//!
//! The key lies in the [`SecretStore`] the app sets (the keychain of the operating system)
//! and goes only to the provider ([`ai_provider::AiRequest::key`]): the UI learns whether
//! one is set and its last four characters, and no file of the orchestrator holds it.
//! Settings of the accounts that are no secret (standard model, #220; address of a local
//! server, #219) belong in the user-local folder, never in the project.

use std::sync::Mutex;

use ai_provider::{AiMessage, AiRequest, ApiKey, KeyUse};
use serde::Serialize;

use super::run::{lock, provider_failure};
use super::servers::AiServer;
use super::state::KnownProvider;
use crate::{Orchestrator, OrchestratorError};

/// The account with a provider that takes an API key, as the UI sees it: never the key
/// itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AiAccount {
    /// The ID of the provider, e.g. `claude`.
    pub provider: String,
    /// Its name for the user, e.g. „Claude“.
    pub name: String,
    /// Whether the provider answers nothing without a key (Claude); otherwise the key is
    /// optional (a local server).
    pub key_required: bool,
    /// Whether a key is set.
    pub key_set: bool,
    /// The last four characters of the key, to tell keys apart; empty without a key or for
    /// a key of eight characters or less.
    pub key_end: String,
    /// The address and the model name of a local server (#219) the user types in; `None`
    /// for a provider with a fixed address. Such an account is marked as experimental in
    /// the chat.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub server: Option<AiServer>,
}

/// What *Prüfen* found: whether the provider answered a short request with the key, and a
/// message for the user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AiKeyCheck {
    pub ok: bool,
    pub message: String,
}

impl Orchestrator {
    /// The accounts: every provider that takes a key, in the order they were added, with
    /// whether a key is set. An error if the keychain cannot be read.
    pub fn ai_accounts(&self) -> Result<Vec<AiAccount>, OrchestratorError> {
        self.ai
            .providers()
            .iter()
            .filter(|known| known.provider.key_use() != KeyUse::NotUsed)
            .map(|known| self.ai_account(known))
            .collect()
    }

    /// Sets `key` (without spaces around it) as the API key of the provider `provider`, in
    /// place of the one before, and returns its account. An error for an empty key, an
    /// unknown provider or if the keychain cannot be written.
    pub fn set_ai_key(
        &mut self,
        provider: &str,
        key: &str,
    ) -> Result<AiAccount, OrchestratorError> {
        let known = self.known_provider(provider)?;
        let key = key.trim();
        if key.is_empty() {
            return Err(ai_error("Der API-Key ist leer."));
        }
        self.ai
            .secret_store()
            .write(provider, &ApiKey::new(key))
            .map_err(|error| keychain_error(&error.message))?;
        self.ai_account(&known)
    }

    /// Removes the API key of the provider `provider` and returns its account. An error for
    /// an unknown provider or if the keychain cannot be written.
    pub fn remove_ai_key(&mut self, provider: &str) -> Result<AiAccount, OrchestratorError> {
        let known = self.known_provider(provider)?;
        self.ai
            .secret_store()
            .delete(provider)
            .map_err(|error| keychain_error(&error.message))?;
        self.ai_account(&known)
    }

    pub(super) fn ai_account(&self, known: &KnownProvider) -> Result<AiAccount, OrchestratorError> {
        let key = self
            .ai
            .secret_store()
            .read(&known.id)
            .map_err(|error| keychain_error(&error.message))?;
        Ok(AiAccount {
            provider: known.id.clone(),
            name: known.name.clone(),
            key_required: known.provider.key_use() == KeyUse::Required,
            key_set: key.is_some(),
            key_end: key.as_ref().map(key_end).unwrap_or_default(),
            server: known
                .provider
                .local_server()
                .then(|| self.ai_server(&known.id)),
        })
    }

    fn known_provider(&self, provider: &str) -> Result<KnownProvider, OrchestratorError> {
        self.ai
            .provider(Some(provider))
            .ok_or_else(|| ai_error(&format!("Den KI-Anbieter „{provider}“ gibt es nicht.")))
    }
}

/// *Prüfen*: sends the provider `provider` a short request with its key, without tools,
/// and says whether it answered. Like an order it locks `orchestrator` only to look up the
/// provider and its key, never while the provider works; it blocks until the answer is in.
pub fn check_ai_key(orchestrator: &Mutex<Orchestrator>, provider: &str) -> AiKeyCheck {
    let (known, store, server) = {
        let orchestrator = lock(orchestrator);
        (
            orchestrator.known_provider(provider),
            orchestrator.ai.secret_store(),
            orchestrator.ai_server(provider),
        )
    };
    let failed = |message: String| AiKeyCheck { ok: false, message };
    let known = match known {
        Ok(known) => known,
        Err(error) => return failed(error.to_string()),
    };
    let key = match store.read(provider) {
        Ok(key) => key,
        Err(error) => return failed(keychain_error(&error.message).to_string()),
    };
    if key.is_none() && known.provider.key_use() == KeyUse::Required {
        return failed(format!("Für {} ist kein API-Key gesetzt.", known.name));
    }
    let request = AiRequest {
        model: server.model().map(str::to_string),
        system: String::new(),
        stable_system_len: 0,
        messages: vec![AiMessage::User {
            text: "Antworte nur mit OK.".to_string(),
            attachments: Vec::new(),
        }],
        tools: Vec::new(),
        address: server.address().map(str::to_string),
        key,
    };
    match known.provider.send(&request) {
        Ok(_) => AiKeyCheck {
            ok: true,
            message: if request.key.is_some() {
                format!("{} antwortet, der API-Key funktioniert.", known.name)
            } else {
                format!("{} antwortet.", known.name)
            },
        },
        Err(error) => failed(provider_failure(&error)),
    }
}

/// The last four characters of `key`, if it has more than eight: the end of a short key
/// would give away too much of it.
fn key_end(key: &ApiKey) -> String {
    let characters: Vec<char> = key.expose().chars().collect();
    if characters.len() > 8 {
        characters[characters.len() - 4..].iter().collect()
    } else {
        String::new()
    }
}

fn ai_error(message: &str) -> OrchestratorError {
    OrchestratorError::Ai {
        message: message.to_string(),
    }
}

fn keychain_error(message: &str) -> OrchestratorError {
    ai_error(&format!(
        "Der Schlüsselbund des Betriebssystems ist nicht erreichbar: {message}"
    ))
}
