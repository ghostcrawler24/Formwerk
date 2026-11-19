//! Agent-Doku (#288): the `AGENTS.md` and the JSON Schemas in `schema/` of the project
//! folder, for agents outside Formwerk (Claude Code, Codex …). They are made from the same
//! source as the AI tool `describe_type` ([`crate::ai::docs`], [`crate::ai::examples`]), not
//! from a second one.
//!
//! The Orchestrator writes them when it creates a project and when it opens one whose
//! `AGENTS.md` is missing or names a smaller version than [`AGENT_GUIDE_VERSION`]; with the
//! same or a larger version it touches nothing, so an app update makes no diff in Git. This
//! is no Undo Step; the files show as Working Changes until the next Model Commit. Writing
//! is best effort: if it fails, the project opens anyway and a Validation Warning names the
//! reason (see [`crate::ProjectState::diagnostics`]). The Project Kernel ignores both when
//! loading.
//!
//! Whoever changes what the files say raises [`AGENT_GUIDE_VERSION`] and writes the golden
//! file `fixtures/agent-guide/AGENTS.md` anew; `tests/agent_guide.rs` asks for both.

use std::fs;
use std::path::Path;

use project_kernel::{
    AGENT_SCHEMA_FOLDER, ComponentKind, MAX_DESCRIPTION_CHARACTERS, ParameterBound,
    ParameterDefinition, ParameterKind, parameter_list, parameter_record_path,
    project_settings_parameter_list,
};
use serde_json::{Map, Value, json};

use crate::ai::docs::{self, NameGroup};
use crate::ai::examples;

/// The version of the Agent-Doku, a whole number. Raise it with every change of what
/// `AGENTS.md` or `schema/` say; a project with a smaller version gets them anew when it
/// opens.
pub const AGENT_GUIDE_VERSION: u32 = 3;

/// The file in the project folder.
pub(crate) const GUIDE_FILE: &str = "AGENTS.md";

/// The folder of the JSON Schemas in the project folder, which the kernel skips when loading.
pub(crate) const SCHEMA_FOLDER: &str = AGENT_SCHEMA_FOLDER;

/// The start of the line that names the version in the head of `AGENTS.md`.
const VERSION_PREFIX: &str = "<!-- Version der Agent-Doku: ";

/// Writes `AGENTS.md` and `schema/` into `folder`; the previous schema files that are no
/// longer made are removed.
pub(crate) fn write(folder: &Path) -> Result<(), String> {
    let schemas = schemas();
    let schema_folder = folder.join(SCHEMA_FOLDER);
    fs::create_dir_all(&schema_folder).map_err(|error| failure(&schema_folder, error))?;
    for entry in fs::read_dir(&schema_folder).map_err(|error| failure(&schema_folder, error))? {
        let path = entry
            .map_err(|error| failure(&schema_folder, error))?
            .path();
        let current = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| schemas.iter().any(|(made, _)| made == name));
        if path.is_file() && !current {
            fs::remove_file(&path).map_err(|error| failure(&path, error))?;
        }
    }
    for (name, text) in &schemas {
        let path = schema_folder.join(name);
        fs::write(&path, text).map_err(|error| failure(&path, error))?;
    }
    let guide = folder.join(GUIDE_FILE);
    fs::write(&guide, guide_text()).map_err(|error| failure(&guide, error))
}

/// Writes them anew when `folder` has no `AGENTS.md` or one with a smaller version; with the
/// same or a larger version nothing changes.
pub(crate) fn write_if_older(folder: &Path) -> Result<(), String> {
    match fs::read_to_string(folder.join(GUIDE_FILE)) {
        Ok(text) if version_of(&text).is_some_and(|version| version >= AGENT_GUIDE_VERSION) => {
            Ok(())
        }
        _ => write(folder),
    }
}

