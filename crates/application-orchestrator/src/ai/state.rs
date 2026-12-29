//! The AI providers the orchestrator knows, and where their keys are.

use std::sync::{Arc, Mutex};

use ai_provider::{AiProvider, MemorySecretStore, PageFetcher, SecretStore};

use super::registry::ToolRegistry;
use crate::Orchestrator;

/// What belongs to the AI and lasts beyond an order: the providers by their ID, in the
/// order they were added, the store of their API keys, the tools of the AI, and the open AI
/// Change Set.
pub(crate) struct AiState {
    providers: Vec<KnownProvider>,
    secret_store: Arc<dyn SecretStore>,
    /// Loads the pages of the links attached to an order (#230); none until the app sets it.
    page_fetcher: Option<Arc<dyn PageFetcher>>,
    /// The tools of the AI (#510).
    pub(super) registry: ToolRegistry,
    /// The open AI Change Set of the project in Approval (#223), one at most.
    pub(super) open_set: Option<super::approval::OpenSet>,
    /// The clock that books an order to a day (#231); `None`: the system time.
    pub(super) clock: Option<super::usage::Clock>,
    /// Counts the projects opened, created and closed: an order runs on the project it
    /// started on and ends without a change once this differs.
    pub(super) project: u64,
    /// Why the Provenance Log of an AI Change Set finished meanwhile could not be written
    /// (#227), until the next decision, answer or order tells the user.
    pub(super) log_failure: Option<String>,
    /// The conversation of the chat that is current (#281), per project; `None` until the
    /// chat is first read.
    pub(super) chat: Mutex<Option<super::chat::CurrentChat>>,
    /// Whether the AI has the patch prototype `propose_patch` (#289); off by default.
    pub(super) patch_prototype: bool,
    /// The only tools the AI is offered, of those of its mode (#290); `None`: all of them.
    pub(super) tool_limit: Option<Vec<String>>,
}

impl Default for AiState {
    /// No provider, an empty store in memory until the app sets its own, and Formwerk's own
    /// tools.
    fn default() -> Self {
        Self {
            providers: Vec::new(),
            secret_store: Arc::new(MemorySecretStore::new()),
            page_fetcher: None,
            registry: ToolRegistry::default(),
            open_set: None,
            clock: None,
            project: 0,
            log_failure: None,
            chat: Mutex::new(None),
            patch_prototype: false,
            tool_limit: None,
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

    /// Loads the pages of the links attached to an order with `fetcher` from now on (#230);
    /// the app's is the HTTP client of `ai-http` (ADR 0008). Without one a link is said not
    /// to load.
    pub fn set_page_fetcher(&mut self, fetcher: Arc<dyn PageFetcher>) {
        self.ai.page_fetcher = Some(fetcher);
    }

    /// Turns the patch prototype of the AI (#289) on or off: while it is on, the AI also
    /// gets the tool `propose_patch` in Approval and Full Access, which checks a JSON Patch
    /// on a file of the project and applies nothing. It serves to measure the Testaufträge;
    /// the app turns it on only in a debug build (`FORMWERK_E2E_AI_PATCH`).
    pub fn set_ai_patch_prototype(&mut self, on: bool) {
        self.ai.patch_prototype = on;
    }

    /// Offers the AI only the tools named in `tools`, of those its mode and the patch
    /// prototype give it, and names only those in the system text; `None` offers all of them
    /// again. A call of a tool left out is a call of an unknown tool. Only for the run of the
    /// Testaufträge in their variants (#290, part of the measurement of ADR 0012), so the
    /// variant `heute` sees the tools and the system text as after M10; the app never sets it,
    /// and nothing else should.
    pub fn set_ai_tool_limit(&mut self, tools: Option<&[&str]>) {
        self.ai.tool_limit = tools.map(|tools| tools.iter().map(|tool| tool.to_string()).collect());
    }

    /// The loader of pages, if the app set one.
    pub(crate) fn page_fetcher(&self) -> Option<Arc<dyn PageFetcher>> {
        self.ai.page_fetcher.clone()
    }
}
