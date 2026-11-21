//! The GitHub adapter (#409, ADR 0008): [`GithubHost`] translates the requests of
//! [`RemoteHost`] to the GitHub API and its answers back, around a [`Transport`]. It holds
//! no logic of its own beyond the translation and the way back of the sign-in; how often to
//! ask for it and where the token is kept, the orchestrator decides.
//!
//! The repositories of the account (#410) come in pages, the next one named in the header
//! `Link` of the answer; a new one is created empty under the account. The issues of a
//! repository and their comments (#411) come in pages in the same way.
//!
//! The sign-in (#419) is GitHub's OAuth flow with an authorization code for native apps
//! (RFC 8252): the browser opens GitHub's page with the Client-ID of Formwerk's OAuth App
//! ([`BUILD_CLIENT_ID`]), a `state` and the challenge of PKCE `S256` (RFC 7636); GitHub sends
//! it back to a receiver on `127.0.0.1` at a free port (`sign_in.rs`), which exchanges the
//! code with the Client Secret ([`BUILD_CLIENT_SECRET`]) and the verifier for the token.
//! On a desktop the secret cannot be kept secret; PKCE and `state` secure the flow.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;

use http_transport::{HttpRequest, HttpResponse, HttpTransport, Method, Transport, TransportError};
use remote_host::{
    AccessToken, BrowserSignIn, HostAccount, HostComment, HostError, HostIssue, HostRepository,
    RemoteHost, RepositoryPage, SignInPoll,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use sign_in::{CALLBACK, Exchange, Receiver};

mod sign_in;

/// The Client-ID of Formwerk's OAuth App on GitHub, set when the app is built
/// (`FORMWERK_GITHUB_CLIENT_ID`); `None` in a build without it, which signs in nowhere.
pub const BUILD_CLIENT_ID: Option<&str> = option_env!("FORMWERK_GITHUB_CLIENT_ID");

/// The Client Secret of Formwerk's OAuth App, set when the app is built
/// (`FORMWERK_GITHUB_CLIENT_SECRET`); GitHub asks for it when the code is exchanged. `None`
/// in a build without it, which signs in nowhere.
pub const BUILD_CLIENT_SECRET: Option<&str> = option_env!("FORMWERK_GITHUB_CLIENT_SECRET");

/// Where GitHub's pages, the sign-in and the repositories over HTTPS lie.
const GITHUB: &str = "https://github.com";

/// Where the REST API of GitHub lies.
const API: &str = "https://api.github.com";

/// What the token may do: push to and read private repositories with their issues (`repo`),
/// and read the name of the account (`read:user`).
const SCOPES: &str = "repo read:user";

/// The version of the REST API the translation follows.
const API_VERSION: &str = "2022-11-28";

/// The user name Git signs in with at GitHub; the token is the password.
const GIT_USER: &str = "x-access-token";

/// The most items GitHub gives on one page of a list.
const PER_PAGE: &str = "per_page=100";

/// How long a sign-in waits for the way back from GitHub's page.
const SIGN_IN_TIME: Duration = Duration::from_secs(10 * 60);

/// Seconds between two polls of a sign-in: the way back is received meanwhile, a poll only
/// looks whether it came.
const POLL_INTERVAL: u32 = 1;

/// The host GitHub, over its API.
pub struct GithubHost {
    client_id: String,
    client_secret: String,
    transport: Arc<dyn Transport>,
    sign_in_time: Duration,
    /// The sign-in that runs, with its number; at most one.
    sign_in: Mutex<Option<(u64, Receiver)>>,
    /// How many sign-ins started, for the number of the next.
    sign_ins: AtomicU64,
}

impl GithubHost {
    /// GitHub for the OAuth App `client_id` with `client_secret` over HTTPS; an error if the
    /// HTTP client cannot start, e.g. without TLS.
    pub fn new(client_id: &str, client_secret: &str) -> Result<Self, TransportError> {
        Ok(Self::with_transport(
            client_id,
            client_secret,
            Arc::new(HttpTransport::new()?),
        ))
    }

    /// GitHub for the OAuth App `client_id` with `client_secret` over `transport`, e.g. a
    /// fake in tests.
    pub fn with_transport(
        client_id: &str,
        client_secret: &str,
        transport: Arc<dyn Transport>,
    ) -> Self {
        Self {
            client_id: client_id.to_string(),
            client_secret: client_secret.to_string(),
            transport,
            sign_in_time: SIGN_IN_TIME,
            sign_in: Mutex::new(None),
            sign_ins: AtomicU64::new(0),
        }
    }

    /// A sign-in expires after `time` instead of 10 minutes, e.g. at once in a test.
    pub fn with_sign_in_time(mut self, time: Duration) -> Self {
        self.sign_in_time = time;
        self
    }

    /// The exchange of the code GitHub sends the browser back with for the token: with the
    /// Client Secret, the way back `redirect` and the verifier of PKCE.
    fn exchange(&self, redirect: String, verifier: String) -> Exchange {
        let transport = Arc::clone(&self.transport);
        let client_id = self.client_id.clone();
        let client_secret = self.client_secret.clone();
        Box::new(move |code: &str| {
            let url = format!("{GITHUB}/login/oauth/access_token");
            let body = json!({
                "client_id": client_id,
                "client_secret": client_secret,
                "code": code,
                "redirect_uri": redirect,
                "code_verifier": verifier,
            });
            let response = transport
                .send(&HttpRequest {
                    method: Method::Post,
                    url: &url,
                    headers: &[("accept", "application/json"), ("user-agent", "Formwerk")],
                    body: Some(&body),
                })
                .map_err(|error| HostError::Unreachable {
                    message: error.message,
                })?;
            // GitHub answers an error of the exchange with status 200 and a field `error`.
            let answer = json_of(&checked(response)?)?;
            if let Some(error) = flow_error(&answer) {
                return Err(error);
            }
            Ok(SignInPoll::Confirmed(AccessToken::new(text(
                &answer,
                "access_token",
            )?)))
        })
    }

    fn running_sign_in(&self) -> MutexGuard<'_, Option<(u64, Receiver)>> {
        self.sign_in.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Gets `path` from the REST API with `token`.
    fn get_api(&self, path: &str, token: &AccessToken) -> Result<Value, HostError> {
        let response =
            checked(self.call_api(Method::Get, &format!("{API}{path}"), token, None)?)?;
        json_of(&response)
    }

    /// Gets the list at `path` from the REST API with `token`, all its pages one after the
    /// other: the next one is named in the header `Link`. `what` names the list in the
    /// message if it is none.
    fn get_pages(
        &self,
        path: &str,
        token: &AccessToken,
        what: &str,
    ) -> Result<Vec<Value>, HostError> {
        let mut items = Vec::new();
        let mut next = Some(format!("{API}{path}"));
        while let Some(url) = next {
            let response = checked(self.call_api(Method::Get, &url, token, None)?)?;
            let Value::Array(page) = json_of(&response)? else {
                return Err(HostError::Answer {
                    message: format!("die Liste {what} fehlt"),
                });
            };
            items.extend(page);
            // The token goes nowhere but to the API.
            next = next_page(&response).filter(|next| next.starts_with(API));
        }
        Ok(items)
    }

    /// Sends a request to `url` of the REST API with `token`; the answer, whatever its status.
    fn call_api(
        &self,
        method: Method,
        url: &str,
        token: &AccessToken,
        body: Option<&Value>,
    ) -> Result<HttpResponse, HostError> {
        let authorization = format!("Bearer {}", token.expose());
        self.transport
            .send(&HttpRequest {
                method,
                url,
                headers: &[
                    ("accept", "application/vnd.github+json"),
                    ("authorization", &authorization),
                    ("x-github-api-version", API_VERSION),
                    ("user-agent", "Formwerk"),
                ],
                body,
            })
            .map_err(|error| HostError::Unreachable {
                message: error.message,
            })
    }
}

impl RemoteHost for GithubHost {
    fn start_sign_in(&self) -> Result<BrowserSignIn, HostError> {
        // The sign-in that ran before is over.
        self.running_sign_in().take();
        let state = random_text()?;
        let verifier = random_text()?;
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        let (receiver, port) =
            Receiver::open(state.clone(), self.sign_in_time).map_err(|error| {
                HostError::Unreachable {
                    message: error.to_string(),
                }
            })?;
        let redirect = format!("http://127.0.0.1:{port}{CALLBACK}");
        receiver.exchange_with(self.exchange(redirect.clone(), verifier));
        let url = format!(
            "{GITHUB}/login/oauth/authorize?client_id={}&redirect_uri={}&scope={}&state={state}\
             &code_challenge={challenge}&code_challenge_method=S256",
            encoded(&self.client_id),
            encoded(&redirect),
            encoded(SCOPES),
        );
        let id = self.sign_ins.fetch_add(1, Ordering::Relaxed) + 1;
        *self.running_sign_in() = Some((id, receiver));
        Ok(BrowserSignIn {
            id,
            url,
            interval: POLL_INTERVAL,
        })
    }

    fn poll_sign_in(&self, id: u64) -> Result<SignInPoll, HostError> {
        let mut running = self.running_sign_in();
        let Some((_, receiver)) = running.as_ref().filter(|(other, _)| *other == id) else {
            return Ok(SignInPoll::Expired);
        };
        let outcome = receiver.poll();
        match outcome {
            None => Ok(SignInPoll::Pending),
            Some(outcome) => {
                running.take();
                outcome
            }
        }
    }

    fn cancel_sign_in(&self, id: u64) {
        let mut running = self.running_sign_in();
        if running.as_ref().is_some_and(|(other, _)| *other == id) {
            running.take();
        }
    }

    fn account(&self, token: &AccessToken) -> Result<HostAccount, HostError> {
        let answer = self.get_api("/user", token)?;
        Ok(HostAccount {
            login: text(&answer, "login")?,
            name: answer
                .get("name")
                .and_then(Value::as_str)
                .map(str::to_string),
        })
    }

    fn git_user(&self, address: &str) -> Option<String> {
        address
            .strip_prefix(GITHUB)
            .is_some_and(|path| path.starts_with('/'))
            .then(|| GIT_USER.to_string())
    }

    // The repositories (#410): GitHub gives them in pages, the next one named in the header
    // `Link`.
    fn repositories(&self, token: &AccessToken) -> Result<Vec<HostRepository>, HostError> {
        self.get_pages(
            &format!("/user/repos?{PER_PAGE}&sort=updated"),
            token,
            "der Repositorys",
        )?
        .iter()
        .map(repository_of)
        .collect()
    }

    fn create_repository(
        &self,
        token: &AccessToken,
        name: &str,
        private: bool,
    ) -> Result<HostRepository, HostError> {
        let response = self.call_api(
            Method::Post,
            &format!("{API}/user/repos"),
            token,
            Some(&json!({ "name": name, "private": private, "auto_init": false })),
        )?;
        if response.status == 422 && names_field(&response, "name") {
            return Err(HostError::NameTaken {
                name: name.to_string(),
            });
        }
        repository_of(&json_of(&checked(response)?)?)
    }

    fn repository_page(&self, address: &str) -> Option<RepositoryPage> {
        let path = address.strip_prefix(GITHUB)?.strip_prefix('/')?;
        let name = path
            .strip_suffix(".git")
            .unwrap_or(path)
            .trim_end_matches('/');
        (name.split('/').count() == 2 && !name.starts_with('/')).then(|| RepositoryPage {
            name: name.to_string(),
            url: format!("{GITHUB}/{name}"),
        })
    }

    fn issues(&self, token: &AccessToken, address: &str) -> Result<Vec<HostIssue>, HostError> {
        let repository = repository_path(address)?;
        self.get_pages(
            &format!("/repos/{repository}/issues?state=all&{PER_PAGE}"),
            token,
            "der Issues",
        )?
        .iter()
        // GitHub lists pull requests among the issues.
        .filter(|item| item.get("pull_request").is_none())
        .map(host_issue)
        .collect()
    }

    fn issue_comments(
        &self,
        token: &AccessToken,
        address: &str,
        number: u32,
    ) -> Result<Vec<HostComment>, HostError> {
        let repository = repository_path(address)?;
        self.get_pages(
            &format!("/repos/{repository}/issues/{number}/comments?{PER_PAGE}"),
            token,
            "der Kommentare",
        )?
        .iter()
        .map(|item| {
            Ok(HostComment {
                author: author(item)?,
                body: optional_text(item, "body"),
                created_at: text(item, "created_at")?,
            })
        })
        .collect()
    }

    fn create_issue(
        &self,
        token: &AccessToken,
        address: &str,
        title: &str,
        body: &str,
    ) -> Result<HostIssue, HostError> {
        let repository = repository_path(address)?;
        let response = checked(self.call_api(
            Method::Post,
            &format!("{API}/repos/{repository}/issues"),
            token,
            Some(&json!({ "title": title, "body": body })),
        )?)?;
        host_issue(&json_of(&response)?)
    }
}

/// The issue of the JSON `item` of the REST API.
fn host_issue(item: &Value) -> Result<HostIssue, HostError> {
    Ok(HostIssue {
        number: number(item)?,
        title: text(item, "title")?,
        body: optional_text(item, "body"),
        open: text(item, "state")? == "open",
        author: author(item)?,
        labels: item
            .get("labels")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|label| label.get("name")?.as_str().map(str::to_string))
            .collect(),
        url: text(item, "html_url")?,
        created_at: text(item, "created_at")?,
    })
}

