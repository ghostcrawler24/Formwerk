//! Agent-Doku (#288): the `AGENTS.md` and the JSON Schemas of `schema/` for the AI in
//! Formwerk. They are made from the same source as the AI tool `describe_type`
//! ([`crate::ai::docs`], [`crate::ai::examples`]), not from a second one, and the AI reads
//! them from the program with `read_project_file` ([`generated_file`]).
//!
//! Formwerk writes them into no project folder (#403, ADR 0017): they are part of the
//! program, not of the user's project. Earlier versions wrote them on creating and opening a
//! project; opening a project and loading it after a checkout remove what Formwerk wrote
//! there ([`remove`]). This is no Undo Step; the removal shows as Working Changes until the
//! next Model Commit, and alone it blocks neither a switch nor a merge (#402). Removing is
//! best effort: if it fails, the project opens anyway and a Validation Warning names the
//! reason (see [`crate::ProjectState::diagnostics`]). The Project Kernel ignores both when
//! loading, as older commits still hold them.
//!
//! Whoever changes what the files say raises [`AGENT_GUIDE_VERSION`] and writes the golden
//! file `fixtures/agent-guide/AGENTS.md` anew; `tests/agent_guide.rs` asks for both.

use std::fs;
use std::path::Path;

use project_kernel::{
    AGENT_SCHEMA_FOLDER, ComponentKind, MAX_DESCRIPTION_CHARACTERS, ParameterBound,
    ParameterDefinition, ParameterKind, component_module, parameter_list, parameter_record_path,
    project_settings_parameter_list,
};
use serde_json::{Map, Value, json};

use crate::ai::commands;
use crate::ai::docs::{self, NameGroup};
use crate::ai::examples;

/// The version of the Agent-Doku, a whole number, named in the head of `AGENTS.md`. Raise it
/// with every change of what `AGENTS.md` or `schema/` say.
pub const AGENT_GUIDE_VERSION: u32 = 21;

/// The path of the guide below the project folder, as the AI reads it and earlier versions
/// wrote it.
pub(crate) const GUIDE_FILE: &str = "AGENTS.md";

/// The folder of the JSON Schemas below the project folder, which the kernel skips when
/// loading.
pub(crate) const SCHEMA_FOLDER: &str = AGENT_SCHEMA_FOLDER;

/// The start of the line that names the version in the head of `AGENTS.md`.
const VERSION_PREFIX: &str = "<!-- Version der Agent-Doku: ";

/// The start of every `AGENTS.md` Formwerk made, in every version.
const GUIDE_HEAD: &str = "<!-- Erzeugt von Formwerk";

/// The start of the `title` of every JSON Schema Formwerk made, in every version.
const SCHEMA_TITLE_PREFIX: &str = "Formwerk: ";

/// Removes from `folder` the Agent-Doku an earlier version of Formwerk wrote there, and only
/// it (#403):
///
/// - `AGENTS.md` if it starts with the head Formwerk gave it in every version
///   ([`GUIDE_HEAD`]); a guide of the user's own stays.
/// - Each file right below `schema/` whose name ends in `.schema.json` and whose JSON has a
///   `title` that starts with `Formwerk: `. Every schema Formwerk ever made has both, also
///   one under a name it no longer makes (a Component Kind renamed or dropped), which a newer
///   version would have removed as outdated; the name alone would also take a schema of the
///   user's own, so the title decides. Other files stay.
/// - `schema/` itself if it is empty after that.
///
/// The first file that cannot be removed ends it with the reason.
pub(crate) fn remove(folder: &Path) -> Result<(), String> {
    let guide = folder.join(GUIDE_FILE);
    if fs::read_to_string(&guide).is_ok_and(|text| text.starts_with(GUIDE_HEAD)) {
        fs::remove_file(&guide).map_err(|error| failure(&guide, error))?;
    }
    let schema_folder = folder.join(SCHEMA_FOLDER);
    let Ok(entries) = fs::read_dir(&schema_folder) else {
        return Ok(());
    };
    for entry in entries {
        let path = entry
            .map_err(|error| failure(&schema_folder, error))?
            .path();
        if made_by_formwerk(&path) {
            fs::remove_file(&path).map_err(|error| failure(&path, error))?;
        }
    }
    let empty = fs::read_dir(&schema_folder)
        .map_err(|error| failure(&schema_folder, error))?
        .next()
        .is_none();
    if empty {
        fs::remove_dir(&schema_folder).map_err(|error| failure(&schema_folder, error))?;
    }
    Ok(())
}

