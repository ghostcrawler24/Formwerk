//! Formwerk's own tools of the AI (Tool Use) for the AI Command Registry (`registry.rs`):
//! the reading ones with their JSON Schema and what they do on the orchestrator, then the
//! writing ones of `proposal.rs`, `patch.rs` and `memory.rs`.

use std::collections::HashSet;

use ai_provider::AiTool;
use project_kernel::{Object3d, OpeningDetail, ProjectSnapshot, opening_details};
use serde_json::{Map, Value, json};

use super::context::{host_chain, key_values, overview};
use super::docs::describe;
use super::ids::path_with_record_ids;
use super::project_files::{MAX_FILE_BYTES, READ_PLACES, read_file, shown};
use super::registry::{AiProjectReader, AiToolAnswer, RegisteredAiTool, current_ids};
use crate::criteria::SeenIn;
use crate::parameters::object_parameters_of;
use crate::{Criterion, OrchestratorError, ValueOrigin};

/// „Übersicht“: the overview of the model, as in the system text, but as it is now, with the
/// proposals of the order (#564).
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

/// Formwerk's own tools, in the order the AI gets them: the reading ones, then „Änderung
/// vorschlagen“, „Patch vorschlagen“ and „Merken“. A new tool is an entry here.
pub(super) fn own() -> Vec<RegisteredAiTool> {
    vec![
        RegisteredAiTool::own_reading(overview_tool(), read_overview),
        RegisteredAiTool::own_reading(read_component_tool(), read_component),
        RegisteredAiTool::own_reading(select_by_criteria_tool(), select_by_criteria),
        RegisteredAiTool::own_reading(read_project_file_tool(), read_project_file),
        RegisteredAiTool::own_reading(describe_type_tool(), describe_type),
        super::help::registered(),
        super::recall::registered(),
        super::proposal::registered(),
        super::patch::registered(),
        super::memory::registered(),
    ]
}

/// The tool „Übersicht“: the overview of the model as it is now.
fn overview_tool() -> AiTool {
    AiTool {
        name: OVERVIEW.to_string(),
        description: "Übersicht des Modells, wie es jetzt ist, samt deinen gültigen, noch nicht \
                      angewendeten Einträgen: Storeys und Bauteile mit ID, Typ, Name, \
                      Beschreibung, Host-Baum, Kennwerten und Meldungen der Prüfung \
                      (findings; alle Parameter: read_component), dazu Views mit ihren \
                      View Overrides und Saved Views mit ihren Einstellungen."
            .to_string(),
        input_schema: json!({
            "type": "object",
            "properties": {},
            "additionalProperties": false,
        }),
    }
}

/// The tool „Bauteil lesen“: the parameters of one component.
fn read_component_tool() -> AiTool {
    AiTool {
        name: READ_COMPONENT.to_string(),
        description: "Liest die Parameter eines Bauteils (Längen in Metern, Winkel in Grad), auch \
                      die eines Bauteils, das du in diesem Auftrag vorgeschlagen hast; \
                      bei Fenster und Tür mit Typ auch, welche Werte aus dem Typ kommen \
                      (fromType) und welche es überschreibt (overridden). keyValues nennt \
                      Kennwerte, die kein Parameter sind, z. B. die Höhen der Ober- und \
                      Unterkante einer Decke (top, bottom); hostChain bei einem Subblock seine \
                      Hosts vom direkten bis zum obersten Block."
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
    }
}

/// The tool „Typ beschreiben“ (#286): a type or a term as Markdown.
fn describe_type_tool() -> AiTool {
    AiTool {
        name: DESCRIBE_TYPE.to_string(),
        description: "Beschreibt einen Typ als Markdown mit Feldern (Schlüssel, Art, Einheit, \
                      Grenzen, Standard) und Regeln: eine Bauteilart (z. B. wall, window), \
                      eine Attributart (z. B. layer, assembly), project, storeys, view, \
                      savedView, viewOverride oder einen Befehl von propose_change (z. B. \
                      createWall), ids (Main ID, Branch ID, branchId); oder schlägt einen \
                      Begriff nach (z. B. Block, Subblock, hostRef, Bezugsseite). Ein unbekannter Name liefert die Liste der \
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
    }
}

