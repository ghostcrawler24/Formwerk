//! The GitHub account (#409), at Seam B (ADR 0001): the sign-in in the browser (#419) against
//! the fake of `remote-host`, the token in a `MemorySecretStore` in place of the keychain,
//! signing out; Push, Fetch, Pull and cloning to an address of the host with that token; and
//! the repositories of the account (#410): listing them, connecting the project with a new one
//! or with an empty one of the list, its page on the host. The calls run
//! as free functions over the orchestrator's mutex and ask the host outside its lock
//! (ADR 0008). The Remote over HTTP is a small server on `127.0.0.1` that refuses every
//! access and keeps what it got (no network); the repositories of the fake lie in local bare
//! repositories.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;

use ai_provider::{ApiKey, MemorySecretStore, SecretStore};
use application_orchestrator::{
    GithubAccount, GithubRepository, GithubSignIn, GithubSignInStatus, Orchestrator, ProjectRemote,
    RemotePage, clone_project, connect_new_github_repository, connect_remote, fetch_remote,
    github_account, github_repositories, github_sign_in_status, pull_remote, push_remote,
    start_github_sign_in,
};
use git2::{BranchType, Repository, RepositoryInitOptions, Signature};
use remote_host::{
    AccessToken, FakeRemoteHost, HostAccount, HostError, HostRepository, SIGN_IN_PAGE, SignInPoll,
};

mod support;
use support::{
    ProjectFixture, UserDataFolder, assert_accepted, hide_machine_git_configuration,
    set_test_author, wall_from,
};

/// The token GitHub hands out in these tests.
const TOKEN: &str = "gho_test-token";

#[test]
fn without_a_token_nobody_is_signed_in() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _) = with_host(&user_data, FakeRemoteHost::new());

    assert_eq!(github_account(&orchestrator), Ok(None));
}

#[test]
fn the_sign_in_gives_the_page_for_the_browser_waits_for_the_way_back_and_keeps_the_token() {
    let user_data = UserDataFolder::new();
    let host = FakeRemoteHost::new()
        .answering_polls([SignInPoll::Pending, SignInPoll::Confirmed(token())])
        .with_account(TOKEN, octocat());
    let (orchestrator, store) = with_host(&user_data, host);

    let sign_in = start_github_sign_in(&orchestrator).unwrap();
    let waiting = github_sign_in_status(&orchestrator);
    let confirmed = github_sign_in_status(&orchestrator);

    assert_eq!(
        sign_in,
        GithubSignIn {
            url: SIGN_IN_PAGE.to_string(),
            interval: 1,
        }
    );
    assert_eq!(waiting, GithubSignInStatus::Waiting { interval: 1 });
    assert_eq!(
        confirmed,
        GithubSignInStatus::SignedIn {
            account: octocat_account()
        }
    );
    assert_eq!(store.read("github").unwrap(), Some(ApiKey::new(TOKEN)));
    assert_eq!(github_account(&orchestrator), Ok(Some(octocat_account())));
}

#[test]
fn abbrechen_while_waiting_ends_the_sign_in_at_the_host_and_keeps_no_token() {
    let user_data = UserDataFolder::new();
    let host = Arc::new(
        FakeRemoteHost::new()
            .answering_polls([SignInPoll::Pending, SignInPoll::Confirmed(token())])
            .with_account(TOKEN, octocat()),
    );
    let (orchestrator, store) = with_shared_host(&user_data, host.clone());
    start_github_sign_in(&orchestrator).unwrap();
    github_sign_in_status(&orchestrator);

    orchestrator.lock().unwrap().cancel_github_sign_in();
    let after_it = github_sign_in_status(&orchestrator);

    assert_eq!(host.cancelled(), vec![1]);
    assert_eq!(after_it, failed("Es läuft keine Anmeldung bei GitHub."));
    assert_eq!(store.read("github").unwrap(), None);
    assert_eq!(github_account(&orchestrator), Ok(None));
}

