//! Modellwahl, Standardmodell und Chatverlauf (#220) at Seam B (ADR 0001): the provider and
//! the model of an order go into the request to the adapter; each adapter ships a list of
//! models, and the user sets a standard model per provider; the chat of a project is
//! saved and loaded again. Standard models and chats lie in the user-local folder, never in
//! the project.

use std::fs;
use std::sync::{Arc, Mutex};

use ai_provider::{
    AiError, AiProvider, AiRequest, AiResponse, ModelInfo, ModelList, ScriptedProvider,
};
use application_orchestrator::Orchestrator;
use application_orchestrator::ai::{
    AiCancel, AiChatLine, AiChatRecord, AiMode, AiModel, AiOrder, run_ai_order,
};

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, folder_contents, orchestrator_with};

/// A provider with a list of models that answers like its script.
struct ListedProvider {
    script: Arc<ScriptedProvider>,
    models: ModelList,
}

impl AiProvider for ListedProvider {
    fn send(&self, request: &AiRequest) -> Result<AiResponse, AiError> {
        self.script.send(request)
    }

    fn models(&self) -> ModelList {
        self.models.clone()
    }
}

fn model(id: &str, name: &str, images: bool, pdfs: bool) -> ModelInfo {
    ModelInfo {
        id: id.to_string(),
        name: name.to_string(),
        images,
        pdfs,
    }
}

/// A provider with the models „Groß“ (the standard, reads pictures and PDFs) and „Klein“
/// (pictures only), listed on 2026-10-01.
fn listed(script: &str) -> (ListedProvider, Arc<ScriptedProvider>) {
    let script = Arc::new(ScriptedProvider::from_json(script).unwrap());
    let provider = ListedProvider {
        script: script.clone(),
        models: ModelList {
            as_of: "2026-10-01".to_string(),
            models: vec![
                model("gross-1", "Groß", true, true),
                model("klein-1", "Klein", true, false),
            ],
        },
    };
    (provider, script)
}

/// A new orchestrator over `user_data` with the project `name` open and the providers
/// `fake` (no models) and `listed` („Gelistet“, over `provider`).
fn open(
    user_data: &UserDataFolder,
    project: &str,
    provider: ListedProvider,
) -> (Mutex<Orchestrator>, ProjectFixture) {
    let project = support::fixture_project(project);
    let mut orchestrator = orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.open_project(project.path()).unwrap();
    let fake = ScriptedProvider::from_json("[]").unwrap();
    orchestrator.add_ai_provider("fake", "Fake", Arc::new(fake));
    orchestrator.add_ai_provider("listed", "Gelistet", Arc::new(provider));
    (Mutex::new(orchestrator), project)
}

fn lines(texts: &[&str]) -> Vec<AiChatLine> {
    texts
        .iter()
        .enumerate()
        .map(|(position, text)| {
            if position % 2 == 0 {
                AiChatLine::User {
                    text: text.to_string(),
                    mode: None,
                }
            } else {
                AiChatLine::Ai {
                    text: text.to_string(),
                }
            }
        })
        .collect()
}

#[test]
fn the_chosen_provider_and_model_go_into_the_request_to_the_adapter() {
    let user_data = UserDataFolder::new();
    let (provider, script) = listed(r#"[{ "text": "Klein antwortet." }]"#);
    let (orchestrator, _project) = open(&user_data, "valid-wall-hosted-opening", provider);

    let order = AiOrder {
        max_rounds: None,
        text: "Hallo?".to_string(),
        mode: AiMode::Ask,
        provider: Some("listed".to_string()),
        model: Some("klein-1".to_string()),
    };
    run_ai_order(&orchestrator, &order, &AiCancel::new());

    let requests = script.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].model.as_deref(), Some("klein-1"));
}

#[test]
fn each_adapter_lists_its_models_and_the_standard_model_is_the_first_unless_the_user_chose() {
    let user_data = UserDataFolder::new();
    let (provider, _script) = listed("[]");
    let (orchestrator, _project) = open(&user_data, "valid-wall-hosted-opening", provider);

    let providers = orchestrator.lock().unwrap().ai_providers();

    assert_eq!(
        providers.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(),
        ["fake", "listed"]
    );
    // The fake ships no model: an order without one gets the provider's own standard.
    assert_eq!(providers[0].models, []);
    assert_eq!(providers[0].default_model, "");
    let listed = &providers[1];
    assert_eq!(listed.name, "Gelistet");
    assert_eq!(listed.models_as_of, "2026-10-01");
    assert_eq!(
        listed.models,
        [
            AiModel {
                id: "gross-1".to_string(),
                name: "Groß".to_string(),
                images: true,
                pdfs: true,
            },
            AiModel {
                id: "klein-1".to_string(),
                name: "Klein".to_string(),
                images: true,
                pdfs: false,
            },
        ]
    );
    assert_eq!(listed.default_model, "gross-1");
}

