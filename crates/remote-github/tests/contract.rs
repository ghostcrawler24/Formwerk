//! Contract of the GitHub adapter (#409), like the AI adapters (ADR 0008): the adapter is a
//! pure translation around a [`Transport`], and these tests hand it a fake transport that
//! answers with the JSON fixtures under `tests/fixtures/`, one answer after the other. No
//! network.
//!
//! - Device Flow: ask for a code; poll while it waits, after `slow_down`, when confirmed,
//!   refused or expired.
//! - The account of a token.
//! - The repositories of the account, over all pages of the header `Link` (#410); creating
//!   one, and a name the account has already.
//! - The issues of a repository (pages, without pull requests) and the comments of one (#411).
//! - HTTP 401, 403, 404, 422, 500 and no connection → the kind of failure.

use std::collections::VecDeque;
use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

use http_transport::{HttpReply, HttpRequest, HttpResponse, Method, Transport, TransportError};
use remote_github::GithubHost;
use remote_host::{
    AccessToken, DeviceCode, HostAccount, HostComment, HostError, HostIssue, HostRepository,
    RemoteHost, RepositoryPage, SignInPoll,
};
use serde_json::{Value, json};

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
        GithubHost::with_transport(CLIENT_ID, transport.clone()),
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

fn poll(name: &str) -> Result<SignInPoll, HostError> {
    let (host, _) = answering(200, name);
    host.poll_sign_in("3584d83530557fdd1f46af8289938c8ef79f9dc5")
}

#[test]
fn the_sign_in_asks_github_for_a_device_code_with_the_client_id_and_the_scopes() {
    let (host, transport) = answering(200, "device_code.json");

    let code = host.start_sign_in().unwrap();

    assert_eq!(
        code,
        DeviceCode {
            device_code: "3584d83530557fdd1f46af8289938c8ef79f9dc5".to_string(),
            user_code: "WDJB-MJHT".to_string(),
            verification_uri: "https://github.com/login/device".to_string(),
            expires_in: 900,
            interval: 5,
        }
    );
    let sent = only_request(&transport);
    assert_eq!(sent.method, Method::Post);
    assert_eq!(sent.url, "https://github.com/login/device/code");
    assert_eq!(sent.header("accept"), Some("application/json"));
    assert_eq!(
        sent.body,
        Some(json!({ "client_id": CLIENT_ID, "scope": "repo read:user" }))
    );
}

#[test]
fn a_poll_sends_the_device_code_and_waits_while_the_user_has_not_confirmed() {
    let (host, transport) = answering(200, "access_token_pending.json");

    let answer = host.poll_sign_in("3584d83530557fdd1f46af8289938c8ef79f9dc5");

    assert_eq!(answer, Ok(SignInPoll::Pending));
    let sent = only_request(&transport);
    assert_eq!(sent.method, Method::Post);
    assert_eq!(sent.url, "https://github.com/login/oauth/access_token");
    assert_eq!(sent.header("accept"), Some("application/json"));
    assert_eq!(
        sent.body,
        Some(json!({
            "client_id": CLIENT_ID,
            "device_code": "3584d83530557fdd1f46af8289938c8ef79f9dc5",
            "grant_type": "urn:ietf:params:oauth:grant-type:device_code",
        }))
    );
}

#[test]
fn slow_down_gives_the_longer_interval_github_asks_for() {
    assert_eq!(
        poll("access_token_slow_down.json"),
        Ok(SignInPoll::SlowDown { interval: Some(10) })
    );
}

#[test]
fn a_confirmed_sign_in_gives_the_token() {
    assert_eq!(
        poll("access_token.json"),
        Ok(SignInPoll::Confirmed(AccessToken::new(
            "gho_16C7e42F292c6912E7710c838347Ae178B4a"
        )))
    );
}

#[test]
fn a_refused_or_expired_sign_in_is_told_apart() {
    assert_eq!(poll("access_token_denied.json"), Ok(SignInPoll::Denied));
    assert_eq!(poll("access_token_expired.json"), Ok(SignInPoll::Expired));
}

#[test]
fn another_error_of_the_device_flow_is_refused_with_githubs_description() {
    assert_eq!(
        poll("access_token_flow_disabled.json"),
        Err(HostError::Rejected {
            message: "Device flow has not been enabled for this OAuth app.".to_string()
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
        host.start_sign_in(),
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