#[test]
fn a_refused_or_expired_sign_in_says_so_and_keeps_no_token() {
    let user_data = UserDataFolder::new();
    let host = FakeRemoteHost::new().answering_polls([SignInPoll::Denied, SignInPoll::Expired]);
    let (orchestrator, store) = with_host(&user_data, host);

    start_github_sign_in(&orchestrator).unwrap();
    let denied = github_sign_in_status(&orchestrator);
    let after_it = github_sign_in_status(&orchestrator);
    start_github_sign_in(&orchestrator).unwrap();
    let expired = github_sign_in_status(&orchestrator);

    assert_eq!(denied, failed("Die Anmeldung wurde auf GitHub abgelehnt."));
    assert_eq!(after_it, failed("Es läuft keine Anmeldung bei GitHub."));
    assert_eq!(
        expired,
        failed("Die Anmeldung im Browser ist abgelaufen. Versuche es neu.")
    );
    assert_eq!(store.read("github").unwrap(), None);
    assert_eq!(github_account(&orchestrator), Ok(None));
}

#[test]
fn a_sign_in_cancelled_while_github_is_asked_keeps_no_token() {
    let user_data = UserDataFolder::new();
    // The poll cancels the sign-in through the mutex, which it can only while the call
    // does not hold the lock.
    let shared: Arc<OnceLock<Arc<Mutex<Orchestrator>>>> = Arc::new(OnceLock::new());
    let hook = Arc::clone(&shared);
    let host = FakeRemoteHost::new()
        .answering_polls([SignInPoll::Confirmed(token())])
        .with_account(TOKEN, octocat())
        .on_poll(move || {
            hook.get()
                .expect("the orchestrator is there")
                .lock()
                .unwrap()
                .cancel_github_sign_in();
        });
    let (orchestrator, store) = with_host(&user_data, host);
    let orchestrator = Arc::new(orchestrator);
    shared.set(Arc::clone(&orchestrator)).ok().unwrap();
    start_github_sign_in(&orchestrator).unwrap();

    let status = github_sign_in_status(&orchestrator);

    assert_eq!(status, failed("Die Anmeldung wurde abgebrochen."));
    assert_eq!(store.read("github").unwrap(), None);
}

#[test]
fn signing_out_removes_the_token() {
    let user_data = UserDataFolder::new();
    let host = FakeRemoteHost::new()
        .answering_polls([SignInPoll::Confirmed(token())])
        .with_account(TOKEN, octocat());
    let (orchestrator, store) = with_host(&user_data, host);
    start_github_sign_in(&orchestrator).unwrap();
    github_sign_in_status(&orchestrator);

    orchestrator.lock().unwrap().sign_out_of_github().unwrap();

    assert_eq!(store.read("github").unwrap(), None);
    assert_eq!(github_account(&orchestrator), Ok(None));
}

#[test]
fn a_token_github_no_longer_takes_has_expired() {
    let user_data = UserDataFolder::new();
    let (orchestrator, store) = with_host(&user_data, FakeRemoteHost::new());
    store
        .write("github", &ApiKey::new("gho_withdrawn"))
        .unwrap();

    let account = github_account(&orchestrator);

    assert_eq!(
        account.map_err(|error| error.to_string()),
        Err("Dein Zugang zu GitHub ist abgelaufen. Melde dich neu an.".to_string())
    );
}

#[test]
fn without_network_the_sign_in_says_there_is_no_connection() {
    let user_data = UserDataFolder::new();
    let host = FakeRemoteHost::new().failing(HostError::Unreachable {
        message: "dns error".to_string(),
    });
    let (orchestrator, _) = with_host(&user_data, host);

    let started = start_github_sign_in(&orchestrator);

    assert_eq!(
        started.map_err(|error| error.to_string()),
        Err("Keine Verbindung zu GitHub".to_string())
    );
}