#[test]
fn the_standard_model_of_a_provider_lies_in_the_user_folder_and_is_free_text() {
    let user_data = UserDataFolder::new();
    let (provider, _script) = listed("[]");
    let (orchestrator, project) = open(&user_data, "valid-wall-hosted-opening", provider);
    let in_the_project = folder_contents(project.path());

    let set = orchestrator
        .lock()
        .unwrap()
        .set_default_model("listed", Some("klein-1"))
        .unwrap();
    // A name that is not in the list is allowed: the provider decides whether it knows it.
    let free = orchestrator
        .lock()
        .unwrap()
        .set_default_model("fake", Some("  mein-modell  "))
        .unwrap();

    assert_eq!(set.default_model, "klein-1");
    assert_eq!(free.default_model, "mein-modell");
    // After a restart (a new orchestrator over the same folder) the choice is still there.
    let (provider, _script) = listed("[]");
    let (restarted, _other) = open(&user_data, "valid-wall-hosted-opening", provider);
    let providers = restarted.lock().unwrap().ai_providers();
    assert_eq!(providers[0].default_model, "mein-modell");
    assert_eq!(providers[1].default_model, "klein-1");
    // Without a name the standard of the adapter is back.
    let reset = restarted
        .lock()
        .unwrap()
        .set_default_model("listed", None)
        .unwrap();
    assert_eq!(reset.default_model, "gross-1");
    // Nothing of it in the project.
    assert_eq!(folder_contents(project.path()), in_the_project);
    assert!(
        fs::read_dir(user_data.path()).unwrap().next().is_some(),
        "the choice should lie in the user folder"
    );
}

#[test]
fn an_unknown_provider_has_no_standard_model_to_set() {
    let user_data = UserDataFolder::new();
    let (provider, _script) = listed("[]");
    let (orchestrator, _project) = open(&user_data, "valid-wall-hosted-opening", provider);

    let result = orchestrator
        .lock()
        .unwrap()
        .set_default_model("nirgends", Some("x"));

    assert!(result.is_err());
}

#[test]
fn the_chat_of_a_project_is_saved_in_the_user_folder_and_loaded_after_a_restart() {
    let user_data = UserDataFolder::new();
    let (provider, _script) = listed("[]");
    let (orchestrator, project) = open(&user_data, "valid-wall-hosted-opening", provider);
    let in_the_project = folder_contents(project.path());
    assert_eq!(
        orchestrator.lock().unwrap().ai_chat().unwrap(),
        AiChatRecord::default(),
        "a project without a chat has an empty one"
    );

    let chat = AiChatRecord {
        provider: Some("listed".to_string()),
        model: Some("klein-1".to_string()),
        lines: lines(&[
            "Wie dick ist die Wand?",
            "0,24 m.",
            "Und das Fenster?",
            "1,2 m.",
        ]),
        ..AiChatRecord::default()
    };
    orchestrator.lock().unwrap().save_ai_chat(&chat).unwrap();

    let (provider, _script) = listed("[]");
    let (restarted, _same_project) = open(&user_data, "valid-wall-hosted-opening", provider);
    let loaded = restarted.lock().unwrap().ai_chat().unwrap();
    // The ID and the beginning are given with the first save (#281).
    assert!(loaded.id.is_some());
    assert_eq!(
        AiChatRecord {
            id: None,
            started: None,
            ..loaded
        },
        chat
    );
    // The project folder got no file for it.
    assert_eq!(folder_contents(project.path()), in_the_project);
    // The chat of another project is another.
    let (provider, _script) = listed("[]");
    let (other, _other_project) = open(&user_data, "valid-two-storeys", provider);
    assert_eq!(
        other.lock().unwrap().ai_chat().unwrap(),
        AiChatRecord::default()
    );
}

#[test]
fn a_new_chat_replaces_the_saved_one_and_an_unreadable_file_gives_an_empty_chat() {
    let user_data = UserDataFolder::new();
    let (provider, _script) = listed("[]");
    let (orchestrator, _project) = open(&user_data, "valid-wall-hosted-opening", provider);
    let chat = AiChatRecord {
        provider: None,
        model: None,
        lines: lines(&["Hallo?", "Hallo."]),
        ..AiChatRecord::default()
    };
    orchestrator.lock().unwrap().save_ai_chat(&chat).unwrap();

    // Neuer Chat begins an empty one (#281).
    orchestrator.lock().unwrap().new_ai_chat().unwrap();
    assert_eq!(
        orchestrator.lock().unwrap().ai_chat().unwrap(),
        AiChatRecord::default()
    );

    // A file that is no chat is no reason to fail.
    orchestrator.lock().unwrap().save_ai_chat(&chat).unwrap();
    for (name, _) in folder_contents(&user_data.path()) {
        if name.ends_with(".json") {
            fs::write(user_data.path().join(&name), "{ kaputt").unwrap();
        }
    }
    assert_eq!(
        orchestrator.lock().unwrap().ai_chat().unwrap(),
        AiChatRecord::default()
    );
}

#[test]
fn without_an_open_project_there_is_no_chat() {
    let user_data = UserDataFolder::new();
    let orchestrator = orchestrator_with(FakeEngine::new(), &user_data);

    assert!(orchestrator.ai_chat().is_err());
    assert!(orchestrator.save_ai_chat(&AiChatRecord::default()).is_err());
    assert!(orchestrator.new_ai_chat().is_err());
}
