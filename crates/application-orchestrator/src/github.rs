//! The GitHub account (#409): signing in with GitHub's Device Flow, the account as *Konten*
//! shows it, signing out, and the access Push and Fetch take to an address on GitHub. The
//! repositories of the account (#410): listing them, and connecting the project with a new
//! one.
//!
//! The host ([`RemoteHost`], GitHub in the app, a fake in tests) talks over the network, so
//! the calls to it run as free functions over the orchestrator's mutex, like an AI order
//! (ADR 0008): they lock it only to take the host and the sign-in that runs and to keep the
//! result. The token lies in the [`SecretStore`] beside the API keys of the AI, under its own
//! entry „github“ (in the app the keychain of the operating system), never in the project;
//! it goes to the host and, as the password of Git, to its repositories, nowhere else.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use ai_provider::{ApiKey, SecretStore};
use remote_host::{AccessToken, HostAccount, HostError, HostRepository, RemoteHost, SignInPoll};
use serde::Serialize;
use version_control::RemoteAccess;

use crate::{ModelBranch, Orchestrator, OrchestratorError, connect_remote};

/// The entry of the token in the [`SecretStore`].
pub const GITHUB_KEYCHAIN_ENTRY: &str = "github";

/// The messages of the account, word for word as the UI shows them.
pub(crate) const NOT_SIGNED_IN: &str = "Melde dich zuerst bei GitHub an.";
const NOT_SET_UP: &str =
    "Die Anmeldung bei GitHub ist in dieser Version von Formwerk nicht eingerichtet.";
const NO_SIGN_IN: &str = "Es läuft keine Anmeldung bei GitHub.";
const SIGN_IN_CANCELLED: &str = "Die Anmeldung wurde abgebrochen.";
const SIGN_IN_DENIED: &str = "Die Anmeldung wurde auf GitHub abgelehnt.";
const SIGN_IN_EXPIRED: &str = "Der Code ist abgelaufen. Melde dich neu an.";

/// How many seconds longer to wait after `slow_down` if GitHub names no interval, as the
/// Device Flow prescribes.
const SLOW_DOWN: u32 = 5;

/// The account at GitHub, as *Konten* shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct GithubAccount {
    /// The name the account signs in with, e.g. `octocat`.
    pub login: String,
    /// The name of its owner, if the account gives one.
    pub name: Option<String>,
}

/// A sign-in that started: what the dialog of the Device Flow shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct GithubSignIn {
    /// The code the user types in on GitHub's page, e.g. `WDJB-MJHT`.
    pub user_code: String,
    /// GitHub's page to type it in, e.g. `https://github.com/login/device`.
    pub verification_uri: String,
    /// Seconds until the code expires.
    pub expires_in: u32,
    /// Seconds to wait before the first [`github_sign_in_status`].
    pub interval: u32,
}

/// Where a sign-in stands after asking GitHub once ([`github_sign_in_status`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum GithubSignInStatus {
    /// The user has not confirmed yet: ask again after `interval` seconds.
    Waiting { interval: u32 },
    /// The user confirmed; the token lies in the keychain.
    SignedIn { account: GithubAccount },
    /// The sign-in is over without a token; `message` says why.
    Failed { message: String },
}

/// The account part of the orchestrator: the host the app set, the sign-in that runs and the
/// account read last.
#[derive(Default)]
pub(crate) struct GithubState {
    host: Option<Arc<dyn RemoteHost>>,
    sign_in: Option<PendingSignIn>,
    account: Option<GithubAccount>,
    /// The issues read last, of the tab *Issues* (#411, `issues.rs`).
    pub(crate) issues: Option<crate::issues::KnownIssues>,
    /// Counts every start of a sign-in and every sign-out, so that a call that asked GitHub
    /// meanwhile keeps nothing of what is no longer asked for.
    generation: u64,
}

/// A sign-in waiting for the user.
#[derive(Clone)]
struct PendingSignIn {
    generation: u64,
    device_code: String,
    interval: u32,
}

