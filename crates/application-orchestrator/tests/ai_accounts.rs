//! Konten der KI-Anbieter (#218) at Seam B (ADR 0001): the API key of a provider lies in
//! a [`SecretStore`] (here the fake in memory). Without a key, an order to a provider that
//! needs one fails as „kein Key“ with the way to *Einstellungen › Konten* and sends
//! nothing; with a key, the provider gets it, but it never comes back to the UI: the
//! accounts show only whether one is set and its last four characters, and no file of the
//! project or of the app holds it. *Prüfen* sends a short request.

use std::path::Path;
use std::sync::{Arc, Mutex};

use ai_provider::{
    AiError, AiErrorKind, AiProvider, AiRequest, AiResponse, ApiKey, KeyUse, MemorySecretStore,
    ScriptedProvider, SecretStore,
};
use application_orchestrator::Orchestrator;
use application_orchestrator::ai::{
    AiAccount, AiCancel, AiChatLine, AiKeyCheck, AiMode, AiOrder, AiOrderStatus, check_ai_key,
    run_ai_order,
};

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, folder_contents, orchestrator_with};

const KEY: &str = "sk-ant-geheim-0123456789-wxyz";

/// A provider that needs a key, like Claude, and answers like its script.
struct KeyedProvider(Arc<ScriptedProvider>);

impl AiProvider for KeyedProvider {
    fn send(&self, request: &AiRequest) -> Result<AiResponse, AiError> {
        self.0.send(request)
    }

    fn key_use(&self) -> KeyUse {
        KeyUse::Required
    }
}

/// A provider that needs a key and refuses every one.
struct RefusingProvider;

impl AiProvider for RefusingProvider {
    fn send(&self, _request: &AiRequest) -> Result<AiResponse, AiError> {
        Err(AiError::new(AiErrorKind::InvalidKey, "invalid x-api-key"))
    }

    fn key_use(&self) -> KeyUse {
        KeyUse::Required
    }
}

/// An orchestrator with the project `valid-wall-hosted-opening` open, the provider
/// `claude` („Claude“) over the script `script` and before it the fake `fake` that takes no
/// key, and the store of the keys.
fn open_with_claude(
    user_data: &UserDataFolder,
    script: &str,
) -> (
    Mutex<Orchestrator>,
    ProjectFixture,
    Arc<ScriptedProvider>,
    Arc<MemorySecretStore>,
) {
    let project = support::fixture_project("valid-wall-hosted-opening");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.open_project(project.path()).unwrap();
    let script = Arc::new(ScriptedProvider::from_json(script).unwrap());
    let fake = ScriptedProvider::from_json("[]").unwrap();
    orchestrator.add_ai_provider("fake", "Fake", Arc::new(fake));
    orchestrator.add_ai_provider("claude", "Claude", Arc::new(KeyedProvider(script.clone())));
    let store = Arc::new(MemorySecretStore::new());
    orchestrator.set_secret_store(store.clone());
    (Mutex::new(orchestrator), project, script, store)
}

fn ask_claude(text: &str) -> AiOrder {
    AiOrder {
        max_rounds: None,
        text: text.to_string(),
        mode: AiMode::Ask,
        provider: Some("claude".to_string()),
        model: None,
    }
}

/// Whether a file below `folder` (if it exists) holds `text`.
fn some_file_holds(folder: &Path, text: &str) -> bool {
    folder.exists()
        && folder_contents(folder)
            .iter()
            .any(|(_, bytes)| String::from_utf8_lossy(bytes).contains(text))
}

#[test]
fn without_a_key_an_order_fails_as_no_key_with_the_way_to_the_accounts_and_sends_nothing() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project, script, _store) =
        open_with_claude(&user_data, r#"[{ "text": "Nie gesendet." }]"#);

    let end = run_ai_order(&orchestrator, &ask_claude("Hallo?"), &AiCancel::new());

    assert_eq!(end.status, AiOrderStatus::Failed);
    assert_eq!(
        end.lines,
        [AiChatLine::Account {
            text: "Für Claude ist kein API-Key gesetzt (Einstellungen › Konten).".to_string(),
        }]
    );
    assert_eq!(script.requests(), []);
}

