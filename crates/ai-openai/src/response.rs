//! The answer of the Chat Completions API as an [`AiResponse`], or the kind of its failure.

use ai_provider::{AiError, AiErrorKind, AiResponse, AiToolCall, StopReason, TokenUsage};
use serde_json::{Value, json};

/// The answer with the status `status` and the body `body`: a completion for 200, else the
/// failure with the server's own message.
pub(crate) fn response(status: u16, body: &str) -> Result<AiResponse, AiError> {
    if status != 200 {
        return Err(failure(status, body));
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
        // A local server may leave out the usage.
        tokens: TokenUsage {
            input: completion["usage"]["prompt_tokens"].as_u64().unwrap_or(0),
            output: completion["usage"]["completion_tokens"]
                .as_u64()
                .unwrap_or(0),
        },
        provider_content: None,
    })
}

/// A call of a tool. The arguments come as text: none at all (a tool without arguments on a
/// local server) is an empty object, text that is no JSON stays text, so the tool says what
/// is wrong with it.
fn tool_call(call: &Value) -> AiToolCall {
    let function = &call["function"];
    let text = function["arguments"].as_str().unwrap_or_default().trim();
    let arguments = if text.is_empty() {
        json!({})
    } else {
        serde_json::from_str(text).unwrap_or_else(|_| json!(text))
    };
    AiToolCall {
        id: call["id"].as_str().unwrap_or_default().to_string(),
        name: function["name"].as_str().unwrap_or_default().to_string(),
        arguments,
    }
}

/// The failure for an error status: the key refused (401, 403), a limit (429), an unknown
/// model (404: a local server answers so for a model it does not have, and for a wrong
/// address), anything else is the server's own error. The message is the server's, or the
/// body.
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