/// The text Formwerk writes for the file `path` of the project folder (`AGENTS.md` or
/// `schema/<name>`, with `/`), as [`write`] would write it now; `None` for any other path.
/// The AI reads them so with `read_project_file` (#285): they are no Project Records, and a
/// copy on the disk may be older or changed by hand.
pub(crate) fn generated_file(path: &str) -> Option<String> {
    if path == GUIDE_FILE {
        return Some(guide_text());
    }
    let name = path.strip_prefix(SCHEMA_FOLDER)?.strip_prefix('/')?;
    schemas()
        .into_iter()
        .find(|(made, _)| made == name)
        .map(|(_, text)| text)
}

/// The version `text`, an `AGENTS.md`, names in its head, if it names one.
fn version_of(text: &str) -> Option<u32> {
    text.lines()
        .find_map(|line| line.strip_prefix(VERSION_PREFIX))?
        .trim_end()
        .strip_suffix("-->")?
        .trim()
        .parse()
        .ok()
}

fn failure(path: &Path, error: std::io::Error) -> String {
    format!(
        "Agent-Doku: {} konnte nicht geschrieben werden: {error}",
        path.display()
    )
}

/// The text of `AGENTS.md`.
pub(crate) fn guide_text() -> String {
    let mut text = format!(
        "<!-- Erzeugt von Formwerk, nicht von Hand ändern. -->\n\
         {VERSION_PREFIX}{AGENT_GUIDE_VERSION} -->\n\n"
    );
    text.push_str(INTRODUCTION);
    let names = docs::known_names();
    for (group, heading) in [
        (NameGroup::ComponentKinds, "Bauteilarten"),
        (NameGroup::AttributeKinds, "Attributarten"),
        (NameGroup::Project, "Projekt-Dateien"),
    ] {
        text.push_str(&format!("\n## {heading}\n"));
        for name in names_of(&names, group) {
            text.push('\n');
            text.push_str(&section(&name));
        }
    }
    text.push_str(EXAMPLES_INTRODUCTION);
    for example in examples::all() {
        text.push_str(&format!("\n### `{}`\n\n", example.command));
        text.push_str(&demote(&demote(&examples::describe(example))));
    }
    text.push_str("\n## Begriffe\n\n");
    for name in names_of(&names, NameGroup::Terms) {
        text.push_str(&format!(
            "{}\n\n",
            docs::describe(&name, None).unwrap_or_default()
        ));
    }
    // `GLOSSARY.md` has the line endings of the checkout; the file is the same everywhere.
    text.trim_end().replace("\r\n", "\n") + "\n"
}

const INTRODUCTION: &str = "\
# Formwerk-Projekt für Agents

Dieser Ordner ist ein Projekt von Formwerk, einer CAD- und BIM-Software für Gebäude. Das Projekt
besteht aus Textdateien (JSON) und ist ein Git-Repository. Du darfst die Dateien lesen und
ändern.

## Aufbau des Ordners

- `project.json`: ID, Name und Projekt-Einstellungen.
- `storeys.json`: die Geschosse (Storeys) mit Höhenlage und Geschosshöhe.
- `id-counters.json`: die höchste je vergebene Nummer je ID-Präfix. Eine neue ID zählt von dort
  weiter, auch wenn das Bauteil mit der höheren Nummer gelöscht wurde.
- `objects/<ID>/object.json`: ein Bauteil (Block); Subblöcke (Fenster, Türen, Öffnungen) liegen
  als weitere Dateien in dessen Ordner.
- `cad/*.json`: die CAD-Attribute (Layer, Stiftsets, Schraffuren, Oberflächen, Baustoffe,
  Aufbauten …).
- `provenance.jsonl`: das Herkunftsprotokoll der Aktionen der KI in Formwerk.
- `schema/`: JSON-Schemas je Dateiart (`object.<Bauteilart>.schema.json`, `project.schema.json`).
- `AGENTS.md`: diese Datei.

## Regel: Änderungen müssen gültig bleiben

