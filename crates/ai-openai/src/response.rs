//! The answer of the Chat Completions API as an [`AiResponse`], or the kind of its failure.

use ai_http::status_failure;
use ai_provider::{AiError, AiErrorKind, AiResponse, AiToolCall, StopReason, TokenUsage};
use serde_json::{Value, json};

/// The answer with the status `status` and the body `body`: a completion for 200, else the
/// failure with the server's own message.
pub(crate) fn response(status: u16, body: &str) -> Result<AiResponse, AiError> {
    if status != 200 {
        // 404: a local server answers so for a model it does not have, and for a wrong
        // address.
        return Err(status_failure(status, body));
    }
    let completion: Value = serde_json::from_str(body).map_err(|error| {
        AiError::new(
            AiErrorKind::Provider,
            format!("Die Antwort ist kein JSON: {error}"),
        )
    })?;
    let choice = &completion["choices"][0];
    let message = &choice["message"];
    if !message.is_object() {
        return Err(AiError::new(
            AiErrorKind::Provider,
            "Die Antwort hat keine Nachricht.",
        ));
    }
    let tool_calls: Vec<AiToolCall> = message["tool_calls"]
        .as_array()
        .map(|calls| calls.iter().map(tool_call).collect())
        .unwrap_or_default();
    Ok(AiResponse {
        text: message["content"].as_str().unwrap_or_default().to_string(),
        stop_reason: match choice["finish_reason"].as_str() {
            _ if !tool_calls.is_empty() => StopReason::ToolUse,
            Some("stop") => StopReason::EndTurn,
            Some("length") => StopReason::MaxTokens,
            _ => StopReason::Other,
        },
        tool_calls,
        tokens: tokens(&completion["usage"]),
        provider_content: None,
    })
}

/// The tokens of `usage`; a local server may leave it out. The cached tokens are a part of
/// `prompt_tokens` (Chat Completions reference, checked 2026-12-29:
/// <https://developers.openai.com/api/reference/resources/chat/subresources/completions/methods/create>);
/// OpenAI caches without a mark in the request.
fn tokens(usage: &Value) -> TokenUsage {
    let count = |value: &Value| value.as_u64().unwrap_or(0);
    let details = &usage["prompt_tokens_details"];
    TokenUsage {
        input: count(&usage["prompt_tokens"]),
        output: count(&usage["completion_tokens"]),
        cache_read: count(&details["cached_tokens"]),
        cache_write: count(&details["cache_write_tokens"]),
    }
}

/// A call of a tool. The arguments come as text: none at all (a tool without arguments on a
/// local server) is an empty object, text that is no JSON stays text, so the tool says what
/// is wrong with it.
fn tool_call(call: &Value) -> AiToolCall {
    let function = &call["function"];
    AiToolCall {
        id: call["id"].as_str().unwrap_or_default().to_string(),
        name: function["name"].as_str().unwrap_or_default().to_string(),
        arguments: arguments(&function["arguments"]),
    }
}

/// The arguments of a call of a tool, which both APIs give as text.
pub(crate) fn arguments(value: &Value) -> Value {
    let text = value.as_str().unwrap_or_default().trim();
    if text.is_empty() {
        json!({})
    } else {
        serde_json::from_str(text).unwrap_or_else(|_| json!(text))
    }
}