#[test]
fn a_set_key_goes_to_the_provider_but_never_back_to_the_ui_or_into_a_file() {
    let user_data = UserDataFolder::new();
    let (orchestrator, project, script, store) =
        open_with_claude(&user_data, r#"[{ "text": "Die Wand ist 0,24 m dick." }]"#);

    let account = orchestrator
        .lock()
        .unwrap()
        .set_ai_key("claude", &format!("  {KEY}\n"))
        .unwrap();
    let end = run_ai_order(&orchestrator, &ask_claude("Wie dick?"), &AiCancel::new());
    let accounts = orchestrator.lock().unwrap().ai_accounts().unwrap();

    let claude = AiAccount {
        provider: "claude".to_string(),
        name: "Claude".to_string(),
        key_required: true,
        key_set: true,
        key_end: "wxyz".to_string(),
        server: None,
    };
    assert_eq!(account, claude);
    // The fake takes no key, so it has no account.
    assert_eq!(accounts, [claude]);
    assert_eq!(end.status, AiOrderStatus::Answered);
    assert_eq!(script.requests()[0].key, Some(ApiKey::new(KEY)));
    assert_eq!(store.read("claude").unwrap(), Some(ApiKey::new(KEY)));

    let to_the_ui = [
        serde_json::to_string(&account).unwrap(),
        serde_json::to_string(&accounts).unwrap(),
        serde_json::to_string(&end).unwrap(),
    ];
    for json in to_the_ui {
        assert!(!json.contains("geheim"), "{json}");
    }
    assert!(!some_file_holds(project.path(), "geheim"));
    assert!(!some_file_holds(&user_data.path(), "geheim"));
}

#[test]
fn removing_the_key_leaves_the_account_without_one() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project, _script, store) = open_with_claude(&user_data, "[]");
    let mut unlocked = orchestrator.lock().unwrap();
    unlocked.set_ai_key("claude", KEY).unwrap();

    let account = unlocked.remove_ai_key("claude").unwrap();

    assert!(!account.key_set);
    assert_eq!(account.key_end, "");
    assert_eq!(store.read("claude").unwrap(), None);
    assert_eq!(unlocked.ai_accounts().unwrap(), [account]);
}

#[test]
fn an_empty_key_or_an_unknown_provider_is_refused() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project, _script, store) = open_with_claude(&user_data, "[]");
    let mut unlocked = orchestrator.lock().unwrap();

    let empty = unlocked.set_ai_key("claude", "   ").unwrap_err();
    let unknown = unlocked.set_ai_key("gemini", KEY).unwrap_err();

    assert_eq!(empty.to_string(), "Der API-Key ist leer.");
    assert_eq!(
        unknown.to_string(),
        "Den KI-Anbieter „gemini“ gibt es nicht."
    );
    assert_eq!(store.read("claude").unwrap(), None);
}

#[test]
fn checking_the_key_sends_a_short_request_and_says_whether_it_works() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project, script, _store) =
        open_with_claude(&user_data, r#"[{ "text": "OK" }]"#);

    let without_key = check_ai_key(&orchestrator, "claude");
    orchestrator
        .lock()
        .unwrap()
        .set_ai_key("claude", KEY)
        .unwrap();
    let works = check_ai_key(&orchestrator, "claude");
    orchestrator
        .lock()
        .unwrap()
        .add_ai_provider("claude", "Claude", Arc::new(RefusingProvider));
    let refused = check_ai_key(&orchestrator, "claude");

    assert_eq!(
        without_key,
        AiKeyCheck {
            ok: false,
            message: "Für Claude ist kein API-Key gesetzt.".to_string(),
        }
    );
    assert_eq!(
        works,
        AiKeyCheck {
            ok: true,
            message: "Claude antwortet, der API-Key funktioniert.".to_string(),
        }
    );
    assert_eq!(
        refused,
        AiKeyCheck {
            ok: false,
            message: "Der Anbieter lehnt den API-Key ab: invalid x-api-key".to_string(),
        }
    );
    let requests = script.requests();
    assert_eq!(requests.len(), 1, "only the check with a key is sent");
    assert_eq!(requests[0].tools, []);
    assert_eq!(requests[0].key, Some(ApiKey::new(KEY)));
}

#[test]
fn a_refused_key_in_an_order_shows_the_way_to_the_accounts() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project, _script, _store) = open_with_claude(&user_data, "[]");
    {
        let mut unlocked = orchestrator.lock().unwrap();
        unlocked.add_ai_provider("claude", "Claude", Arc::new(RefusingProvider));
        unlocked.set_ai_key("claude", KEY).unwrap();
    }

    let end = run_ai_order(&orchestrator, &ask_claude("Hallo?"), &AiCancel::new());

    assert_eq!(end.status, AiOrderStatus::Failed);
    assert_eq!(
        end.lines,
        [AiChatLine::Account {
            text: "Der Anbieter lehnt den API-Key ab: invalid x-api-key".to_string(),
        }]
    );
}
