//! Interface of the host of the Remote (M9, #404): the service a project's repository lies at,
//! GitHub in the MVP, in Formwerk's own types.
//!
//! [`RemoteHost`] is the replaceable part; this crate holds no adapter, no HTTP client and no
//! native code (ADR 0003, ADR 0008). The GitHub adapter is a crate of its own, a pure
//! translation of these types to and from the JSON of the GitHub API around the shared HTTP
//! transport. [`FakeRemoteHost`] is the fake for tests: it answers from what it is given.
//!
//! The Git protocol itself (Push, Fetch) is not here: it runs in the version control, which
//! gets the token of the account as the password of its Remote ([`RemoteHost::git_user`]).
//!
//! It starts with the account (sign-in, #409, in the browser since #419), the repositories of
//! the account (#410) and the issues of a repository with their comments (#411) and opens new
//! ones (#412).

use std::fmt;

mod fake;

pub use fake::{CREATED_AT, FakeRemoteHost, SIGN_IN_PAGE};

/// A replaceable host of Remotes. Every method but [`RemoteHost::git_user`] blocks (a network
/// call for a real host), so the orchestrator calls them without holding its lock; shared
/// between the threads of the calls, so `Send` and `Sync`.
pub trait RemoteHost: Send + Sync {
    /// Starts the sign-in in the browser (#419): makes ready to receive the way back from the
    /// host's page and gives the address of that page, which the UI opens in the browser. A
    /// sign-in that ran before is over. An error if the way back cannot be received.
    fn start_sign_in(&self) -> Result<BrowserSignIn, HostError>;

    /// Asks once, without waiting, whether the sign-in `id` came back from the host's page;
    /// the orchestrator asks again after [`BrowserSignIn::interval`] while it is
    /// [`SignInPoll::Pending`]. A sign-in that is over, or another one, is
    /// [`SignInPoll::Expired`].
    fn poll_sign_in(&self, id: u64) -> Result<SignInPoll, HostError>;

    /// *Abbrechen*: the sign-in `id` is over, its way back is no longer received; a later one
    /// keeps no token. Without it, nothing happens. Asks no network.
    fn cancel_sign_in(&self, id: u64);

    /// The account the token `token` belongs to.
    fn account(&self, token: &AccessToken) -> Result<HostAccount, HostError>;

    /// The user name Git signs in with at the repository address `address`, with the token of
    /// the account as the password; `None` if the address does not lie at this host, so its
    /// token must not go there. Asks no network.
    fn git_user(&self, address: &str) -> Option<String>;

    /// The repositories the account of `token` may see, its own and those it works in, all
    /// of them (#410).
    fn repositories(&self, token: &AccessToken) -> Result<Vec<HostRepository>, HostError>;

    /// Creates the empty repository `name` under the account of `token`, private if `private`
    /// (#410); [`HostError::NameTaken`] if the account has one of that name.
    fn create_repository(
        &self,
        token: &AccessToken,
        name: &str,
        private: bool,
    ) -> Result<HostRepository, HostError>;

    /// The page of the repository at the address `address` on the host (#410); `None` if the
    /// address does not lie at this host. Asks no network.
    fn repository_page(&self, address: &str) -> Option<RepositoryPage>;
    /// The issues of the repository at `address`, open and closed, newest first; pull requests
    /// are none (#411). [`HostError::NotFound`] for an address that does not lie at the host.
    fn issues(&self, token: &AccessToken, address: &str) -> Result<Vec<HostIssue>, HostError>;

    /// The comments of the issue `number` of the repository at `address`, oldest first.
    fn issue_comments(
        &self,
        token: &AccessToken,
        address: &str,
        number: u32,
    ) -> Result<Vec<HostComment>, HostError>;

    /// Opens a new issue with `title` and `body` in the repository at `address` as the
    /// account of `token` and gives it back as the host made it (#412). An empty title is
    /// [`HostError::Rejected`]; [`HostError::NotFound`] for an address that does not lie at
    /// the host.
    fn create_issue(
        &self,
        token: &AccessToken,
        address: &str,
        title: &str,
        body: &str,
    ) -> Result<HostIssue, HostError>;
}

/// The start of a sign-in in the browser (#419).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowserSignIn {
    /// Names the sign-in in [`RemoteHost::poll_sign_in`] and [`RemoteHost::cancel_sign_in`].
    pub id: u64,
    /// The host's page the browser opens to confirm the sign-in, e.g.
    /// `https://github.com/login/oauth/authorize?client_id=…`.
    pub url: String,
    /// Seconds to wait between two polls.
    pub interval: u32,
}

