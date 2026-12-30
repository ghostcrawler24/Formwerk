//! The Responses API of OpenAI's own service (#566): an [`AiRequest`] as its JSON body and its
//! answer as an [`AiResponse`]. Checked 2026-12-29:
//! <https://developers.openai.com/api/reference/resources/responses/methods/create> and the
//! guides on reasoning, function calling, file inputs and prompt caching there.
//!
//! Requests are stateless (`store: false`): nothing of the conversation stays with OpenAI, so
//! every output item of an answer, the reasoning with its encrypted content included, goes back
//! unchanged with the next round.

use ai_http::status_failure;
use ai_provider::{
    AiAttachment, AiError, AiErrorKind, AiMessage, AiRequest, AiResponse, AiTool, AiToolCall,
    StopReason, TokenUsage,
};
use serde_json::{Map, Value, json};

use crate::request::{data_url, result_text};
use crate::response::arguments;

/// The mark of the content this adapter wrote into [`AiResponse::provider_content`]: the
/// items go back only to this API and the model that wrote them.
const ORIGIN: &str = "openai-responses";

/// The body of the request for `model`: the system text as `instructions` (left out if
/// empty), the conversation as items, and the tools. `strict` is off: this API would otherwise
/// try strict mode, which refuses optional parameters.
pub(crate) fn body(request: &AiRequest, model: &str) -> Value {
    let mut body = Map::new();
    body.insert("model".to_string(), json!(model));
    body.insert("store".to_string(), json!(false));
    body.insert(
        "include".to_string(),
        json!(["reasoning.encrypted_content"]),
    );
    if !request.system.is_empty() {
        body.insert("instructions".to_string(), json!(request.system));
    }
    body.insert(
        "input".to_string(),
        request
            .messages
            .iter()
            .flat_map(|message| items(message, model))
            .collect(),
    );
    if !request.tools.is_empty() {
        body.insert(
            "tools".to_string(),
            request.tools.iter().map(tool).collect(),
        );
    }
    Value::Object(body)
}

fn tool(tool: &AiTool) -> Value {
    json!({
        "type": "function",
        "name": tool.name,
        "description": tool.description,
        "parameters": tool.input_schema,
        "strict": false,
    })
}

/// The items of one message of the conversation.
fn items(message: &AiMessage, model: &str) -> Vec<Value> {
    match message {
        AiMessage::User { text, attachments } => {
            let mut content: Vec<Value> = attachments.iter().map(attachment).collect();
            content.push(json!({ "type": "input_text", "text": text }));
            vec![json!({ "role": "user", "content": content })]
        }
        AiMessage::Assistant {
            text,
            tool_calls,
            provider_content,
        } => own_items(provider_content.as_ref(), model).unwrap_or_else(|| {
            let text = (!text.is_empty()).then(|| json!({ "role": "assistant", "content": text }));
            text.into_iter()
                .chain(tool_calls.iter().map(function_call))
                .collect()
        }),
        AiMessage::ToolResults { results } => results
            .iter()
            .map(|result| {
                json!({
                    "type": "function_call_output",
                    "call_id": result.call_id,
                    "output": result_text(result),
                })
            })
            .collect(),
    }
}

/// The items of `content`, if this API wrote them with `model`.
fn own_items(content: Option<&Value>, model: &str) -> Option<Vec<Value>> {
    let content = content?;
    (content["origin"] == ORIGIN && content["model"] == model)
        .then(|| content["items"].as_array().cloned())
        .flatten()
}

fn function_call(call: &AiToolCall) -> Value {
    json!({
        "type": "function_call",
        "call_id": call.id,
        "name": call.name,
        "arguments": call.arguments.to_string(),
    })
}

/// An image and a PDF as data URLs, a text inline with the name of its file.
fn attachment(attachment: &AiAttachment) -> Value {
    match attachment {
        AiAttachment::Image {
            media_type, data, ..
        } => json!({
            "type": "input_image",
            "image_url": data_url(media_type, data),
            "detail": "auto",
        }),
        AiAttachment::Pdf { name, data } => json!({
            "type": "input_file",
            "filename": name,
            "file_data": data_url("application/pdf", data),
        }),
        AiAttachment::Text { name, text } => {
            json!({ "type": "input_text", "text": format!("Datei {name}:\n{text}") })
        }
    }
}

/// The answer with the status `status` and the body `body` to a request for `model`.
pub(crate) fn response(status: u16, body: &str, model: &str) -> Result<AiResponse, AiError> {
    if status != 200 {
        return Err(status_failure(status, body));
    }
    let answer: Value = serde_json::from_str(body).map_err(|error| {
        AiError::new(
            AiErrorKind::Provider,
            format!("Die Antwort ist kein JSON: {error}"),
        )
    })?;
    if answer["status"] == "failed" {
        let error = &answer["error"];
        let kind = match error["code"].as_str() {
            Some("rate_limit_exceeded") => AiErrorKind::RateLimited,
            _ => AiErrorKind::Provider,
        };
        return Err(AiError::new(
            kind,
            error["message"].as_str().unwrap_or_default(),
        ));
    }
    let Some(output) = answer["output"].as_array() else {
        return Err(AiError::new(
            AiErrorKind::Provider,
            "Die Antwort hat keinen Inhalt.",
        ));
    };
    let mut texts = Vec::new();
    let mut refused = false;
    let mut tool_calls = Vec::new();
    for item in output {
        match item["type"].as_str() {
            Some("message") => {
                for part in item["content"].as_array().into_iter().flatten() {
                    refused |= part["type"] == "refusal";
                    let text = part["text"].as_str().or_else(|| part["refusal"].as_str());
                    texts.extend(text);
                }
            }
            Some("function_call") => tool_calls.push(AiToolCall {
                id: item["call_id"].as_str().unwrap_or_default().to_string(),
                name: item["name"].as_str().unwrap_or_default().to_string(),
                arguments: arguments(&item["arguments"]),
            }),
            _ => {}
        }
    }
    let stop_reason = match answer["incomplete_details"]["reason"].as_str() {
        _ if !tool_calls.is_empty() => StopReason::ToolUse,
        Some("max_output_tokens") => StopReason::MaxTokens,
        Some(_) => StopReason::Other,
        None if refused => StopReason::Other,
        None => StopReason::EndTurn,
    };
    Ok(AiResponse {
        text: texts.join("\n\n"),
        tool_calls,
        tokens: tokens(&answer["usage"]),
        stop_reason,
        provider_content: Some(json!({ "origin": ORIGIN, "model": model, "items": output })),
    })
}

/// The tokens of `usage`: those read from and written to the cache are parts of
/// `input_tokens`, those of the reasoning a part of `output_tokens`.
fn tokens(usage: &Value) -> TokenUsage {
    let count = |value: &Value| value.as_u64().unwrap_or(0);
    let details = &usage["input_tokens_details"];
    TokenUsage {
        input: count(&usage["input_tokens"]),
        output: count(&usage["output_tokens"]),
        cache_read: count(&details["cached_tokens"]),
        cache_write: count(&details["cache_write_tokens"]),
    }
}