impl Orchestrator {
    /// Signs in at GitHub with `host` from now on (#409): the app's is the GitHub adapter with
    /// the Client-ID of Formwerk's OAuth App (ADR 0003). Without one, the sign-in is not set
    /// up and Push and Fetch go without a token.
    pub fn set_remote_host(&mut self, host: Arc<dyn RemoteHost>) {
        self.github.host = Some(host);
    }

    /// *Abbrechen* in the dialog of the Device Flow: forgets the sign-in that runs, so that a
    /// confirmation after it keeps no token. Without one, nothing happens.
    pub fn cancel_github_sign_in(&mut self) {
        self.github.sign_in = None;
        self.github.generation += 1;
    }

    /// *Abmelden*: removes the token from the keychain. An error if the keychain cannot be
    /// written.
    pub fn sign_out_of_github(&mut self) -> Result<(), OrchestratorError> {
        self.cancel_github_sign_in();
        self.github.account = None;
        self.ai
            .secret_store()
            .delete(GITHUB_KEYCHAIN_ENTRY)
            .map_err(|error| keychain_error(&error.message))
    }
}

/// The account the token in the keychain belongs to; `None` without a token or without a
/// host. Asks GitHub the first time after a start and keeps the answer, until GitHub refuses
/// the token in a call ([`forgetting_an_expired_account`]). An error if the token expired or
/// GitHub cannot be reached.
pub fn github_account(
    orchestrator: &Mutex<Orchestrator>,
) -> Result<Option<GithubAccount>, OrchestratorError> {
    let (host, store, known, generation) = {
        let orchestrator = lock(orchestrator);
        (
            orchestrator.github.host.clone(),
            orchestrator.ai.secret_store(),
            orchestrator.github.account.clone(),
            orchestrator.github.generation,
        )
    };
    let Some(host) = host else {
        return Ok(None);
    };
    if known.is_some() {
        return Ok(known);
    }
    let Some(token) = read_token(store.as_ref())? else {
        return Ok(None);
    };
    let account = github_account_of(host.account(&token).map_err(host_error)?);
    let mut orchestrator = lock(orchestrator);
    if orchestrator.github.generation == generation {
        orchestrator.github.account = Some(account.clone());
    }
    Ok(Some(account))
}

/// *Anmelden*: asks GitHub for a code the user types in on GitHub's page; the sign-in then
/// waits for the confirmation ([`github_sign_in_status`]). A sign-in that ran before is
/// forgotten. An error without a host or if GitHub cannot be reached.
pub fn start_github_sign_in(
    orchestrator: &Mutex<Orchestrator>,
) -> Result<GithubSignIn, OrchestratorError> {
    let host = lock(orchestrator)
        .github
        .host
        .clone()
        .ok_or_else(not_set_up)?;
    let code = host.start_sign_in().map_err(host_error)?;
    let mut orchestrator = lock(orchestrator);
    orchestrator.cancel_github_sign_in();
    orchestrator.github.sign_in = Some(PendingSignIn {
        generation: orchestrator.github.generation,
        device_code: code.device_code,
        interval: code.interval,
    });
    Ok(GithubSignIn {
        user_code: code.user_code,
        verification_uri: code.verification_uri,
        expires_in: code.expires_in,
        interval: code.interval,
    })
}

