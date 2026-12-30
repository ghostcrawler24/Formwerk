//! The answer of the Messages API as an [`AiResponse`], or the kind of its failure.

use ai_http::status_failure;
use ai_provider::{AiError, AiErrorKind, AiResponse, AiToolCall, StopReason, TokenUsage};
use serde_json::{Value, json};

use crate::request::ORIGIN;

/// The answer with the status `status` and the body `body` to a request for `model`: a
/// message for 200, else the failure with Claude's own message.
pub(crate) fn response(status: u16, body: &str, model: &str) -> Result<AiResponse, AiError> {
    if status != 200 {
        // 404: the address is fixed, so only the model can be missing.
        return Err(status_failure(status, body));
    }
    let message: Value = serde_json::from_str(body).map_err(|error| {
        AiError::new(
            AiErrorKind::Provider,
            format!("Die Antwort von Claude ist kein JSON: {error}"),
        )
    })?;
    let Some(content) = message["content"].as_array() else {
        return Err(AiError::new(
            AiErrorKind::Provider,
            "Die Antwort von Claude hat keinen Inhalt.",
        ));
    };
    let texts: Vec<&str> = content
        .iter()
        .filter(|block| block["type"] == "text")
        .filter_map(|block| block["text"].as_str())
        .collect();
    let tool_calls = content
        .iter()
        .filter(|block| block["type"] == "tool_use")
        .map(|block| AiToolCall {
            id: text_of(&block["id"]),
            name: text_of(&block["name"]),
            arguments: block["input"].clone(),
        })
        .collect();
    Ok(AiResponse {
        text: texts.join("\n\n"),
        tool_calls,
        tokens: tokens(&message["usage"]),
        stop_reason: match message["stop_reason"].as_str() {
            Some("end_turn") => StopReason::EndTurn,
            Some("tool_use") => StopReason::ToolUse,
            Some("max_tokens") => StopReason::MaxTokens,
            _ => StopReason::Other,
        },
        // Thinking blocks must go back with the tool calls they led to.
        provider_content: Some(json!({ "origin": ORIGIN, "model": model, "blocks": content })),
    })
}

/// The tokens of `usage`. Claude counts those written to and read from its cache beside
/// `input_tokens`, which are only the ones behind the last mark; the input is all three.
fn tokens(usage: &Value) -> TokenUsage {
    let count = |field: &str| usage[field].as_u64().unwrap_or(0);
    let cache_read = count("cache_read_input_tokens");
    let cache_write = count("cache_creation_input_tokens");
    TokenUsage {
        input: count("input_tokens") + cache_read + cache_write,
        output: count("output_tokens"),
        cache_read,
        cache_write,
    }
}

fn text_of(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_string()
}
