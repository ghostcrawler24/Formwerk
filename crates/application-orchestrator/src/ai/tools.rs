//! The tools of the AI (Tool Use), each with its JSON Schema, and running them on the
//! orchestrator. Reading tools are offered in every mode; tools that change the project
//! come with the modes Approval and Full Access.

use ai_provider::{AiTool, AiToolCall, AiToolResult};
use serde_json::{Map, Value, json};

use super::context::overview;
use super::docs::describe;
use super::ids::{path_with_record_ids, with_record_ids};
use super::project_files::{MAX_FILE_BYTES, READ_PLACES, read_file};
use super::{AiChatLine, AiMode};
use crate::{Criterion, Orchestrator, ValueOrigin};

/// „Übersicht“: the overview of the model, as in the system text, but as it is now.
const OVERVIEW: &str = "overview";
/// „Bauteil lesen“: the parameters of one component.
const READ_COMPONENT: &str = "read_component";
/// „Nach Kriterien auswählen“ (#229): the components that criteria hit, selected in the
/// active view.
const SELECT_BY_CRITERIA: &str = "select_by_criteria";
/// „Projektdatei lesen“ (#285): the text of a file of the project.
pub(crate) const READ_PROJECT_FILE: &str = "read_project_file";
/// „Typ beschreiben“ (#286): the fields and rules of a type, or a term, as Markdown.
pub(crate) const DESCRIBE_TYPE: &str = "describe_type";

/// The tools offered to the AI in `mode`; in Ask only the reading ones. With the patch
/// prototype `patch` (#289) on, Approval and Full Access also offer `propose_patch`.
pub(crate) fn offered(mode: AiMode, patch: bool) -> Vec<AiTool> {
    match mode {
        AiMode::Ask => reading_tools(),
        AiMode::FullAccess | AiMode::Approval => [reading_tools(), changing_tools(patch)].concat(),
    }
}

/// Of `tools`, those `limit` names, in their order (#290); all of them without a limit.
pub(crate) fn limited(tools: Vec<AiTool>, limit: Option<&[String]>) -> Vec<AiTool> {
    match limit {
        Some(limit) => tools
            .into_iter()
            .filter(|tool| limit.contains(&tool.name))
            .collect(),
        None => tools,
    }
}

/// The tools that change the project, for Approval and Full Access: „Änderung
/// vorschlagen“, run by the AI Change Set of the order, and with `patch` „Patch
/// vorschlagen“ of the patch prototype, run by the patches of the order; neither by
/// [`run`].
fn changing_tools(patch: bool) -> Vec<AiTool> {
    let mut tools = vec![super::proposal::tool()];
    if patch {
        tools.push(super::patch::tool());
    }
    tools
}

/// The tools that only read, for every mode.
fn reading_tools() -> Vec<AiTool> {
    vec![
        AiTool {
            name: OVERVIEW.to_string(),
            description: "Übersicht des Modells, wie sie jetzt ist: Storeys und Bauteile mit ID, \
                          Typ, Name, Beschreibung, Host-Baum, Kennwerten und Meldungen der Prüfung \
                          (findings; alle Parameter: read_component)."
                .to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {},
                "additionalProperties": false,
            }),
        },
        AiTool {
            name: READ_COMPONENT.to_string(),
            description: "Liest die Parameter eines Bauteils (Längen in Metern, Winkel in Grad); \
                          bei Fenster und Tür mit Typ auch, welche Werte aus dem Typ kommen \
                          (fromType) und welche es überschreibt (overridden)."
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
        select_by_criteria_tool(),
        read_project_file_tool(),
        AiTool {
            name: DESCRIBE_TYPE.to_string(),
            description: "Beschreibt einen Typ als Markdown mit Feldern (Schlüssel, Art, Einheit, \
                          Grenzen, Standard) und Regeln: eine Bauteilart (z. B. wall, window), \
                          eine Attributart (z. B. layer, assembly), project, storeys oder einen \
                          Befehl von propose_change (z. B. createWall), ids (Main ID, \
                          Branch ID, branchId); oder schlägt einen Begriff nach (z. B. \
                          Subblock, Bezugsseite). Ein unbekannter Name liefert die Liste der \
                          bekannten."
                .to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "name": {
                        "type": "string",
                        "description": "Name des Typs oder Begriffs, z. B. wall",
                    },
                },
                "required": ["name"],
                "additionalProperties": false,
            }),
        },
    ]
}