Formwerk prüft das Projekt beim Öffnen. Eine Änderung muss das Projekt gültig lassen: Die Dateien
müssen den Schemas entsprechen, jede Referenz (`layerRef`, `baseStorey`, `wallRef` …) muss auf
etwas zeigen, das es gibt, und IDs bleiben stabil und eindeutig. Ein Projekt mit einem Validation
Error öffnet Formwerk trotzdem, zeigt aber den Fehler an. Ändere nichts an `AGENTS.md` und
`schema/`: Formwerk schreibt beides neu, wenn sich die Version der Agent-Doku ändert.
";

const EXAMPLES_INTRODUCTION: &str = "
## Beispiele

Zu jedem Befehl, mit dem die KI in Formwerk ein Bauteil ändert, ein geprüftes Beispiel: die Eingabe,
die Dateien, die er ändert oder löscht, wie sie vorher waren, und die Dateien, die danach neu oder
geändert sind. Du änderst die Dateien direkt; die Beispiele zeigen, wie sie nachher aussehen
müssen.
";

/// The names of the group `group` of [`docs::known_names`].
fn names_of(names: &[(NameGroup, Vec<String>)], group: NameGroup) -> Vec<String> {
    names
        .iter()
        .find(|(known, _)| *known == group)
        .map(|(_, names)| names.clone())
        .unwrap_or_default()
}

/// The description of `name` from [`docs::describe`], its headings one level deeper.
fn section(name: &str) -> String {
    demote(&docs::describe(name, None).unwrap_or_default())
}

/// `text` with every Markdown heading one level deeper, so it fits below `##`; lines inside
/// code blocks stay.
fn demote(text: &str) -> String {
    let mut in_code = false;
    let mut demoted = String::new();
    for line in text.split_inclusive('\n') {
        if line.starts_with("```") {
            in_code = !in_code;
        }
        if !in_code && line.starts_with('#') {
            demoted.push('#');
        }
        demoted.push_str(line);
    }
    demoted
}

/// The JSON Schemas: the file name below `schema/` and the text, one per Component Kind and
/// one for `project.json`.
fn schemas() -> Vec<(String, String)> {
    let mut schemas: Vec<(String, String)> = ComponentKind::KNOWN
        .iter()
        .map(|kind| {
            (
                format!("object.{}.schema.json", kind.record_text()),
                schema_text(&object_schema(kind)),
            )
        })
        .collect();
    schemas.push((
        "project.schema.json".to_string(),
        schema_text(&project_schema()),
    ));
    schemas
}

fn schema_text(schema: &Value) -> String {
    serde_json::to_string_pretty(schema).unwrap_or_default() + "\n"
}

/// The schema of the `object.json` of a Component Kind: the fields every 3D Object has and
/// the parameters of its list, each at the path of its value in the record
/// ([`parameter_record_path`]), e.g. `references.topStorey` of a wall; a parameter that is no
/// field of the record (`structure` of the wall) is left out, and a field written here stays.
fn object_schema(kind: &ComponentKind) -> Value {
    let name = kind.record_text();
    let mut properties = json!({
        "id": { "type": "string", "description": "Stabile ID, gleich dem Ordnernamen." },
        "recordSchemaVersion": { "const": 1 },
        "type": { "const": name },
        "role": { "enum": ["block", "subblock"] },
        "name": { "type": "string" },
        "layerRef": { "type": "string", "description": "ID eines Layers in cad/layers.json." },
        "references": { "type": "object" },
        "placement": { "type": "object" },
        "parameters": { "type": "object" },
    });
    let properties = properties.as_object_mut().expect("an object");
    for definition in parameter_list(name).unwrap_or_default() {
        if let Some(path) = parameter_record_path(name, &definition.key) {
            insert_at(properties, &path, property(&definition));
        }
    }
    if let Some(description) = properties
        .get_mut("description")
        .and_then(Value::as_object_mut)
    {
        description.insert("maxLength".to_string(), json!(MAX_DESCRIPTION_CHARACTERS));
    }
    json!({
        "$schema": "http://json-schema.org/draft-07/schema#",
        "title": format!("Formwerk: object.json der Bauteilart {name}"),
        "type": "object",
        "required": ["id", "recordSchemaVersion", "type", "role"],
        "properties": properties,
    })
}

