//! An [`AiRequest`] as the JSON body of the Messages API.

use ai_provider::{AiAttachment, AiMessage, AiRequest, AiTool, AiToolCall, AiToolResult};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde_json::{Map, Value, json};

use crate::STANDARD_MODEL;

/// Most tokens of one answer, the thinking of the current models included: room for a long
/// answer while the request still ends before the transport's timeout without streaming.
const MAX_TOKENS: u32 = 16_000;

/// The mark of the content this adapter wrote into `AiResponse::provider_content`.
pub(crate) const ORIGIN: &str = "claude-messages";

/// The body of the request: the model (the standard model without one), the system text
/// ([`system`]; left out if empty, which Claude refuses), the tools and the conversation.
pub(crate) fn body(request: &AiRequest) -> Value {
    let mut body = Map::new();
    let model = model(request);
    body.insert("model".to_string(), json!(model));
    body.insert("max_tokens".to_string(), json!(MAX_TOKENS));
    if !request.system.is_empty() {
        body.insert("system".to_string(), system(request));
    }
    if !request.tools.is_empty() {
        body.insert(
            "tools".to_string(),
            request.tools.iter().map(tool).collect(),
        );
    }
    body.insert(
        "messages".to_string(),
        request
            .messages
            .iter()
            .map(|entry| message(entry, model))
            .collect(),
    );
    Value::Object(body)
}

/// The model the request goes to.
pub(crate) fn model(request: &AiRequest) -> &str {
    request.model.as_deref().unwrap_or(STANDARD_MODEL)
}

/// The system text: without a stable part as it is, else as text blocks, the stable one marked
/// for the cache. Claude caches what stands before the mark, the tools and then the system
/// text, so one mark covers both (prompt caching of the Messages API, checked 2026-12-29:
/// <https://platform.claude.com/docs/en/build-with-claude/prompt-caching>). A part shorter than
/// the model's minimum (512 tokens for the current models) is simply not cached.
///
/// The conversation is not marked: writing the cache costs more than plain input, and an order
/// of one or two rounds would pay that without ever reading it.
fn system(request: &AiRequest) -> Value {
    let (stable, changing) = request.system_parts();
    if stable.is_empty() {
        return json!(changing);
    }
    let mut blocks = vec![json!({
        "type": "text",
        "text": stable,
        "cache_control": { "type": "ephemeral" },
    })];
    // Claude refuses an empty text block.
    if !changing.is_empty() {
        blocks.push(json!({ "type": "text", "text": changing }));
    }
    Value::Array(blocks)
}

fn tool(tool: &AiTool) -> Value {
    json!({
        "name": tool.name,
        "description": tool.description,
        "input_schema": tool.input_schema,
    })
}

/// A message: the user's with the attachments before the text (as Claude advises), an
/// answer of the same model as it gave it if it is at hand, else rebuilt from text and tool
/// calls, and the tool results as a message of the user.
fn message(message: &AiMessage, model: &str) -> Value {
    match message {
        AiMessage::User { text, attachments } => {
            let mut content: Vec<Value> = attachments.iter().map(attachment).collect();
            content.push(json!({ "type": "text", "text": text }));
            json!({ "role": "user", "content": content })
        }
        AiMessage::Assistant {
            text,
            tool_calls,
            provider_content,
        } => {
            let content = own_content(provider_content.as_ref(), model).unwrap_or_else(|| {
                let text = (!text.is_empty()).then(|| json!({ "type": "text", "text": text }));
                text.into_iter()
                    .chain(tool_calls.iter().map(tool_use))
                    .collect()
            });
            json!({ "role": "assistant", "content": content })
        }
        AiMessage::ToolResults { results } => {
            let content: Vec<Value> = results.iter().map(tool_result).collect();
            json!({ "role": "user", "content": content })
        }
    }
}

/// The content blocks of `content`, if Claude wrote them with `model`: thinking blocks are
/// bound to the model, and another provider's content is nothing Claude reads.
fn own_content(content: Option<&Value>, model: &str) -> Option<Value> {
    let content = content?;
    (content["origin"] == ORIGIN && content["model"] == model).then(|| content["blocks"].clone())
}

/// An image as an image block, a PDF and a text as a document with the name as its title.
fn attachment(attachment: &AiAttachment) -> Value {
    match attachment {
        AiAttachment::Image {
            media_type, data, ..
        } => json!({
            "type": "image",
            "source": {
                "type": "base64",
                "media_type": media_type,
                "data": BASE64.encode(data),
            },
        }),
        AiAttachment::Pdf { name, data } => json!({
            "type": "document",
            "title": name,
            "source": {
                "type": "base64",
                "media_type": "application/pdf",
                "data": BASE64.encode(data),
            },
        }),
        AiAttachment::Text { name, text } => json!({
            "type": "document",
            "title": name,
            "source": { "type": "text", "media_type": "text/plain", "data": text },
        }),
    }
}

fn tool_use(call: &AiToolCall) -> Value {
    json!({
        "type": "tool_use",
        "id": call.id,
        "name": call.name,
        "input": call.arguments,
    })
}

/// A tool result; `is_error` only for a failed call.
fn tool_result(result: &AiToolResult) -> Value {
    let mut block = json!({
        "type": "tool_result",
        "tool_use_id": result.call_id,
        "content": result.content,
    });
    if result.is_error {
        block["is_error"] = json!(true);
    }
    block
}
