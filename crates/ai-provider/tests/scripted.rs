//! The scripted fake provider (`ScriptedProvider`) at its public interface: the tests and
//! the end-to-end demo of the orchestrator play their orders to it.

use ai_provider::{AiProvider, AiRequest, ScriptedProvider};

fn request(system: &str) -> AiRequest {
    AiRequest {
        model: None,
        system: system.to_string(),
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
