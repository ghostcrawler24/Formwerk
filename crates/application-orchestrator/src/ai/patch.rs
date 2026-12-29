//! Der Patch-Prototyp (#289): the tool „Patch vorschlagen“ (`propose_patch`), with which the
//! AI describes a change as a JSON Patch (RFC 6902: `add`, `remove`, `replace`, `move`,
//! `copy`, `test`) on a file of the project. It is offered only while the debug switch of
//! the orchestrator is on ([`Orchestrator::set_ai_patch_prototype`]) and serves to measure
//! the writing way „Code“ on the Testaufträge (#280).
//!
//! The orchestrator applies the patch to the text of the record in the snapshot, and the
//! kernel checks the project state with the new record through „Records ersetzen“ with the
//! Herkunft KI, so AI Access and locked Layers apply; only the Validation Errors it adds
//! block it. The AI gets „gültig“ with the Change Entries, or „blockiert“ with the kernel's
//! messages. Nothing is applied: no preview in Approval, no Undo Step, no Provenance Log. A
//! later patch of the same order is checked on the state after the valid ones before it.
//! Creating or deleting a file is outside the prototype. The answer to a valid patch names the
//! fields that have a command of their own, as the AI Command Registry knows them (#511).

use ai_provider::{AiTool, AiToolCall, AiToolResult};
use project_kernel::{
    ChangeSource, ProjectChange, ProjectSnapshot, RecordReplacement, check_change, new_errors,
    validate_project,
};
use serde_json::{Value, json};

use super::AiChatLine;
use super::change_set::{change_text, entry_change};
use super::commands::{RecordKind, command_for_field};
use super::ids::{path_with_record_ids, with_record_ids};
use super::project_files::{PATCH_PLACES, allowed_path, shown};
use super::registry::RegisteredAiTool;
use crate::Orchestrator;

/// „Patch vorschlagen“ (#289): a JSON Patch on a file of the project, checked, not applied.
const PROPOSE_PATCH: &str = "propose_patch";

/// „Patch vorschlagen“ for the AI Command Registry, in Approval and Full Access while the
/// switch is on: checked with the patches of the order, never applied.
pub(super) fn registered() -> RegisteredAiTool {
    RegisteredAiTool::own_writing(tool(), |writes, orchestrator, call| {
        let (result, line) = writes.patches.propose(orchestrator, call);
        (result, Some(line))
    })
    .of_prototype()
}

/// The tool „Patch vorschlagen“ with its schema.
fn tool() -> AiTool {
    AiTool {
        name: PROPOSE_PATCH.to_string(),
        description: format!(
            "Prüft eine Änderung als JSON Patch (RFC 6902: add, remove, replace, move, copy, \
             test) an einer bestehenden Datei des Projekts, wie Formwerk jede Änderung prüft \
             (Validation, Sperre für die KI), und sagt, ob sie gültig ist und welche Bauteile \
             sie ändert, oder warum sie blockiert ist. Erlaubt sind {}; Dateien anlegen oder \
             löschen geht nicht. Der Patch wird nicht angewendet; ein weiterer Patch dieses \
             Auftrags gilt auf dem Stand nach den gültigen davor.",
            PATCH_PLACES.describe()
        ),
        input_schema: json!({
            "type": "object",
            "properties": {
                "path": {
                    "type": "string",
                    "description": "Pfad relativ zum Projektordner, z. B. objects/wall-001/object.json",
                },
                "patch": {
                    "type": "array",
                    "description": "Die Operationen des JSON Patch, in ihrer Reihenfolge.",
                    "items": {
                        "type": "object",
                        "properties": {
                            "op": {
                                "type": "string",
                                "enum": ["add", "remove", "replace", "move", "copy", "test"],
                            },
                            "path": {
                                "type": "string",
                                "description": "JSON Pointer, z. B. /parameters/thickness",
                            },
                            "from": {
                                "type": "string",
                                "description": "JSON Pointer der Quelle, für move und copy",
                            },
                            "value": {
                                "description": "Der Wert, für add, replace und test",
                            },
                        },
                        "required": ["op", "path"],
                    },
                },
            },
            "required": ["path", "patch"],
            "additionalProperties": false,
        }),
    }
}

/// The patches of an order: the project state after its valid ones, on which the next one
/// is checked; `None` before the first valid one.
#[derive(Default)]
pub(crate) struct Patches {
    state: Option<ProjectSnapshot>,
}

impl Patches {
    /// The call `call` of „Patch vorschlagen“ on the open project of `orchestrator`: the
    /// result for the AI and the line for the chat, the same message when it is refused.
    pub(crate) fn propose(
        &mut self,
        orchestrator: &Orchestrator,
        call: &AiToolCall,
    ) -> (AiToolResult, AiChatLine) {
        let (content, line, ok) = match self.check(orchestrator, &call.arguments) {
            Ok((content, line)) => (content, line, true),
            Err(message) => (message.clone(), message, false),
        };
        (
            AiToolResult {
                call_id: call.id.clone(),
                content,
                is_error: !ok,
            },
            AiChatLine::System { ok, text: line },
        )
    }

