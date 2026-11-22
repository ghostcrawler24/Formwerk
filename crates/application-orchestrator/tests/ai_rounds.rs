//! Höchstzahl der Runden eines KI-Auftrags (#452) at Seam B (ADR 0001): der Auftrag trägt sie
//! (`maxRounds`), ohne Angabe gilt der Standard 10; die Meldung beim Erreichen nennt die
//! Zahl. Die Einstellung des Nutzers liegt im user-lokalen Ordner, nie im Projekt.

use std::sync::{Arc, Mutex};

use ai_provider::ScriptedProvider;
use application_orchestrator::Orchestrator;
use application_orchestrator::ai::{
    AiCancel, AiChatLine, AiMode, AiOrder, AiOrderEnd, AiOrderStatus, DEFAULT_MAX_ROUNDS,
    run_ai_order,
};

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, folder_contents, orchestrator_with};

/// A script in which the AI calls a tool `calls` times and only then answers.
fn endless(calls: usize) -> Arc<ScriptedProvider> {
    let call = r#"{ "toolCalls": [{ "name": "overview", "arguments": {} }] }"#;
    let mut answers = vec![call; calls];
    answers.push(r#"{ "text": "Fertig." }"#);
    Arc::new(ScriptedProvider::from_json(&format!("[{}]", answers.join(","))).unwrap())
}

fn open_with(
    user_data: &UserDataFolder,
    provider: Arc<ScriptedProvider>,
) -> (Mutex<Orchestrator>, ProjectFixture) {
    let project = support::fixture_project("valid-wall-hosted-opening");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator.add_ai_provider("fake", "Fake", provider);
    (Mutex::new(orchestrator), project)
}

fn order(max_rounds: Option<u32>) -> AiOrder {
    AiOrder {
        text: "Lies alles.".to_string(),
        mode: AiMode::Ask,
        provider: None,
        model: None,
        max_rounds,
    }
}

fn run(orchestrator: &Mutex<Orchestrator>, order: &AiOrder) -> AiOrderEnd {
    run_ai_order(orchestrator, order, &AiCancel::new())
}

fn last_line(end: &AiOrderEnd) -> String {
    match end.lines.last() {
        Some(AiChatLine::System { text, .. }) => text.clone(),
        other => panic!("the last line should be a system line, is {other:?}"),
    }
}

#[test]
fn an_order_with_max_rounds_3_ends_after_exactly_3_rounds() {
    let user_data = UserDataFolder::new();
    let provider = endless(20);
    let (orchestrator, _project) = open_with(&user_data, provider.clone());

    let end = run(&orchestrator, &order(Some(3)));

    assert_eq!(end.status, AiOrderStatus::Failed);
    assert_eq!(provider.requests().len(), 3);
    assert_eq!(
        last_line(&end),
        "Die KI hat nach 3 Runden noch keine Antwort gegeben."
    );
}

#[test]
fn an_order_without_max_rounds_ends_after_the_standard_of_10() {
    let user_data = UserDataFolder::new();
    let provider = endless(20);
    let (orchestrator, _project) = open_with(&user_data, provider.clone());

    let end = run(&orchestrator, &order(None));

    assert_eq!(DEFAULT_MAX_ROUNDS, 10);
    assert_eq!(end.status, AiOrderStatus::Failed);
    assert_eq!(provider.requests().len(), 10);
    assert!(last_line(&end).contains("nach 10 Runden"), "{end:?}");
}

#[test]
fn an_order_with_max_rounds_15_runs_beyond_the_10th_round() {
    let user_data = UserDataFolder::new();
    let provider = endless(12);
    let (orchestrator, _project) = open_with(&user_data, provider.clone());

    let end = run(&orchestrator, &order(Some(15)));

    assert_eq!(end.status, AiOrderStatus::Answered);
    assert_eq!(provider.requests().len(), 13);
}

#[test]
fn max_rounds_of_an_order_is_held_between_1_and_100() {
    let user_data = UserDataFolder::new();
    let provider = endless(150);
    let (orchestrator, _project) = open_with(&user_data, provider.clone());

    run(&orchestrator, &order(Some(0)));
    assert_eq!(provider.requests().len(), 1);
    let end = run(&orchestrator, &order(Some(500)));
    assert_eq!(provider.requests().len(), 101);
    assert!(last_line(&end).contains("nach 100 Runden"), "{end:?}");
}

#[test]
fn the_setting_of_the_user_lies_in_the_user_folder_and_survives_a_restart() {
    let user_data = UserDataFolder::new();
    let (orchestrator, project) = open_with(&user_data, endless(0));
    let in_the_project = folder_contents(project.path());
    assert_eq!(
        orchestrator.lock().unwrap().ai_max_rounds(),
        DEFAULT_MAX_ROUNDS
    );

    let set = orchestrator.lock().unwrap().set_ai_max_rounds(25).unwrap();

    assert_eq!(set, 25);
    let (restarted, _other) = open_with(&user_data, endless(0));
    assert_eq!(restarted.lock().unwrap().ai_max_rounds(), 25);
    assert_eq!(folder_contents(project.path()), in_the_project);
}

#[test]
fn a_value_outside_1_to_100_is_not_taken_over() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open_with(&user_data, endless(0));
    orchestrator.lock().unwrap().set_ai_max_rounds(7).unwrap();

    for rounds in [0, 101] {
        assert!(
            orchestrator
                .lock()
                .unwrap()
                .set_ai_max_rounds(rounds)
                .is_err(),
            "{rounds} should be refused"
        );
    }

    assert_eq!(orchestrator.lock().unwrap().ai_max_rounds(), 7);
}
