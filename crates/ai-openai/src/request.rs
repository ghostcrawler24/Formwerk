//! An [`AiRequest`] as the JSON body of the Chat Completions API, which local servers speak.

use ai_provider::{AiAttachment, AiMessage, AiRequest, AiTool, AiToolCall, AiToolResult};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde_json::{Map, Value, json};

/// The body of the request: the model (a local server without one picks its own), the system
/// text as the first message (left out if empty; its stable part stands first, so a server
/// that caches does it by itself), the tools and the conversation.
pub(crate) fn body(request: &AiRequest) -> Value {
    let mut body = Map::new();
    if let Some(model) = &request.model {
        body.insert("model".to_string(), json!(model));
    }
    let system = (!request.system.is_empty())
        .then(|| json!({ "role": "system", "content": request.system }));
    body.insert(
        "messages".to_string(),
        system
            .into_iter()
            .chain(request.messages.iter().flat_map(messages))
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
        "function": {
            "name": tool.name,
            "description": tool.description,
            "parameters": tool.input_schema,
        },
    })
}

/// The messages of one message of the conversation: the results of the tools are one
/// message each here, not one message of the user for all.
fn messages(message: &AiMessage) -> Vec<Value> {
    match message {
        AiMessage::User { text, attachments } => {
            let mut content: Vec<Value> = attachments.iter().map(attachment).collect();
            content.push(json!({ "type": "text", "text": text }));
            vec![json!({ "role": "user", "content": content })]
        }
        AiMessage::Assistant {
            text, tool_calls, ..
        } => {
            let mut message = json!({
                "role": "assistant",
                "content": if text.is_empty() { Value::Null } else { json!(text) },
            });
            if !tool_calls.is_empty() {
                message["tool_calls"] = tool_calls.iter().map(tool_call).collect();
            }
            vec![message]
        }
        AiMessage::ToolResults { results } => results.iter().map(tool_result).collect(),
    }
}

/// An image as a data URL, a PDF as a file, a text inline with the name of its file.
fn attachment(attachment: &AiAttachment) -> Value {
    match attachment {
        AiAttachment::Image {
            media_type, data, ..
        } => json!({
            "type": "image_url",
            "image_url": { "url": data_url(media_type, data) },
        }),
        AiAttachment::Pdf { name, data } => json!({
            "type": "file",
            "file": {
                "filename": name,
                "file_data": data_url("application/pdf", data),
            },
        }),
        AiAttachment::Text { name, text } => {
            json!({ "type": "text", "text": format!("Datei {name}:\n{text}") })
        }
    }
}

pub(crate) fn data_url(media_type: &str, data: &[u8]) -> String {
    format!("data:{media_type};base64,{}", BASE64.encode(data))
}

/// A call of a tool; the arguments go as text, as the API has them.
fn tool_call(call: &AiToolCall) -> Value {
    json!({
        "id": call.id,
        "type": "function",
        "function": { "name": call.name, "arguments": call.arguments.to_string() },
    })
}

/// A tool result as a message.
fn tool_result(result: &AiToolResult) -> Value {
    json!({ "role": "tool", "tool_call_id": result.call_id, "content": result_text(result) })
}

/// The text of a tool result; neither API has a flag for a failed call, so the text says it.
pub(crate) fn result_text(result: &AiToolResult) -> String {
    if result.is_error {
        format!("Fehler: {}", result.content)
    } else {
        result.content.clone()
    }
}
