//! The adapter for Claude (#218): [`ClaudeProvider`] speaks Anthropic's Messages API for
//! the AI Orchestrator.
//!
//! It is a pure translation around a [`Transport`] (ADR 0008): `request.rs` turns an
//! [`AiRequest`] into the JSON of the Messages API, `response.rs` turns the answer back into
//! an [`AiResponse`], an error status or a missing connection into an [`AiErrorKind`]. The
//! transport only posts the JSON; the contract tests (`tests/contract.rs`) give it a fake
//! one with JSON fixtures, the app the [`HttpTransport`]. No streaming (#216: not in the
//! MVP), so one answer comes whole.

use std::sync::Arc;

use ai_http::{HttpTransport, Transport};
use ai_provider::{AiError, AiErrorKind, AiProvider, AiRequest, AiResponse, KeyUse, ModelList};

mod models;
mod request;
mod response;

/// The address of the Messages API.
pub const MESSAGES_URL: &str = "https://api.anthropic.com/v1/messages";

/// The version of the API the translation follows (header `anthropic-version`).
const API_VERSION: &str = "2023-06-01";

/// The model of a request without one: the current Opus.
pub const STANDARD_MODEL: &str = "claude-opus-5-6";

/// Claude as an [`AiProvider`]: it needs an API key ([`KeyUse::Required`]) and sends each
/// request to the Messages API.
pub struct ClaudeProvider {
    transport: Arc<dyn Transport>,
}

impl ClaudeProvider {
    /// Claude over HTTPS; an error if the HTTP client cannot start. Create it outside an
    /// async runtime, e.g. at the start of the app.
    pub fn new() -> Result<Self, String> {
        let transport = HttpTransport::new().map_err(|error| error.message)?;
        Ok(Self::with_transport(Arc::new(transport)))
    }

    /// Claude over `transport`, e.g. a fake one in a test.
    pub fn with_transport(transport: Arc<dyn Transport>) -> Self {
        Self { transport }
    }
}

impl AiProvider for ClaudeProvider {
    fn send(&self, request: &AiRequest) -> Result<AiResponse, AiError> {
        let key = request
            .key
            .as_ref()
            .ok_or_else(|| AiError::new(AiErrorKind::NoKey, ""))?;
        let model = request::model(request);
        if let Some(failure) = models::retired(model) {
            return Err(failure);
        }
        let headers = [
            ("x-api-key", key.expose()),
            ("anthropic-version", API_VERSION),
        ];
        let reply = self
            .transport
            .post_json(MESSAGES_URL, &headers, &request::body(request))
            .map_err(|error| AiError::new(AiErrorKind::Network, error.message))?;
        response::response(reply.status, &reply.body, model)
    }

    fn key_use(&self) -> KeyUse {
        KeyUse::Required
    }

    fn models(&self) -> ModelList {
        models::models()
    }
}