#[test]
fn without_a_host_the_sign_in_is_not_set_up() {
    let user_data = UserDataFolder::new();
    let orchestrator = Mutex::new(support::orchestrator(&user_data));

    let started = start_github_sign_in(&orchestrator);

    assert_eq!(
        started.map_err(|error| error.to_string()),
        Err(
            "Die Anmeldung bei GitHub ist in dieser Version von Formwerk nicht eingerichtet."
                .to_string()
        )
    );
    assert_eq!(github_account(&orchestrator), Ok(None));
}

#[test]
fn push_and_fetch_to_the_host_go_with_the_token_and_a_refused_one_has_expired() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let server = RefusingServer::start();
    let host = FakeRemoteHost::new().serving(&server.prefix());
    let (orchestrator, store) = with_host(&user_data, host);
    store.write("github", &ApiKey::new(TOKEN)).unwrap();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    committed_project_with_a_wall(&orchestrator, &folder, &server.address());

    let pushed = push_remote(&orchestrator).map_err(|error| error.to_string());
    let fetched = fetch_remote(&orchestrator).map_err(|error| error.to_string());

    let expired = "Dein Zugang zu GitHub ist abgelaufen. Melde dich neu an.".to_string();
    assert_eq!(pushed, Err(expired.clone()));
    assert_eq!(fetched, Err(expired));
    // Basic with x-access-token:gho_test-token.
    assert!(
        server
            .authorizations()
            .contains(&"Basic eC1hY2Nlc3MtdG9rZW46Z2hvX3Rlc3QtdG9rZW4=".to_string()),
        "the token should have gone along: {:?}",
        server.authorizations()
    );
}

#[test]
fn after_a_refused_token_the_account_is_forgotten_so_that_konten_offers_the_sign_in() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let server = RefusingServer::start();
    let host = FakeRemoteHost::new()
        .serving(&server.prefix())
        .with_account(TOKEN, octocat());
    let (orchestrator, store) = with_host(&user_data, host);
    store.write("github", &ApiKey::new(TOKEN)).unwrap();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    committed_project_with_a_wall(&orchestrator, &folder, &server.address());
    let before = github_account(&orchestrator);
    // GitHub has withdrawn the token meanwhile: it no longer knows its account.
    orchestrator
        .lock()
        .unwrap()
        .set_remote_host(Arc::new(FakeRemoteHost::new().serving(&server.prefix())));

    let pushed = push_remote(&orchestrator).map_err(|error| error.to_string());
    let after = github_account(&orchestrator).map_err(|error| error.to_string());

    let expired = "Dein Zugang zu GitHub ist abgelaufen. Melde dich neu an.".to_string();
    assert_eq!(before, Ok(Some(octocat_account())));
    assert_eq!(pushed, Err(expired.clone()));
    assert_eq!(after, Err(expired));
}

#[test]
fn the_token_goes_to_no_address_of_another_host() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let server = RefusingServer::start();
    let host = FakeRemoteHost::new().serving("https://github.com/");
    let (orchestrator, store) = with_host(&user_data, host);
    store.write("github", &ApiKey::new(TOKEN)).unwrap();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    committed_project_with_a_wall(&orchestrator, &folder, &server.address());

    let pushed = push_remote(&orchestrator);

    assert!(pushed.is_err());
    assert_eq!(server.authorizations(), Vec::<String>::new());
}

#[test]
fn pull_and_cloning_from_the_host_go_with_the_token() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let server = RefusingServer::start();
    let host = FakeRemoteHost::new().serving(&server.prefix());
    let (orchestrator, store) = with_host(&user_data, host);
    store.write("github", &ApiKey::new(TOKEN)).unwrap();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    committed_project_with_a_wall(&orchestrator, &folder, &server.address());
    track_origin_main(&folder);
    let second = ProjectFixture::empty_folder("Zweiter Rechner");

    let pulled = pull_remote(&orchestrator, None).map_err(|error| error.to_string());
    let pulls = server.authorizations().len();
    let cloned = clone_project(&orchestrator, &server.address(), second.path())
        .map_err(|error| error.to_string());

    let expired = "Dein Zugang zu GitHub ist abgelaufen. Melde dich neu an.".to_string();
    assert_eq!(pulled.map(|_| ()), Err(expired.clone()));
    assert_eq!(cloned.map(|_| ()), Err(expired));
    let token = "Basic eC1hY2Nlc3MtdG9rZW46Z2hvX3Rlc3QtdG9rZW4=".to_string();
    let authorizations = server.authorizations();
    assert!(
        authorizations[..pulls].contains(&token) && authorizations[pulls..].contains(&token),
        "the token should have gone along with both: {authorizations:?}"
    );
}