/// The tool „Projektdatei lesen“ (#285): the text of a file of the project as the open
/// project has it now. It only reads.
fn read_project_file_tool() -> AiTool {
    AiTool {
        name: READ_PROJECT_FILE.to_string(),
        description: format!(
            "Liest den Text einer Datei des Projekts, wie das offene Projekt sie jetzt hat \
             (auch mit Änderungen, die noch nicht gesichert sind). Erlaubt sind {}; höchstens \
             {} KB je Datei. Ein Block liegt in objects/<ID>/object.json, ein Subblock (z. B. \
             ein Fenster) im Ordner seines Hosts in objects/<Host-ID>/<ID>.json. Ändert nichts \
             am Projekt.",
            READ_PLACES.describe(),
            MAX_FILE_BYTES / 1024
        ),
        input_schema: json!({
            "type": "object",
            "properties": {
                "path": {
                    "type": "string",
                    "description": "Pfad relativ zum Projektordner, z. B. objects/wall-001/object.json",
                },
            },
            "required": ["path"],
            "additionalProperties": false,
        }),
    }
}

/// The tool „Nach Kriterien auswählen“ (#229): the operation of *Suchen & Auswählen*. It
/// only reads; the app selects the hits in the active view when the order ends.
fn select_by_criteria_tool() -> AiTool {
    AiTool {
        name: SELECT_BY_CRITERIA.to_string(),
        description: "Wählt die Bauteile aus, auf die alle Kriterien zutreffen (ohne Kriterien: \
                      alle), in der aktiven View des Nutzers und gibt ihre IDs zurück. Bauteile \
                      auf ausgeblendeten oder gesperrten Layern fehlen. Ändert nichts am Projekt. \
                      Felder: type (Bauteilart: wall, slab, window, door, freeform für eine \
                      Freiform, genericObject für ein Objekt, stair für eine Treppe), layer \
                      (Layer-ID), assembly \
                      (Assembly-ID, null für keine), buildingMaterial (Building-Material-ID), \
                      storey (ID des Base Storey; bei Fenstern und Türen das der Wand), height \
                      und thickness (Gesamtdicke, beide in Metern), name, renovationStatus \
                      (existing, demolish oder new), function (Funktion einer Decke, z. B. \
                      floor), windowType und doorType (ID des Fenster- bzw. Türtyps), typeRef \
                      (ID eines Fenster- oder Türtyps, null für ohne Typ), host (ID der Wand, \
                      in der ein Fenster oder eine Tür steht), id (ID des Bauteils, die Main ID \
                      oder die Branch ID, die es vorher hatte). Vergleiche: is und isNot; für \
                      height und thickness auch lessThan und greaterThan; für name und id auch \
                      contains (ohne Groß-/Kleinschreibung). \
                      Der Wert ist Text für type, storey, name, renovationStatus, function und id, \
                      eine ID für layer, assembly, buildingMaterial, windowType, doorType, \
                      typeRef und host, eine Zahl für height und thickness."
            .to_string(),
        input_schema: json!({
            "type": "object",
            "properties": {
                "criteria": {
                    "type": "array",
                    "description": "Alle Kriterien müssen zutreffen.",
                    "items": {
                        "type": "object",
                        "properties": {
                            "field": {
                                "type": "string",
                                "enum": [
                                    "type", "layer", "assembly", "buildingMaterial", "storey",
                                    "height", "thickness", "name", "renovationStatus", "function",
                                    "windowType", "doorType", "typeRef", "host", "id"
                                ],
                            },
                            "operator": {
                                "type": "string",
                                "enum": ["is", "isNot", "lessThan", "greaterThan", "contains"],
                            },
                            "value": {
                                "description": "Text, ID oder Zahl, je nach Feld; null für keine ID.",
                            },
                        },
                        "required": ["field", "operator", "value"],
                        "additionalProperties": false,
                    },
                },
                "storey": {
                    "type": "string",
                    "description": "Nur Bauteile dieses Base Storey, z. B. storey-ground.",
                },
            },
            "additionalProperties": false,
        }),
    }
}

/// What running a tool call gave: the result for the AI and the line for the chat.
pub(crate) struct ToolRun {
    pub(crate) result: AiToolResult,
    pub(crate) line: AiChatLine,
    /// The IDs the call selected for the active view, if it was a selection.
    pub(crate) select: Option<Vec<String>>,
}

/// Runs `call` on `orchestrator`, which has an open project. A call the tools cannot run
/// (an unknown tool, a missing argument, an unknown component) is a result with
/// `is_error` for the AI to read, never an error of the order.
pub(crate) fn run(orchestrator: &Orchestrator, call: &AiToolCall) -> ToolRun {
    let mut select = None;
    // A component may be named by either form of its ID; the tools see the ID its records
    // have (#462, #453).
    let current = || match orchestrator.current_project() {
        Ok(project) => with_record_ids(&project.id_aliases, &call.arguments),
        Err(_) => call.arguments.clone(),
    };
    let outcome = match call.name.as_str() {
        OVERVIEW => orchestrator
            .current_project()
            .map(|project| {
                let rechecked = orchestrator.rechecked(project);
                let (snapshot, report) = project.state_or(rechecked.as_deref());
                (overview(snapshot, report), "Übersicht gelesen".to_string())
            })
            .map_err(|error| error.to_string()),
        READ_COMPONENT => read_component(orchestrator, &current()),
        SELECT_BY_CRITERIA => {
            select_by_criteria(orchestrator, &current()).map(|(content, done, ids)| {
                select = Some(ids);
                (content, done)
            })
        }
        READ_PROJECT_FILE => read_project_file(orchestrator, &call.arguments),
        DESCRIBE_TYPE => describe_type(orchestrator, &call.arguments),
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
        select,
    }
}

