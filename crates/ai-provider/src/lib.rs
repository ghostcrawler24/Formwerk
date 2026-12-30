//! Interface of the AI providers: what the AI Orchestrator asks of a model, in Formwerk's
//! own types (M10, #216).
//!
//! [`AiProvider`] is the replaceable part; this crate holds no adapter, no HTTP client and
//! no native code (ADR 0003). The adapters for Claude and OpenAI are crates of their own,
//! each a pure translation of [`AiRequest`] and [`AiResponse`] to and from the provider's
//! JSON plus a thin transport. [`ScriptedProvider`] is the fake for tests and the
//! end-to-end demo: it plays a script of answers and keeps every request it got.
//!
//! The API keys of the providers lie behind a [`SecretStore`] (#218): the app keeps them in
//! the keychain of the operating system, [`MemorySecretStore`] is the fake in memory.

use std::fmt;

mod retired;
mod scripted;
mod secrets;

pub use retired::RetiredModel;
pub use scripted::ScriptedProvider;
pub use secrets::{ApiKey, MemorySecretStore, SecretStore, SecretStoreError};

/// A replaceable AI provider. It is shared between the thread of an order and the app, so
/// it is `Send` and `Sync`.
pub trait AiProvider: Send + Sync {
    /// Sends `request` and waits for the provider's answer: one round of the conversation.
    /// It blocks (a network call for a real provider), so the AI Orchestrator calls it
    /// without holding its lock.
    fn send(&self, request: &AiRequest) -> Result<AiResponse, AiError>;

    /// Whether the provider takes an API key ([`AiRequest::key`]); left out, it takes none,
    /// like the scripted fake.
    fn key_use(&self) -> KeyUse {
        KeyUse::NotUsed
    }

    /// Whether the user sets where the provider runs and which model it answers with (#219):
    /// a server of their own, e.g. Ollama or LM Studio. Such an account has an address
    /// ([`AiRequest::address`]) and a model name typed in, and the chat marks it as
    /// experimental. Left out, the provider is a fixed service.
    fn local_server(&self) -> bool {
        false
    }

    /// The models the adapter ships (#220), the standard model first; left out, none (the
    /// scripted fake has no choice). A model not in the list can still be named in an
    /// [`AiRequest`]: the provider decides whether it knows it.
    fn models(&self) -> ModelList {
        ModelList::default()
    }
}

/// The models an adapter ships, with the day the list was last checked against the
/// provider's documentation: providers add and retire models, so the list ages.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModelList {
    /// The day of the last check, `YYYY-MM-DD`.
    pub as_of: String,
    /// The models, the standard model (the one a new chat starts with) first.
    pub models: Vec<ModelInfo>,
}

/// A model of a provider as the chat head offers it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelInfo {
    /// The provider's ID of the model, e.g. `claude-sonnet-5-5`; what [`AiRequest::model`]
    /// carries.
    pub id: String,
    /// The name for the user, e.g. „Claude Sonnet 5.5“.
    pub name: String,
    /// Whether the model reads pictures.
    pub images: bool,
    /// Whether the model reads PDFs.
    pub pdfs: bool,
}

/// Whether a provider takes an API key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyUse {
    /// It answers nothing without a key, e.g. Claude: an order without one fails as
    /// [`AiErrorKind::NoKey`] before anything is sent.
    Required,
    /// It takes a key if one is set, e.g. a local server.
    Optional,
    /// It takes none.
    NotUsed,
}

/// One request to a provider: the whole conversation so far, as providers keep no state.
#[derive(Debug, Clone, PartialEq)]
pub struct AiRequest {
    /// The model by the provider's ID, e.g. `claude-sonnet-4-5`; `None`: the provider's
    /// standard model.
    pub model: Option<String>,
    /// System text: role, AI Interaction Mode, rules and the overview of the model.
    pub system: String,
    /// The conversation, the oldest first; it starts with a message of the user.
    pub messages: Vec<AiMessage>,
    /// The tools the model may call in its answer.
    pub tools: Vec<AiTool>,
    /// The API key of the account, from the [`SecretStore`]; `None` without one.
    pub key: Option<ApiKey>,
    /// The address of the server the user set for the account (#219), e.g.
    /// `http://localhost:11434/v1`; `None` without one. Only a provider that is a
    /// [`AiProvider::local_server`] looks at it, the others have a fixed address.
    pub address: Option<String>,
    /// The first bytes of `system` that are the same from request to request, so a provider
    /// can keep them cached (#516); 0 marks nothing.
    pub stable_system_len: usize,
}

impl AiRequest {
    /// The system text as its stable part and the rest ([`AiRequest::stable_system_len`]);
    /// either can be empty. A length that is no boundary of a character marks nothing.
    pub fn system_parts(&self) -> (&str, &str) {
        self.system
            .split_at_checked(self.stable_system_len)
            .unwrap_or(("", &self.system))
    }
}

/// A message of the conversation.
#[derive(Debug, Clone, PartialEq)]
pub enum AiMessage {
    /// What the user wrote, with the files and pages attached to it.
    User {
        text: String,
        attachments: Vec<AiAttachment>,
    },
    /// An answer of the model: its text and the tools it called, and the answer as the
    /// provider gave it ([`AiResponse::provider_content`]).
    Assistant {
        text: String,
        tool_calls: Vec<AiToolCall>,
        provider_content: Option<serde_json::Value>,
    },
    /// The results of the tools the model called in its previous answer, one per call.
    ToolResults { results: Vec<AiToolResult> },
}

