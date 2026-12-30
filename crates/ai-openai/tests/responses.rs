//! Contract of the OpenAI adapter with the Responses API (#566), the interface of OpenAI's own
//! service: the models of the gpt-6 family call tools only there. A fake transport with the
//! JSON fixtures under `tests/fixtures/`, no network. Local servers keep the Chat Completions
//! API (`contract.rs`).

use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

use ai_http::{HttpReply, Transport, TransportError};
use ai_openai::{LOCAL_ADDRESS, OpenAiProvider, STANDARD_MODEL};
use ai_provider::{
    AiAttachment, AiErrorKind, AiMessage, AiProvider, AiRequest, AiResponse, AiTool, AiToolCall,
    AiToolResult, ApiKey, StopReason, TokenUsage,
};
use serde_json::{Value, json};

/// A transport that answers every request with `reply` and keeps the URL and body it got.
struct FakeTransport {
    reply: HttpReply,
    posted: Mutex<Vec<(String, Value)>>,
}

impl Transport for FakeTransport {
    fn post_json(
        &self,
        url: &str,
        _headers: &[(&str, &str)],
        body: &Value,
    ) -> Result<HttpReply, TransportError> {
        self.posted
            .lock()
            .unwrap()
            .push((url.to_string(), body.clone()));
        Ok(self.reply.clone())
    }
}

