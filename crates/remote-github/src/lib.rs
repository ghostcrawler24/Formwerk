//! The GitHub adapter (#409, ADR 0008): [`GithubHost`] translates the requests of
//! [`RemoteHost`] to the GitHub API and its answers back, around a [`Transport`]. It holds
//! no logic of its own beyond the translation; how long to wait between polls and where the
//! token is kept, the orchestrator decides.
//!
//! The sign-in is GitHub's OAuth Device Flow: no local server and no client secret, only the
//! public Client-ID of Formwerk's OAuth App ([`BUILD_CLIENT_ID`]).

use std::sync::Arc;

use http_transport::{HttpRequest, HttpResponse, HttpTransport, Method, Transport, TransportError};
use remote_host::{AccessToken, DeviceCode, HostAccount, HostError, RemoteHost, SignInPoll};
use serde_json::{Value, json};

/// The Client-ID of Formwerk's OAuth App on GitHub, set when the app is built
/// (`FORMWERK_GITHUB_CLIENT_ID`); `None` in a build without it, which signs in nowhere.
pub const BUILD_CLIENT_ID: Option<&str> = option_env!("FORMWERK_GITHUB_CLIENT_ID");

/// Where GitHub's pages, the Device Flow and the repositories over HTTPS lie.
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

/// The host GitHub, over its API.
pub struct GithubHost {
    client_id: String,
    transport: Arc<dyn Transport>,
}

impl GithubHost {
    /// GitHub for the OAuth App `client_id` over HTTPS; an error if the HTTP client cannot
    /// start, e.g. without TLS.
    pub fn new(client_id: &str) -> Result<Self, TransportError> {
        Ok(Self::with_transport(
            client_id,
            Arc::new(HttpTransport::new()?),
        ))
    }

    /// GitHub for the OAuth App `client_id` over `transport`, e.g. a fake in tests.
    pub fn with_transport(client_id: &str, transport: Arc<dyn Transport>) -> Self {
        Self {
            client_id: client_id.to_string(),
            transport,
        }
    }

    /// Posts `body` to a page of the Device Flow and gives back its JSON. GitHub answers
    /// errors of the flow with status 200 and a field `error`.
    fn post_device_flow(&self, path: &str, body: &Value) -> Result<Value, HostError> {
        let url = format!("{GITHUB}{path}");
        let response = self.send(&HttpRequest {
            method: Method::Post,
            url: &url,
            headers: &[("accept", "application/json"), ("user-agent", "Formwerk")],
            body: Some(body),
        })?;
        json_of(&response)
    }

    /// Gets `path` from the REST API with `token`.
    fn get_api(&self, path: &str, token: &AccessToken) -> Result<Value, HostError> {
        let url = format!("{API}{path}");
        let authorization = format!("Bearer {}", token.expose());
        let response = self.send(&HttpRequest {
            method: Method::Get,
            url: &url,
            headers: &[
                ("accept", "application/vnd.github+json"),
                ("authorization", &authorization),
                ("x-github-api-version", API_VERSION),
                ("user-agent", "Formwerk"),
            ],
            body: None,
        })?;
        json_of(&response)
    }

    /// Sends `request`; an answer with an error status is the kind of failure.
    fn send(&self, request: &HttpRequest) -> Result<HttpResponse, HostError> {
        let response = self
            .transport
            .send(request)
            .map_err(|error| HostError::Unreachable {
                message: error.message,
            })?;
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
}

impl RemoteHost for GithubHost {
    fn start_sign_in(&self) -> Result<DeviceCode, HostError> {
        let answer = self.post_device_flow(
            "/login/device/code",
            &json!({ "client_id": self.client_id, "scope": SCOPES }),
        )?;
        if let Some(error) = flow_error(&answer) {
            return Err(error);
        }
        Ok(DeviceCode {
            device_code: text(&answer, "device_code")?,
            user_code: text(&answer, "user_code")?,
            verification_uri: text(&answer, "verification_uri")?,
            expires_in: seconds(&answer, "expires_in")?,
            interval: seconds(&answer, "interval")?,
        })
    }

    fn poll_sign_in(&self, device_code: &str) -> Result<SignInPoll, HostError> {
        let answer = self.post_device_flow(
            "/login/oauth/access_token",
            &json!({
                "client_id": self.client_id,
                "device_code": device_code,
                "grant_type": "urn:ietf:params:oauth:grant-type:device_code",
            }),
        )?;
        match answer.get("error").and_then(Value::as_str) {
            None => Ok(SignInPoll::Confirmed(AccessToken::new(text(
                &answer,
                "access_token",
            )?))),
            Some("authorization_pending") => Ok(SignInPoll::Pending),
            Some("slow_down") => Ok(SignInPoll::SlowDown {
                interval: seconds(&answer, "interval").ok(),
            }),
            Some("access_denied") => Ok(SignInPoll::Denied),
            Some("expired_token") => Ok(SignInPoll::Expired),
            Some(_) => Err(flow_error(&answer).expect("the answer has an error")),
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
}

/// The JSON of an answer.
fn json_of(response: &HttpResponse) -> Result<Value, HostError> {
    serde_json::from_str(&response.body).map_err(|error| HostError::Answer {
        message: error.to_string(),
    })
}

/// The error of the Device Flow in `answer`, with GitHub's description; `None` without one.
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

/// The field `name` of `answer` in seconds.
fn seconds(answer: &Value, name: &str) -> Result<u32, HostError> {
    answer
        .get(name)
        .and_then(Value::as_u64)
        .and_then(|value| u32::try_from(value).ok())
        .ok_or_else(|| missing(name))
}

fn missing(name: &str) -> HostError {
    HostError::Answer {
        message: format!("das Feld „{name}“ fehlt"),
    }
}