/// Whether the file `path` below `schema/` is a JSON Schema Formwerk made (see [`remove`]).
fn made_by_formwerk(path: &Path) -> bool {
    let named_so = path
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.ends_with(".schema.json"));
    named_so
        && path.is_file()
        && fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .is_some_and(|schema| {
                schema["title"]
                    .as_str()
                    .is_some_and(|title| title.starts_with(SCHEMA_TITLE_PREFIX))
            })
}

/// The text Formwerk makes for the file `path` below the project folder (`AGENTS.md` or
/// `schema/<name>`, with `/`); `None` for any other path. The AI reads them so with
/// `read_project_file` (#285): they are no Project Records, and a copy on the disk, from an
/// earlier version, may be older or changed by hand.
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

fn failure(path: &Path, error: std::io::Error) -> String {
    format!(
        "Agent-Doku: {} konnte nicht entfernt werden: {error}",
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
    text.push('\n');
    text.push_str(&demote(docs::IDS));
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
    for (command, example) in commands::examples() {
        text.push_str(&format!("\n### `{command}`\n\n"));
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

Ein Projekt von Formwerk, einer CAD- und BIM-Software für Gebäude, ist ein Ordner mit Textdateien
(JSON) und zugleich ein Git-Repository. Diese Beschreibung liegt nicht darin: Formwerk erzeugt sie
und die Schemas selbst, und du liest beides mit `read_project_file`, `AGENTS.md` und
`schema/object.<Bauteilart>.schema.json` bzw. `schema/project.schema.json`. Eine Datei dieser Namen
im Projektordner ist nicht von Formwerk oder stammt aus einer früheren Version.

Mit `read_project_file` liest du auch `project.json`, `storeys.json` und die Dateien unter
`objects/`, `cad/`, `views/` und `saved-views/`. Du änderst keine Datei selbst, sondern schlägst
Änderungen mit den Werkzeugen vor, die dein Modus dir gibt, z. B. `propose_change`; die Dateien
schreibt Formwerk.

## Aufbau des Ordners

- `project.json`: ID, Name und Projekt-Einstellungen.
- `storeys.json`: die Geschosse (Storeys) mit Höhenlage und Geschosshöhe.
- `id-counters.json`: die höchste je vergebene Nummer einer Main ID je ID-Präfix. Eine neue Main ID
  zählt von dort weiter, auch wenn das Bauteil mit der höheren Nummer gelöscht wurde.
- `branch-codes.json`: der Branch Code je Branch, aus dem die Branch IDs entstehen (siehe *IDs*).
- `objects/<ID>/object.json`: ein Bauteil (Block), auch eine Treppe (`stair`), eine Freiform
  (`freeform`) oder ein Objekt (`genericObject`); Subblöcke (Fenster, Türen und was in einem
  Bauteil sitzt) liegen als `<ID>.json` im Ordner ihres obersten Blocks.
- `views/<ID>/view.json`: die Grundriss-View eines Geschosses mit `viewType` `floorPlan`, `name`
  und `storeyRef`. Jedes Geschoss hat genau eine: Formwerk legt sie mit dem Geschoss an und löscht
  sie mit ihm. Ältere Projekte bekommen sie beim Öffnen; fehlt sie einem Geschoss doch, legt
  `createFloorPlanView` sie an.
- `views/<ID>/overrides/<ID>.json`: ein View Override mit `type` `viewOverride`, `overrideType`
  `graphical` und `references` mit `viewRef` und `targetObjectRef` (das Bauteil). Er ändert nur,
  wie die View das Bauteil zeichnet, nie seine Geometrie: Unter `parameters` stehen `visibility`
  (`visible` oder `hidden`), `pen`, `color`, `fill` (`#rrggbb`) und `lineTypeRef`, je nur wenn
  gesetzt; jedes andere Feld ist ein Validation Error. Er geht mit seinem Bauteil. Die Übersicht
  nennt sie je View (`overrides`); `setViewOverride` setzt sie, `resetViewOverrides` entfernt sie.
- `saved-views/<ID>.json`: eine Saved View mit `type` `savedView`, `name`, `viewRef` (die View, die
  sie zeigt) und `scale` (50 für 1:50, größer als 0). Dürfen fehlen: `region` (`center` `[x, y]` und
  `width` in Metern), `penSetRef`, `layerCombinationRef`, `renovationFilterRef`,
  `modelViewOptionsRef`, `overrideRuleRefs` (Liste von IDs, die spätere Regel gewinnt) und
  `display.style` (`hiddenLine` oder `wireframe`, nur Linien). Statt eines Verweises kann sie eigene
  Werte nur für sich haben: `penSet`, `layerCombination`, `renovationFilter` und `modelViewOptions`
  mit den Feldern eines solchen Eintrags ohne `id` und `name`, `overrideRules` als Liste von Regeln
  ohne `id`; Verweis und eigene Werte für dasselbe zugleich sind ein Validation Error. Wird das
  Geschoss gelöscht, löscht Formwerk auch die Saved Views seiner View. Die Übersicht nennt Views
  (`views`) und Saved Views (`savedViews`) mit ihren Einstellungen, die eigenen Werte stehen nur in
  der Datei; `createSavedView` legt eine an, `changeSavedView` ändert ihre Einstellungen.
- `assets/<ID>/`: eine importierte Datei mit ihrer `asset.json`, auf die ein Objekt verweist.
- `cad/*.json`: die CAD-Attribute (Layer, Stiftsets, Schraffuren, Oberflächen, Baustoffe,
  Aufbauten …).
- `provenance/ai/`: das Herkunftsprotokoll der KI in Formwerk, eine Datei je Auftrag, der etwas
  vorgeschlagen hat.
- `provenance/merge/`: eine Datei je Merge und je Übernahme aus einem Branch, auch mit den
  Zuordnungen alter zu neuen IDs (siehe *IDs*).

## Regel: Änderungen müssen gültig bleiben

Formwerk prüft das Projekt beim Öffnen und jede Änderung, bevor es sie anwendet. Eine Änderung muss
das Projekt gültig lassen: Jede Referenz (`layerRef`, `baseStorey`, `wallRef` …) muss auf etwas
zeigen, das es gibt, und IDs bleiben stabil und eindeutig. Eine Änderung, nach der das Projekt einen
Validation Error hat, blockiert Formwerk. Ein Projekt, das schon einen hat, öffnet es trotzdem und
zeigt den Fehler an.
";

const EXAMPLES_INTRODUCTION: &str = "
## Beispiele

Zu jedem Befehl, mit dem die KI in Formwerk das Projekt ändert, mindestens ein geprüftes Beispiel:
die Eingabe, die Dateien, die er ändert oder löscht, wie sie vorher waren, und die Dateien, die
danach neu oder geändert sind. Du schickst nur die Eingabe; die Dateien schreibt Formwerk.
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
        "id": {
            "type": "string",
            "description": "Stabile ID, gleich dem Ordnernamen: Main ID wie wall-015 oder in \
                            einem Branch Branch ID wie wall~DV-7f3k9q.",
        },
        "branchId": {
            "type": "string",
            "description": "Die Branch ID, die das Objekt vor seiner Main ID hatte; steht \
                            direkt nach id und ändert sich nie.",
        },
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
    // What a promoted detail has from its host stands nowhere in its record (ADR 0022).
    if component_module(kind).is_some_and(|module| module.inherits_from_host()) {
        properties.shift_remove("layerRef");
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
