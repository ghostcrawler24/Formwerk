//! The scripted fake provider (`ScriptedProvider`) at its public interface: the tests and
//! the end-to-end demo of the orchestrator play their orders to it.

use ai_provider::{AiProvider, AiRequest, ScriptedProvider};

fn request(system: &str) -> AiRequest {
    AiRequest {
        model: None,
        system: system.to_string(),
        stable_system_len: 0,
        messages: Vec::new(),
        tools: Vec::new(),
        key: None,
        address: None,
    }
}

#[test]
fn an_answer_can_say_the_system_text_it_got() {
    let provider = ScriptedProvider::from_json(r#"[{ "echoSystem": true }, { "text": "fest" }]"#)
        .expect("a valid script");

    let echoed = provider
        .send(&request("Übersicht: Wand mit Eingang"))
        .unwrap();
    let fixed = provider.send(&request("anderer Text")).unwrap();

    assert_eq!(echoed.text, "Übersicht: Wand mit Eingang");
    assert_eq!(fixed.text, "fest");
}

#[test]
fn an_answer_can_count_tokens_of_the_cache() {
    let provider = ScriptedProvider::from_json(
        r#"[{ "tokens": { "input": 100, "output": 5, "cacheRead": 60, "cacheWrite": 30 } }]"#,
    )
    .expect("a valid script");

    let tokens = provider.send(&request("x")).unwrap().tokens;

    assert_eq!(
        (
            tokens.input,
            tokens.output,
            tokens.cache_read,
            tokens.cache_write
        ),
        (100, 5, 60, 30)
    );
}

#[test]
fn the_system_text_splits_at_the_stable_length_and_nowhere_inside_a_character() {
    let mut split = request("Regeln Übersicht");

    split.stable_system_len = "Regeln ".len();
    assert_eq!(split.system_parts(), ("Regeln ", "Übersicht"));
    split.stable_system_len = "Regeln ".len() + 1;
    assert_eq!(split.system_parts(), ("", "Regeln Übersicht"));
}
