//! The fake host for tests: it answers from what it is given and asks no network.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::{AccessToken, DeviceCode, HostAccount, HostError, RemoteHost, SignInPoll};

/// A [`RemoteHost`] without network. The sign-in hands out the code `WDJB-MJHT` with an
/// interval of 5 seconds and answers the polls in the order given, then
/// [`SignInPoll::Pending`]; an account is known by its token, any other token is
/// [`HostError::Unauthorized`]. Git signs in as `x-access-token` at the addresses it serves.
pub struct FakeRemoteHost {
    state: Mutex<FakeState>,
}

/// Called during each poll, outside every lock of the fake: e.g. a test that cancels the
/// sign-in while the host is asked.
type PollHook = Box<dyn Fn() + Send + Sync>;

struct FakeState {
    device_code: DeviceCode,
    polls: VecDeque<SignInPoll>,
    accounts: Vec<(String, HostAccount)>,
    address_prefix: Option<String>,
    failure: Option<HostError>,
    on_poll: Option<Arc<PollHook>>,
    polled: usize,
}

impl FakeRemoteHost {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(FakeState {
                device_code: DeviceCode {
                    device_code: "fake-device-code".to_string(),
                    user_code: "WDJB-MJHT".to_string(),
                    verification_uri: "https://github.com/login/device".to_string(),
                    expires_in: 900,
                    interval: 5,
                },
                polls: VecDeque::new(),
                accounts: Vec::new(),
                address_prefix: None,
                failure: None,
                on_poll: None,
                polled: 0,
            }),
        }
    }

    /// The host answers the next polls with `polls`, in this order.
    pub fn answering_polls(self, polls: impl IntoIterator<Item = SignInPoll>) -> Self {
        self.state().polls.extend(polls);
        self
    }

    /// The token `token` belongs to `account`.
    pub fn with_account(self, token: &str, account: HostAccount) -> Self {
        self.state().accounts.push((token.to_string(), account));
        self
    }

    /// The host serves the repository addresses that start with `prefix`, e.g. the address
    /// of a local test server.
    pub fn serving(self, prefix: &str) -> Self {
        self.state().address_prefix = Some(prefix.to_string());
        self
    }

    /// Every call that would ask the host fails with `failure`, e.g. without network.
    pub fn failing(self, failure: HostError) -> Self {
        self.state().failure = Some(failure);
        self
    }

    /// `hook` runs during every poll, before the answer.
    pub fn on_poll(self, hook: impl Fn() + Send + Sync + 'static) -> Self {
        self.state().on_poll = Some(Arc::new(Box::new(hook)));
        self
    }

    /// How often the sign-in was polled so far.
    pub fn polled(&self) -> usize {
        self.state().polled
    }

    fn state(&self) -> MutexGuard<'_, FakeState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn failure(&self) -> Result<(), HostError> {
        self.state().failure.clone().map_or(Ok(()), Err)
    }
}

impl Default for FakeRemoteHost {
    fn default() -> Self {
        Self::new()
    }
}

impl RemoteHost for FakeRemoteHost {
    fn start_sign_in(&self) -> Result<DeviceCode, HostError> {
        self.failure()?;
        Ok(self.state().device_code.clone())
    }

    fn poll_sign_in(&self, device_code: &str) -> Result<SignInPoll, HostError> {
        let hook = {
            let mut state = self.state();
            state.polled += 1;
            state.on_poll.clone()
        };
        if let Some(hook) = hook {
            hook();
        }
        self.failure()?;
        let mut state = self.state();
        if device_code != state.device_code.device_code {
            return Err(HostError::Rejected {
                message: "unbekannter Gerätecode".to_string(),
            });
        }
        Ok(state.polls.pop_front().unwrap_or(SignInPoll::Pending))
    }

    fn account(&self, token: &AccessToken) -> Result<HostAccount, HostError> {
        self.failure()?;
        self.state()
            .accounts
            .iter()
            .find(|(known, _)| known == token.expose())
            .map(|(_, account)| account.clone())
            .ok_or(HostError::Unauthorized)
    }

    fn git_user(&self, address: &str) -> Option<String> {
        self.state()
            .address_prefix
            .as_ref()
            .filter(|prefix| address.starts_with(prefix.as_str()))
            .map(|_| "x-access-token".to_string())
    }
}
