//! Lokale OpenAI-kompatible Server (#219) at Seam B (ADR 0001): a provider that is a local
//! server (Ollama, LM Studio) has an account with an address and a model name the user
//! types in, kept in the user-local folder and never in the project. The key is optional:
//! an order goes out without one. Address, model and key reach the provider with the
//! request; an order's own model wins over the one of the account.

use std::sync::{Arc, Mutex};

use ai_provider::{AiError, AiProvider, AiRequest, AiResponse, ApiKey, KeyUse, ScriptedProvider};
use application_orchestrator::Orchestrator;
use application_orchestrator::ai::{
    AiAccount, AiCancel, AiKeyCheck, AiMode, AiOrder, AiOrderStatus, AiServer, check_ai_key,
    run_ai_order,
};

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, folder_contents, orchestrator_with};

/// A local server: its key is optional, and it is a server of the user's.
struct LocalServer(Arc<ScriptedProvider>);

impl AiProvider for LocalServer {
    fn send(&self, request: &AiRequest) -> Result<AiResponse, AiError> {
        self.0.send(request)
    }

    fn key_use(&self) -> KeyUse {
        KeyUse::Optional
    }

    fn local_server(&self) -> bool {
        true
    }
}

/// An orchestrator with the project `valid-wall-hosted-opening` open and the provider
/// `local` („OpenAI-kompatibel (experimentell)“) over the script `script`.
fn open_with_local_server(
    user_data: &UserDataFolder,
) -> (Mutex<Orchestrator>, ProjectFixture, Arc<ScriptedProvider>) {
    let project = support::fixture_project("valid-wall-hosted-opening");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.open_project(project.path()).unwrap();
    let script = Arc::new(
        ScriptedProvider::from_json(r#"[{ "text": "Hallo." }, { "text": "Nochmal." }]"#).unwrap(),
    );
    orchestrator.add_ai_provider(
        "local",
        "OpenAI-kompatibel (experimentell)",
        Arc::new(LocalServer(script.clone())),
    );
    (Mutex::new(orchestrator), project, script)
}

fn ask_local(model: Option<&str>) -> AiOrder {
    AiOrder {
        max_rounds: None,
        text: "Hallo?".to_string(),
        mode: AiMode::Ask,
        provider: Some("local".to_string()),
        model: model.map(str::to_string),
    }
}

#[test]
fn the_account_of_a_local_server_has_an_optional_key_and_an_address_and_model_to_type_in() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project, _script) = open_with_local_server(&user_data);

    let accounts = orchestrator.lock().unwrap().ai_accounts().unwrap();

    assert_eq!(
        accounts,
        [AiAccount {
            provider: "local".to_string(),
            name: "OpenAI-kompatibel (experimentell)".to_string(),
            key_required: false,
            key_set: false,
            key_end: String::new(),
            server: Some(AiServer {
                address: String::new(),
                model: String::new(),
            }),
        }]
    );
}

#[test]
fn an_order_without_a_key_and_without_settings_goes_out_with_nothing_of_them() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project, script) = open_with_local_server(&user_data);

    let end = run_ai_order(&orchestrator, &ask_local(None), &AiCancel::new());

    assert_eq!(end.status, AiOrderStatus::Answered);
    let request = &script.requests()[0];
    assert_eq!(
        (&request.key, &request.address, &request.model),
        (&None, &None, &None)
    );
}

#[test]
fn address_and_model_of_the_account_reach_the_provider_and_the_model_of_an_order_wins() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project, script) = open_with_local_server(&user_data);

    let account = orchestrator
        .lock()
        .unwrap()
        .set_ai_server("local", "  http://localhost:1234/v1 ", " llama3.1 ")
        .unwrap();
    orchestrator
        .lock()
        .unwrap()
        .set_ai_key("local", "lokal-0123456789")
        .unwrap();
    run_ai_order(&orchestrator, &ask_local(None), &AiCancel::new());
    run_ai_order(&orchestrator, &ask_local(Some("qwen3")), &AiCancel::new());

    assert_eq!(
        account.server,
        Some(AiServer {
            address: "http://localhost:1234/v1".to_string(),
            model: "llama3.1".to_string(),
        })
    );
    let requests = script.requests();
    assert_eq!(
        requests[0].address.as_deref(),
        Some("http://localhost:1234/v1")
    );
    assert_eq!(requests[0].model.as_deref(), Some("llama3.1"));
    assert_eq!(requests[0].key, Some(ApiKey::new("lokal-0123456789")));
    assert_eq!(requests[1].model.as_deref(), Some("qwen3"));
}