    /// Applies the patch `arguments.patch` to the file `arguments.path` and checks the
    /// state with it: the result for the AI and the line for the chat when it is valid,
    /// else why not. A valid patch's state becomes the one the next patch is checked on.
    fn check(
        &mut self,
        orchestrator: &Orchestrator,
        arguments: &Value,
    ) -> Result<(String, String), String> {
        let (Some(path), Some(patch)) = (
            arguments.get("path").and_then(Value::as_str),
            arguments.get("patch"),
        ) else {
            return Err(
                "propose_patch braucht den Pfad einer Datei (path) und einen JSON Patch (patch)."
                    .to_string(),
            );
        };
        let project = orchestrator
            .current_project()
            .map_err(|error| format!("Patch an {path} ist ungültig: {error}"))?;
        // Path and values may name a component by either form of its ID (#453).
        let path = path_with_record_ids(&project.id_aliases, path);
        let patch = with_record_ids(&project.id_aliases, patch);
        let relative = allowed_path(&path, &PATCH_PLACES)?;
        let shown = shown(&relative);
        let refused = |reason: String| format!("Patch an {shown} ist ungültig: {reason}");
        let fields = changed_fields(&patch);
        let patch: json_patch::Patch = serde_json::from_value(patch)
            .map_err(|error| refused(format!("kein JSON Patch nach RFC 6902 ({error})")))?;
        let snapshot = match &self.state {
            Some(state) => state.clone(),
            None => project.snapshot.clone(),
        };
        let Some(record) = snapshot.record(&relative) else {
            return Err(format!(
                "Datei „{shown}“ nicht gefunden; ein Patch ändert nur eine bestehende Datei."
            ));
        };
        let mut json: Value = serde_json::from_str(record.text())
            .map_err(|error| refused(format!("die Datei ist kein JSON ({error})")))?;
        let commands = commands_for(&fields, &RecordKind::of(&relative, &json));
        json_patch::patch(&mut json, &patch).map_err(|error| refused(error.to_string()))?;
        let mut text = serde_json::to_string_pretty(&json).expect("a JSON value serializes");
        text.push('\n');
        let change = ProjectChange::ReplaceRecords(vec![RecordReplacement {
            path: relative.clone(),
            text,
        }]);
        let source = ChangeSource::Ai {
            allowed_once: Vec::new(),
        };
        let checked = check_change(&snapshot, &change, &source)
            .map_err(|error| refused(error.to_string()))?;
        let (outcome, after) = checked.into_parts();
        let Some(after) = after else {
            let mut message = format!(
                "Patch an {shown} ist blockiert: {}.",
                new_errors(&validate_project(&snapshot), outcome.report())
                    .iter()
                    .map(|diagnostic| diagnostic.message())
                    .collect::<Vec<_>>()
                    .join("; ")
            );
            if !outcome.locked_for_ai().is_empty() {
                message.push_str(
                    " Für die KI gesperrte Bauteile änderst du nicht; der Nutzer entscheidet.",
                );
            }
            return Err(message);
        };
        let changes: Vec<String> = outcome
            .entries()
            .iter()
            .map(|entry| change_text(&entry_change(entry, &[&after, &snapshot])))
            .collect();
        let mut content = if changes.is_empty() {
            format!("Patch an {shown} gültig, ohne Änderung. Er wird nicht angewendet.")
        } else {
            format!(
                "Patch an {shown} gültig ({}). Er wird nicht angewendet; ein weiterer Patch \
                 gilt auf dem Stand danach.",
                changes.join(", ")
            )
        };
        content.push_str(&commands);
        self.state = Some(after);
        Ok((content, format!("Patch an {shown} geprüft: gültig")))
    }
}

/// The JSON Pointers of the fields that the operations of `patch` change, each once.
fn changed_fields(patch: &Value) -> Vec<String> {
    let mut fields: Vec<String> = Vec::new();
    for operation in patch.as_array().into_iter().flatten() {
        let keys: &[&str] = match operation["op"].as_str() {
            Some("test") => &[],
            Some("move") => &["from", "path"],
            _ => &["path"],
        };
        for field in keys.iter().filter_map(|key| operation[*key].as_str()) {
            if !fields.iter().any(|known| known == field) {
                fields.push(field.to_string());
            }
        }
    }
    fields
}

/// The sentence that names those of `fields` of a record of the kind `record` that a command
/// changes, each with its command; empty without one.
fn commands_for(fields: &[String], record: &RecordKind) -> String {
    let named: Vec<String> = fields
        .iter()
        .filter_map(|field| Some(format!("{field} ({})", command_for_field(record, field)?)))
        .collect();
    if named.is_empty() {
        return String::new();
    }
    format!(" Felder mit eigenem Befehl: {}.", named.join(", "))
}
