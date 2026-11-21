//! The fake host for tests: it answers from what it is given and asks no network.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::{
    AccessToken, BrowserSignIn, HostAccount, HostComment, HostError, HostIssue, HostRepository,
    RemoteHost, RepositoryPage, SignInPoll,
};

/// When the fake opens every new issue.
pub const CREATED_AT: &str = "2026-11-21T09:00:00Z";

/// The page of the host the fake's sign-in opens in the browser.
pub const SIGN_IN_PAGE: &str =
    "https://github.com/login/oauth/authorize?client_id=formwerk-fake&state=fake";

/// A [`RemoteHost`] without network and without a browser. Each sign-in gets the next number,
/// the page [`SIGN_IN_PAGE`] and an interval of 1 second; the polls of the sign-in that runs
/// are answered in the order given, then [`SignInPoll::Pending`], those of another one with
/// [`SignInPoll::Expired`]; a cancelled sign-in is over. An account is known by its token, any other token is
/// [`HostError::Unauthorized`]. Git signs in as `x-access-token` at the addresses it serves.
/// The repositories are those given and those created, for every account; a new one lies at
/// `https://github.com/<login>/<name>.git` unless a test gives another place.
/// A repository has the issues and comments it is given; one without is
/// [`HostError::NotFound`]. A new issue (#412) gets the next number of its repository, the
/// login of the account of the token as its author and the time [`CREATED_AT`].
pub struct FakeRemoteHost {
    state: Mutex<FakeState>,
}

/// Called during each poll, outside every lock of the fake: e.g. a test that cancels the
/// sign-in while the host is asked.
type PollHook = Box<dyn Fn() + Send + Sync>;

struct FakeState {
    /// The number of the sign-in that runs; `None` without one.
    sign_in: Option<u64>,
    sign_ins: u64,
    cancelled: Vec<u64>,
    polls: VecDeque<SignInPoll>,
    accounts: Vec<(String, HostAccount)>,
    address_prefix: Option<String>,
    /// The issues by the address of their repository, and the comments by address and number.
    issues: Vec<(String, Vec<HostIssue>)>,
    comments: Vec<(String, u32, Vec<HostComment>)>,
    failure: Option<HostError>,
    on_poll: Option<Arc<PollHook>>,
    polled: usize,
    repositories: Vec<HostRepository>,
    repository_place: Option<String>,
}