#[test]
fn the_repositories_of_the_account_are_listed() {
    let user_data = UserDataFolder::new();
    let host = FakeRemoteHost::new()
        .with_account(TOKEN, octocat())
        .with_repository(host_repository(
            "octocat/musterhaus",
            "https://github.com/octocat/musterhaus.git",
        ))
        .with_repository(host_repository(
            "architekten-bund/rathaus",
            "https://github.com/architekten-bund/rathaus.git",
        ));
    let (orchestrator, store) = with_host(&user_data, host);
    store.write("github", &ApiKey::new(TOKEN)).unwrap();

    let repositories = github_repositories(&orchestrator);

    assert_eq!(
        repositories,
        Ok(vec![
            GithubRepository {
                name: "octocat/musterhaus".to_string(),
                address: "https://github.com/octocat/musterhaus.git".to_string(),
                page: "https://github.com/octocat/musterhaus".to_string(),
                private: true,
            },
            GithubRepository {
                name: "architekten-bund/rathaus".to_string(),
                address: "https://github.com/architekten-bund/rathaus.git".to_string(),
                page: "https://github.com/architekten-bund/rathaus".to_string(),
                private: true,
            },
        ])
    );
}

#[test]
fn without_a_token_the_repositories_need_the_sign_in() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _) = with_host(&user_data, FakeRemoteHost::new());

    let repositories = github_repositories(&orchestrator);

    assert_eq!(
        repositories.map_err(|error| error.to_string()),
        Err("Melde dich zuerst bei GitHub an.".to_string())
    );
}

#[test]
fn a_new_repository_is_created_under_the_account_and_the_project_connected_and_pushed() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let place = ProjectFixture::empty_folder("github");
    let musterhaus = bare_repository(&place, "Musterhaus.git");
    let host = FakeRemoteHost::new()
        .with_account(TOKEN, octocat())
        .creating_repositories_at(&format!("{}/", address_of(place.path())));
    let (orchestrator, store) = with_host(&user_data, host);
    store.write("github", &ApiKey::new(TOKEN)).unwrap();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    committed_project(&orchestrator, &folder);

    let branches = connect_new_github_repository(&orchestrator, "Musterhaus", true).unwrap();

    let address = format!("{}/Musterhaus.git", address_of(place.path()));
    let created = github_repositories(&orchestrator).unwrap();
    assert_eq!(
        created
            .iter()
            .map(|repository| (
                repository.name.as_str(),
                repository.address.as_str(),
                repository.private
            ))
            .collect::<Vec<_>>(),
        [("octocat/Musterhaus", address.as_str(), true)]
    );
    assert_eq!(
        orchestrator.lock().unwrap().remote(),
        Ok(Some(ProjectRemote {
            address: address.clone(),
            page: Some(RemotePage {
                name: "octocat/Musterhaus".to_string(),
                url: "https://github.com/octocat/Musterhaus".to_string(),
            }),
        }))
    );
    let main = branches
        .iter()
        .find(|branch| branch.name == "main")
        .unwrap();
    assert_eq!(
        main.upstream
            .as_ref()
            .map(|upstream| upstream.name.as_str()),
        Some("origin/main")
    );
    let remote = Repository::open_bare(&musterhaus).unwrap();
    assert_eq!(
        remote
            .find_reference("refs/heads/main")
            .unwrap()
            .target()
            .map(|id| id.to_string()),
        main.commit_id
    );
}

