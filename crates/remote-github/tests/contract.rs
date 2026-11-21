//! Contract of the GitHub adapter (#409), like the AI adapters (ADR 0008): the adapter is a
//! pure translation around a [`Transport`], and these tests hand it a fake transport that
//! answers with the JSON fixtures under `tests/fixtures/`, one answer after the other. No
//! network.
//!
//! - Sign-in in the browser (#419): GitHub's page with the Client-ID, the way back to a free
//!   port on `127.0.0.1`, the scopes, `state` and PKCE `S256`; the way back with the right
//!   `state` exchanges the code with secret and verifier for the token, a wrong one nothing;
//!   refused, expired, cancelled, a failed exchange. The tests play the browser with a request
//!   to `127.0.0.1`.
//! - The account of a token.
//! - The repositories of the account, over all pages of the header `Link` (#410); creating
//!   one, and a name the account has already.
//! - The issues of a repository (pages, without pull requests) and the comments of one (#411).
//! - HTTP 401, 403, 404, 422, 500 and no connection → the kind of failure.

use std::collections::VecDeque;
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use http_transport::{HttpReply, HttpRequest, HttpResponse, Method, Transport, TransportError};
use remote_github::GithubHost;
use remote_host::{
    AccessToken, HostAccount, HostComment, HostError, HostIssue, HostRepository, RemoteHost,
    RepositoryPage, SignInPoll,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// The Client-ID of the tests' OAuth App.
const CLIENT_ID: &str = "Iv1.formwerk-test";

/// A request the fake transport got.
#[derive(Debug, Clone)]
struct Sent {
    method: Method,
    url: String,
    headers: Vec<(String, String)>,
    body: Option<Value>,
}

impl Sent {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(other, _)| other.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
}

/// A transport that answers the requests with `replies` in order and keeps what it got.
struct FakeTransport {
    replies: Mutex<VecDeque<Result<HttpResponse, TransportError>>>,
    sent: Mutex<Vec<Sent>>,
}

impl Transport for FakeTransport {
    fn post_json(
        &self,
        url: &str,
        headers: &[(&str, &str)],
        body: &Value,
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
        self.sent.lock().unwrap().push(Sent {
            method: request.method,
            url: request.url.to_string(),
            headers: request
                .headers
                .iter()
                .map(|&(name, value)| (name.to_string(), value.to_string()))
                .collect(),
            body: request.body.cloned(),
        });
        self.replies
            .lock()
            .unwrap()
            .pop_front()
            .expect("the test gave an answer for every request")
    }
}

/// The adapter over a fake transport that answers with `replies`, and that transport.
fn github(
    replies: impl IntoIterator<Item = Result<HttpResponse, TransportError>>,
) -> (GithubHost, Arc<FakeTransport>) {
    let transport = Arc::new(FakeTransport {
        replies: Mutex::new(replies.into_iter().collect()),
        sent: Mutex::new(Vec::new()),
    });
    (
        GithubHost::with_transport(CLIENT_ID, CLIENT_SECRET, transport.clone()),
        transport,
    )
}

/// The adapter over a fake transport that answers one request with the fixture `name` and
/// `status`.
fn answering(status: u16, name: &str) -> (GithubHost, Arc<FakeTransport>) {
    github([Ok(reply(status, name))])
}

fn reply(status: u16, name: &str) -> HttpResponse {
    HttpResponse {
        status,
        headers: vec![("content-type".to_string(), "application/json".to_string())],
        body: fixture_text(name),
    }
}

fn fixture_text(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn only_request(transport: &FakeTransport) -> Sent {
    let sent = transport.sent.lock().unwrap();
    assert_eq!(sent.len(), 1, "one request: {sent:?}");
    sent[0].clone()
}

/// The Client Secret of the tests' OAuth App, made up.
const CLIENT_SECRET: &str = "formwerk-test-secret";

/// The token of `access_token.json`.
const TOKEN: &str = "gho_16C7e42F292c6912E7710c838347Ae178B4a";

/// What the tab of the browser shows after a sign-in.
const SIGNED_IN_PAGE: &str = "Angemeldet bei Formwerk. Du kannst diesen Tab schließen.";

/// A sign-in that started: its number, the parameters of GitHub's page it opens, decoded,
/// and the way back the browser goes to.
struct Started {
    id: u64,
    parameters: Vec<(String, String)>,
    redirect: String,
}

impl Started {
    fn parameter(&self, name: &str) -> &str {
        self.parameters
            .iter()
            .find(|(other, _)| other == name)
            .map(|(_, value)| value.as_str())
            .unwrap_or_else(|| panic!("the page has the parameter {name}: {:?}", self.parameters))
    }

    /// The port of the way back on `127.0.0.1`.
    fn port(&self) -> u16 {
        self.redirect
            .strip_prefix("http://127.0.0.1:")
            .and_then(|rest| rest.strip_suffix("/callback"))
            .and_then(|port| port.parse().ok())
            .unwrap_or_else(|| panic!("a way back to 127.0.0.1: {}", self.redirect))
    }

    /// The way back with the query `query`, as GitHub sends the browser there.
    fn back(&self, query: &str) -> (u16, String) {
        browse(&format!("{}?{query}", self.redirect))
    }

    /// The way back with the code `code` and the right `state`.
    fn confirmed(&self, code: &str) -> (u16, String) {
        let state = self.parameter("state").to_string();
        self.back(&format!("code={code}&state={state}"))
    }
}

/// Starts a sign-in at `host` and reads the page it opens.
fn start(host: &GithubHost) -> Started {
    let sign_in = host.start_sign_in().unwrap();
    let (page, query) = sign_in
        .url
        .split_once('?')
        .expect("the page has parameters");
    assert_eq!(page, "https://github.com/login/oauth/authorize");
    let parameters: Vec<(String, String)> = query
        .split('&')
        .map(|pair| {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            (decoded(name), decoded(value))
        })
        .collect();
    let redirect = parameters
        .iter()
        .find(|(name, _)| name == "redirect_uri")
        .map(|(_, value)| value.clone())
        .expect("the page names the way back");
    Started {
        id: sign_in.id,
        parameters,
        redirect,
    }
}

/// The browser: `GET` of `url` on `127.0.0.1`; the status and the page of the answer.
fn browse(url: &str) -> (u16, String) {
    let rest = url.strip_prefix("http://").expect("an address over HTTP");
    let (authority, path) = rest.split_once('/').expect("an address with a path");
    let mut stream = TcpStream::connect(authority).expect("the way back is received");
    write!(
        stream,
        "GET /{path} HTTP/1.1\r\nHost: {authority}\r\nAccept: text/html\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    let (head, page) = answer.split_once("\r\n\r\n").expect("an HTTP answer");
    let status = head
        .split_whitespace()
        .nth(1)
        .and_then(|status| status.parse().ok())
        .expect("a status");
    (status, page.to_string())
}

/// `text` with its `%XX` and `+` decoded, as in the query of an address.
fn decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'%' => {
                out.push(u8::from_str_radix(&text[index + 1..index + 3], 16).unwrap());
                index += 3;
            }
            b'+' => {
                out.push(b' ');
                index += 1;
            }
            byte => {
                out.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8(out).unwrap()
}

/// Whether nothing receives on `port` of `127.0.0.1` any more.
fn is_free(port: u16) -> bool {
    TcpListener::bind(("127.0.0.1", port)).is_ok()
}

#[test]
fn the_sign_in_opens_githubs_page_with_the_client_id_a_way_back_to_a_free_port_and_pkce() {
    let (host, transport) = github([]);

    let started = start(&host);

    assert_eq!(started.parameter("client_id"), CLIENT_ID);
    assert_ne!(started.port(), 0);
    assert!(!is_free(started.port()), "the way back is received");
    assert_eq!(started.parameter("scope"), "repo read:user");
    assert_eq!(started.parameter("code_challenge_method"), "S256");
    // 32 bytes of SHA-256 in Base64 without padding.
    assert_eq!(started.parameter("code_challenge").len(), 43);
    assert!(
        started.parameter("state").len() >= 22,
        "a state hard to guess"
    );
    assert_eq!(host.poll_sign_in(started.id), Ok(SignInPoll::Pending));
    assert!(
        transport.sent.lock().unwrap().is_empty(),
        "GitHub is not asked yet"
    );
}

#[test]
fn the_way_back_with_the_right_state_exchanges_the_code_with_secret_and_verifier_for_the_token() {
    let (host, transport) = answering(200, "access_token.json");
    let started = start(&host);

    let (status, page) = started.confirmed("c0de-from-github");

    assert_eq!(status, 200);
    assert!(page.contains(SIGNED_IN_PAGE), "{page}");
    assert_eq!(
        host.poll_sign_in(started.id),
        Ok(SignInPoll::Confirmed(AccessToken::new(TOKEN)))
    );
    let sent = only_request(&transport);
    assert_eq!(sent.method, Method::Post);
    assert_eq!(sent.url, "https://github.com/login/oauth/access_token");
    assert_eq!(sent.header("accept"), Some("application/json"));
    let body = sent.body.expect("the exchange has a body");
    let verifier = body["code_verifier"]
        .as_str()
        .expect("the verifier is sent")
        .to_string();
    assert_eq!(
        body,
        json!({
            "client_id": CLIENT_ID,
            "client_secret": CLIENT_SECRET,
            "code": "c0de-from-github",
            "redirect_uri": started.redirect,
            "code_verifier": verifier,
        })
    );
    // PKCE S256 (RFC 7636): the challenge on GitHub's page is the hash of the verifier.
    assert_eq!(
        started.parameter("code_challenge"),
        URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
    );
    assert!(is_free(started.port()), "the sign-in is over");
    assert_eq!(host.poll_sign_in(started.id), Ok(SignInPoll::Expired));
}

#[test]
fn a_way_back_with_a_wrong_or_no_state_or_another_path_exchanges_nothing_and_keeps_waiting() {
    let (host, transport) = answering(200, "access_token.json");
    let started = start(&host);

    let wrong = started.back("code=stolen&state=not-the-state");
    let without = started.back("code=stolen");
    let favicon = browse(&started.redirect.replace("/callback", "/favicon.ico"));

    assert_eq!(wrong.0, 400);
    assert_eq!(without.0, 400);
    assert_eq!(favicon.0, 404);
    assert!(!wrong.1.contains(SIGNED_IN_PAGE));
    assert_eq!(host.poll_sign_in(started.id), Ok(SignInPoll::Pending));
    assert!(
        transport.sent.lock().unwrap().is_empty(),
        "nothing exchanged"
    );
    // The sign-in still runs: the right way back still signs in.
    assert_eq!(started.confirmed("c0de").0, 200);
    assert_eq!(
        host.poll_sign_in(started.id),
        Ok(SignInPoll::Confirmed(AccessToken::new(TOKEN)))
    );
}

#[test]
fn a_sign_in_refused_on_github_is_denied_without_an_exchange() {
    let (host, transport) = github([]);
    let started = start(&host);
    let state = started.parameter("state").to_string();

    let (status, page) = started.back(&format!(
        "error=access_denied&error_description=The+user+has+denied+your+application+access.&state={state}"
    ));

    assert_eq!(status, 200);
    assert!(page.contains("abgelehnt"), "{page}");
    assert_eq!(host.poll_sign_in(started.id), Ok(SignInPoll::Denied));
    assert!(transport.sent.lock().unwrap().is_empty());
    assert!(is_free(started.port()));
}

#[test]
fn a_sign_in_that_takes_too_long_has_expired_and_frees_its_port() {
    let (host, _) = github([]);
    let host = host.with_sign_in_time(Duration::ZERO);
    let started = start(&host);

    assert_eq!(host.poll_sign_in(started.id), Ok(SignInPoll::Expired));
    assert!(is_free(started.port()));
}

#[test]
fn cancelling_or_starting_anew_ends_the_sign_in_and_frees_its_port() {
    let (host, _) = github([]);
    let cancelled = start(&host);
    let replaced = start(&host);
    let running = start(&host);

    host.cancel_sign_in(cancelled.id);

    assert!(is_free(cancelled.port()));
    assert!(is_free(replaced.port()));
    assert_eq!(host.poll_sign_in(cancelled.id), Ok(SignInPoll::Expired));
    assert_eq!(host.poll_sign_in(replaced.id), Ok(SignInPoll::Expired));
    // Cancelling an old sign-in leaves the one that runs.
    assert!(!is_free(running.port()));
    assert_eq!(host.poll_sign_in(running.id), Ok(SignInPoll::Pending));
    host.cancel_sign_in(running.id);
    assert!(is_free(running.port()));
}

#[test]
fn a_failed_exchange_is_the_kind_of_failure_in_formwerk_and_in_the_tab() {
    let exchange = |reply: Result<HttpResponse, TransportError>| {
        let (host, _) = github([reply]);
        let started = start(&host);
        let (_, page) = started.confirmed("c0de");
        let poll = host.poll_sign_in(started.id);
        if let Err(error) = &poll {
            assert!(page.contains(&error.to_string()), "{page}");
        }
        assert!(is_free(started.port()));
        poll
    };

    assert_eq!(
        exchange(Ok(reply(200, "access_token_bad_code.json"))),
        Err(HostError::Rejected {
            message: "The code passed is incorrect or expired.".to_string()
        })
    );
    assert_eq!(
        exchange(Ok(reply(500, "error_500.json"))),
        Err(HostError::Server { status: 500 })
    );
    assert_eq!(
        exchange(Err(TransportError::new("dns error: no such host"))),
        Err(HostError::Unreachable {
            message: "dns error: no such host".to_string()
        })
    );
}

#[test]
fn the_account_of_a_token_is_read_with_the_token_as_bearer() {
    let (host, transport) = answering(200, "user.json");

    let account = host.account(&AccessToken::new("gho_test"));

    assert_eq!(
        account,
        Ok(HostAccount {
            login: "octocat".to_string(),
            name: Some("The Octocat".to_string()),
        })
    );
    let sent = only_request(&transport);
    assert_eq!(sent.method, Method::Get);
    assert_eq!(sent.url, "https://api.github.com/user");
    assert_eq!(sent.body, None);
    assert_eq!(sent.header("authorization"), Some("Bearer gho_test"));
    assert_eq!(sent.header("accept"), Some("application/vnd.github+json"));
    assert_eq!(sent.header("x-github-api-version"), Some("2022-11-28"));
    assert_eq!(sent.header("user-agent"), Some("Formwerk"));
}

#[test]
fn an_account_without_a_name_has_only_its_login() {
    let (host, _) = answering(200, "user_without_name.json");

    assert_eq!(
        host.account(&AccessToken::new("gho_test")),
        Ok(HostAccount {
            login: "baumeister".to_string(),
            name: None,
        })
    );
}

#[test]
fn http_errors_and_no_connection_become_the_kinds_of_failure() {
    let account = |reply: Result<HttpResponse, TransportError>| {
        let (host, _) = github([reply]);
        host.account(&AccessToken::new("gho_test"))
    };
    assert_eq!(
        account(Ok(reply(401, "error_401.json"))),
        Err(HostError::Unauthorized)
    );
    assert_eq!(
        account(Ok(reply(403, "error_403.json"))),
        Err(HostError::Forbidden {
            message: "Resource not accessible by integration".to_string()
        })
    );
    assert_eq!(
        account(Ok(HttpResponse {
            status: 404,
            headers: Vec::new(),
            body: r#"{"message":"Not Found"}"#.to_string(),
        })),
        Err(HostError::NotFound)
    );
    assert_eq!(
        account(Ok(HttpResponse {
            status: 422,
            headers: Vec::new(),
            body: r#"{"message":"Validation Failed"}"#.to_string(),
        })),
        Err(HostError::Rejected {
            message: "Validation Failed".to_string()
        })
    );
    assert_eq!(
        account(Ok(reply(500, "error_500.json"))),
        Err(HostError::Server { status: 500 })
    );
    assert_eq!(
        account(Err(TransportError::new("dns error: no such host"))),
        Err(HostError::Unreachable {
            message: "dns error: no such host".to_string()
        })
    );
}

#[test]
fn an_answer_that_is_not_the_expected_json_is_unreadable() {
    let (host, _) = github([Ok(HttpResponse {
        status: 200,
        headers: Vec::new(),
        body: "<html>Wartung</html>".to_string(),
    })]);

    assert!(matches!(
        host.account(&AccessToken::new("gho_test")),
        Err(HostError::Answer { .. })
    ));
}

#[test]
fn the_messages_of_the_kinds_of_failure_tell_the_user_what_to_do() {
    assert_eq!(
        HostError::Unauthorized.to_string(),
        "Dein Zugang zu GitHub ist abgelaufen. Melde dich neu an."
    );
    assert_eq!(
        HostError::Unreachable {
            message: "timeout".to_string()
        }
        .to_string(),
        "Keine Verbindung zu GitHub"
    );
}

/// The address of the repository of the issue tests.
const REPOSITORY: &str = "https://github.com/octocat/musterhaus.git";

/// A page of a list with the fixture `name`, and the link to the next one if there is one.
fn page(name: &str, next: Option<&str>) -> HttpResponse {
    let mut response = reply(200, name);
    if let Some(next) = next {
        response.headers.push((
            "Link".to_string(),
            format!(
                "<{next}>; rel=\"next\", \
                 <https://api.github.com/repositories/1/issues?page=9>; rel=\"last\""
            ),
        ));
    }
    response
}

#[test]
fn the_issues_are_read_page_by_page_open_and_closed_without_pull_requests() {
    let next = "https://api.github.com/repositories/1/issues?state=all&per_page=100&page=2";
    let (host, transport) = github([
        Ok(page("issues_page_1.json", Some(next))),
        Ok(page("issues_page_2.json", None)),
    ]);

    let issues = host.issues(&AccessToken::new("gho_test"), REPOSITORY);

    assert_eq!(
        issues,
        Ok(vec![
            HostIssue {
                number: 13,
                title: "#wall-001 zu dünn".to_string(),
                body: "Die Wand #wall-001 trägt die Decke, siehe #12.".to_string(),
                open: true,
                author: "octocat".to_string(),
                labels: vec!["Mangel".to_string(), "Statik".to_string()],
                url: "https://github.com/octocat/musterhaus/issues/13".to_string(),
                created_at: "2026-11-19T08:30:00Z".to_string(),
            },
            HostIssue {
                number: 12,
                title: "Dach dämmen".to_string(),
                body: String::new(),
                open: false,
                author: "baumeister".to_string(),
                labels: Vec::new(),
                url: "https://github.com/octocat/musterhaus/issues/12".to_string(),
                created_at: "2026-11-02T14:00:00Z".to_string(),
            },
        ])
    );
    let sent = transport.sent.lock().unwrap().clone();
    assert_eq!(
        sent.iter()
            .map(|sent| sent.url.as_str())
            .collect::<Vec<_>>(),
        [
            "https://api.github.com/repos/octocat/musterhaus/issues?state=all&per_page=100",
            next,
        ]
    );
    assert!(sent.iter().all(|sent| sent.method == Method::Get
        && sent.header("authorization") == Some("Bearer gho_test")));
}

#[test]
fn the_comments_of_an_issue_are_read_oldest_first() {
    let (host, transport) = github([Ok(page("issue_comments.json", None))]);

    let comments = host.issue_comments(&AccessToken::new("gho_test"), REPOSITORY, 13);

    assert_eq!(
        comments,
        Ok(vec![
            HostComment {
                author: "baumeister".to_string(),
                body: "Besser 24 cm, wie #wall-002.".to_string(),
                created_at: "2026-11-19T09:00:00Z".to_string(),
            },
            HostComment {
                author: "octocat".to_string(),
                body: "Einverstanden.".to_string(),
                created_at: "2026-11-20T09:00:00Z".to_string(),
            },
        ])
    );
    assert_eq!(
        only_request(&transport).url,
        "https://api.github.com/repos/octocat/musterhaus/issues/13/comments?per_page=100"
    );
}

#[test]
fn a_repository_that_is_not_on_github_has_no_issues_there() {
    let (host, transport) = github([]);

    let issues = host.issues(
        &AccessToken::new("gho_test"),
        "https://gitlab.com/octocat/musterhaus.git",
    );

    assert_eq!(issues, Err(HostError::NotFound));
    assert!(transport.sent.lock().unwrap().is_empty());
}

#[test]
fn git_signs_in_with_the_token_only_at_github() {
    let (host, _) = github([]);

    assert_eq!(
        host.git_user("https://github.com/octocat/haus.git"),
        Some("x-access-token".to_string())
    );
    assert_eq!(host.git_user("https://gitlab.com/octocat/haus.git"), None);
    assert_eq!(
        host.git_user("https://github.com.example.org/haus.git"),
        None
    );
    assert_eq!(host.git_user("C:/Projekte/haus.git"), None);
}

#[test]
fn the_repositories_of_the_account_are_read_over_every_page_github_links() {
    let next = "https://api.github.com/user/repos?per_page=100&sort=updated&page=2";
    let mut first = reply(200, "repos_page1.json");
    first.headers.push((
        "Link".to_string(),
        format!(
            r#"<{next}>; rel="next", <https://api.github.com/user/repos?per_page=100&sort=updated&page=2>; rel="last""#
        ),
    ));
    let mut last = reply(200, "repos_page2.json");
    last.headers.push((
        "Link".to_string(),
        r#"<https://api.github.com/user/repos?per_page=100&sort=updated&page=1>; rel="prev", <https://api.github.com/user/repos?per_page=100&sort=updated&page=1>; rel="first""#
            .to_string(),
    ));
    let (host, transport) = github([Ok(first), Ok(last)]);

    let repositories = host.repositories(&AccessToken::new("gho_test"));

    assert_eq!(
        repositories,
        Ok(vec![
            repository("octocat/musterhaus", true),
            repository("octocat/anbau", false),
            repository("architekten-bund/rathaus", true),
        ])
    );
    let sent = transport.sent.lock().unwrap();
    let urls: Vec<&str> = sent.iter().map(|sent| sent.url.as_str()).collect();
    assert_eq!(
        urls,
        [
            "https://api.github.com/user/repos?per_page=100&sort=updated",
            next
        ]
    );
    assert!(sent.iter().all(|sent| sent.method == Method::Get
        && sent.header("authorization") == Some("Bearer gho_test")));
}

#[test]
fn a_new_repository_is_created_under_the_account_private_as_asked() {
    let (host, transport) = answering(201, "repo_created.json");

    let created = host.create_repository(&AccessToken::new("gho_test"), "Musterhaus", true);

    assert_eq!(created, Ok(repository("octocat/Musterhaus", true)));
    let sent = only_request(&transport);
    assert_eq!(sent.method, Method::Post);
    assert_eq!(sent.url, "https://api.github.com/user/repos");
    assert_eq!(sent.header("authorization"), Some("Bearer gho_test"));
    assert_eq!(
        sent.body,
        Some(json!({ "name": "Musterhaus", "private": true, "auto_init": false }))
    );
}

#[test]
fn a_name_the_account_has_already_is_taken() {
    let (host, _) = answering(422, "error_422_name_taken.json");

    let created = host.create_repository(&AccessToken::new("gho_test"), "Musterhaus", true);

    assert_eq!(
        created,
        Err(HostError::NameTaken {
            name: "Musterhaus".to_string()
        })
    );
    assert_eq!(
        created.unwrap_err().to_string(),
        "Ein Repository „Musterhaus“ gibt es unter deinem Konto schon. Wähle einen anderen Namen."
    );
}

#[test]
fn the_page_of_a_repository_on_github_is_named_by_owner_and_name() {
    let (host, _) = github([]);

    let page = |address: &str| host.repository_page(address);

    let musterhaus = Some(RepositoryPage {
        name: "octocat/musterhaus".to_string(),
        url: "https://github.com/octocat/musterhaus".to_string(),
    });
    assert_eq!(
        page("https://github.com/octocat/musterhaus.git"),
        musterhaus
    );
    assert_eq!(page("https://github.com/octocat/musterhaus"), musterhaus);
    assert_eq!(page("https://gitlab.com/octocat/musterhaus.git"), None);
    assert_eq!(page("C:/Projekte/musterhaus.git"), None);
}

/// The repository `full_name` on GitHub as the fixtures give it.
fn repository(full_name: &str, private: bool) -> HostRepository {
    HostRepository {
        name: full_name.to_string(),
        address: format!("https://github.com/{full_name}.git"),
        page: format!("https://github.com/{full_name}"),
        private,
    }
}

#[test]
fn a_new_issue_is_posted_with_title_and_text_and_comes_back_as_the_issue_github_made() {
    let (host, transport) = answering(201, "issue_created.json");

    let issue = host.create_issue(
        &AccessToken::new("gho_test"),
        REPOSITORY,
        "Wand zu dünn",
        "Siehe #wall-001.",
    );

    assert_eq!(
        issue,
        Ok(HostIssue {
            number: 14,
            title: "Wand zu dünn".to_string(),
            body: "Siehe #wall-001.".to_string(),
            open: true,
            author: "octocat".to_string(),
            labels: Vec::new(),
            url: "https://github.com/octocat/musterhaus/issues/14".to_string(),
            created_at: "2026-11-21T09:15:00Z".to_string(),
        })
    );
    let sent = only_request(&transport);
    assert_eq!(sent.method, Method::Post);
    assert_eq!(
        sent.url,
        "https://api.github.com/repos/octocat/musterhaus/issues"
    );
    assert_eq!(sent.header("authorization"), Some("Bearer gho_test"));
    assert_eq!(
        sent.body,
        Some(json!({ "title": "Wand zu dünn", "body": "Siehe #wall-001." }))
    );
}

#[test]
fn a_new_issue_that_github_refuses_or_the_token_may_not_make_is_told_apart() {
    let create = |status, name| {
        let (host, _) = answering(status, name);
        host.create_issue(&AccessToken::new("gho_test"), REPOSITORY, "", "")
    };
    assert_eq!(
        create(422, "error_422.json"),
        Err(HostError::Rejected {
            message: "Validation Failed".to_string()
        })
    );
    assert_eq!(create(401, "error_401.json"), Err(HostError::Unauthorized));
}

#[test]
fn a_new_issue_in_a_repository_that_is_not_on_github_is_not_sent() {
    let (host, transport) = github([]);

    let issue = host.create_issue(
        &AccessToken::new("gho_test"),
        "https://example.com/octocat/musterhaus.git",
        "Titel",
        "",
    );

    assert_eq!(issue, Err(HostError::NotFound));
    assert!(transport.sent.lock().unwrap().is_empty());
}