/// The tool „Projektdatei lesen“ (#285): the text of a file of the project as the open
/// project has it now. It only reads.
fn read_project_file_tool() -> AiTool {
    AiTool {
        name: READ_PROJECT_FILE.to_string(),
        description: format!(
            "Liest den Text einer Datei des Projekts, wie das offene Projekt sie jetzt hat \
             (auch mit Änderungen, die noch nicht gesichert sind, und mit deinen gültigen \
             Einträgen). Erlaubt sind {}; höchstens \
             {} KB je Datei. Ein Block liegt in objects/<ID>/object.json, ein Subblock (z. B. \
             ein Fenster) im Ordner seines obersten Blocks (der letzte in hostChain) in \
             objects/<Block-ID>/<ID>.json, eine View in views/<ID>/view.json, ein View Override \
             in views/<View-ID>/overrides/<ID>.json, eine Saved View in saved-views/<ID>.json. \
             Ändert nichts am Projekt.",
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
    let details: Vec<&str> = opening_details().iter().map(OpeningDetail::name).collect();
    let (last, others) = details.split_last().expect("windows have details");
    let details = format!("{} oder {last}", others.join(", "));
    AiTool {
        name: SELECT_BY_CRITERIA.to_string(),
        description: format!(
            "Wählt die Bauteile aus, auf die alle Kriterien zutreffen (ohne Kriterien: \
                      alle), in der aktiven View des Nutzers und gibt ihre IDs zurück. Markiert \
                      nur, was es im Projekt gibt; Treffer, die nur vorgeschlagen sind, \
                      nennt die Antwort unter proposed. Bauteile \
                      auf ausgeblendeten oder gesperrten Layern fehlen. Ändert nichts am Projekt. \
                      Felder: type (Bauteilart: wall, slab, window, door, freeform für eine \
                      Freiform, genericObject für ein Objekt, part für ein gefördertes Detail eines \
                      Fensters oder einer Tür, stair für eine Treppe), layer (Layer-ID), assembly \
                      (Assembly-ID, null für keine), buildingMaterial (Building-Material-ID), \
                      storey (ID des Base Storey; bei einem Subblock, z. B. einem Fenster, das \
                      seines obersten Blocks), height \
                      und thickness (Gesamtdicke, beide in Metern), name, renovationStatus \
                      (existing, demolish oder new), function (Funktion einer Decke, z. B. \
                      floor), windowType und doorType (ID des Fenster- bzw. Türtyps), typeRef \
                      (ID eines Fenster- oder Türtyps, null für ohne Typ), host (ID des Bauteils, \
                      in dem ein Subblock direkt sitzt, z. B. der Wand eines Fensters; null: \
                      ohne Host), block (ID des obersten Blocks: der Block selbst und alles, was \
                      auf irgendeiner Ebene in ihm sitzt), id (ID des Bauteils, die Main ID \
                      oder die Branch ID, die es vorher hatte), part (welches geförderte Detail \
                      ein part ist: {details}), connectedTo (ID einer Wand: die \
                      Wände, die mit ihr an einer Ecke oder einem T-Anschluss verbunden sind; \
                      null: ohne Verbindung), insideArea (ganz in einem Bereich des Grundrisses) \
                      und touchesArea (ganz oder teilweise darin, auch nur am Rand berührt). Ein \
                      Bereich gilt für alle Storeys; es zählt der Körper im Grundriss, bei \
                      Fenster und Tür ihr Stück der Wand, bei der Decke der Umriss ohne \
                      Aussparungen, bei der Treppe ihre Läufe und Podeste. Vergleiche: is und isNot; für \
                      height und thickness auch lessThan und greaterThan; für name und id auch \
                      contains (ohne Groß-/Kleinschreibung). \
                      Der Wert ist Text für type, storey, name, renovationStatus, function, id und \
                      part, \
                      eine ID für layer, assembly, buildingMaterial, windowType, doorType, \
                      typeRef, host, block und connectedTo, eine Zahl für height und thickness, für \
                      insideArea und touchesArea eine Liste von Punkten [x, y] in Metern: zwei \
                      gegenüberliegende Ecken eines Rechtecks, z. B. [[0, 0], [5, 4]], oder die \
                      Ecken eines Polygons der Reihe nach."
        ),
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
                                "enum": super::commands::criteria(),
                            },
                            "operator": {
                                "type": "string",
                                "enum": ["is", "isNot", "lessThan", "greaterThan", "contains"],
                            },
                            "value": {
                                "description": "Text, ID, Zahl oder Liste von Punkten [x, y], \
                                                je nach Feld; null für keine ID.",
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

/// „Übersicht“: the overview of the model as JSON, and the line „Übersicht gelesen“.
fn read_overview(
    project: &AiProjectReader<'_>,
    _arguments: &Value,
) -> Result<AiToolAnswer, String> {
    let (snapshot, report) = project.state().map_err(|error| error.to_string())?;
    Ok(AiToolAnswer::new(
        overview(snapshot, report),
        "Übersicht gelesen",
    ))
}

/// Why something of the project cannot be read, before „es“ or „sie“.
const DELETED_BY_PROPOSAL: &str = "dein Vorschlag löscht";

/// Whether a proposal of the order deletes the component `id`: the open project has it, the
/// state `snapshot` that `project` reads does not.
fn deleted_by_proposal(
    project: &AiProjectReader<'_>,
    snapshot: &ProjectSnapshot,
    id: &str,
) -> bool {
    let has_it = |snapshot: &ProjectSnapshot| snapshot.first_object(id).is_some();
    !has_it(snapshot)
        && project
            .orchestrator()
            .current_project()
            .is_ok_and(|open| has_it(&open.snapshot))
}

/// „Bauteil lesen“: the ID, type and parameters of the component `arguments.id` as JSON,
/// and the line „Bauteil … gelesen“. The parameters of a window or door with a type are the
/// values as they resolve with it; `fromType` names the keys whose value comes from the type,
/// `overridden` those whose value of the type it overrides (Story 43), `keyValues` the
/// Kennwerte of the overview that are no parameter, and `hostChain` the hosts of a Subblock.
fn read_component(
    project: &AiProjectReader<'_>,
    arguments: &Value,
) -> Result<AiToolAnswer, String> {
    let arguments = current_ids(project.orchestrator(), arguments);
    let Some(id) = arguments.get("id").and_then(Value::as_str) else {
        return Err("read_component braucht die ID eines Bauteils (id).".to_string());
    };
    let not_read = |message: String| format!("Bauteil {id} nicht gelesen: {message}");
    let (snapshot, _) = project
        .state()
        .map_err(|error| not_read(error.to_string()))?;
    if deleted_by_proposal(project, snapshot, id) {
        return Err(not_read(format!("{DELETED_BY_PROPOSAL} es")));
    }
    let parameters = object_parameters_of(snapshot, &[id.to_string()])
        .map_err(|error| not_read(error.to_string()))?;
    let object_type = snapshot.first_object(id).map(|object| object.object_type());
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
    let hosts = snapshot
        .first_object(id)
        .map(|object| host_chain(snapshot, object))
        .unwrap_or_default();
    if !hosts.is_empty() {
        content["hostChain"] = json!(hosts);
    }
    // What the overview says of it beyond its parameters, e.g. the top and bottom of a slab.
    let further: Map<String, Value> = snapshot
        .first_object(id)
        .map(|object| key_values(snapshot, object))
        .unwrap_or_default()
        .into_iter()
        .filter(|(key, _)| !parameters.iter().any(|parameter| parameter.key == *key))
        .collect();
    if !further.is_empty() {
        content["keyValues"] = Value::Object(further);
    }
    Ok(AiToolAnswer::new(
        content.to_string(),
        format!("Bauteil {id} gelesen"),
    ))
}

/// „Projektdatei lesen“: the text of the file `arguments.path` from the snapshot of the
/// open project with the proposals of the order, as the next AI Patch finds it, and the line
/// „Datei … gelesen“. A path outside the allowed places, a missing or a too large file is a
/// message for the AI.
fn read_project_file(
    project: &AiProjectReader<'_>,
    arguments: &Value,
) -> Result<AiToolAnswer, String> {
    let Some(path) = arguments.get("path").and_then(Value::as_str) else {
        return Err("read_project_file braucht den Pfad einer Datei (path).".to_string());
    };
    let not_read = |error: OrchestratorError| format!("Datei {path} nicht gelesen: {error}");
    let open = project.orchestrator().current_project().map_err(not_read)?;
    let (snapshot, _) = project.state().map_err(not_read)?;
    // A path may name the component by either form of its ID (#453).
    let path = path_with_record_ids(&open.id_aliases, path);
    let (shown, text) = read_file(snapshot, &path).map_err(|message| {
        let deleted = open
            .snapshot
            .objects()
            .iter()
            .filter(|object| shown(object.record_path()) == path)
            .any(|object| deleted_by_proposal(project, snapshot, object.id()));
        if deleted {
            format!("Datei {path} nicht gelesen: {DELETED_BY_PROPOSAL} sie")
        } else {
            message
        }
    })?;
    Ok(AiToolAnswer::new(text, format!("Datei {shown} gelesen")))
}

/// „Typ beschreiben“: the description of the type `arguments.name` ([`describe`]), with the
/// standard values of the project, and the line „Typ … beschrieben“. An unknown name
/// gives the list of the known ones, for the AI to choose from, not an error.
fn describe_type(project: &AiProjectReader<'_>, arguments: &Value) -> Result<AiToolAnswer, String> {
    let Some(name) = arguments.get("name").and_then(Value::as_str) else {
        return Err("describe_type braucht den Namen eines Typs (name).".to_string());
    };
    // A type is no state of the model: the standard values come from the open project, and the
    // answer says nothing about proposals.
    let snapshot = project
        .orchestrator()
        .current_project()
        .ok()
        .map(|project| &project.snapshot);
    Ok(match describe(name, snapshot) {
        Ok(text) => AiToolAnswer::new(text, format!("Typ {name} beschrieben")),
        Err(known) => AiToolAnswer::new(
            known,
            format!("Typ {name} unbekannt, Liste der Typen gelesen"),
        ),
    })
}

/// „Nach Kriterien auswählen“: the IDs that `arguments.criteria` (all components without)
/// hit, with `arguments.storey` only those of that Storey, as JSON for the AI, the line
/// „n Bauteile ausgewählt“ and the IDs. The criteria hold for the state with the proposals of
/// the order (#564); a hit that only a proposal has cannot be selected and stands under
/// `proposed` instead. It reads only: nothing changes, nothing is logged.
fn select_by_criteria(
    project: &AiProjectReader<'_>,
    arguments: &Value,
) -> Result<AiToolAnswer, String> {
    let orchestrator = project.orchestrator();
    let arguments = current_ids(orchestrator, arguments);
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
    let (snapshot, _) = project
        .state()
        .map_err(|error| not_selected(error.to_string()))?;
    let hits = orchestrator
        .select_by_criteria_in(snapshot, &criteria, storey, &SeenIn::FloorPlans)
        .map_err(|error| not_selected(error.to_string()))?;
    let open = orchestrator
        .current_project()
        .map_err(|error| not_selected(error.to_string()))?;
    let in_project: HashSet<&str> = open.snapshot.objects().iter().map(Object3d::id).collect();
    let (ids, proposed): (Vec<String>, Vec<String>) = hits
        .into_iter()
        .partition(|id| in_project.contains(id.as_str()));
    let count = ids.len();
    let mut line = match count {
        1 => "1 Bauteil ausgewählt".to_string(),
        count => format!("{count} Bauteile ausgewählt"),
    };
    let mut content = json!({ "count": count, "ids": ids });
    if !proposed.is_empty() {
        line.push_str(&format!(" ({} Treffer nur vorgeschlagen)", proposed.len()));
        content["proposed"] = json!(proposed);
        content["note"] = json!(
            "Die Bauteile unter proposed sind nur vorgeschlagen und darum nicht markiert. \
             Sag das dem Nutzer; schlage sie nicht noch einmal vor."
        );
    }
    Ok(AiToolAnswer::new(content.to_string(), line).selecting(ids))
}