/// „Bauteil lesen“: the ID, type and parameters of the component `arguments.id` as JSON,
/// and the line „Bauteil … gelesen“. The parameters of a window or door with a type are the
/// values as they resolve with it; `fromType` names the keys whose value comes from the type,
/// `overridden` those whose value of the type it overrides (Story 43).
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
    // The values of the type of a window or door with a type (#434): which come from the type
    // and which it overrides.
    let keys_from = |origin: ValueOrigin| -> Vec<&str> {
        parameters
            .iter()
            .filter(|parameter| parameter.origin == Some(origin))
            .map(|parameter| parameter.key.as_str())
            .collect()
    };
    let from_type = keys_from(ValueOrigin::Type);
    let overridden = keys_from(ValueOrigin::Override);
    let mut content = json!({
        "id": id,
        "type": object_type,
        "parameters": parameters
            .iter()
            .map(|parameter| (parameter.key.clone(), json!(parameter.value)))
            .collect::<Map<String, Value>>(),
    });
    if !from_type.is_empty() || !overridden.is_empty() {
        content["fromType"] = json!(from_type);
        content["overridden"] = json!(overridden);
    }
    Ok((content.to_string(), format!("Bauteil {id} gelesen")))
}

/// „Projektdatei lesen“: the text of the file `arguments.path` from the snapshot of the
/// open project, and the line „Datei … gelesen“. A path outside the allowed places, a
/// missing or a too large file is a message for the AI.
fn read_project_file(
    orchestrator: &Orchestrator,
    arguments: &Value,
) -> Result<(String, String), String> {
    let Some(path) = arguments.get("path").and_then(Value::as_str) else {
        return Err("read_project_file braucht den Pfad einer Datei (path).".to_string());
    };
    let project = orchestrator
        .current_project()
        .map_err(|error| format!("Datei {path} nicht gelesen: {error}"))?;
    // A path may name the component by either form of its ID (#453).
    let path = path_with_record_ids(&project.id_aliases, path);
    let (shown, text) = read_file(&project.snapshot, &path)?;
    Ok((text, format!("Datei {shown} gelesen")))
}

/// „Typ beschreiben“: the description of the type `arguments.name` ([`describe`]), with the
/// standard values of the open project, and the line „Typ … beschrieben“. An unknown name
/// gives the list of the known ones, for the AI to choose from, not an error.
fn describe_type(
    orchestrator: &Orchestrator,
    arguments: &Value,
) -> Result<(String, String), String> {
    let Some(name) = arguments.get("name").and_then(Value::as_str) else {
        return Err("describe_type braucht den Namen eines Typs (name).".to_string());
    };
    let snapshot = orchestrator
        .current_project()
        .ok()
        .map(|project| &project.snapshot);
    Ok(match describe(name, snapshot) {
        Ok(text) => (text, format!("Typ {name} beschrieben")),
        Err(known) => (
            known,
            format!("Typ {name} unbekannt, Liste der Typen gelesen"),
        ),
    })
}

/// „Nach Kriterien auswählen“: the IDs that `arguments.criteria` (all components without)
/// hit, with `arguments.storey` only those of that Storey, as JSON for the AI, the line
/// „n Bauteile ausgewählt“ and the IDs. It reads only: nothing changes, nothing is logged.
fn select_by_criteria(
    orchestrator: &Orchestrator,
    arguments: &Value,
) -> Result<(String, String, Vec<String>), String> {
    let not_selected =
        |message: String| format!("Auswahl nach Kriterien fehlgeschlagen: {message}");
    let criteria: Vec<Criterion> = match arguments.get("criteria") {
        None | Some(Value::Null) => Vec::new(),
        Some(criteria) => serde_json::from_value(criteria.clone()).map_err(|error| {
            not_selected(format!(
                "criteria braucht eine Liste aus field, operator und value ({error})"
            ))
        })?,
    };
    let storey = match arguments.get("storey") {
        None | Some(Value::Null) => None,
        Some(Value::String(storey)) => Some(storey.as_str()),
        Some(_) => return Err(not_selected("storey braucht eine ID als Text".to_string())),
    };
    let ids = orchestrator
        .select_by_criteria(&criteria, storey)
        .map_err(|error| not_selected(error.to_string()))?;
    let count = ids.len();
    let line = match count {
        1 => "1 Bauteil ausgewählt".to_string(),
        count => format!("{count} Bauteile ausgewählt"),
    };
    let content = json!({ "count": count, "ids": ids }).to_string();
    Ok((content, line, ids))
}
