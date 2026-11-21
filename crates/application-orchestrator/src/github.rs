//! The GitHub account (#409): signing in with GitHub's Device Flow, the account as *Konten*
//! shows it, signing out, and the access Push and Fetch take to an address on GitHub.
//!
//! The host ([`RemoteHost`], GitHub in the app, a fake in tests) talks over the network, so
//! the calls to it run as free functions over the orchestrator's mutex, like an AI order
//! (ADR 0008): they lock it only to take the host and the sign-in that runs and to keep the
//! result. The token lies in the [`SecretStore`] beside the API keys of the AI, under its own
//! entry „github“ (in the app the keychain of the operating system), never in the project;
//! it goes to the host and, as the password of Git, to its repositories, nowhere else.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use ai_provider::{ApiKey, SecretStore};
use remote_host::{AccessToken, HostAccount, RemoteHost, SignInPoll};
use serde::Serialize;
use version_control::RemoteAccess;

use crate::{Orchestrator, OrchestratorError};

/// The entry of the token in the [`SecretStore`].
const KEYCHAIN_ENTRY: &str = "github";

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
            .delete(KEYCHAIN_ENTRY)
            .map_err(|error| keychain_error(&error.message))
    }
}

/// The account the token in the keychain belongs to; `None` without a token or without a
/// host. Asks GitHub the first time after a start and keeps the answer. An error if the
/// token expired or GitHub cannot be reached.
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
    let account = github_account_of(
        host.account(&token)
            .map_err(|error| github_error(error.to_string()))?,
    );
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
    let host = lock(orchestrator).github.host.clone().ok_or_else(|| {
        github_error(
            "Die Anmeldung bei GitHub ist in dieser Version von Formwerk nicht eingerichtet."
                .to_string(),
        )
    })?;
    let code = host
        .start_sign_in()
        .map_err(|error| github_error(error.to_string()))?;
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
        return failed("Es läuft keine Anmeldung bei GitHub.");
    };
    let poll = host.poll_sign_in(&pending.device_code);
    let mut guard = lock(orchestrator);
    let Some(current) = guard
        .github
        .sign_in
        .as_mut()
        .filter(|current| current.generation == pending.generation)
    else {
        return failed("Die Anmeldung wurde abgebrochen.");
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
            return failed("Die Anmeldung wurde auf GitHub abgelehnt.");
        }
        Ok(SignInPoll::Expired) => {
            guard.github.sign_in = None;
            return failed("Der Code ist abgelaufen. Melde dich neu an.");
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
        return failed("Die Anmeldung wurde abgebrochen.");
    }
    orchestrator.github.sign_in = None;
    let account = match account {
        Ok(account) => github_account_of(account),
        Err(error) => return failed(&error.to_string()),
    };
    if let Err(error) = store.write(KEYCHAIN_ENTRY, &ApiKey::new(token.expose())) {
        return failed(&keychain_error(&error.message).to_string());
    }
    orchestrator.github.account = Some(account.clone());
    GithubSignInStatus::SignedIn { account }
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
fn read_token(store: &dyn SecretStore) -> Result<Option<AccessToken>, OrchestratorError> {
    Ok(store
        .read(KEYCHAIN_ENTRY)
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

fn github_error(message: String) -> OrchestratorError {
    OrchestratorError::Github { message }
}

fn keychain_error(message: &str) -> OrchestratorError {
    github_error(format!(
        "Der Schlüsselbund des Betriebssystems ist nicht erreichbar: {message}"
    ))
}

fn lock(orchestrator: &Mutex<Orchestrator>) -> MutexGuard<'_, Orchestrator> {
    orchestrator.lock().unwrap_or_else(PoisonError::into_inner)
}