#[test]
fn the_settings_stay_in_the_user_data_folder_and_survive_a_restart_but_never_enter_the_project() {
    let user_data = UserDataFolder::new();
    let (orchestrator, project, _script) = open_with_local_server(&user_data);
    orchestrator
        .lock()
        .unwrap()
        .set_ai_server("local", "http://192.168.0.5:1234/v1", "mistral")
        .unwrap();
    orchestrator
        .lock()
        .unwrap()
        .set_ai_key("local", "lokal-geheim-0123456789")
        .unwrap();

    let mut restarted = orchestrator_with(FakeEngine::new(), &user_data);
    restarted.add_ai_provider(
        "local",
        "OpenAI-kompatibel (experimentell)",
        Arc::new(LocalServer(Arc::new(
            ScriptedProvider::from_json("[]").unwrap(),
        ))),
    );

    assert_eq!(
        restarted.ai_accounts().unwrap()[0].server,
        Some(AiServer {
            address: "http://192.168.0.5:1234/v1".to_string(),
            model: "mistral".to_string(),
        })
    );
    let holds = |folder: &std::path::Path, text: &str| {
        folder_contents(folder)
            .iter()
            .any(|(_, bytes)| String::from_utf8_lossy(bytes).contains(text))
    };
    assert!(holds(&user_data.path(), "192.168.0.5"));
    assert!(!holds(project.path(), "192.168.0.5"));
    assert!(!holds(project.path(), "mistral"));
    // The key is no setting: it lies in the keychain only.
    assert!(!holds(&user_data.path(), "geheim"));
}

#[test]
fn an_address_without_http_and_a_provider_with_a_fixed_address_are_refused() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project, _script) = open_with_local_server(&user_data);
    let mut unlocked = orchestrator.lock().unwrap();
    unlocked.add_ai_provider(
        "claude",
        "Claude",
        Arc::new(ScriptedProvider::from_json("[]").unwrap()),
    );

    let no_scheme = unlocked
        .set_ai_server("local", "localhost:1234", "")
        .unwrap_err();
    let fixed = unlocked
        .set_ai_server("claude", "http://localhost:1234/v1", "")
        .unwrap_err();
    let cleared = unlocked.set_ai_server("local", "", "").unwrap();

    assert_eq!(
        no_scheme.to_string(),
        "Die Adresse muss mit http:// oder https:// beginnen."
    );
    assert_eq!(
        fixed.to_string(),
        "Für „claude“ lassen sich Adresse und Modell nicht einstellen."
    );
    assert_eq!(cleared.server, Some(AiServer::default()));
}

#[test]
fn checking_a_local_server_works_without_a_key_and_uses_its_address_and_model() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project, script) = open_with_local_server(&user_data);
    orchestrator
        .lock()
        .unwrap()
        .set_ai_server("local", "http://localhost:1234/v1", "llama3.1")
        .unwrap();

    let check = check_ai_key(&orchestrator, "local");

    assert_eq!(
        check,
        AiKeyCheck {
            ok: true,
            message: "OpenAI-kompatibel (experimentell) antwortet.".to_string(),
        }
    );
    let request = &script.requests()[0];
    assert_eq!(request.address.as_deref(), Some("http://localhost:1234/v1"));
    assert_eq!(request.model.as_deref(), Some("llama3.1"));
    assert_eq!(request.key, None);
}

#[test]
fn the_standard_model_of_a_local_server_is_the_model_name_typed_in() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project, _script) = open_with_local_server(&user_data);
    let mut unlocked = orchestrator.lock().unwrap();

    let before = unlocked.ai_providers();
    unlocked
        .set_ai_server("local", "http://localhost:1234/v1", "llama3.1")
        .unwrap();
    let after = unlocked.ai_providers();

    assert_eq!(
        (before[0].models.len(), before[0].default_model.as_str()),
        (0, "")
    );
    assert_eq!(after[0].default_model, "llama3.1");
}
