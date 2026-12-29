//! The adapter for OpenAI and for local OpenAI-compatible servers (#219): [`OpenAiProvider`]
//! speaks the Responses API of OpenAI's own service (#566) and, for local servers, the Chat
//! Completions API, which Ollama and LM Studio speak.
//!
//! Like the adapter for Claude it is a pure translation around a [`Transport`] (ADR 0008):
//! `responses.rs` for the Responses API, `request.rs` and `response.rs` for Chat Completions
//! turn an [`AiRequest`] into the JSON of the API and the answer back into an [`AiResponse`],
//! an error status or a missing connection into an [`AiErrorKind`]. The transport only posts
//! the JSON; the contract tests (`tests/responses.rs`, `tests/contract.rs`) give it a fake one
//! with JSON fixtures, the app the [`HttpTransport`]. No streaming (#216: not in the MVP).
//!
//! One adapter, two providers: [`OpenAiProvider::openai`] is the service of OpenAI at a
//! fixed address and needs a key; [`OpenAiProvider::compatible`] is a server of the user's
//! at an address the account sets ([`AiRequest::address`], else the standard address), with
//! an optional key and the model name typed in.

use std::sync::Arc;

use ai_http::{HttpTransport, Transport};
use ai_provider::{AiError, AiErrorKind, AiProvider, AiRequest, AiResponse, KeyUse, ModelList};

mod models;
mod request;
mod response;
mod responses;

/// The address of the service of OpenAI.
pub const OPENAI_ADDRESS: &str = "https://api.openai.com/v1";

/// The standard address of a local server: that of Ollama.
pub const LOCAL_ADDRESS: &str = "http://localhost:11434/v1";

/// The model of OpenAI for a request without one.
pub const STANDARD_MODEL: &str = "gpt-6.2-sol";

/// OpenAI or a local server as an [`AiProvider`]. OpenAI's service gets the Responses API at
/// `<address>/responses` (its current models call tools only there), a local server the Chat
/// Completions API at `<address>/chat/completions`.
pub struct OpenAiProvider {
    transport: Arc<dyn Transport>,
    /// The address without a request of its own to say it.
    address: String,
    /// A server of the user's: the key is optional, the address and the model are theirs.
    local: bool,
}

impl OpenAiProvider {
    /// OpenAI over HTTPS; an error if the HTTP client cannot start. Create it outside an
    /// async runtime, e.g. at the start of the app.
    pub fn new() -> Result<Self, String> {
        let transport = HttpTransport::new().map_err(|error| error.message)?;
        Ok(Self::openai(Arc::new(transport)))
    }

    /// A local OpenAI-compatible server over HTTP(S), at [`LOCAL_ADDRESS`] unless the
    /// account says otherwise; an error if the HTTP client cannot start.
    pub fn new_local() -> Result<Self, String> {
        let transport = HttpTransport::new().map_err(|error| error.message)?;
        Ok(Self::compatible(Arc::new(transport), LOCAL_ADDRESS))
    }

    /// OpenAI over `transport`, e.g. a fake one in a test.
    pub fn openai(transport: Arc<dyn Transport>) -> Self {
        Self {
            transport,
            address: OPENAI_ADDRESS.to_string(),
            local: false,
        }
    }

    /// A local server over `transport` at `address` unless a request names another one.
    pub fn compatible(transport: Arc<dyn Transport>, address: impl Into<String>) -> Self {
        Self {
            transport,
            address: address.into(),
            local: true,
        }
    }

    /// Where this request goes: the address of the account if it has one and the provider is
    /// a local server, else the provider's own.
    fn url(&self, request: &AiRequest) -> String {
        let named = request
            .address
            .as_deref()
            .map(str::trim)
            .filter(|address| self.local && !address.is_empty());
        let address = named.unwrap_or(&self.address).trim_end_matches('/');
        let path = if self.local {
            "chat/completions"
        } else {
            "responses"
        };
        format!("{address}/{path}")
    }
}

impl AiProvider for OpenAiProvider {
    fn send(&self, request: &AiRequest) -> Result<AiResponse, AiError> {
        if !self.local && request.key.is_none() {
            return Err(AiError::new(AiErrorKind::NoKey, ""));
        }
        let model = request.model.as_deref().unwrap_or(STANDARD_MODEL);
        // A local server has names of its own.
        let retired = (!self.local).then(|| models::retired(model)).flatten();
        if let Some(failure) = retired {
            return Err(failure);
        }
        let authorization = request
            .key
            .as_ref()
            .map(|key| format!("Bearer {}", key.expose()));
        let headers: Vec<(&str, &str)> = authorization
            .iter()
            .map(|value| ("authorization", value.as_str()))
            .collect();
        let body = if self.local {
            request::body(request)
        } else {
            responses::body(request, model)
        };
        let reply = self
            .transport
            .post_json(&self.url(request), &headers, &body)
            .map_err(|error| AiError::new(AiErrorKind::Network, error.message))?;
        if self.local {
            response::response(reply.status, &reply.body)
        } else {
            responses::response(reply.status, &reply.body, model)
        }
    }

    fn key_use(&self) -> KeyUse {
        if self.local {
            KeyUse::Optional
        } else {
            KeyUse::Required
        }
    }

    fn local_server(&self) -> bool {
        self.local
    }

    /// The models of OpenAI; a local server ships none, its model is the name typed in.
    fn models(&self) -> ModelList {
        if self.local {
            ModelList::default()
        } else {
            models::models()
        }
    }
}
