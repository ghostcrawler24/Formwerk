//! The AI providers the orchestrator knows, and where their keys are.

use std::sync::Arc;

use ai_provider::{AiProvider, MemorySecretStore, SecretStore};

use crate::Orchestrator;

/// What belongs to the AI and lasts beyond an order: the providers by their ID, in the
/// order they were added, the store of their API keys, and the open AI Change Set.
pub(crate) struct AiState {
    providers: Vec<KnownProvider>,
    secret_store: Arc<dyn SecretStore>,
    /// The open AI Change Set of the project in Approval (#223), one at most.
    pub(super) open_set: Option<super::approval::OpenSet>,
    /// The clock that books an order to a day (#231); `None`: the system time.
    pub(super) clock: Option<super::usage::Clock>,
}

impl Default for AiState {
    /// No provider, and an empty store in memory until the app sets its own.
    fn default() -> Self {
        Self {
            providers: Vec::new(),
            secret_store: Arc::new(MemorySecretStore::new()),
            open_set: None,
            clock: None,
        }
    }
}

/// A provider the orchestrator knows.
#[derive(Clone)]
pub(crate) struct KnownProvider {
    /// Unique among the providers, e.g. `claude`.
    pub(crate) id: String,
    /// Name for the user, e.g. „Claude“.
    pub(crate) name: String,
    pub(crate) provider: Arc<dyn AiProvider>,
}

impl AiState {
    /// The provider `id`, or the first one without; `None` if there is no such provider.
    pub(crate) fn provider(&self, id: Option<&str>) -> Option<KnownProvider> {
        self.providers
            .iter()
            .find(|known| id.is_none_or(|id| known.id == id))
            .cloned()
    }

    /// Every provider, in the order they were added.
    pub(crate) fn providers(&self) -> &[KnownProvider] {
        &self.providers
    }

    /// The store of the API keys.
    pub(crate) fn secret_store(&self) -> Arc<dyn SecretStore> {
        self.secret_store.clone()
    }
}

impl Orchestrator {
    /// Adds `provider` as the AI provider `id`, named `name` for the user; one with the same
    /// ID gives way to it. The app adds the providers at start (ADR 0003); an order without
    /// a provider goes to the first.
    pub fn add_ai_provider(
        &mut self,
        id: impl Into<String>,
        name: impl Into<String>,
        provider: Arc<dyn AiProvider>,
    ) {
        let known = KnownProvider {
            id: id.into(),
            name: name.into(),
            provider,
        };
        let providers = &mut self.ai.providers;
        match providers.iter_mut().find(|other| other.id == known.id) {
            Some(other) => *other = known,
            None => providers.push(known),
        }
    }

    /// Keeps the API keys of the providers in `store` from now on (#218): the app's is the
    /// keychain of the operating system (ADR 0003). Until then they lie in memory and are
    /// gone with the orchestrator.
    pub fn set_secret_store(&mut self, store: Arc<dyn SecretStore>) {
        self.ai.secret_store = store;
    }
}
