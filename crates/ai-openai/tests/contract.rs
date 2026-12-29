//! Contract of the OpenAI adapter (#219), like the one of the Claude adapter: the adapter is
//! a pure translation around a [`Transport`], and these tests hand it a fake transport with
//! the JSON fixtures under `tests/fixtures/`. No network.
//!
//! - A request with tools, attachments and tool results → the HTTP JSON of the Chat
//!   Completions API; the address of the server lands in the URL, the key in the headers.
//! - The answer with text and with a tool call → [`AiResponse`].
//! - HTTP 401, 429, 500, an unknown model and no connection → the kind of failure.
//! - The local server is the same adapter at another address: the key is optional, the
//!   address of the account wins over the standard one.

use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

use ai_http::{HttpReply, Transport, TransportError};
use ai_openai::{LOCAL_ADDRESS, OpenAiProvider};
use ai_provider::{
    AiAttachment, AiErrorKind, AiMessage, AiProvider, AiRequest, AiTool, AiToolCall, AiToolResult,
    ApiKey, KeyUse, StopReason, TokenUsage,
};
use serde_json::{Value, json};

/// A request the fake transport got.
#[derive(Debug, Clone)]
struct Posted {
    url: String,
    headers: Vec<(String, String)>,
    body: Value,
}

/// A transport that answers every request with `reply` and keeps what it got.
struct FakeTransport {
    reply: Result<HttpReply, TransportError>,
    posted: Mutex<Vec<Posted>>,
}

impl Transport for FakeTransport {
    fn post_json(
        &self,
        url: &str,
        headers: &[(&str, &str)],
        body: &Value,
    ) -> Result<HttpReply, TransportError> {
        self.posted.lock().unwrap().push(Posted {
            url: url.to_string(),
            headers: headers
                .iter()
                .map(|&(name, value)| (name.to_string(), value.to_string()))
                .collect(),
            body: body.clone(),
        });
        self.reply.clone()
    }
}

fn transport(reply: Result<HttpReply, TransportError>) -> Arc<FakeTransport> {
    Arc::new(FakeTransport {
        reply,
        posted: Mutex::new(Vec::new()),
    })
}

fn replying(status: u16, name: &str) -> Arc<FakeTransport> {
    transport(Ok(HttpReply {
        status,
        body: fixture_text(name),
    }))
}

/// OpenAI over a fake transport that answers with the fixture `name` and `status`.
fn openai(status: u16, name: &str) -> (OpenAiProvider, Arc<FakeTransport>) {
    let transport = replying(status, name);
    (OpenAiProvider::openai(transport.clone()), transport)
}

/// A local server over a fake transport that answers with the fixture `name` and `status`.
fn local(status: u16, name: &str) -> (OpenAiProvider, Arc<FakeTransport>) {
    let transport = replying(status, name);
    (
        OpenAiProvider::compatible(transport.clone(), LOCAL_ADDRESS),
        transport,
    )
}

fn fixture_text(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn fixture(name: &str) -> Value {
    serde_json::from_str(&fixture_text(name)).unwrap()
}

/// „Antworte mit OK.“ to the standard model, with a key.
fn short_request() -> AiRequest {
    AiRequest {
        model: None,
        system: String::new(),
        stable_system_len: 0,
        messages: vec![AiMessage::User {
            text: "Antworte mit OK.".to_string(),
            attachments: Vec::new(),
        }],
        tools: Vec::new(),
        key: Some(ApiKey::new("sk-test-1234")),
        address: None,
    }
}

fn header<'a>(posted: &'a Posted, name: &str) -> Option<&'a str> {
    posted
        .headers
        .iter()
        .find(|(other, _)| other.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.as_str())
}

#[test]
fn a_request_with_tools_attachments_and_tool_results_becomes_the_json_of_chat_completions() {
    let (provider, transport) = openai(200, "response_text.json");
    let request = AiRequest {
        model: Some("gpt-5".to_string()),
        system: "Du bist der Assistent von Formwerk.".to_string(),
        stable_system_len: 0,
        messages: vec![
            AiMessage::User {
                text: "Wie dick ist die Wand?".to_string(),
                attachments: vec![
                    AiAttachment::Image {
                        name: "skizze.png".to_string(),
                        media_type: "image/png".to_string(),
                        data: b"PNG".to_vec(),
                    },
                    AiAttachment::Pdf {
                        name: "plan.pdf".to_string(),
                        data: b"%PDF".to_vec(),
                    },
                    AiAttachment::Text {
                        name: "notiz.txt".to_string(),
                        text: "Bestand: EG".to_string(),
                    },
                ],
            },
            AiMessage::Assistant {
                text: "Ich lese die Wand.".to_string(),
                tool_calls: vec![AiToolCall {
                    id: "call_01".to_string(),
                    name: "read_component".to_string(),
                    arguments: json!({ "id": "wall-001" }),
                }],
                provider_content: None,
            },
            AiMessage::ToolResults {
                results: vec![
                    AiToolResult {
                        call_id: "call_01".to_string(),
                        content: r#"{"thickness":0.24}"#.to_string(),
                        is_error: false,
                    },
                    AiToolResult {
                        call_id: "call_02".to_string(),
                        content: "Unbekanntes Bauteil wall-009".to_string(),
                        is_error: true,
                    },
                ],
            },
        ],
        tools: vec![AiTool {
            name: "read_component".to_string(),
            description: "Liest die Parameter eines Bauteils.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": { "id": { "type": "string" } },
                "required": ["id"]
            }),
        }],
        key: Some(ApiKey::new("sk-test-1234")),
        address: None,
    };

    provider.send(&request).unwrap();

    let posted = transport.posted.lock().unwrap()[0].clone();
    assert_eq!(posted.url, "https://api.openai.com/v1/chat/completions");
    assert_eq!(
        header(&posted, "authorization"),
        Some("Bearer sk-test-1234")
    );
    assert_eq!(posted.body, fixture("request_with_tools.json"));
}