/// The schema of `project.json`: the common fields and the Project Settings below
/// `settings`.
fn project_schema() -> Value {
    let (top, settings): (Vec<_>, Vec<_>) = project_settings_parameter_list()
        .into_iter()
        .partition(|definition| definition.key == "name");
    let mut properties = Map::new();
    properties.insert("id".to_string(), json!({ "type": "string" }));
    properties.insert("recordSchemaVersion".to_string(), json!({ "const": 1 }));
    properties.insert("type".to_string(), json!({ "const": "formwerkProject" }));
    for definition in &top {
        properties.insert(definition.key.clone(), property(definition));
    }
    properties.insert("settings".to_string(), object_of(&settings));
    json!({
        "$schema": "http://json-schema.org/draft-07/schema#",
        "title": "Formwerk: project.json",
        "type": "object",
        "required": ["id", "recordSchemaVersion", "type", "name"],
        "properties": properties,
    })
}

/// An object schema with a property per parameter; a key with dots (`units.length`) nests.
fn object_of(list: &[ParameterDefinition]) -> Value {
    let mut root = Map::new();
    for definition in list {
        insert_at(&mut root, &definition.key, property(definition));
    }
    json!({ "type": "object", "properties": root })
}

/// Puts `schema` into the properties `root` at `path` (with dots), each part before the last
/// an object schema with its own properties; a property already at `path` stays.
fn insert_at(root: &mut Map<String, Value>, path: &str, schema: Value) {
    let mut parts: Vec<&str> = path.split('.').collect();
    let last = parts.pop().unwrap_or_default();
    let mut properties = root;
    for part in parts {
        let object = properties
            .entry(part.to_string())
            .or_insert_with(|| json!({ "type": "object" }))
            .as_object_mut()
            .expect("an object");
        properties = object
            .entry("properties")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .expect("an object");
    }
    properties.entry(last.to_string()).or_insert(schema);
}

/// The schema of one parameter.
fn property(definition: &ParameterDefinition) -> Value {
    let mut schema = match &definition.kind {
        ParameterKind::Length | ParameterKind::Angle | ParameterKind::Number => {
            json!({ "type": "number" })
        }
        ParameterKind::Integer | ParameterKind::Pen => json!({ "type": "integer" }),
        ParameterKind::Choice(options) => {
            let values: Vec<&str> = options.iter().map(|option| option.value.as_str()).collect();
            json!({ "enum": values })
        }
        ParameterKind::CadAttribute(_) | ParameterKind::Storey | ParameterKind::Text => {
            json!({ "type": "string" })
        }
        ParameterKind::Color => json!({ "type": "string", "pattern": "^#[0-9a-fA-F]{6}$" }),
        ParameterKind::Switch => json!({ "type": "boolean" }),
        ParameterKind::Table(columns) => {
            json!({ "type": "array", "items": object_of(columns) })
        }
        ParameterKind::CriterionValue => json!({ "type": ["number", "string"] }),
    };
    let object = schema.as_object_mut().expect("an object");
    object.insert("description".to_string(), json!(definition.label));
    if let Some(min) = definition.min {
        bound(object, min, "minimum", "exclusiveMinimum");
    }
    if let Some(max) = definition.max {
        bound(object, max, "maximum", "exclusiveMaximum");
    }
    schema
}

/// Sets the bound of a number under `inclusive` if it allows the value itself, else under
/// `exclusive`.
fn bound(object: &mut Map<String, Value>, bound: ParameterBound, inclusive: &str, exclusive: &str) {
    let key = if bound.inclusive {
        inclusive
    } else {
        exclusive
    };
    object.insert(key.to_string(), json!(bound.value));
}