/// Asks GitHub once whether the user has confirmed the sign-in that runs. Once confirmed,
/// the token goes into the keychain and the account is known; refused, expired or cancelled
/// meanwhile, the sign-in is over without a token. `slow_down` lengthens the interval.
pub fn github_sign_in_status(orchestrator: &Mutex<Orchestrator>) -> GithubSignInStatus {
    let (host, store, pending) = {
        let orchestrator = lock(orchestrator);
        (
            orchestrator.github.host.clone(),
            orchestrator.ai.secret_store(),
            orchestrator.github.sign_in.clone(),
        )
    };
    let (Some(host), Some(pending)) = (host, pending) else {
        return failed(NO_SIGN_IN);
    };
    let poll = host.poll_sign_in(&pending.device_code);
    let mut guard = lock(orchestrator);
    let Some(current) = guard
        .github
        .sign_in
        .as_mut()
        .filter(|current| current.generation == pending.generation)
    else {
        return failed(SIGN_IN_CANCELLED);
    };
    let token = match poll {
        Ok(SignInPoll::Pending) => {
            return GithubSignInStatus::Waiting {
                interval: current.interval,
            };
        }
        Ok(SignInPoll::SlowDown { interval }) => {
            current.interval = interval.unwrap_or(current.interval + SLOW_DOWN);
            return GithubSignInStatus::Waiting {
                interval: current.interval,
            };
        }
        Ok(SignInPoll::Confirmed(token)) => token,
        Ok(SignInPoll::Denied) => {
            guard.github.sign_in = None;
            return failed(SIGN_IN_DENIED);
        }
        Ok(SignInPoll::Expired) => {
            guard.github.sign_in = None;
            return failed(SIGN_IN_EXPIRED);
        }
        Err(error) => {
            guard.github.sign_in = None;
            return failed(&error.to_string());
        }
    };
    drop(guard);
    let account = host.account(&token);
    let mut orchestrator = lock(orchestrator);
    if orchestrator.github.generation != pending.generation {
        return failed(SIGN_IN_CANCELLED);
    }
    orchestrator.github.sign_in = None;
    let account = match account {
        Ok(account) => github_account_of(account),
        Err(error) => return failed(&error.to_string()),
    };
    if let Err(error) = store.write(GITHUB_KEYCHAIN_ENTRY, &ApiKey::new(token.expose())) {
        return failed(&keychain_error(&error.message).to_string());
    }
    orchestrator.github.account = Some(account.clone());
    GithubSignInStatus::SignedIn { account }
}

/// A repository of the account at GitHub (#410), as „Mit GitHub verbinden“ and „Von GitHub
/// öffnen“ list it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct GithubRepository {
    /// Its name with the owner, e.g. `octocat/musterhaus`.
    pub name: String,
    /// The address to connect the project with or to clone, e.g.
    /// `https://github.com/octocat/musterhaus.git`.
    pub address: String,
    /// Its page on GitHub.
    pub page: String,
    /// Whether only the account and those it invites see it.
    pub private: bool,
}

/// The repositories of the account (#410), its own and those it works in. An error while
/// signed out, if the token expired or GitHub cannot be reached.
pub fn github_repositories(
    orchestrator: &Mutex<Orchestrator>,
) -> Result<Vec<GithubRepository>, OrchestratorError> {
    forgetting_an_expired_account(orchestrator, || {
        let (host, token) = signed_in(orchestrator)?;
        Ok(host
            .repositories(&token)
            .map_err(host_error)?
            .into_iter()
            .map(github_repository_of)
            .collect())
    })
}

/// „Mit GitHub verbinden“ with a new repository (#410): creates the empty repository `name`
/// under the account, private if `private`, and connects the open project with it like
/// [`connect_remote`], which pushes the current branch. An error, and nothing created,
/// without an open project or while signed out; and if the account has a repository of that
/// name already. Answers with the Model Branches after it.
pub fn connect_new_github_repository(
    orchestrator: &Mutex<Orchestrator>,
    name: &str,
    private: bool,
) -> Result<Vec<ModelBranch>, OrchestratorError> {
    lock(orchestrator).current_project()?;
    let repository = forgetting_an_expired_account(orchestrator, || {
        let (host, token) = signed_in(orchestrator)?;
        host.create_repository(&token, name.trim(), private)
            .map_err(host_error)
    })?;
    connect_remote(orchestrator, &repository.address)
}

