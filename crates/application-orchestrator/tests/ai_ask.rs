//! KI-Chat im Ask Mode (#217) at Seam B (ADR 0001): an order goes to a scripted fake
//! provider ([`ScriptedProvider`], which plays its answers and keeps what it got), with the
//! overview of the model in the context and only reading tools; *Bauteil lesen* gives the
//! parameters of one component. The order runs outside the orchestrator's lock, so another
//! operation runs while the provider works; a cancelled order changes nothing.

use std::sync::{Arc, Mutex, mpsc};
use std::thread;

use ai_provider::{AiError, AiMessage, AiProvider, AiRequest, AiResponse, ScriptedProvider};
use application_orchestrator::ai::{
    AiCancel, AiChatLine, AiMode, AiOrder, AiOrderEnd, AiOrderStatus, run_ai_order,
};
use application_orchestrator::{
    ChangeStatus, NewWall, Orchestrator, ParameterSetting, ParameterValue,
};

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, folder_contents, orchestrator_with};

/// The project `valid-wall-hosted-opening` (wall-001 with window-001 and door-001 in it, on
/// the Storey „Ground Storey“) open in a new orchestrator that has `provider` as its only
/// AI provider.
fn open_with(
    user_data: &UserDataFolder,
    provider: Arc<dyn AiProvider>,
) -> (Mutex<Orchestrator>, ProjectFixture) {
    let project = support::fixture_project("valid-wall-hosted-opening");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator.add_ai_provider("fake", "Fake", provider);
    (Mutex::new(orchestrator), project)
}

fn ask(text: &str) -> AiOrder {
    AiOrder {
        max_rounds: None,
        text: text.to_string(),
        mode: AiMode::Ask,
        provider: None,
        model: None,
    }
}

fn run(orchestrator: &Mutex<Orchestrator>, order: &AiOrder) -> AiOrderEnd {
    run_ai_order(orchestrator, order, &AiCancel::new())
}

fn ai(text: &str) -> AiChatLine {
    AiChatLine::Ai {
        text: text.to_string(),
    }
}