impl FakeRemoteHost {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(FakeState {
                sign_in: None,
                sign_ins: 0,
                cancelled: Vec::new(),
                polls: VecDeque::new(),
                accounts: Vec::new(),
                address_prefix: None,
                issues: Vec::new(),
                comments: Vec::new(),
                failure: None,
                on_poll: None,
                polled: 0,
                repositories: Vec::new(),
                repository_place: None,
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

    /// The repository at `address` has `issues` (#411).
    pub fn with_issues(self, address: &str, issues: impl IntoIterator<Item = HostIssue>) -> Self {
        self.state()
            .issues
            .push((address.to_string(), issues.into_iter().collect()));
        self
    }

    /// The issue `number` of the repository at `address` has `comments`.
    pub fn with_comments(
        self,
        address: &str,
        number: u32,
        comments: impl IntoIterator<Item = HostComment>,
    ) -> Self {
        self.state()
            .comments
            .push((address.to_string(), number, comments.into_iter().collect()));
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

    /// The account has `repository` (#410).
    pub fn with_repository(self, repository: HostRepository) -> Self {
        self.state().repositories.push(repository);
        self
    }

    /// A repository created from now on lies at `<place><name>.git`, e.g. in a folder of
    /// bare repositories a test made (#410).
    pub fn creating_repositories_at(self, place: &str) -> Self {
        self.state().repository_place = Some(place.to_string());
        self
    }

    /// How often the sign-in was polled so far.
    pub fn polled(&self) -> usize {
        self.state().polled
    }

    /// The numbers of the sign-ins cancelled so far, in order.
    pub fn cancelled(&self) -> Vec<u64> {
        self.state().cancelled.clone()
    }

    fn state(&self) -> MutexGuard<'_, FakeState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn failure(&self) -> Result<(), HostError> {
        self.state().failure.clone().map_or(Ok(()), Err)
    }

    /// The failure of a call with `token`: the given one, or an unknown token.
    fn failure_with(&self, token: &AccessToken) -> Result<(), HostError> {
        self.account(token).map(drop)
    }
}

impl Default for FakeRemoteHost {
    fn default() -> Self {
        Self::new()
    }
}

impl RemoteHost for FakeRemoteHost {
    fn start_sign_in(&self) -> Result<BrowserSignIn, HostError> {
        self.failure()?;
        let mut state = self.state();
        state.sign_ins += 1;
        state.sign_in = Some(state.sign_ins);
        Ok(BrowserSignIn {
            id: state.sign_ins,
            url: SIGN_IN_PAGE.to_string(),
            interval: 1,
        })
    }

    fn poll_sign_in(&self, id: u64) -> Result<SignInPoll, HostError> {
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
        if state.sign_in != Some(id) {
            return Ok(SignInPoll::Expired);
        }
        let poll = state.polls.pop_front().unwrap_or(SignInPoll::Pending);
        if poll != SignInPoll::Pending {
            state.sign_in = None;
        }
        Ok(poll)
    }

    fn cancel_sign_in(&self, id: u64) {
        let mut state = self.state();
        state.cancelled.push(id);
        if state.sign_in == Some(id) {
            state.sign_in = None;
        }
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

    fn repositories(&self, token: &AccessToken) -> Result<Vec<HostRepository>, HostError> {
        self.account(token)?;
        Ok(self.state().repositories.clone())
    }

    fn create_repository(
        &self,
        token: &AccessToken,
        name: &str,
        private: bool,
    ) -> Result<HostRepository, HostError> {
        let login = self.account(token)?.login;
        let mut state = self.state();
        let full_name = format!("{login}/{name}");
        if state
            .repositories
            .iter()
            .any(|known| known.name == full_name)
        {
            return Err(HostError::NameTaken {
                name: name.to_string(),
            });
        }
        let place = state
            .repository_place
            .clone()
            .unwrap_or_else(|| format!("https://github.com/{login}/"));
        let repository = HostRepository {
            name: full_name.clone(),
            address: format!("{place}{name}.git"),
            page: format!("https://github.com/{full_name}"),
            private,
        };
        state.repositories.push(repository.clone());
        Ok(repository)
    }

    fn repository_page(&self, address: &str) -> Option<RepositoryPage> {
        self.state()
            .repositories
            .iter()
            .find(|repository| repository.address == address)
            .map(|repository| RepositoryPage {
                name: repository.name.clone(),
                url: repository.page.clone(),
            })
    }

    fn issues(&self, token: &AccessToken, address: &str) -> Result<Vec<HostIssue>, HostError> {
        self.failure_with(token)?;
        self.state()
            .issues
            .iter()
            .find(|(known, _)| known == address)
            .map(|(_, issues)| issues.clone())
            .ok_or(HostError::NotFound)
    }

    fn issue_comments(
        &self,
        token: &AccessToken,
        address: &str,
        number: u32,
    ) -> Result<Vec<HostComment>, HostError> {
        self.failure_with(token)?;
        let state = self.state();
        if !state.issues.iter().any(|(known, _)| known == address) {
            return Err(HostError::NotFound);
        }
        Ok(state
            .comments
            .iter()
            .find(|(known, other, _)| known == address && *other == number)
            .map(|(_, _, comments)| comments.clone())
            .unwrap_or_default())
    }

    fn create_issue(
        &self,
        token: &AccessToken,
        address: &str,
        title: &str,
        body: &str,
    ) -> Result<HostIssue, HostError> {
        let account = self.account(token)?;
        if title.trim().is_empty() {
            return Err(HostError::Rejected {
                message: "Validation Failed".to_string(),
            });
        }
        let mut state = self.state();
        let (_, issues) = state
            .issues
            .iter_mut()
            .find(|(known, _)| known == address)
            .ok_or(HostError::NotFound)?;
        let number = issues.iter().map(|issue| issue.number).max().unwrap_or(0) + 1;
        let issue = HostIssue {
            number,
            title: title.to_string(),
            body: body.to_string(),
            open: true,
            author: account.login,
            labels: Vec::new(),
            url: format!("{}/issues/{number}", address.trim_end_matches(".git")),
            created_at: CREATED_AT.to_string(),
        };
        issues.insert(0, issue.clone());
        Ok(issue)
    }
}