/// The answer to one poll of a sign-in ([`RemoteHost::poll_sign_in`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignInPoll {
    /// The way back from the host's page has not come yet.
    Pending,
    /// The user confirmed; the token of the account.
    Confirmed(AccessToken),
    /// The user refused the sign-in on the host's page.
    Denied,
    /// The sign-in took too long, or is over.
    Expired,
}

/// The token an account accesses the host and its repositories with. It goes to the host and
/// into the keychain, nowhere else; `Debug` does not show it.
#[derive(Clone, PartialEq, Eq)]
pub struct AccessToken(String);

impl AccessToken {
    pub fn new(token: impl Into<String>) -> Self {
        Self(token.into())
    }

    /// The token itself, for the request to the host or as the password of Git.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for AccessToken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("AccessToken(…)")
    }
}

/// An account at the host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostAccount {
    /// The name the account signs in with, e.g. `octocat`.
    pub login: String,
    /// The name of its owner, if the account gives one.
    pub name: Option<String>,
}

/// A repository at the host (#410).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostRepository {
    /// Its name with the owner, e.g. `octocat/musterhaus`.
    pub name: String,
    /// The address Git clones and pushes it at, e.g. `https://github.com/octocat/musterhaus.git`.
    pub address: String,
    /// Its page on the host, e.g. `https://github.com/octocat/musterhaus`.
    pub page: String,
    /// Whether only the account and those it invites see it.
    pub private: bool,
}

/// The page of a repository on the host, as the panel „Git“ links it (#410).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepositoryPage {
    /// The name of the repository with the owner, e.g. `octocat/musterhaus`.
    pub name: String,
    /// The address of the page, e.g. `https://github.com/octocat/musterhaus`.
    pub url: String,
}

/// An issue of a repository at the host (#411).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostIssue {
    /// Its number in the repository, e.g. `12` for `#12`.
    pub number: u32,
    pub title: String,
    /// Its text; empty without one.
    pub body: String,
    /// Whether it is open; else it is closed.
    pub open: bool,
    /// The login of the account that opened it.
    pub author: String,
    /// The names of its labels.
    pub labels: Vec<String>,
    /// Its page at the host.
    pub url: String,
    /// When it was opened, RFC 3339 in UTC, e.g. `2026-11-19T08:30:00Z`.
    pub created_at: String,
}

/// A comment of an issue (#411).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostComment {
    /// The login of the account that wrote it.
    pub author: String,
    pub body: String,
    /// When it was written, RFC 3339 in UTC.
    pub created_at: String,
}

/// Why a call to the host failed. `Display` is the message for the user, German like the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostError {
    /// The token is no longer valid (HTTP 401): expired or withdrawn.
    Unauthorized,
    /// The account may not do this (HTTP 403); `message` as the host gives it.
    Forbidden { message: String },
    /// What was asked for does not exist, or the account may not see it (HTTP 404).
    NotFound,
    /// The host refused the request (HTTP 422, or an error of the sign-in other than
    /// refusing it); `message` as the host gives it.
    Rejected { message: String },
    /// The account has a repository of the name `name` already (HTTP 422 on creating one).
    NameTaken { name: String },
    /// The host failed with an error of its own (HTTP 5xx and other statuses).
    Server { status: u16 },
    /// No answer came, e.g. without network; `message` as the transport said it.
    Unreachable { message: String },
    /// The answer of the host could not be read; `message` says what was wrong with it.
    Answer { message: String },
}

impl fmt::Display for HostError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unauthorized => {
                formatter.write_str("Dein Zugang zu GitHub ist abgelaufen. Melde dich neu an.")
            }
            Self::Forbidden { message } => {
                write!(formatter, "GitHub verweigert den Zugriff: {message}")
            }
            Self::NotFound => formatter.write_str("GitHub kennt das Gesuchte nicht."),
            Self::Rejected { message } => {
                write!(formatter, "GitHub hat die Anfrage abgelehnt: {message}")
            }
            Self::NameTaken { name } => write!(
                formatter,
                "Ein Repository „{name}“ gibt es unter deinem Konto schon. Wähle einen anderen Namen."
            ),
            Self::Server { status } => write!(
                formatter,
                "GitHub antwortet mit einem Fehler (HTTP {status}). Versuche es später noch einmal."
            ),
            Self::Unreachable { .. } => formatter.write_str("Keine Verbindung zu GitHub"),
            Self::Answer { message } => {
                write!(
                    formatter,
                    "Die Antwort von GitHub ist unverständlich: {message}"
                )
            }
        }
    }
}

impl std::error::Error for HostError {}
