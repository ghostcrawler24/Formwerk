//! The thin transport of the AI adapters (#218, ADR 0008): „send JSON to a URL with these
//! headers and give back the status and the body“, nothing else.
//!
//! An adapter (`ai-claude`, later `ai-openai`) is a pure translation of Formwerk's request
//! to the provider's JSON and of the provider's answer back, around a [`Transport`]. Its
//! contract tests hand it a fake transport with JSON fixtures, so they run without network;
//! the app hands it [`HttpTransport`], the only HTTP client of Formwerk.

use std::fmt;
use std::io::Read;
use std::time::Duration;

use ai_provider::{AiError, AiErrorKind, FetchError, FetchedPage, PageFetcher};

/// Sends a JSON request and gives back the answer, whatever its status. Shared between the
/// threads of the orders, so `Send` and `Sync`.
pub trait Transport: Send + Sync {
    /// Posts `body` to `url` with the headers `headers` (name, value) and waits for the
    /// answer. An error only if no answer came (no connection, timeout); an answer with an
    /// error status is an [`HttpReply`].
    fn post_json(
        &self,
        url: &str,
        headers: &[(&str, &str)],
        body: &serde_json::Value,
    ) -> Result<HttpReply, TransportError>;
}

/// The answer of the server: its HTTP status and its body as text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpReply {
    pub status: u16,
    pub body: String,
}

/// The failure of a provider for the error status `status` with the body `body`, the same
/// for every adapter: the key refused (401, 403), a limit (429), an unknown model (404),
/// anything else the provider's own error (e.g. 500, 529 overloaded). The message is the
/// provider's (`error.message` of a JSON body), else the body, else the status.
pub fn status_failure(status: u16, body: &str) -> AiError {
    let kind = match status {
        401 | 403 => AiErrorKind::InvalidKey,
        429 => AiErrorKind::RateLimited,
        404 => AiErrorKind::UnknownModel,
        _ => AiErrorKind::Provider,
    };
    let message = serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|error| error["error"]["message"].as_str().map(str::to_string))
        .unwrap_or_else(|| {
            if body.trim().is_empty() {
                format!("HTTP {status}")
            } else {
                body.trim().to_string()
            }
        });
    AiError::new(kind, message)
}

/// No answer came; `message` says why, as the HTTP client said it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportError {
    pub message: String,
}

impl TransportError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for TransportError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for TransportError {}

/// How long a request may take: a model that thinks long and calls tools can take minutes
/// for one answer, without streaming (#216: none in the MVP).
const TIMEOUT: Duration = Duration::from_secs(10 * 60);

/// The [`Transport`] over HTTPS with `reqwest`, blocking: an order runs on a thread of its
/// own anyway. Create it outside an async runtime (e.g. at the start of the app); clones
/// share the connections.
#[derive(Debug, Clone)]
pub struct HttpTransport {
    client: reqwest::blocking::Client,
}

impl HttpTransport {
    /// The transport; an error if the HTTP client cannot start, e.g. without TLS.
    pub fn new() -> Result<Self, TransportError> {
        let client = reqwest::blocking::Client::builder()
            .timeout(TIMEOUT)
            .build()
            .map_err(|error| TransportError::new(error.to_string()))?;
        Ok(Self { client })
    }
}

/// How long a page may take to load: a link is context, the user waits for it.
const PAGE_TIMEOUT: Duration = Duration::from_secs(20);

/// The [`PageFetcher`] over HTTP(S) (#230): a GET that follows redirects, reads at most the
/// limit of bytes and fails for any status but 2xx. Create and use it outside an async
/// runtime, like [`HttpTransport`].
#[derive(Debug, Clone)]
pub struct HttpPageFetcher {
    client: reqwest::blocking::Client,
}

impl HttpPageFetcher {
    /// The fetcher; an error if the HTTP client cannot start.
    pub fn new() -> Result<Self, TransportError> {
        let client = reqwest::blocking::Client::builder()
            .timeout(PAGE_TIMEOUT)
            .user_agent("Formwerk")
            .build()
            .map_err(|error| TransportError::new(error.to_string()))?;
        Ok(Self { client })
    }
}

impl PageFetcher for HttpPageFetcher {
    fn fetch(&self, url: &str, max_bytes: usize) -> Result<FetchedPage, FetchError> {
        let response = self
            .client
            .get(url)
            .send()
            .map_err(|error| FetchError::new(error.to_string()))?;
        let status = response.status();
        if !status.is_success() {
            return Err(FetchError::new(format!("Status {}", status.as_u16())));
        }
        let content_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .to_string();
        let mut body = Vec::new();
        response
            .take(max_bytes as u64 + 1)
            .read_to_end(&mut body)
            .map_err(|error| FetchError::new(error.to_string()))?;
        if body.len() > max_bytes {
            return Err(FetchError::new(format!(
                "die Seite ist größer als {} MB",
                max_bytes / (1024 * 1024)
            )));
        }
        Ok(FetchedPage { content_type, body })
    }
}

impl Transport for HttpTransport {
    fn post_json(
        &self,
        url: &str,
        headers: &[(&str, &str)],
        body: &serde_json::Value,
    ) -> Result<HttpReply, TransportError> {
        let mut request = self
            .client
            .post(url)
            .header("content-type", "application/json")
            .body(body.to_string());
        for &(name, value) in headers {
            request = request.header(name, value);
        }
        let response = request
            .send()
            .map_err(|error| TransportError::new(error.to_string()))?;
        let status = response.status().as_u16();
        let body = response
            .bytes()
            .map_err(|error| TransportError::new(error.to_string()))?;
        Ok(HttpReply {
            status,
            body: String::from_utf8_lossy(&body).into_owned(),
        })
    }
}
