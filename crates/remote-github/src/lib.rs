//! The GitHub adapter (#409, ADR 0008): [`GithubHost`] translates the requests of
//! [`RemoteHost`] to the GitHub API and its answers back, around a [`Transport`]. It holds
//! no logic of its own beyond the translation; how long to wait between polls and where the
//! token is kept, the orchestrator decides.
//!
//! The repositories of the account (#410) come in pages, the next one named in the header
//! `Link` of the answer; a new one is created empty under the account. The issues of a
//! repository and their comments (#411) come in pages in the same way.
//!
//! The sign-in is GitHub's OAuth Device Flow: no local server and no client secret, only the
//! public Client-ID of Formwerk's OAuth App ([`BUILD_CLIENT_ID`]).

use std::sync::Arc;

use http_transport::{HttpRequest, HttpResponse, HttpTransport, Method, Transport, TransportError};
use remote_host::{
    AccessToken, DeviceCode, HostAccount, HostComment, HostError, HostIssue, HostRepository,
    RemoteHost, RepositoryPage, SignInPoll,
};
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

/// The most items GitHub gives on one page of a list.
const PER_PAGE: &str = "per_page=100";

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

    /// Sends `request`; an answer with an error status is the kind of failure.
    fn send(&self, request: &HttpRequest) -> Result<HttpResponse, HostError> {
        let response = self
            .transport
            .send(request)
            .map_err(|error| HostError::Unreachable {
                message: error.message,
            })?;
        checked(response)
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