/// The text the provider got as the results of the tools it called, in its last request.
fn tool_results(request: &AiRequest) -> String {
    match request.messages.last() {
        Some(AiMessage::ToolResults { results }) => results
            .iter()
            .map(|result| result.content.as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        other => panic!("the last message should hold tool results, is {other:?}"),
    }
}

#[test]
fn an_order_in_ask_mode_gets_the_answer_with_the_overview_and_its_key_values_in_the_context() {
    let user_data = UserDataFolder::new();
    let provider = Arc::new(
        ScriptedProvider::from_json(r#"[{ "text": "Die Wand hat ein Fenster und eine Tür." }]"#)
            .unwrap(),
    );
    let (orchestrator, _project) = open_with(&user_data, provider.clone());

    let end = run(&orchestrator, &ask("Was steckt in der Wand?"));

    assert_eq!(end.status, AiOrderStatus::Answered);
    assert_eq!(end.lines, [ai("Die Wand hat ein Fenster und eine Tür.")]);
    let requests = provider.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(
        requests[0].messages,
        [AiMessage::User {
            text: "Was steckt in der Wand?".to_string(),
            attachments: Vec::new(),
        }]
    );
    let context = &requests[0].system;
    for overview in [
        "storey-ground",
        "Ground Storey",
        "wall-001",
        "Wall With Hosted Openings",
        "window-001",
        "door-001",
    ] {
        assert!(
            context.contains(overview),
            "the context should name {overview}:\n{context}"
        );
    }
    // #284: the overview has the Kennwerte (a wall's thickness), but not all parameters.
    assert!(context.contains("keyValues"), "{context}");
    assert!(context.contains("0.24"), "{context}");
    for parameter in ["insetOffset", "centerDistanceAlongHost"] {
        assert!(
            !context.contains(parameter),
            "the context should hold no other parameter, holds {parameter}:\n{context}"
        );
    }
}

#[test]
fn read_component_gives_the_parameters_of_the_component() {
    let user_data = UserDataFolder::new();
    let provider = Arc::new(
        ScriptedProvider::from_json(
            r#"[
                { "toolCalls": [{ "name": "read_component", "arguments": { "id": "wall-001" } }] },
                { "text": "Die Wand ist 0,24 m dick." }
            ]"#,
        )
        .unwrap(),
    );
    let (orchestrator, _project) = open_with(&user_data, provider.clone());

    let end = run(&orchestrator, &ask("Wie dick ist #wall-001?"));

    assert_eq!(end.status, AiOrderStatus::Answered);
    assert_eq!(
        end.lines,
        [
            AiChatLine::System {
                ok: true,
                text: "Bauteil wall-001 gelesen".to_string(),
            },
            ai("Die Wand ist 0,24 m dick."),
        ]
    );
    let requests = provider.requests();
    assert_eq!(requests.len(), 2);
    let results = tool_results(&requests[1]);
    assert!(results.contains("\"thickness\""), "{results}");
    assert!(results.contains("0.24"), "{results}");
    assert!(results.contains("\"height\""), "{results}");
}

#[test]
fn reading_an_unknown_component_goes_back_to_the_ai_as_an_error() {
    let user_data = UserDataFolder::new();
    let provider = Arc::new(
        ScriptedProvider::from_json(
            r#"[
                { "toolCalls": [{ "name": "read_component", "arguments": { "id": "wall-099" } }] },
                { "text": "Die Wand gibt es nicht." }
            ]"#,
        )
        .unwrap(),
    );
    let (orchestrator, _project) = open_with(&user_data, provider.clone());

    let end = run(&orchestrator, &ask("Wie dick ist wall-099?"));

    assert_eq!(end.status, AiOrderStatus::Answered);
    assert!(
        matches!(&end.lines[0], AiChatLine::System { ok: false, text } if text.contains("wall-099")),
        "{:?}",
        end.lines
    );
    let Some(AiMessage::ToolResults { results }) = provider.requests()[1].messages.last().cloned()
    else {
        panic!("the second request should end with the tool results");
    };
    assert!(results[0].is_error);
}

#[test]
fn in_ask_mode_only_reading_tools_are_offered_and_no_file_is_written() {
    let user_data = UserDataFolder::new();
    let provider = Arc::new(
        ScriptedProvider::from_json(
            r#"[
                { "toolCalls": [
                    { "name": "overview", "arguments": {} },
                    { "name": "read_component", "arguments": { "id": "wall-001" } }
                ] },
                { "text": "Fertig." }
            ]"#,
        )
        .unwrap(),
    );
    let (orchestrator, project) = open_with(&user_data, provider.clone());
    let before = folder_contents(project.path());

    let end = run(&orchestrator, &ask("Lösche die Tür."));

    assert_eq!(end.status, AiOrderStatus::Answered);
    let offered: Vec<String> = provider.requests()[0]
        .tools
        .iter()
        .map(|tool| tool.name.clone())
        .collect();
    // Selecting changes nothing either (#229), nor does describing a type (#286).
    assert_eq!(
        offered,
        [
            "overview",
            "read_component",
            "select_by_criteria",
            "read_project_file",
            "describe_type",
            "read_help",
            "recall"
        ]
    );
    let results = tool_results(&provider.requests()[1]);
    assert!(results.contains("window-001"), "{results}");
    assert_eq!(folder_contents(project.path()), before);
}

#[test]
fn without_a_provider_the_order_fails_with_a_message() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-wall-hosted-opening");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();

    let end = run(&Mutex::new(orchestrator), &ask("Hallo?"));

    assert_eq!(end.status, AiOrderStatus::Failed);
    assert_eq!(
        end.lines,
        [AiChatLine::System {
            ok: false,
            text: "Es ist kein KI-Anbieter eingerichtet.".to_string(),
        }]
    );
}