/// `owner/name` of the repository at `address` on GitHub, e.g. of
/// `https://github.com/octocat/musterhaus.git`; [`HostError::NotFound`] for an address
/// elsewhere.
fn repository_path(address: &str) -> Result<String, HostError> {
    let path = address
        .strip_prefix(GITHUB)
        .and_then(|path| path.strip_prefix('/'))
        .ok_or(HostError::NotFound)?
        .trim_end_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    match path.split('/').collect::<Vec<_>>()[..] {
        [owner, name] if !owner.is_empty() && !name.is_empty() => Ok(format!("{owner}/{name}")),
        _ => Err(HostError::NotFound),
    }
}

/// A repository as the REST API gives it.
fn repository_of(answer: &Value) -> Result<HostRepository, HostError> {
    Ok(HostRepository {
        name: text(answer, "full_name")?,
        address: text(answer, "clone_url")?,
        page: text(answer, "html_url")?,
        private: answer
            .get("private")
            .and_then(Value::as_bool)
            .ok_or_else(|| missing("private"))?,
    })
}

/// The address of the next page in the header `Link` of `response`
/// (`<…>; rel="next", <…>; rel="last"`); `None` on the last page.
fn next_page(response: &HttpResponse) -> Option<String> {
    response.header("link")?.split(',').find_map(|link| {
        let (address, relations) = link.split_once(';')?;
        relations
            .split(';')
            .any(|relation| relation.trim() == r#"rel="next""#)
            .then(|| {
                address
                    .trim()
                    .trim_start_matches('<')
                    .trim_end_matches('>')
                    .to_string()
            })
    })
}

/// Whether an error answer of the REST API names the field `field` among its errors.
fn names_field(response: &HttpResponse, field: &str) -> bool {
    serde_json::from_str::<Value>(&response.body)
        .ok()
        .and_then(|answer| answer.get("errors")?.as_array().cloned())
        .is_some_and(|errors| {
            errors
                .iter()
                .any(|error| error.get("field").and_then(Value::as_str) == Some(field))
        })
}

/// `response` if its status is a success; else the kind of failure.
fn checked(response: HttpResponse) -> Result<HttpResponse, HostError> {
    match response.status {
        200..=299 => Ok(response),
        401 => Err(HostError::Unauthorized),
        403 => Err(HostError::Forbidden {
            message: message_of(&response),
        }),
        404 => Err(HostError::NotFound),
        422 => Err(HostError::Rejected {
            message: message_of(&response),
        }),
        status => Err(HostError::Server { status }),
    }
}

/// The JSON of an answer.
fn json_of(response: &HttpResponse) -> Result<Value, HostError> {
    serde_json::from_str(&response.body).map_err(|error| HostError::Answer {
        message: error.to_string(),
    })
}

/// The error of the sign-in in `answer`, with GitHub's description; `None` without one.
fn flow_error(answer: &Value) -> Option<HostError> {
    let error = answer.get("error")?.as_str()?;
    let message = answer
        .get("error_description")
        .and_then(Value::as_str)
        .unwrap_or(error);
    Some(HostError::Rejected {
        message: message.to_string(),
    })
}

/// The field `message` of an error answer of the REST API, or its status without one.
fn message_of(response: &HttpResponse) -> String {
    serde_json::from_str::<Value>(&response.body)
        .ok()
        .and_then(|answer| answer.get("message")?.as_str().map(str::to_string))
        .unwrap_or_else(|| format!("HTTP {}", response.status))
}

/// The text field `name` of `answer`.
fn text(answer: &Value, name: &str) -> Result<String, HostError> {
    answer
        .get(name)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| missing(name))
}

/// The text field `name` of `answer`; empty if it is missing or `null`.
fn optional_text(answer: &Value, name: &str) -> String {
    answer
        .get(name)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

/// The login of the author of an issue or a comment `answer`.
fn author(answer: &Value) -> Result<String, HostError> {
    text(answer.get("user").ok_or_else(|| missing("user"))?, "login")
}

/// The number of the issue `answer`.
fn number(answer: &Value) -> Result<u32, HostError> {
    answer
        .get("number")
        .and_then(Value::as_u64)
        .and_then(|value| u32::try_from(value).ok())
        .ok_or_else(|| missing("number"))
}

/// 32 random bytes in Base64 for addresses, for `state` and the verifier of PKCE (43
/// characters, as RFC 7636 asks).
fn random_text() -> Result<String, HostError> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(|error| HostError::Unreachable {
        message: error.to_string(),
    })?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

/// `text` for the query of an address: everything but letters, digits and `-._~` as `%XX`.
fn encoded(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                char::from(byte).to_string()
            }
            byte => format!("%{byte:02X}"),
        })
        .collect()
}

fn missing(name: &str) -> HostError {
    HostError::Answer {
        message: format!("das Feld „{name}“ fehlt"),
    }
}