#[test]
fn a_name_the_account_has_already_is_refused_and_nothing_is_connected() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let host = FakeRemoteHost::new()
        .with_account(TOKEN, octocat())
        .with_repository(host_repository(
            "octocat/Musterhaus",
            "https://github.com/octocat/Musterhaus.git",
        ));
    let (orchestrator, store) = with_host(&user_data, host);
    store.write("github", &ApiKey::new(TOKEN)).unwrap();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    committed_project(&orchestrator, &folder);

    let connected = connect_new_github_repository(&orchestrator, "Musterhaus", true);

    assert_eq!(
        connected.map_err(|error| error.to_string()),
        Err(
            "Ein Repository „Musterhaus“ gibt es unter deinem Konto schon. Wähle einen anderen Namen."
                .to_string()
        )
    );
    assert_eq!(orchestrator.lock().unwrap().remote(), Ok(None));
}

#[test]
fn an_empty_repository_of_the_list_is_connected_and_one_with_commits_refused() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let place = ProjectFixture::empty_folder("github");
    let empty = bare_repository(&place, "leer.git");
    let full = bare_repository(&place, "voll.git");
    commit_a_readme(&full);
    let (empty, full) = (address_of(&empty), address_of(&full));
    let host = FakeRemoteHost::new()
        .with_account(TOKEN, octocat())
        .with_repository(host_repository("octocat/voll", &full))
        .with_repository(host_repository("octocat/leer", &empty));
    let (orchestrator, store) = with_host(&user_data, host);
    store.write("github", &ApiKey::new(TOKEN)).unwrap();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    committed_project(&orchestrator, &folder);
    let listed = github_repositories(&orchestrator).unwrap();

    let refused =
        connect_remote(&orchestrator, &listed[0].address).map_err(|error| error.to_string());
    let connected = connect_remote(&orchestrator, &listed[1].address);

    assert_eq!(
        refused,
        Err("Das Repository ist nicht leer. Wähle ein leeres oder lege ein neues an.".to_string())
    );
    assert!(connected.is_ok(), "{connected:?}");
    assert_eq!(
        orchestrator
            .lock()
            .unwrap()
            .remote()
            .unwrap()
            .map(|remote| remote.address),
        Some(empty)
    );
}

/// An orchestrator with the host `host` and a keychain in memory, which is returned as well.
fn with_host(
    user_data: &UserDataFolder,
    host: FakeRemoteHost,
) -> (Mutex<Orchestrator>, Arc<MemorySecretStore>) {
    with_shared_host(user_data, Arc::new(host))
}

/// [`with_host`] with a host the test keeps as well, to see what it was asked.
fn with_shared_host(
    user_data: &UserDataFolder,
    host: Arc<FakeRemoteHost>,
) -> (Mutex<Orchestrator>, Arc<MemorySecretStore>) {
    let store = Arc::new(MemorySecretStore::new());
    let mut orchestrator = support::orchestrator(user_data);
    orchestrator.set_secret_store(store.clone());
    orchestrator.set_remote_host(host);
    (Mutex::new(orchestrator), store)
}

/// A new project in `folder` with a wall in its first Model Commit on `main`, connected
/// with the Remote at `address` without asking it.
fn committed_project_with_a_wall(
    orchestrator: &Mutex<Orchestrator>,
    folder: &ProjectFixture,
    address: &str,
) {
    let mut orchestrator = orchestrator.lock().unwrap();
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
            .unwrap(),
    );
    orchestrator.model_commit("Erste Wand", "").unwrap();
    Repository::open(folder.path())
        .unwrap()
        .remote("origin", address)
        .unwrap();
}

/// A new project in `folder` with a wall in its first Model Commit on `main`, without a
/// Remote.
fn committed_project(orchestrator: &Mutex<Orchestrator>, folder: &ProjectFixture) {
    let mut orchestrator = orchestrator.lock().unwrap();
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
            .unwrap(),
    );
    orchestrator.model_commit("Erste Wand", "").unwrap();
}

