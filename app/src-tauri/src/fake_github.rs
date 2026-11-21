//! The fake GitHub of the end-to-end test of M9 (#416, Seam D in ADR 0001): in a debug build
//! with `FORMWERK_E2E_GITHUB` ([`crate::TestOverrides::github_repository`]), the app has
//! [`FakeRemoteHost`] instead of the GitHub adapter. It is signed in, has exactly the local
//! bare repository the variable names, with the issue „#wall-001 zu dünn“, and puts new
//! repositories next to it; every address in the folder of that repository lies „on GitHub“,
//! so the panel „Git“ links the repository and the tab „Issues“ appears. Git itself pushes to
//! and pulls from the bare repository as from any local Remote.
//!
//! The token lies in a secret store in memory instead of the keychain, so the test neither
//! reads the user's GitHub account nor writes to the keychain; the API keys of the AI that
//! the keychain holds are not there in such a run.

use std::path::{MAIN_SEPARATOR, Path};
use std::sync::Arc;

use ai_provider::{ApiKey, MemorySecretStore, SecretStore, SecretStoreError};
use application_orchestrator::Orchestrator;
use remote_host::{FakeRemoteHost, HostAccount, HostIssue, HostRepository};

/// The entry of the token in the secret store, the one the orchestrator reads.
const KEYCHAIN_ENTRY: &str = "github";

/// The token of the account of the fake.
const TOKEN: &str = "formwerk-e2e-token";

/// The account the app is signed in with.
const LOGIN: &str = "formwerk-e2e";

/// Gives `orchestrator` the fake GitHub with the bare repository at `repository` and signs
/// it in, see the head of this module.
pub(crate) fn sign_in(
    orchestrator: &mut Orchestrator,
    repository: &Path,
) -> Result<(), SecretStoreError> {
    let address = repository.to_string_lossy().into_owned();
    let place = match repository.parent() {
        Some(folder) => format!("{}{MAIN_SEPARATOR}", folder.display()),
        None => String::new(),
    };
    let name = repository
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    let full_name = format!("{LOGIN}/{name}");
    let page = format!("https://github.com/{full_name}");
    let host = FakeRemoteHost::new()
        .with_account(
            TOKEN,
            HostAccount {
                login: LOGIN.to_string(),
                name: Some("Formwerk E2E".to_string()),
            },
        )
        .serving(&place)
        .creating_repositories_at(&place)
        .with_repository(HostRepository {
            name: full_name,
            address: address.clone(),
            page: page.clone(),
            private: true,
        })
        .with_issues(
            &address,
            [HostIssue {
                number: 1,
                title: "#wall-001 zu dünn".to_string(),
                body: "Die Außenwand #wall-001 braucht mehr Dämmung.".to_string(),
                open: true,
                author: LOGIN.to_string(),
                labels: Vec::new(),
                url: format!("{page}/issues/1"),
                created_at: "2026-11-19T08:30:00Z".to_string(),
            }],
        );
    let store = MemorySecretStore::new();
    store.write(KEYCHAIN_ENTRY, &ApiKey::new(TOKEN))?;
    orchestrator.set_secret_store(Arc::new(store));
    orchestrator.set_remote_host(Arc::new(host));
    Ok(())
}