fn answering(status: u16, body: String) -> (OpenAiProvider, Arc<FakeTransport>) {
    let transport = Arc::new(FakeTransport {
        reply: HttpReply { status, body },
        posted: Mutex::new(Vec::new()),
    });
    (OpenAiProvider::openai(transport.clone()), transport)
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

/// OpenAI answering 200 with `body`.
fn answering_json(body: Value) -> (OpenAiProvider, Arc<FakeTransport>) {
    answering(200, body.to_string())
}

fn posted(transport: &FakeTransport, index: usize) -> Value {
    transport.posted.lock().unwrap()[index].1.clone()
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

fn read_component() -> AiTool {
    AiTool {
        name: "read_component".to_string(),
        description: "Liest die Parameter eines Bauteils.".to_string(),
        input_schema: json!({
            "type": "object",
            "properties": { "id": { "type": "string" } },
            "required": ["id"]
        }),
    }
}

/// The request of the next round after `response`, with the result of its call.
fn next_round(request: &AiRequest, response: AiResponse) -> AiRequest {
    let mut next = request.clone();
    next.messages.push(AiMessage::Assistant {
        text: response.text,
        tool_calls: response.tool_calls,
        provider_content: response.provider_content,
    });
    next.messages.push(AiMessage::ToolResults {
        results: vec![AiToolResult {
            call_id: "call_01".to_string(),
            content: "{}".to_string(),
            is_error: false,
        }],
    });
    next
}

#[test]
fn a_request_with_tools_attachments_and_tool_results_becomes_the_json_of_the_responses_api() {
    let (provider, transport) = answering(200, fixture_text("responses_text.json"));
    let request = AiRequest {
        model: Some("gpt-6.1-terra".to_string()),
        system: "Du bist der Assistent von Formwerk.".to_string(),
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
        tools: vec![read_component()],
        ..short_request()
    };

    provider.send(&request).unwrap();

    assert_eq!(
        transport.posted.lock().unwrap()[0].0,
        "https://api.openai.com/v1/responses"
    );
    // Strict mode is the default of this API and would reject optional parameters.
    assert_eq!(
        posted(&transport, 0),
        fixture("responses_request_with_tools.json")
    );
}

#[test]
fn a_request_without_model_and_system_goes_to_the_standard_model_and_is_not_stored() {
    let (provider, transport) = answering(200, fixture_text("responses_text.json"));

    provider.send(&short_request()).unwrap();

    assert_eq!(STANDARD_MODEL, "gpt-6.2-sol");
    assert_eq!(
        posted(&transport, 0),
        json!({
            "model": "gpt-6.2-sol",
            "store": false,
            "include": ["reasoning.encrypted_content"],
            "input": [{
                "role": "user",
                "content": [{ "type": "input_text", "text": "Antworte mit OK." }]
            }]
        })
    );
}

#[test]
fn an_answer_with_text_becomes_a_response_and_the_reasoning_tokens_count_in_the_output() {
    let (provider, _) = answering(200, fixture_text("responses_text.json"));

    let response = provider.send(&short_request()).unwrap();

    assert_eq!(response.text, "Die Wand ist 0,24 m dick.");
    assert_eq!(response.tool_calls, []);
    assert_eq!(response.stop_reason, StopReason::EndTurn);
    // 40 output tokens, 30 of them reasoning; read and written are parts of the input.
    assert_eq!(
        response.tokens,
        TokenUsage {
            input: 1200,
            output: 40,
            cache_read: 1000,
            cache_write: 100,
        }
    );
}

#[test]
fn a_function_call_becomes_a_tool_call_and_the_reasoning_goes_back_unchanged() {
    let (provider, transport) = answering(200, fixture_text("responses_tool_call.json"));
    let request = AiRequest {
        tools: vec![read_component()],
        ..short_request()
    };

    let response = provider.send(&request).unwrap();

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

    provider.send(&next_round(&request, response)).unwrap();

    let input = posted(&transport, 1)["input"].as_array().unwrap().clone();
    let output = fixture("responses_tool_call.json")["output"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(input[1..4], output[..]);
    assert_eq!(
        input[4],
        json!({ "type": "function_call_output", "call_id": "call_01", "output": "{}" })
    );
}

#[test]
fn the_content_of_another_model_or_provider_is_not_replayed_but_rebuilt() {
    let (provider, transport) = answering(200, fixture_text("responses_tool_call.json"));
    let response = provider.send(&short_request()).unwrap();
    let rebuilt = json!([
        { "role": "assistant", "content": "Ich lese die Wand." },
        {
            "type": "function_call",
            "call_id": "call_01",
            "name": "read_component",
            "arguments": "{\"id\":\"wall-001\"}"
        }
    ]);

    // Another model of the same provider, then the content of another provider.
    let mut other_model = next_round(&short_request(), response.clone());
    other_model.model = Some("gpt-6-luna".to_string());
    let foreign = next_round(
        &short_request(),
        AiResponse {
            provider_content: Some(json!([{ "type": "thinking", "signature": "eA==" }])),
            ..response
        },
    );
    provider.send(&other_model).unwrap();
    provider.send(&foreign).unwrap();

    for index in [1, 2] {
        let input = posted(&transport, index)["input"]
            .as_array()
            .unwrap()
            .clone();
        assert_eq!(Value::Array(input[1..3].to_vec()), rebuilt, "{index}");
    }
}

#[test]
fn an_incomplete_or_refused_answer_says_so_in_the_stop_reason() {
    let cases = [
        (
            json!({
                "status": "incomplete",
                "incomplete_details": { "reason": "max_output_tokens" },
                "output": []
            }),
            StopReason::MaxTokens,
            "",
        ),
        (
            json!({
                "status": "incomplete",
                "incomplete_details": { "reason": "content_filter" },
                "output": []
            }),
            StopReason::Other,
            "",
        ),
        (
            json!({
                "status": "completed",
                "output": [{
                    "type": "message",
                    "role": "assistant",
                    "content": [{ "type": "refusal", "refusal": "Dabei helfe ich nicht." }]
                }]
            }),
            StopReason::Other,
            "Dabei helfe ich nicht.",
        ),
    ];
    for (body, stop_reason, text) in cases {
        let (provider, _) = answering_json(body);

        let response = provider.send(&short_request()).unwrap();

        assert_eq!(
            (response.stop_reason, response.text.as_str()),
            (stop_reason, text)
        );
    }
}

#[test]
fn errors_of_the_api_and_of_a_failed_answer_become_kinds_of_failure() {
    let cases = [
        (
            404,
            json!({ "error": {
                "message": "The model `gpt-x` does not exist.",
                "type": "invalid_request_error",
                "code": "model_not_found"
            } }),
            AiErrorKind::UnknownModel,
            "The model `gpt-x` does not exist.",
        ),
        (
            400,
            json!({ "error": {
                "message": "The requested model 'gpt-x' does not exist.",
                "type": "invalid_request_error",
                "code": "model_not_found"
            } }),
            AiErrorKind::UnknownModel,
            "The requested model 'gpt-x' does not exist.",
        ),
        (
            200,
            json!({ "status": "failed", "output": [],
                "error": { "code": "server_error", "message": "Kaputt." } }),
            AiErrorKind::Provider,
            "Kaputt.",
        ),
        (
            200,
            json!({ "status": "failed", "output": [],
                "error": { "code": "rate_limit_exceeded", "message": "Zu viel." } }),
            AiErrorKind::RateLimited,
            "Zu viel.",
        ),
    ];
    for (status, body, kind, message) in cases {
        let (provider, _) = answering(status, body.to_string());

        let error = provider.send(&short_request()).unwrap_err();

        assert_eq!((error.kind, error.message.as_str()), (kind, message));
    }
}

#[test]
fn a_retired_model_is_not_sent_and_the_failure_names_the_one_to_take() {
    for (model, replacement) in [
        ("gpt-5", "gpt-6.2-sol"),
        ("gpt-5-mini", "gpt-6.1-terra"),
        ("gpt-5-nano-2025-08-07", "gpt-6-luna"),
    ] {
        let (provider, transport) = answering(200, fixture_text("responses_text.json"));

        let error = provider
            .send(&AiRequest {
                model: Some(model.to_string()),
                ..short_request()
            })
            .unwrap_err();

        assert_eq!(error.kind, AiErrorKind::UnknownModel);
        assert!(error.message.contains(model), "{}", error.message);
        assert!(error.message.contains(replacement), "{}", error.message);
        assert!(error.message.contains("11.12.2026"), "{}", error.message);
        assert!(transport.posted.lock().unwrap().is_empty());
    }
}

#[test]
fn a_local_server_runs_the_model_of_that_name_whatever_openai_retired() {
    let transport = Arc::new(FakeTransport {
        reply: HttpReply {
            status: 200,
            body: fixture_text("response_text.json"),
        },
        posted: Mutex::new(Vec::new()),
    });
    let provider = OpenAiProvider::compatible(transport.clone(), LOCAL_ADDRESS);

    provider
        .send(&AiRequest {
            model: Some("gpt-5".to_string()),
            ..short_request()
        })
        .unwrap();

    assert_eq!(posted(&transport, 0)["model"], "gpt-5");
}

#[test]
fn the_list_has_the_models_of_today_with_pictures_and_pdfs() {
    let (provider, _) = answering(200, fixture_text("responses_text.json"));

    let list = provider.models();

    assert_eq!(list.as_of, "2026-12-29");
    let ids: Vec<&str> = list.models.iter().map(|model| model.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "gpt-6.2-sol",
            "gpt-6.1-terra",
            "gpt-6-luna",
            "gpt-6.3-astra"
        ]
    );
    assert_eq!(list.models[0].name, "GPT-6.2 Sol");
    assert!(list.models.iter().all(|model| model.images && model.pdfs));
}