/// A provider that answers like `script`, but first says it was reached and waits until
/// the test releases it: the network call of a real provider, held still. Without a release
/// to come, it panics.
struct HeldProvider {
    script: Arc<ScriptedProvider>,
    reached: Mutex<mpsc::Sender<()>>,
    release: Mutex<mpsc::Receiver<()>>,
}

impl AiProvider for HeldProvider {
    fn send(&self, request: &AiRequest) -> Result<AiResponse, AiError> {
        self.reached.lock().unwrap().send(()).unwrap();
        self.release.lock().unwrap().recv().unwrap();
        self.script.send(request)
    }
}

/// A held provider over the script `script`, the script itself (for what it got), the
/// receiver that hears when the provider is reached and the sender that releases it.
fn held(
    script: &str,
) -> (
    Arc<HeldProvider>,
    Arc<ScriptedProvider>,
    mpsc::Receiver<()>,
    mpsc::Sender<()>,
) {
    let script = Arc::new(ScriptedProvider::from_json(script).unwrap());
    let (reached, reached_receiver) = mpsc::channel();
    let (release_sender, release) = mpsc::channel();
    let provider = HeldProvider {
        script: script.clone(),
        reached: Mutex::new(reached),
        release: Mutex::new(release),
    };
    (Arc::new(provider), script, reached_receiver, release_sender)
}

#[test]
fn another_operation_runs_while_an_order_waits_for_the_provider() {
    let user_data = UserDataFolder::new();
    let (provider, _script, reached, release) = held(r#"[{ "text": "Eine Wand." }]"#);
    let (orchestrator, _project) = open_with(&user_data, provider);
    let order = ask("Wie viele Wände gibt es?");

    let (created, end) = thread::scope(|scope| {
        let running = scope.spawn(|| run(&orchestrator, &order));
        reached.recv().unwrap();

        // `try_lock`: an order holding the lock fails here instead of waiting for ever.
        let created = orchestrator.try_lock().ok().map(|mut unlocked| {
            unlocked.create_wall(&NewWall {
                base_storey: "storey-ground".to_string(),
                start: [0.0, 3.0],
                end: [4.0, 3.0],
                parameters: [("height", 2.8), ("thickness", 0.24)]
                    .map(|(key, value)| ParameterSetting {
                        key: key.to_string(),
                        value: Some(ParameterValue::Number(value)),
                    })
                    .to_vec(),
                connections: Default::default(),
            })
        });

        release.send(()).unwrap();
        (created, running.join().unwrap())
    });

    let created = created
        .expect("the order should not hold the lock while the provider works")
        .unwrap();
    assert_eq!(
        created.status,
        ChangeStatus::Accepted,
        "{:?}",
        created.message
    );
    assert_eq!(end.status, AiOrderStatus::Answered);
}

#[test]
fn an_order_cancelled_while_the_provider_works_runs_no_tool_and_changes_nothing() {
    let user_data = UserDataFolder::new();
    let (provider, script, reached, release) = held(
        r#"[
            { "toolCalls": [{ "name": "read_component", "arguments": { "id": "wall-001" } }] },
            { "text": "Nie gesendet." }
        ]"#,
    );
    let (orchestrator, project) = open_with(&user_data, provider);
    let before = folder_contents(project.path());
    let cancel = AiCancel::new();
    let order = ask("Wie dick ist die Wand?");

    let end = thread::scope(|scope| {
        let running = scope.spawn(|| run_ai_order(&orchestrator, &order, &cancel));
        reached.recv().unwrap();
        cancel.cancel();
        release.send(()).unwrap();
        // A second round would wait for a release that never comes, and fail.
        drop(release);
        running.join().unwrap()
    });

    assert_eq!(end.status, AiOrderStatus::Cancelled);
    assert_eq!(
        end.lines,
        [AiChatLine::System {
            ok: false,
            text: "Abgebrochen".to_string(),
        }]
    );
    // Only the one request the order was waiting for: the tool did not run, no second round.
    assert_eq!(script.requests().len(), 1);
    assert_eq!(folder_contents(project.path()), before);
}
