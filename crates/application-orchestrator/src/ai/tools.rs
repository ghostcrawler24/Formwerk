//! The tools of the AI (Tool Use), each with its JSON Schema, and running them on the
//! orchestrator. Reading tools are offered in every mode; tools that change the project
//! come with the modes Approval and Full Access.

use ai_provider::{AiTool, AiToolCall, AiToolResult};
use serde_json::{Map, Value, json};

use super::context::overview;
use super::{AiChatLine, AiMode};
use crate::Orchestrator;

/// „Übersicht“: the overview of the model, as in the system text, but as it is now.
const OVERVIEW: &str = "overview";
/// „Bauteil lesen“: the parameters of one component.
const READ_COMPONENT: &str = "read_component";

/// The tools offered to the AI in `mode`; in Ask only the reading ones.
pub(crate) fn offered(mode: AiMode) -> Vec<AiTool> {
    match mode {
        AiMode::Ask => reading_tools(),
    }
}

/// The tools that only read, for every mode.
fn reading_tools() -> Vec<AiTool> {
    vec![
        AiTool {
            name: OVERVIEW.to_string(),
            description: "Übersicht des Modells, wie sie jetzt ist: Storeys und Bauteile mit ID, \
                          Typ, Name und Host-Baum, ohne Parameter."
                .to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {},
                "additionalProperties": false,
            }),
        },
        AiTool {
            name: READ_COMPONENT.to_string(),
            description: "Liest die Parameter eines Bauteils (Längen in Metern, Winkel in Grad)."
                .to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "id": {
                        "type": "string",
                        "description": "ID des Bauteils, z. B. wall-001",
                    },
                },
                "required": ["id"],
                "additionalProperties": false,
            }),
        },
    ]
}

/// What running a tool call gave: the result for the AI and the line for the chat.
pub(crate) struct ToolRun {
    pub(crate) result: AiToolResult,
    pub(crate) line: AiChatLine,
}

/// Runs `call` on `orchestrator`, which has an open project. A call the tools cannot run
/// (an unknown tool, a missing argument, an unknown component) is a result with
/// `is_error` for the AI to read, never an error of the order.
pub(crate) fn run(orchestrator: &Orchestrator, call: &AiToolCall) -> ToolRun {
    let outcome = match call.name.as_str() {
        OVERVIEW => orchestrator
            .current_project()
            .map(|project| (overview(&project.snapshot), "Übersicht gelesen".to_string()))
            .map_err(|error| error.to_string()),
        READ_COMPONENT => read_component(orchestrator, &call.arguments),
        name => Err(format!("Unbekanntes Werkzeug „{name}“")),
    };
    // A failed call tells the AI and the chat the same message.
    let (content, line, ok) = match outcome {
        Ok((content, done)) => (content, done, true),
        Err(message) => (message.clone(), message, false),
    };
    ToolRun {
        result: AiToolResult {
            call_id: call.id.clone(),
            content,
            is_error: !ok,
        },
        line: AiChatLine::System { ok, text: line },
    }
}

/// „Bauteil lesen“: the ID, type and parameters of the component `arguments.id` as JSON,
/// and the line „Bauteil … gelesen“.
fn read_component(
    orchestrator: &Orchestrator,
    arguments: &Value,
) -> Result<(String, String), String> {
    let Some(id) = arguments.get("id").and_then(Value::as_str) else {
        return Err("read_component braucht die ID eines Bauteils (id).".to_string());
    };
    let not_read = |message: String| format!("Bauteil {id} nicht gelesen: {message}");
    let snapshot = &orchestrator
        .current_project()
        .map_err(|error| not_read(error.to_string()))?
        .snapshot;
    let parameters = orchestrator
        .object_parameters(&[id.to_string()])
        .map_err(|error| not_read(error.to_string()))?;
    let object_type = snapshot
        .objects()
        .iter()
        .find(|object| object.id() == id)
        .map(|object| object.object_type());
    let values: Map<String, Value> = parameters
        .into_iter()
        .map(|parameter| (parameter.key, json!(parameter.value)))
        .collect();
    let content = json!({ "id": id, "type": object_type, "parameters": values }).to_string();
    Ok((content, format!("Bauteil {id} gelesen")))
}
