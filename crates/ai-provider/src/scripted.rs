//! The scripted fake provider for tests and the end-to-end demo.

use std::collections::VecDeque;
use std::fs;
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::Deserialize;

use crate::{
    AiError, AiErrorKind, AiProvider, AiRequest, AiResponse, AiToolCall, StopReason, TokenUsage,
};

/// A provider that plays a script instead of asking a model: each request gets the next
/// answer of the script, whatever it asks, and the provider keeps every request it got
/// ([`ScriptedProvider::requests`]). The app has it only with the environment variable
/// `FORMWERK_E2E_AI_SCRIPT` in a debug build.
///
/// The script is a JSON array of answers, in order, e.g.
///
/// ```json
/// [
///   { "toolCalls": [{ "name": "read_component", "arguments": { "id": "wall-001" } }] },
///   { "text": "Die Wand ist 0,24 m dick.", "tokens": { "input": 1200, "output": 40 } }
/// ]
/// ```
///
/// Each answer has a `text` (empty if left out), `toolCalls` (none if left out; a call
/// without `id` gets `call-1`, `call-2`, … and without `arguments` an empty object) and
/// `tokens` (none if left out). With `"echoSystem": true` the text is the system text of the
/// request, so a demo can show what the model gets (#291). With tool calls it stops for them, without it ends. A request
/// after the last answer gets an error of the kind [`AiErrorKind::Provider`].
#[derive(Debug)]
pub struct ScriptedProvider {
    script: Mutex<Script>,
}

#[derive(Debug, Default)]
struct Script {
    answers: VecDeque<ScriptedAnswer>,
    requests: Vec<AiRequest>,
    calls: usize,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ScriptedAnswer {
    #[serde(default)]
    text: String,
    #[serde(default)]
    echo_system: bool,
    #[serde(default)]
    tool_calls: Vec<ScriptedToolCall>,
    #[serde(default)]
    tokens: ScriptedTokens,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ScriptedToolCall {
    id: Option<String>,
    name: String,
    #[serde(default = "empty_object")]
    arguments: serde_json::Value,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct ScriptedTokens {
    input: u64,
    output: u64,
}

fn empty_object() -> serde_json::Value {
    serde_json::Value::Object(serde_json::Map::new())
}

impl ScriptedProvider {
    /// The provider with the script `script` (see [`ScriptedProvider`]); an error with the
    /// reason if it is no such script.
    pub fn from_json(script: &str) -> Result<Self, String> {
        let answers: Vec<ScriptedAnswer> = serde_json::from_str(script)
            .map_err(|error| format!("invalid script of the fake AI provider: {error}"))?;
        Ok(Self {
            script: Mutex::new(Script {
                answers: answers.into(),
                ..Script::default()
            }),
        })
    }

    /// The provider with the script in the file `path`; an error with the reason if the
    /// file cannot be read or holds no script.
    pub fn from_file(path: &Path) -> Result<Self, String> {
        let script = fs::read_to_string(path).map_err(|error| {
            format!(
                "the script of the fake AI provider {} cannot be read: {error}",
                path.display()
            )
        })?;
        Self::from_json(&script)
    }

    /// Every request the provider got, the first first.
    pub fn requests(&self) -> Vec<AiRequest> {
        self.script().requests.clone()
    }

    fn script(&self) -> MutexGuard<'_, Script> {
        self.script.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl AiProvider for ScriptedProvider {
    fn send(&self, request: &AiRequest) -> Result<AiResponse, AiError> {
        let mut script = self.script();
        script.requests.push(request.clone());
        let answer = script.answers.pop_front().ok_or_else(|| {
            AiError::new(
                AiErrorKind::Provider,
                "the script of the fake AI provider has no answer left",
            )
        })?;
        let tool_calls: Vec<AiToolCall> = answer
            .tool_calls
            .into_iter()
            .map(|call| {
                script.calls += 1;
                AiToolCall {
                    id: call.id.unwrap_or_else(|| format!("call-{}", script.calls)),
                    name: call.name,
                    arguments: call.arguments,
                }
            })
            .collect();
        Ok(AiResponse {
            text: if answer.echo_system {
                request.system.clone()
            } else {
                answer.text
            },
            stop_reason: if tool_calls.is_empty() {
                StopReason::EndTurn
            } else {
                StopReason::ToolUse
            },
            tool_calls,
            tokens: TokenUsage {
                input: answer.tokens.input,
                output: answer.tokens.output,
            },
            provider_content: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(system: &str) -> AiRequest {
        AiRequest {
            model: None,
            system: system.to_string(),
            messages: Vec::new(),
            tools: Vec::new(),
            key: None,
            address: None,
        }
    }

    #[test]
    fn an_answer_can_say_the_system_text_it_got() {
        let provider =
            ScriptedProvider::from_json(r#"[{ "echoSystem": true }, { "text": "fest" }]"#)
                .expect("a valid script");
        let echoed = provider
            .send(&request("Übersicht: Wand mit Eingang"))
            .unwrap();
        assert_eq!(echoed.text, "Übersicht: Wand mit Eingang");
        let fixed = provider.send(&request("anderer Text")).unwrap();
        assert_eq!(fixed.text, "fest");
    }
}
