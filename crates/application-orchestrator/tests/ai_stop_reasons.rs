//! An answer that ends without text and without a tool call (#566) at Seam B (ADR 0001): the
//! models that always think can use up the limit of the output before they write, and a
//! provider may refuse; the chat says so instead of staying silent.

use std::sync::{Arc, Mutex};

use ai_provider::ScriptedProvider;
use application_orchestrator::ai::{
    AiCancel, AiChatLine, AiMode, AiOrder, AiOrderStatus, run_ai_order,
};

mod support;
use support::{FakeEngine, UserDataFolder, orchestrator_with};

fn answer(script: &str) -> (AiOrderStatus, Vec<AiChatLine>) {
    let project = support::fixture_project("valid-wall-hosted-opening");
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator.add_ai_provider(
        "claude",
        "Claude",
        Arc::new(ScriptedProvider::from_json(script).unwrap()),
    );
    let order = AiOrder {
        max_rounds: None,
        text: "Wie dick ist die Wand?".to_string(),
        mode: AiMode::Ask,
        provider: None,
        model: None,
    };
    let end = run_ai_order(&Mutex::new(orchestrator), &order, &AiCancel::new());
    (end.status, end.lines)
}

#[test]
fn an_answer_cut_off_before_any_text_is_a_failed_order_with_a_reason() {
    for (stop_reason, word) in [("maxTokens", "Ausgabelimit"), ("other", "abgelehnt")] {
        let script = format!(r#"[{{ "stopReason": "{stop_reason}" }}]"#);

        let (status, lines) = answer(&script);

        assert_eq!(status, AiOrderStatus::Failed, "{stop_reason}");
        assert!(
            matches!(lines.last(), Some(AiChatLine::System { ok: false, text }) if text.contains(word)),
            "{lines:?}"
        );
    }
}

#[test]
fn text_cut_off_at_the_limit_is_shown_and_named_as_cut_off() {
    let (status, lines) = answer(r#"[{ "text": "Die Wand", "stopReason": "maxTokens" }]"#);

    assert_eq!(status, AiOrderStatus::Answered);
    assert!(
        matches!(lines.last(), Some(AiChatLine::System { ok: false, text }) if text.contains("Ausgabelimit")),
        "{lines:?}"
    );
}