#[test]
fn a_request_without_system_text_has_no_system_message_and_openai_gets_its_standard_model() {
    let (provider, transport) = openai(200, "response_text.json");

    provider.send(&short_request()).unwrap();

    assert_eq!(
        transport.posted.lock().unwrap()[0].body,
        json!({
            "model": "gpt-5",
            "messages": [{
                "role": "user",
                "content": [{ "type": "text", "text": "Antworte mit OK." }]
            }]
        })
    );
}

#[test]
fn the_address_of_the_server_lands_in_the_url_and_the_one_of_the_account_wins() {
    let (provider, transport) = local(200, "response_text.json");

    provider.send(&short_request()).unwrap();
    provider
        .send(&AiRequest {
            address: Some(" http://192.168.0.5:1234/v1/ ".to_string()),
            ..short_request()
        })
        .unwrap();
    provider
        .send(&AiRequest {
            address: Some("  ".to_string()),
            ..short_request()
        })
        .unwrap();

    let urls: Vec<String> = transport
        .posted
        .lock()
        .unwrap()
        .iter()
        .map(|posted| posted.url.clone())
        .collect();
    assert_eq!(
        urls,
        [
            "http://localhost:11434/v1/chat/completions",
            "http://192.168.0.5:1234/v1/chat/completions",
            "http://localhost:11434/v1/chat/completions",
        ]
    );
}

#[test]
fn a_local_server_works_without_a_key_and_without_a_model_name_in_the_request() {
    let (provider, transport) = local(200, "response_text.json");
    let request = AiRequest {
        key: None,
        ..short_request()
    };

    provider.send(&request).unwrap();
    provider
        .send(&AiRequest {
            model: Some("llama3.1".to_string()),
            ..short_request()
        })
        .unwrap();

    let posted = transport.posted.lock().unwrap().clone();
    assert_eq!(header(&posted[0], "authorization"), None);
    assert_eq!(posted[0].body.get("model"), None);
    // A key that is set goes along, and the model the user typed is the model.
    assert_eq!(
        header(&posted[1], "authorization"),
        Some("Bearer sk-test-1234")
    );
    assert_eq!(posted[1].body["model"], "llama3.1");
    assert_eq!(provider.key_use(), KeyUse::Optional);
    assert!(provider.local_server());
}

#[test]
fn an_answer_with_text_becomes_a_response_with_text_and_tokens() {
    let (provider, _) = openai(200, "response_text.json");

    let response = provider.send(&short_request()).unwrap();

    assert_eq!(response.text, "Die Wand ist 0,24 m dick.");
    assert_eq!(response.tool_calls, []);
    assert_eq!(response.stop_reason, StopReason::EndTurn);
    assert_eq!(
        response.tokens,
        TokenUsage {
            input: 1200,
            output: 40,
            ..TokenUsage::default()
        }
    );
}

#[test]
fn an_answer_with_a_tool_call_becomes_a_tool_call_with_parsed_arguments() {
    let (provider, _) = openai(200, "response_tool_calls.json");

    let response = provider.send(&short_request()).unwrap();

    assert_eq!(response.text, "Ich lese die Wand.");
    assert_eq!(
        response.tool_calls,
        [AiToolCall {
            id: "call_01".to_string(),
            name: "read_component".to_string(),
            arguments: json!({ "id": "wall-001" }),
        }]
    );
    assert_eq!(response.stop_reason, StopReason::ToolUse);
    assert_eq!(
        response.tokens,
        TokenUsage {
            input: 900,
            output: 55,
            ..TokenUsage::default()
        }
    );
}

