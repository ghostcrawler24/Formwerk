//! A Remote over HTTP, the way GitHub answers (#409), from a small server on `127.0.0.1` that
//! speaks just enough of Git's smart HTTP protocol; no network. libgit2 talks to it with the
//! same transport as to `https://github.com` (WinHTTP under Windows): an empty repository
//! lists no branches, the access goes along as user and password, a refused access (401) is
//! an expired one, a refused permission (403) is no permission, and a branch GitHub protects
//! refuses the Push with GitHub's reason.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use git2::{ConfigLevel, Repository};
use version_control::{RemoteAccess, VersionControl, VersionControlError};
use version_control_git::GitVersionControl;

/// The bytes of a branch that does not exist: the advertisement of an empty repository.
const NO_COMMIT: &str = "0000000000000000000000000000000000000000";

#[test]
fn an_empty_repository_over_http_has_no_branches() {
    let server = GitServer::start(|request| match request.service() {
        Some(service) => empty_advertisement(service),
        None => status(404),
    });

    let listed = GitVersionControl.remote_branches(&server.address(), None);

    assert_eq!(listed, Ok(Vec::new()));
}

#[test]
fn the_access_goes_to_the_remote_as_user_and_password_and_a_refused_one_has_expired() {
    let server = GitServer::start(|_| unauthorized());
    let (folder, _) = committed_repository();
    let git = GitVersionControl;
    git.set_remote_address(folder.path(), &server.address())
        .unwrap();

    let fetched = git.fetch(folder.path(), Some(&access()));
    let pushed = git.push(folder.path(), "main", Some(&access()));

    assert_eq!(fetched, Err(VersionControlError::AccessExpired));
    assert_eq!(pushed, Err(VersionControlError::AccessExpired));
    assert!(
        server
            .authorizations()
            .contains(&"Basic eC1hY2Nlc3MtdG9rZW46Z2hvX3Rlc3QtdG9rZW4=".to_string()),
        "x-access-token:gho_test-token should have gone along: {:?}",
        server.authorizations()
    );
    assert_eq!(
        VersionControlError::AccessExpired.to_string(),
        "Dein Zugang zu GitHub ist abgelaufen. Melde dich neu an."
    );
}

#[test]
fn a_remote_that_wants_an_access_and_got_none_has_expired_as_well() {
    let server = GitServer::start(|_| unauthorized());

    let listed = GitVersionControl.remote_branches(&server.address(), None);

    assert_eq!(listed, Err(VersionControlError::AccessExpired));
}

#[test]
fn a_refused_permission_is_no_permission() {
    let server = GitServer::start(|_| status(403));
    let (folder, first) = committed_repository();
    let git = GitVersionControl;
    git.set_remote_address(folder.path(), &server.address())
        .unwrap();

    let pushed = git.push(folder.path(), "main", Some(&access()));

    assert_eq!(pushed, Err(VersionControlError::NoPermission));
    assert_eq!(git.upstream(folder.path(), "main").unwrap(), None);
    assert_eq!(git.head_commit(folder.path()).unwrap(), Some(first));
}

#[test]
fn a_protected_branch_refuses_the_push_with_the_reason_of_github() {
    let server = GitServer::start(
        |request| match (request.method.as_str(), request.service()) {
            ("GET", Some(service)) => empty_advertisement(service),
            ("POST", _) if request.target.ends_with("/git-receive-pack") => Response {
                status: 200,
                content_type: Some("application/x-git-receive-pack-result"),
                headers: Vec::new(),
                body: [
                    pkt_line("unpack ok\n"),
                    pkt_line("ng refs/heads/main protected branch hook declined\n"),
                    "0000".to_string(),
                ]
                .concat(),
            },
            _ => status(404),
        },
    );
    let (folder, _) = committed_repository();
    let git = GitVersionControl;
    git.set_remote_address(folder.path(), &server.address())
        .unwrap();

    let pushed = git.push(folder.path(), "main", Some(&access()));

    assert_eq!(
        pushed,
        Err(VersionControlError::PushRejected {
            reason: "protected branch hook declined".to_string()
        })
    );
    assert_eq!(
        pushed.unwrap_err().to_string(),
        "GitHub hat den Push abgelehnt: protected branch hook declined"
    );
    assert_eq!(git.upstream(folder.path(), "main").unwrap(), None);
}

/// The access of an account at GitHub: a token as the password.
fn access() -> RemoteAccess {
    RemoteAccess {
        user: "x-access-token".to_string(),
        password: "gho_test-token".to_string(),
    }
}

/// HTTP 401 with Basic, as GitHub answers a missing or refused token.
fn unauthorized() -> Response {
    Response {
        headers: vec![("WWW-Authenticate", "Basic realm=\"GitHub\"")],
        ..status(401)
    }
}

fn status(status: u16) -> Response {
    Response {
        status,
        content_type: None,
        headers: Vec::new(),
        body: String::new(),
    }
}

/// The refs of an empty repository for `service` (`git-upload-pack` or `git-receive-pack`):
/// none, only the capabilities.
fn empty_advertisement(service: &str) -> Response {
    Response {
        status: 200,
        content_type: Some(match service {
            "git-receive-pack" => "application/x-git-receive-pack-advertisement",
            _ => "application/x-git-upload-pack-advertisement",
        }),
        headers: Vec::new(),
        body: [
            pkt_line(&format!("# service={service}\n")),
            "0000".to_string(),
            pkt_line(&format!("{NO_COMMIT} capabilities^{{}}\0report-status\n")),
            "0000".to_string(),
        ]
        .concat(),
    }
}