/// The host and the token of the account, for a call to the host; an error without either.
fn signed_in(
    orchestrator: &Mutex<Orchestrator>,
) -> Result<(Arc<dyn RemoteHost>, AccessToken), OrchestratorError> {
    let (host, store) = lock(orchestrator).remote_host_and_store();
    let host = host.ok_or_else(not_set_up)?;
    let token = read_token(store.as_ref())?.ok_or_else(|| github_error(NOT_SIGNED_IN))?;
    Ok((host, token))
}

fn github_repository_of(repository: HostRepository) -> GithubRepository {
    GithubRepository {
        name: repository.name,
        address: repository.address,
        page: repository.page,
        private: repository.private,
    }
}

/// What Push and Fetch hand to the Remote at `address`: the token of the account as the
/// password if the address lies at the host, else nothing, so the token goes nowhere else.
pub(crate) fn remote_access(
    host: Option<&Arc<dyn RemoteHost>>,
    store: &dyn SecretStore,
    address: &str,
) -> Result<Option<RemoteAccess>, OrchestratorError> {
    let Some(user) = host.and_then(|host| host.git_user(address)) else {
        return Ok(None);
    };
    Ok(read_token(store)?.map(|token| RemoteAccess {
        user,
        password: token.expose().to_string(),
    }))
}

impl Orchestrator {
    /// The host and the keychain, for a call to a Remote.
    pub(crate) fn remote_host_and_store(
        &self,
    ) -> (Option<Arc<dyn RemoteHost>>, Arc<dyn SecretStore>) {
        (self.github.host.clone(), self.ai.secret_store())
    }
}

/// The token in the keychain, if there is one.
pub(crate) fn read_token(
    store: &dyn SecretStore,
) -> Result<Option<AccessToken>, OrchestratorError> {
    Ok(store
        .read(GITHUB_KEYCHAIN_ENTRY)
        .map_err(|error| keychain_error(&error.message))?
        .map(|key| AccessToken::new(key.expose())))
}

fn github_account_of(account: HostAccount) -> GithubAccount {
    GithubAccount {
        login: account.login,
        name: account.name,
    }
}

fn failed(message: &str) -> GithubSignInStatus {
    GithubSignInStatus::Failed {
        message: message.to_string(),
    }
}

/// Without a host, as in a build without the Client-ID of Formwerk's OAuth App.
fn not_set_up() -> OrchestratorError {
    github_error(NOT_SET_UP)
}

fn keychain_error(message: &str) -> OrchestratorError {
    github_error(format!(
        "Der Schlüsselbund des Betriebssystems ist nicht erreichbar: {message}"
    ))
}

/// Runs `call` to GitHub or to a Remote on it; if GitHub refused the token (HTTP 401,
/// [`OrchestratorError::GithubAccessExpired`]), the account read last is forgotten, so that
/// [`github_account`] asks GitHub again and *Konten* offers the sign-in.
pub(crate) fn forgetting_an_expired_account<T>(
    orchestrator: &Mutex<Orchestrator>,
    call: impl FnOnce() -> Result<T, OrchestratorError>,
) -> Result<T, OrchestratorError> {
    let result = call();
    if let Err(OrchestratorError::GithubAccessExpired { .. }) = &result {
        lock(orchestrator).github.account = None;
    }
    result
}

/// A refusal of the host: a refused token as [`OrchestratorError::GithubAccessExpired`], any
/// other with the host's message.
pub(crate) fn host_error(error: HostError) -> OrchestratorError {
    match error {
        HostError::Unauthorized => OrchestratorError::GithubAccessExpired {
            message: error.to_string(),
        },
        error => github_error(error.to_string()),
    }
}

pub(crate) fn github_error(message: impl Into<String>) -> OrchestratorError {
    OrchestratorError::Github {
        message: message.into(),
    }
}

/// The orchestrator's lock for the free functions that talk to GitHub or a Remote.
pub(crate) fn lock(orchestrator: &Mutex<Orchestrator>) -> MutexGuard<'_, Orchestrator> {
    orchestrator.lock().unwrap_or_else(PoisonError::into_inner)
}