#[test]
fn a_local_server_may_leave_out_the_text_the_arguments_and_the_usage() {
    let (provider, _) = local(200, "response_local_tool_call.json");

    let response = provider.send(&short_request()).unwrap();

    assert_eq!(response.text, "");
    assert_eq!(
        response.tool_calls,
        [AiToolCall {
            id: "call_7".to_string(),
            name: "overview".to_string(),
            arguments: json!({}),
        }]
    );
    assert_eq!(response.tokens, TokenUsage::default());
}

#[test]
fn error_statuses_and_a_missing_connection_become_kinds_of_failure() {
    let cases = [
        (
            401,
            "error_401.json",
            AiErrorKind::InvalidKey,
            "Incorrect API key provided: sk-test.",
        ),
        (
            429,
            "error_429.json",
            AiErrorKind::RateLimited,
            "Rate limit reached for requests",
        ),
        (
            500,
            "error_500.json",
            AiErrorKind::Provider,
            "The server had an error while processing your request.",
        ),
        (
            404,
            "error_404_model.json",
            AiErrorKind::UnknownModel,
            "model 'llama9' not found, try pulling it first",
        ),
    ];
    for (status, name, kind, message) in cases {
        let (provider, _) = openai(status, name);

        let error = provider.send(&short_request()).unwrap_err();

        assert_eq!(
            (error.kind, error.message.as_str()),
            (kind, message),
            "{name}"
        );
    }

    let provider = OpenAiProvider::compatible(
        transport(Err(TransportError::new("connection refused"))),
        LOCAL_ADDRESS,
    );
    let error = provider.send(&short_request()).unwrap_err();
    assert_eq!(error.kind, AiErrorKind::Network);
    assert_eq!(error.message, "connection refused");
}

#[test]
fn openai_without_a_key_sends_nothing_and_fails_as_no_key() {
    let (provider, transport) = openai(200, "response_text.json");
    let request = AiRequest {
        key: None,
        ..short_request()
    };

    let error = provider.send(&request).unwrap_err();

    assert_eq!(error.kind, AiErrorKind::NoKey);
    assert!(transport.posted.lock().unwrap().is_empty());
    assert_eq!(provider.key_use(), KeyUse::Required);
    assert!(!provider.local_server());
}

#[test]
fn the_adapter_ships_a_list_of_models_with_the_standard_model_first() {
    let (provider, _) = openai(200, "response_text.json");

    let list = provider.models();

    assert_eq!(list.as_of.len(), 10, "a day as YYYY-MM-DD: {}", list.as_of);
    let first = &list.models[0];
    assert_eq!(first.id, ai_openai::STANDARD_MODEL);
    assert_eq!(first.name, "GPT-5");
    assert!(first.images && first.pdfs);
    for model in &list.models {
        assert!(!model.id.is_empty() && !model.name.is_empty(), "{model:?}");
    }
}

#[test]
fn a_local_server_ships_no_models_its_model_is_the_name_typed_in() {
    let (provider, _) = local(200, "response_text.json");

    assert_eq!(provider.models().models, []);
}

#[test]
fn both_parts_of_the_system_text_go_as_one_message_in_their_order_without_a_mark() {
    for local_server in [false, true] {
        let (provider, transport) = if local_server {
            local(200, "response_text.json")
        } else {
            openai(200, "response_text.json")
        };
        let stable = "Rolle, Regeln, Kataloge. ";

        provider
            .send(&AiRequest {
                system: format!("{stable}Übersicht: Wand."),
                stable_system_len: stable.len(),
                ..short_request()
            })
            .unwrap();

        let body = transport.posted.lock().unwrap()[0].body.clone();
        assert_eq!(
            body["messages"][0],
            json!({
                "role": "system",
                "content": "Rolle, Regeln, Kataloge. Übersicht: Wand."
            })
        );
        assert!(!body.to_string().contains("cache"));
    }
}

#[test]
fn cached_tokens_are_a_part_of_the_prompt_tokens_and_count_once() {
    let (provider, _) = openai_answering(json!({
        "choices": [{ "message": { "role": "assistant", "content": "Ja." }, "finish_reason": "stop" }],
        "usage": {
            "prompt_tokens": 2006,
            "completion_tokens": 300,
            "prompt_tokens_details": { "cached_tokens": 1920, "cache_write_tokens": 64 }
        }
    }));

    let response = provider.send(&short_request()).unwrap();

    assert_eq!(
        response.tokens,
        TokenUsage {
            input: 2006,
            output: 300,
            cache_read: 1920,
            cache_write: 64,
        }
    );
}

/// OpenAI over a fake transport that answers 200 with `body`.
fn openai_answering(body: Value) -> (OpenAiProvider, Arc<FakeTransport>) {
    let transport = Arc::new(FakeTransport {
        reply: Ok(HttpReply {
            status: 200,
            body: body.to_string(),
        }),
        posted: Mutex::new(Vec::new()),
    });
    (OpenAiProvider::openai(transport.clone()), transport)
}
