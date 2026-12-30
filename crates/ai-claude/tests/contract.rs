//! Contract of the Claude adapter (#218), like Seam G for the geometry: the adapter is a
//! pure translation around a [`Transport`], and these tests hand it a fake transport with
//! the JSON fixtures under `tests/fixtures/`. No network.
//!
//! - A request with tools, attachments and tool results → the HTTP JSON Claude's Messages
//!   API expects, with the key in the headers.
//! - Claude's answer with text and with a tool call → [`AiResponse`].
//! - HTTP 401, 429, 500, an unknown model and no connection → the kind of failure.

use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

use ai_claude::ClaudeProvider;
use ai_http::{HttpReply, Transport, TransportError};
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

/// The adapter over a fake transport that answers `reply`, and that transport.
fn claude(reply: Result<HttpReply, TransportError>) -> (ClaudeProvider, Arc<FakeTransport>) {
    let transport = Arc::new(FakeTransport {
        reply,
        posted: Mutex::new(Vec::new()),
    });
    (ClaudeProvider::with_transport(transport.clone()), transport)
}

/// The adapter over a fake transport that answers with the fixture `name` and `status`.
fn answering(status: u16, name: &str) -> (ClaudeProvider, Arc<FakeTransport>) {
    claude(Ok(HttpReply {
        status,
        body: fixture_text(name),
    }))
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
        key: Some(ApiKey::new("sk-ant-test-1234")),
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
fn a_request_with_tools_attachments_and_tool_results_becomes_the_json_of_the_messages_api() {
    let (provider, transport) = answering(200, "response_text.json");
    let request = AiRequest {
        model: Some("claude-sonnet-5-5".to_string()),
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
                    id: "toolu_01".to_string(),
                    name: "read_component".to_string(),
                    arguments: json!({ "id": "wall-001" }),
                }],
                provider_content: None,
            },
            AiMessage::ToolResults {
                results: vec![
                    AiToolResult {
                        call_id: "toolu_01".to_string(),
                        content: r#"{"thickness":0.24}"#.to_string(),
                        is_error: false,
                    },
                    AiToolResult {
                        call_id: "toolu_02".to_string(),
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
        key: Some(ApiKey::new("sk-ant-test-1234")),
        address: None,
    };

    provider.send(&request).unwrap();

    let posted = transport.posted.lock().unwrap()[0].clone();
    assert_eq!(posted.url, "https://api.anthropic.com/v1/messages");
    assert_eq!(header(&posted, "x-api-key"), Some("sk-ant-test-1234"));
    assert_eq!(header(&posted, "anthropic-version"), Some("2023-06-01"));
    assert_eq!(posted.body, fixture("request_with_tools.json"));
}

#[test]
fn a_request_without_model_and_system_goes_to_the_standard_model_without_a_system_text() {
    let (provider, transport) = answering(200, "response_text.json");

    provider.send(&short_request()).unwrap();

    assert_eq!(
        transport.posted.lock().unwrap()[0].body,
        json!({
            "model": "claude-opus-5-6",
            "max_tokens": 16000,
            "messages": [
                { "role": "user", "content": [{ "type": "text", "text": "Antworte mit OK." }] }
            ]
        })
    );
}

#[test]
fn an_answer_with_text_becomes_a_response_with_text_and_tokens() {
    let (provider, _) = answering(200, "response_text.json");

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
fn an_answer_with_a_tool_call_becomes_a_tool_call_and_goes_back_unchanged() {
    let (provider, transport) = answering(200, "response_tool_use.json");

    let response = provider.send(&short_request()).unwrap();

    assert_eq!(response.text, "Ich lese die Wand.");
    assert_eq!(
        response.tool_calls,
        [AiToolCall {
            id: "toolu_01".to_string(),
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

    // The next round sends the answer back as Claude gave it, thinking block and all.
    let mut next = short_request();
    next.messages.push(AiMessage::Assistant {
        text: response.text,
        tool_calls: response.tool_calls,
        provider_content: response.provider_content,
    });
    next.messages.push(AiMessage::ToolResults {
        results: vec![AiToolResult {
            call_id: "toolu_01".to_string(),
            content: "{}".to_string(),
            is_error: false,
        }],
    });
    provider.send(&next).unwrap();
    let body = transport.posted.lock().unwrap()[1].body.clone();
    assert_eq!(
        body["messages"][1],
        json!({
            "role": "assistant",
            "content": fixture("response_tool_use.json")["content"]
        })
    );
}

#[test]
fn error_statuses_and_a_missing_connection_become_kinds_of_failure() {
    let cases = [
        (
            401,
            "error_401.json",
            AiErrorKind::InvalidKey,
            "invalid x-api-key",
        ),
        (
            429,
            "error_429.json",
            AiErrorKind::RateLimited,
            "Number of request tokens has exceeded your per-minute rate limit",
        ),
        (
            500,
            "error_500.json",
            AiErrorKind::Provider,
            "Internal server error",
        ),
        (
            404,
            "error_404_model.json",
            AiErrorKind::UnknownModel,
            "model: claude-unbekannt",
        ),
    ];
    for (status, name, kind, message) in cases {
        let (provider, _) = answering(status, name);

        let error = provider.send(&short_request()).unwrap_err();

        assert_eq!(
            (error.kind, error.message.as_str()),
            (kind, message),
            "{name}"
        );
    }

    let (provider, _) = claude(Err(TransportError::new("connection refused")));
    let error = provider.send(&short_request()).unwrap_err();
    assert_eq!(error.kind, AiErrorKind::Network);
    assert_eq!(error.message, "connection refused");
}

#[test]
fn without_a_key_nothing_is_sent_and_the_failure_is_no_key() {
    let (provider, transport) = answering(200, "response_text.json");
    let request = AiRequest {
        key: None,
        ..short_request()
    };

    let error = provider.send(&request).unwrap_err();

    assert_eq!(error.kind, AiErrorKind::NoKey);
    assert!(transport.posted.lock().unwrap().is_empty());
    assert_eq!(provider.key_use(), KeyUse::Required);
}

#[test]
fn the_adapter_ships_a_list_of_models_with_the_standard_model_first() {
    let (provider, _) = answering(200, "response_text.json");

    let list = provider.models();

    assert_eq!(list.as_of.len(), 10, "a day as YYYY-MM-DD: {}", list.as_of);
    let first = &list.models[0];
    assert_eq!(first.id, ai_claude::STANDARD_MODEL);
    assert_eq!(first.name, "Claude Opus 5.6");
    assert!(first.images && first.pdfs);
    for model in &list.models {
        assert!(!model.id.is_empty() && !model.name.is_empty(), "{model:?}");
    }
    let ids: Vec<&str> = list.models.iter().map(|model| model.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "claude-opus-5-6",
            "claude-sonnet-5-6",
            "claude-haiku-5-5",
            "claude-fable-5-2"
        ]
    );
}

/// A request whose system text has a stable part of `stable` and then `changing` (#516).
fn split_request(stable: &str, changing: &str) -> AiRequest {
    AiRequest {
        system: format!("{stable}{changing}"),
        stable_system_len: stable.len(),
        tools: vec![AiTool {
            name: "overview".to_string(),
            description: "Gibt die Übersicht.".to_string(),
            input_schema: json!({ "type": "object" }),
        }],
        ..short_request()
    }
}

/// The JSON of the request the adapter posts for `request`.
fn posted_body(request: &AiRequest) -> Value {
    let (provider, transport) = answering(200, "response_text.json");
    provider.send(request).unwrap();
    transport.posted.lock().unwrap()[0].body.clone()
}

#[test]
fn the_stable_part_of_the_system_text_is_a_block_of_its_own_marked_for_the_cache() {
    let body = posted_body(&split_request(
        "Rolle, Regeln, Kataloge. ",
        "Übersicht: Wand.",
    ));

    assert_eq!(
        body["system"],
        json!([
            {
                "type": "text",
                "text": "Rolle, Regeln, Kataloge. ",
                "cache_control": { "type": "ephemeral" }
            },
            { "type": "text", "text": "Übersicht: Wand." }
        ])
    );
    // One mark is enough: the tools stand before the system text in what Claude caches.
    assert_eq!(body.to_string().matches("cache_control").count(), 1);
}

#[test]
fn a_system_text_that_is_all_stable_is_one_marked_block() {
    let body = posted_body(&split_request("Nur Regeln.", ""));

    assert_eq!(
        body["system"],
        json!([{
            "type": "text",
            "text": "Nur Regeln.",
            "cache_control": { "type": "ephemeral" }
        }])
    );
}

#[test]
fn the_tokens_read_from_and_written_to_the_cache_count_as_input_once() {
    // Claude counts them beside `input_tokens`, which are only the ones behind the mark.
    let (provider, _) = claude(Ok(HttpReply {
        status: 200,
        body: json!({
            "content": [{ "type": "text", "text": "Ja." }],
            "stop_reason": "end_turn",
            "usage": {
                "input_tokens": 50,
                "cache_creation_input_tokens": 248,
                "cache_read_input_tokens": 1800,
                "output_tokens": 503
            }
        })
        .to_string(),
    }));

    let response = provider.send(&short_request()).unwrap();

    assert_eq!(
        response.tokens,
        TokenUsage {
            input: 2098,
            output: 503,
            cache_read: 1800,
            cache_write: 248,
        }
    );
}

/// The second round after the answer `response_tool_use.json` to the standard model.
fn round_after(model: Option<&str>, provider_content: Option<Value>) -> Value {
    let (provider, _) = answering(200, "response_tool_use.json");
    let response = provider.send(&short_request()).unwrap();
    let mut next = short_request();
    next.model = model.map(str::to_string);
    next.messages.push(AiMessage::Assistant {
        text: response.text,
        tool_calls: response.tool_calls,
        provider_content: provider_content.or(response.provider_content),
    });
    posted_body(&next)["messages"][1]["content"].clone()
}

#[test]
fn thinking_blocks_go_back_only_to_the_model_that_wrote_them() {
    let rebuilt = json!([
        { "type": "text", "text": "Ich lese die Wand." },
        { "type": "tool_use", "id": "toolu_01", "name": "read_component", "input": { "id": "wall-001" } }
    ]);

    assert_eq!(round_after(Some("claude-sonnet-5-6"), None), rebuilt);
    // The content of another provider in the same conversation.
    let foreign = json!([{ "type": "reasoning", "encrypted_content": "eA==" }]);
    assert_eq!(round_after(None, Some(foreign)), rebuilt);
}

#[test]
fn a_retired_model_is_not_sent_and_the_failure_names_the_one_to_take() {
    for (model, replacement) in [
        ("claude-sonnet-4-5", "claude-sonnet-5-6"),
        ("claude-sonnet-4-5-20250929", "claude-sonnet-5-6"),
        ("claude-opus-4-1-20250805", "claude-opus-4-8"),
    ] {
        let (provider, transport) = answering(200, "response_text.json");

        let error = provider
            .send(&AiRequest {
                model: Some(model.to_string()),
                ..short_request()
            })
            .unwrap_err();

        assert_eq!(error.kind, AiErrorKind::UnknownModel);
        assert!(error.message.contains(model), "{}", error.message);
        assert!(error.message.contains(replacement), "{}", error.message);
        assert!(transport.posted.lock().unwrap().is_empty());
    }
}