/// Makes `origin/main`, at the commit of `main`, the Upstream of `main` in `folder`, as after
/// a Push the server here cannot take.
fn track_origin_main(folder: &ProjectFixture) {
    let repository = Repository::open(folder.path()).unwrap();
    let head = repository.head().unwrap().target().unwrap();
    repository
        .reference("refs/remotes/origin/main", head, true, "Test")
        .unwrap();
    repository
        .find_branch("main", BranchType::Local)
        .unwrap()
        .set_upstream(Some("origin/main"))
        .unwrap();
}

/// A new empty bare repository `name` in `place`, as GitHub makes one: its `HEAD` names
/// `main`. Its path.
fn bare_repository(place: &ProjectFixture, name: &str) -> PathBuf {
    let path = place.path().join(name);
    Repository::init_opts(
        &path,
        RepositoryInitOptions::new().bare(true).initial_head("main"),
    )
    .unwrap();
    path
}

/// A first commit on `main` of the bare repository at `path` with one file.
fn commit_a_readme(path: &Path) {
    let repository = Repository::open_bare(path).unwrap();
    let blob = repository.blob(b"Nur ein Text").unwrap();
    let mut builder = repository.treebuilder(None).unwrap();
    builder.insert("README.md", blob, 0o100644).unwrap();
    let tree = repository.find_tree(builder.write().unwrap()).unwrap();
    let author = Signature::now("Max", "max@example.com").unwrap();
    repository
        .commit(
            Some("refs/heads/main"),
            &author,
            &author,
            "Text",
            &tree,
            &[],
        )
        .unwrap();
}

/// The path `path` as the address of a Remote.
fn address_of(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// The private repository `name` of the fake at `address`, with its page on GitHub.
fn host_repository(name: &str, address: &str) -> HostRepository {
    HostRepository {
        name: name.to_string(),
        address: address.to_string(),
        page: format!("https://github.com/{name}"),
        private: true,
    }
}

fn token() -> AccessToken {
    AccessToken::new(TOKEN)
}

fn octocat() -> HostAccount {
    HostAccount {
        login: "octocat".to_string(),
        name: Some("The Octocat".to_string()),
    }
}

fn octocat_account() -> GithubAccount {
    GithubAccount {
        login: "octocat".to_string(),
        name: Some("The Octocat".to_string()),
    }
}

fn failed(message: &str) -> GithubSignInStatus {
    GithubSignInStatus::Failed {
        message: message.to_string(),
    }
}

/// A Git server over HTTP on `127.0.0.1` that answers every request with 401 and Basic, as
/// GitHub answers a refused token, and keeps the header `Authorization` of each.
struct RefusingServer {
    port: u16,
    authorizations: Arc<Mutex<Vec<String>>>,
}

impl RefusingServer {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let authorizations = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&authorizations);
        thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                let Ok(reading) = stream.try_clone() else {
                    continue;
                };
                // The requests of the advertisement have no body.
                for line in BufReader::new(reading).lines() {
                    let Ok(line) = line else { break };
                    if line.is_empty() {
                        break;
                    }
                    if let Some((name, value)) = line.split_once(':')
                        && name.eq_ignore_ascii_case("authorization")
                    {
                        kept.lock().unwrap().push(value.trim().to_string());
                    }
                }
                let _ = stream.write_all(
                    b"HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Basic realm=\"GitHub\"\r\n\
                      Content-Length: 0\r\nConnection: close\r\n\r\n",
                );
            }
        });
        Self {
            port,
            authorizations,
        }
    }

    /// The start of every address on the server.
    fn prefix(&self) -> String {
        format!("http://127.0.0.1:{}/", self.port)
    }

    fn address(&self) -> String {
        format!("{}musterhaus.git", self.prefix())
    }

    fn authorizations(&self) -> Vec<String> {
        self.authorizations.lock().unwrap().clone()
    }
}
