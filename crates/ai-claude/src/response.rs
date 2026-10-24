//! The answer of the Messages API as an [`AiResponse`], or the kind of its failure.

use ai_provider::{AiError, AiErrorKind, AiResponse, AiToolCall, StopReason, TokenUsage};
use serde_json::Value;

/// The answer with the status `status` and the body `body`: a message for 200, else the
/// failure with Claude's own message.
pub(crate) fn response(status: u16, body: &str) -> Result<AiResponse, AiError> {
    if status != 200 {
        return Err(failure(status, body));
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
        tokens: TokenUsage {
            input: message["usage"]["input_tokens"].as_u64().unwrap_or(0),
            output: message["usage"]["output_tokens"].as_u64().unwrap_or(0),
        },
        stop_reason: match message["stop_reason"].as_str() {
            Some("end_turn") => StopReason::EndTurn,
            Some("tool_use") => StopReason::ToolUse,
            Some("max_tokens") => StopReason::MaxTokens,
            _ => StopReason::Other,
        },
        // Thinking blocks must go back with the tool calls they led to.
        provider_content: Some(Value::Array(content.clone())),
    })
}

fn text_of(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_string()
}

/// The failure for an error status: the key refused (401, 403), a limit (429), an unknown
/// model (404: the address is fixed, so only the model can be missing), anything else is
/// Claude's own error (e.g. 500, 529 overloaded). The message is Claude's, or the body.
fn failure(status: u16, body: &str) -> AiError {
    let kind = match status {
        401 | 403 => AiErrorKind::InvalidKey,
        429 => AiErrorKind::RateLimited,
        404 => AiErrorKind::UnknownModel,
        _ => AiErrorKind::Provider,
    };
    let message = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|error| error["error"]["message"].as_str().map(str::to_string))
        .unwrap_or_else(|| {
            if body.trim().is_empty() {
                format!("HTTP {status}")
            } else {
                body.trim().to_string()
            }
        });
    AiError::new(kind, message)
}