/// A line of Git's packet protocol: its length with the four digits, in hex, then the line.
fn pkt_line(line: &str) -> String {
    format!("{:04x}{line}", line.len() + 4)
}

/// A request the server got.
#[derive(Debug, Clone)]
struct Request {
    method: String,
    /// Path and query, e.g. `/haus.git/info/refs?service=git-upload-pack`.
    target: String,
    authorization: Option<String>,
}

impl Request {
    /// The service of a request for the advertisement of the refs.
    fn service(&self) -> Option<&str> {
        self.target
            .split_once("?service=")
            .map(|(_, service)| service)
    }
}

struct Response {
    status: u16,
    content_type: Option<&'static str>,
    headers: Vec<(&'static str, &'static str)>,
    body: String,
}

/// A server on `127.0.0.1` that answers every request with `answer`, one connection after
/// the other, and keeps the requests; it runs until the test ends.
struct GitServer {
    port: u16,
    requests: Arc<Mutex<Vec<Request>>>,
}

impl GitServer {
    fn start(answer: impl Fn(&Request) -> Response + Send + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&requests);
        thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { return };
                if let Some(request) = serve(stream, &answer) {
                    kept.lock().unwrap().push(request);
                }
            }
        });
        Self { port, requests }
    }

    /// The address of the repository `haus.git` on the server.
    fn address(&self) -> String {
        format!("http://127.0.0.1:{}/haus.git", self.port)
    }

    /// The header `Authorization` of every request that had one.
    fn authorizations(&self) -> Vec<String> {
        self.requests
            .lock()
            .unwrap()
            .iter()
            .filter_map(|request| request.authorization.clone())
            .collect()
    }
}

/// Reads one request from `stream`, with its whole body, answers it and closes the
/// connection.
fn serve(stream: TcpStream, answer: &impl Fn(&Request) -> Response) -> Option<Request> {
    let mut reader = BufReader::new(stream.try_clone().ok()?);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let mut parts = line.split_whitespace();
    let method = parts.next()?.to_string();
    let target = parts.next()?.to_string();
    let mut authorization = None;
    let mut length = 0;
    let mut chunked = false;
    loop {
        let mut header = String::new();
        reader.read_line(&mut header).ok()?;
        let header = header.trim_end();
        if header.is_empty() {
            break;
        }
        let (name, value) = header.split_once(':')?;
        let value = value.trim();
        match name.to_ascii_lowercase().as_str() {
            "authorization" => authorization = Some(value.to_string()),
            "content-length" => length = value.parse().ok()?,
            "transfer-encoding" => chunked = value.eq_ignore_ascii_case("chunked"),
            _ => {}
        }
    }
    if chunked {
        read_chunks(&mut reader)?;
    } else {
        let mut body = vec![0; length];
        reader.read_exact(&mut body).ok()?;
    }
    let request = Request {
        method,
        target,
        authorization,
    };
    let response = answer(&request);
    let mut head = format!(
        "HTTP/1.1 {} Status\r\nContent-Length: {}\r\nConnection: close\r\n",
        response.status,
        response.body.len()
    );
    if let Some(content_type) = response.content_type {
        head.push_str(&format!("Content-Type: {content_type}\r\n"));
    }
    for (name, value) in &response.headers {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    head.push_str("\r\n");
    let mut stream = stream;
    stream.write_all(head.as_bytes()).ok()?;
    stream.write_all(response.body.as_bytes()).ok()?;
    stream.flush().ok()?;
    Some(request)
}

/// Reads a body sent in chunks, to its end.
fn read_chunks(reader: &mut impl BufRead) -> Option<()> {
    loop {
        let mut size = String::new();
        reader.read_line(&mut size).ok()?;
        let size = usize::from_str_radix(size.trim().split(';').next()?, 16).ok()?;
        let mut chunk = vec![0; size + 2];
        reader.read_exact(&mut chunk).ok()?;
        if size == 0 {
            return Some(());
        }
    }
}

/// A new repository with an author and the first commit holding `project.json` with `{}`,
/// and the ID of that commit.
fn committed_repository() -> (TemporaryFolder, String) {
    let folder = TemporaryFolder::new();
    let git = GitVersionControl;
    git.ensure_repository(folder.path()).unwrap();
    let mut config = Repository::open(folder.path())
        .unwrap()
        .config()
        .unwrap()
        .open_level(ConfigLevel::Local)
        .unwrap();
    config.set_str("user.name", "Erika Mustermann").unwrap();
    config
        .set_str("user.email", "erika@example.invalid")
        .unwrap();
    fs::write(folder.path().join("project.json"), "{}\n").unwrap();
    let first = git.commit(folder.path(), "Erster Stand\n").unwrap();
    (folder, first)
}

/// A new empty folder in the system's temporary folder, removed on drop.
struct TemporaryFolder(PathBuf);

impl TemporaryFolder {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "formwerk-version-control-git-http-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TemporaryFolder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
