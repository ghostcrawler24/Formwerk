//! The HTTP transport of Formwerk (ADR 0008): "send this request and give back the status,
//! the headers and the body", nothing else, and the only HTTP client of the program.
//!
//! The AI adapters (`ai-claude`, `ai-openai`, over `ai-http`) and the GitHub adapter are a
//! pure translation of Formwerk's requests to the JSON of a service and back, around a
//! [`Transport`]. Their contract tests hand them a fake transport with JSON fixtures, so
//! they run without network; the app hands them [`HttpTransport`]. This crate knows neither
//! AI nor GitHub.

use std::fmt;
use std::time::Duration;

/// Sends a request and gives back the answer, whatever its status. Shared between the
/// threads of the orders, so `Send` and `Sync`.
pub trait Transport: Send + Sync {
    /// Posts `body` as JSON to `url` with the headers `headers` (name, value) and waits for
    /// the answer. An error only if no answer came (no connection, timeout); an answer with
    /// an error status is an [`HttpReply`].
    fn post_json(
        &self,
        url: &str,
        headers: &[(&str, &str)],
        body: &serde_json::Value,
    ) -> Result<HttpReply, TransportError>;

    /// Sends any request (GET, paged lists with their `Link` header, PATCH, ...) and keeps
    /// the headers of the answer. A fake that only knows [`Transport::post_json`] answers a
    /// POST with a body through it (without headers of the answer) and refuses every other.
    fn send(&self, request: &HttpRequest) -> Result<HttpResponse, TransportError> {
        match (request.method, request.body) {
            (Method::Post, Some(body)) => {
                let reply = self.post_json(request.url, request.headers, body)?;
                Ok(HttpResponse {
                    status: reply.status,
                    headers: Vec::new(),
                    body: reply.body,
                })
            }
            (method, _) => Err(TransportError::new(format!(
                "{method:?} wird von diesem Transport nicht unterstützt"
            ))),
        }
    }
}

/// The answer of the server: its HTTP status and its body as text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpReply {
    pub status: u16,
    pub body: String,
}

/// The HTTP method of an [`HttpRequest`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Put,
    Patch,
    Delete,
}

/// A request: `body` (JSON, sent with `content-type: application/json`) is optional.
#[derive(Debug, Clone, Copy)]
pub struct HttpRequest<'a> {
    pub method: Method,
    pub url: &'a str,
    /// Name and value of every header to send.
    pub headers: &'a [(&'a str, &'a str)],
    pub body: Option<&'a serde_json::Value>,
}

/// The answer to an [`HttpRequest`]: status, the headers of the server (name as sent) and
/// the body as text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

impl HttpResponse {
    /// The value of the header `name` (any case), e.g. `link` for the next page of a list.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(candidate, _)| candidate.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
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

impl Transport for HttpTransport {
    fn post_json(
        &self,
        url: &str,
        headers: &[(&str, &str)],
        body: &serde_json::Value,
    ) -> Result<HttpReply, TransportError> {
        let response = self.send(&HttpRequest {
            method: Method::Post,
            url,
            headers,
            body: Some(body),
        })?;
        Ok(HttpReply {
            status: response.status,
            body: response.body,
        })
    }

    fn send(&self, request: &HttpRequest) -> Result<HttpResponse, TransportError> {
        let method = match request.method {
            Method::Get => reqwest::Method::GET,
            Method::Post => reqwest::Method::POST,
            Method::Put => reqwest::Method::PUT,
            Method::Patch => reqwest::Method::PATCH,
            Method::Delete => reqwest::Method::DELETE,
        };
        let mut builder = self.client.request(method, request.url);
        if let Some(body) = request.body {
            builder = builder
                .header("content-type", "application/json")
                .body(body.to_string());
        }
        for &(name, value) in request.headers {
            builder = builder.header(name, value);
        }
        let response = builder
            .send()
            .map_err(|error| TransportError::new(error.to_string()))?;
        let status = response.status().as_u16();
        let headers = response
            .headers()
            .iter()
            .filter_map(|(name, value)| {
                Some((name.as_str().to_string(), value.to_str().ok()?.to_string()))
            })
            .collect();
        let body = response
            .bytes()
            .map_err(|error| TransportError::new(error.to_string()))?;
        Ok(HttpResponse {
            status,
            headers,
            body: String::from_utf8_lossy(&body).into_owned(),
        })
    }
}
