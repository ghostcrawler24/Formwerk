//! What the AI adapters share on top of the HTTP transport (#218, ADR 0008): the transport
//! itself lives in `http-transport` (also used by the GitHub adapter) and is re-exported
//! here, so an adapter (`ai-claude`, `ai-openai`) names one crate. Here are the AI part, the
//! failure of a provider by its HTTP status ([`status_failure`]), and the loader of the
//! links of attachments ([`HttpPageFetcher`]).

use std::io::Read;
use std::time::Duration;

pub use http_transport::{
    HttpReply, HttpRequest, HttpResponse, HttpTransport, Method, Transport, TransportError,
};

use ai_provider::{AiError, AiErrorKind, FetchError, FetchedPage, PageFetcher};

/// The failure of a provider for the error status `status` with the body `body`, the same
/// for every adapter: the key refused (401, 403), a limit (429), an unknown model (404),
/// anything else the provider's own error (e.g. 500, 529 overloaded). The message is the
/// provider's (`error.message` of a JSON body), else the body, else the status.
pub fn status_failure(status: u16, body: &str) -> AiError {
    let error = serde_json::from_str::<serde_json::Value>(body).ok();
    let code = error
        .as_ref()
        .and_then(|error| error["error"]["code"].as_str());
    let kind = match status {
        401 | 403 => AiErrorKind::InvalidKey,
        429 => AiErrorKind::RateLimited,
        404 => AiErrorKind::UnknownModel,
        // OpenAI names a missing model also with other statuses.
        _ if code == Some("model_not_found") => AiErrorKind::UnknownModel,
        _ => AiErrorKind::Provider,
    };
    let message = error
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
