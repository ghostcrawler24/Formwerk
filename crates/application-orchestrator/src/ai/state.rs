//! The AI providers the orchestrator knows.

use std::sync::Arc;

use ai_provider::AiProvider;

use crate::Orchestrator;

/// What belongs to the AI and lasts beyond an order: the providers by their ID, in the
/// order they were added.
#[derive(Default)]
pub(crate) struct AiState {
    providers: Vec<KnownProvider>,
}

/// A provider the orchestrator knows.
struct KnownProvider {
    /// Unique among the providers, e.g. `claude`.
    id: String,
    /// Name for the user, e.g. „Claude“.
    #[allow(dead_code)] // For the choice of the provider in the chat (#220).
    name: String,
    provider: Arc<dyn AiProvider>,
}

impl AiState {
    /// The provider `id`, or the first one without; `None` if there is no such provider.
    pub(crate) fn provider(&self, id: Option<&str>) -> Option<Arc<dyn AiProvider>> {
        self.providers
            .iter()
            .find(|known| id.is_none_or(|id| known.id == id))
            .map(|known| known.provider.clone())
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
}