/// A file or page attached to a message of the user: only context for the model.
#[derive(Debug, Clone, PartialEq)]
pub enum AiAttachment {
    /// A picture, e.g. a photo or a sketch.
    Image {
        name: String,
        /// E.g. `image/png`.
        media_type: String,
        data: Vec<u8>,
    },
    /// A PDF, e.g. a plan of the building as it stands.
    Pdf { name: String, data: Vec<u8> },
    /// Text, e.g. of a file or of a web page.
    Text { name: String, text: String },
}

/// A tool the model may call.
#[derive(Debug, Clone, PartialEq)]
pub struct AiTool {
    /// Unique among the tools of a request, e.g. `read_component`.
    pub name: String,
    /// What the tool does and when to call it, for the model.
    pub description: String,
    /// JSON Schema of the arguments, an object.
    pub input_schema: serde_json::Value,
}

/// A call of a tool in an answer of the model.
#[derive(Debug, Clone, PartialEq)]
pub struct AiToolCall {
    /// The provider's ID of the call; its result names it.
    pub id: String,
    /// The tool's name.
    pub name: String,
    /// The arguments, as the tool's schema describes them.
    pub arguments: serde_json::Value,
}

/// The result of a tool call, for the model.
#[derive(Debug, Clone, PartialEq)]
pub struct AiToolResult {
    /// The ID of the call ([`AiToolCall::id`]).
    pub call_id: String,
    /// The result as text, usually JSON; for an error, the message.
    pub content: String,
    /// Whether the call failed, e.g. for an unknown component.
    pub is_error: bool,
}

/// The answer of a provider to one request.
#[derive(Debug, Clone, PartialEq)]
pub struct AiResponse {
    /// The text of the answer; can be empty beside tool calls.
    pub text: String,
    /// The tools the model calls, in order; none ends the order.
    pub tool_calls: Vec<AiToolCall>,
    /// Tokens of the request and of the answer.
    pub tokens: TokenUsage,
    /// Why the model stopped.
    pub stop_reason: StopReason,
    /// The answer in the provider's own form, for a provider that wants it back unchanged
    /// in the next request of the order (Claude: with its thinking blocks); `None` for one
    /// that does not.
    pub provider_content: Option<serde_json::Value>,
}

/// Tokens a request took, as the provider counts them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TokenUsage {
    /// Tokens of the request, the cached ones included.
    pub input: u64,
    /// Tokens of the answer.
    pub output: u64,
    /// Of `input`: the tokens read from the provider's cache (#516).
    pub cache_read: u64,
    /// Of `input`: the tokens written to the provider's cache.
    pub cache_write: u64,
}

impl std::ops::AddAssign for TokenUsage {
    fn add_assign(&mut self, other: Self) {
        self.input += other.input;
        self.output += other.output;
        self.cache_read += other.cache_read;
        self.cache_write += other.cache_write;
    }
}

/// Why the model stopped answering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopReason {
    /// The answer is complete.
    EndTurn,
    /// The model waits for the results of its tool calls.
    ToolUse,
    /// The answer reached the limit of tokens and is cut off.
    MaxTokens,
    /// Any other reason the provider gives.
    Other,
}

/// Why a provider gave no answer: the [`AiErrorKind`] for the UI to explain, the provider's
/// own words in `message`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiError {
    pub kind: AiErrorKind,
    /// What the provider or the transport reported, as it reported it.
    pub message: String,
}

impl AiError {
    pub fn new(kind: AiErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }
}

impl fmt::Display for AiError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:?}: {}", self.kind, self.message)
    }
}

impl std::error::Error for AiError {}

/// The kinds of failure every provider reports alike.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiErrorKind {
    /// No key is set for the provider.
    NoKey,
    /// The provider refused the key.
    InvalidKey,
    /// A limit of the account or of the rate was reached.
    RateLimited,
    /// The provider could not be reached.
    Network,
    /// The provider answered with an error of its own.
    Provider,
    /// The provider does not know the model.
    UnknownModel,
    /// The model cannot take an attachment of this kind, e.g. a PDF.
    AttachmentNotSupported,
    /// The request was cancelled.
    Cancelled,
}

/// Loads the page behind a link the user attached to an order (#230). The orchestrator has
/// no HTTP client (ADR 0008): the app hands it one (`ai-http`), tests a fake. It blocks, so
/// the orchestrator calls it without holding its lock.
pub trait PageFetcher: Send + Sync {
    /// Loads `url`. A page bigger than `max_bytes` is an error, not a cut-off page.
    fn fetch(&self, url: &str, max_bytes: usize) -> Result<FetchedPage, FetchError>;
}

/// A page as the server gave it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FetchedPage {
    /// The `Content-Type` of the answer, e.g. `text/html; charset=utf-8`; empty if none.
    pub content_type: String,
    pub body: Vec<u8>,
}

/// A page could not be loaded; `message` says why, for the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FetchError {
    pub message: String,
}

impl FetchError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for FetchError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for FetchError {}
