//! AI Patch (#513): the tool „Patch vorschlagen“ (`propose_patch`), with which the AI changes
//! a field that has no command of its own by a JSON Patch (RFC 6902: `add`, `remove`,
//! `replace`, `move`, `copy`, `test`) on one file of the project. Offered in Approval and Full
//! Access; each call is an entry of the AI Change Set beside those of „Änderung vorschlagen“
//! (`change_set.rs`), with everything that holds for them.
//!
//! The patch is applied to the record as it is after the entries before it, and the kernel
//! checks the result with „Records ersetzen“ with the Herkunft KI, so AI Access and locked
//! Layers apply; only the Validation Errors it adds block it. A command goes before a patch:
//! one that changes a field the AI Command Registry has a command for is invalid, and its
//! message names field and command. So is one that changes what no patch may: links, IDs, AI
//! Access, the lock of a Layer, what kind of file it is, and which entries a file has. All
//! this is read from the record before and after, not from the operations, so it holds
//! whatever way they take (`move`, `copy`, replacing a field above or the whole file).

use std::collections::BTreeMap;
use std::path::Path;

use ai_provider::AiTool;
use project_kernel::{
    AiLock, CadAttributeKind, LockedForAi, ProjectChange, ProjectSnapshot, ProvenancePatch,
    RecordReplacement,
};
use serde::Deserialize;
use serde_json::{Value, json};

use super::change_set::{EntryCheck, EntryProposal, Proposal};
use super::commands::{RecordKind, command_for_field};
use super::ids::path_with_record_ids;
use super::project_files::{PATCH_PLACES, allowed_path, not_found, shown};
use super::registry::RegisteredAiTool;

/// The name of the tool „Patch vorschlagen“.
pub(crate) const PROPOSE_PATCH: &str = "propose_patch";

/// The most fields a title or message names, and the most characters of a value in a title.
const NAMED_FIELDS: usize = 3;
const VALUE_LENGTH: usize = 40;

/// „Patch vorschlagen“ for the AI Command Registry: each call is an entry of the AI Change Set
/// of the order.
pub(super) fn registered() -> RegisteredAiTool {
    RegisteredAiTool::own_writing(tool(), |writes, orchestrator, call| {
        let mut call = call.clone();
        // The path too may name a component by either form of its ID (#453).
        if let (Ok(project), Some(Value::String(path))) = (
            orchestrator.current_project(),
            call.arguments.get_mut("path"),
        ) {
            *path = path_with_record_ids(&project.id_aliases, path);
        }
        (writes.set.propose(orchestrator, &call, read), None)
    })
}

/// The tool „Patch vorschlagen“ with its schema.
fn tool() -> AiTool {
    AiTool {
        name: PROPOSE_PATCH.to_string(),
        description: format!(
            "Ändert ein Feld, für das es keinen Befehl gibt (z. B. den Namen eines Layers oder \
             eines Bauteils), als JSON Patch (RFC 6902) an genau einer bestehenden Datei des \
             Projekts. Hat das Feld einen Befehl, nimm propose_change; ein Patch darauf wird \
             abgelehnt. Jeder Aufruf ist ein Eintrag des Change Sets wie bei propose_change: \
             geprüft auf dem Stand nach den vorigen gültigen Einträgen, mit Nummer und Ergebnis \
             als Antwort und höchstens einem Ersatz (replaces). Erlaubt sind {}. Nicht möglich \
             sind Verknüpfungen (references), IDs, aiAccess, die Sperre eines Layers und das \
             Anlegen oder Löschen von Dateien und Einträgen.",
            PATCH_PLACES.describe()
        ),
        input_schema: json!({
            "type": "object",
            "properties": {
                "path": {
                    "type": "string",
                    "description": "Pfad relativ zum Projektordner, z. B. cad/layers.json",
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
                                "description": "JSON Pointer, z. B. /entries/0/name",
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
                "replaces": {
                    "type": "integer",
                    "description": "Nur für den einen Ersatz: die Nummer des ungültigen \
                                    Eintrags, den dieser Patch ersetzt",
                },
            },
            "required": ["path", "patch"],
            "additionalProperties": false,
        }),
    }
}

/// Reads the input of a call of „Patch vorschlagen“; an error says for the AI what is wrong
/// with it.
fn read(arguments: &Value) -> Result<Proposal, String> {
    #[derive(Deserialize)]
    struct Input {
        path: String,
        patch: json_patch::Patch,
        #[serde(default)]
        replaces: Option<u32>,
    }
    let input = Input::deserialize(arguments).map_err(|error| {
        format!(
            "Der Patch ist nicht lesbar: {error}. propose_patch braucht den Pfad einer Datei \
             (path) und einen JSON Patch nach RFC 6902 (patch)."
        )
    })?;
    Ok(Proposal {
        proposal: EntryProposal::Patch(ProposedPatch {
            path: input.path,
            operations: input.patch,
        }),
        replaces: input.replaces,
    })
}

/// An AI Patch as the AI proposed it.
#[derive(Clone)]
pub(crate) struct ProposedPatch {
    /// The path of the file as the AI named it.
    path: String,
    operations: json_patch::Patch,
}

/// A field that a patch changes.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PatchedField {
    /// Its JSON Pointer in the file, e.g. `/entries/0/name`; that of a whole list whose length
    /// changes, or of a whole object that comes or goes.
    pub(crate) pointer: String,
    /// Its value before; `None` for a field the file did not have.
    pub(crate) before: Option<Value>,
    /// Its value after; `None` for a field the file has no longer.
    pub(crate) after: Option<Value>,
}

/// What a patch does to a state of the project.
pub(crate) struct Patched {
    /// „Records ersetzen“ with the new text of its file.
    pub(crate) change: ProjectChange,
    /// The fields it changes, in the order of the file.
    pub(crate) fields: Vec<PatchedField>,
    /// Set if it changes the entry of a locked Layer, which the kernel leaves to the user.
    pub(crate) locked: Option<EntryCheck>,
}

impl ProposedPatch {
    /// Applies it to its file in `snapshot`; the components and Layers `allowed` are allowed
    /// once. The error says why it is invalid: a path that is not allowed or has no file, an
    /// operation that does not apply, a field with a command or one no patch may change, or
    /// no change at all.
    pub(crate) fn on(
        &self,
        snapshot: &ProjectSnapshot,
        allowed: &[String],
    ) -> Result<Patched, String> {
        let path = allowed_path(&self.path, &PATCH_PLACES)?;
        let record = snapshot.record(&path).ok_or_else(|| {
            format!(
                "{} Ein Patch ändert nur eine bestehende Datei",
                not_found(snapshot, &path)
            )
        })?;
        let before: Value = serde_json::from_str(record.text())
            .map_err(|error| format!("Die Datei {} ist kein JSON ({error})", shown(&path)))?;
        let mut after = before.clone();
        json_patch::patch(&mut after, &self.operations)
            .map_err(|error| format!("Der Patch lässt sich nicht anwenden: {error}"))?;
        let changed = changed_leaves(&before, &after);
        if changed.is_empty() {
            return Err("Der Patch ändert nichts".to_string());
        }
        refuse(&path, &before, &after, &changed)?;
        let mut fields = Vec::new();
        compare(Some(&before), Some(&after), "", &mut fields);
        Ok(Patched {
            locked: locked_layers(&path, &before, &changed, allowed),
            change: ProjectChange::ReplaceRecords(vec![RecordReplacement::of_json(path, &after)]),
            fields,
        })
    }

    /// Its name for the user with the `fields` it changes, e.g. „Patch an cad/layers.json:
    /// /entries/0/name "Wand" → "Mauer"“; only the file without them.
    pub(crate) fn title(&self, fields: &[PatchedField]) -> String {
        let title = format!("Patch an {}", self.file());
        if fields.is_empty() {
            return title;
        }
        let changes = fields.iter().map(|field| {
            format!(
                "{} {} → {}",
                field.pointer,
                short(field.before.as_ref()),
                short(field.after.as_ref())
            )
        });
        format!("{title}: {}", listed(changes.collect()))
    }

    /// File and operations for the Provenance Log.
    pub(crate) fn provenance(&self) -> ProvenancePatch {
        ProvenancePatch {
            path: self.file(),
            operations: json!(self.operations),
        }
    }

    /// The path of its file with `/`, as far as it is allowed; else as the AI named it.
    fn file(&self) -> String {
        allowed_path(&self.path, &PATCH_PLACES)
            .map_or_else(|_| self.path.clone(), |path| shown(&path))
    }
}

/// Refuses a patch of the file `path` from `before` to `after` that creates or deletes an entry
/// of the file, or changes one of its fields `changed` that has a command or that no patch may
/// change; the error names all of these.
fn refuse(path: &Path, before: &Value, after: &Value, changed: &[String]) -> Result<(), String> {
    let record = RecordKind::of(path, before);
    if let Some(list) = record.list() {
        let count = |json: &Value| json[list].as_array().map(Vec::len);
        if count(before) != count(after) {
            return Err(format!(
                "Einträge der Datei (/{list}) anlegen oder löschen geht mit einem Patch nicht"
            ));
        }
    }
    let mut commands = Vec::new();
    let mut kept: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for field in changed {
        if let Some(command) = command_for_field(&record, field) {
            commands.push(format!("{field} ({command})"));
        } else if let Some(reason) = no_patch(&record, field) {
            kept.entry(reason).or_default().push(field.clone());
        }
    }
    let mut reasons = Vec::new();
    if !commands.is_empty() {
        reasons.push(format!(
            "Felder mit eigenem Befehl änderst du mit propose_change: {}",
            listed(commands)
        ));
    }
    for (reason, fields) in kept {
        reasons.push(format!("{reason}: {}", listed(fields)));
    }
    if reasons.is_empty() {
        Ok(())
    } else {
        Err(reasons.join("; "))
    }
}

/// Why no patch may change the field at the JSON Pointer `field` of a record of the kind
/// `record`; `None` if it may.
fn no_patch(record: &RecordKind, field: &str) -> Option<&'static str> {
    let parts: Vec<&str> = field.split('/').skip(1).collect();
    if parts.contains(&"aiAccess") {
        return Some("AI Access ändert nur der Nutzer");
    }
    if parts.contains(&"id") {
        return Some("Die ID vergibt Formwerk");
    }
    match (record, parts.as_slice()) {
        (_, [] | ["type" | "role" | "recordSchemaVersion", ..]) => {
            Some("Die Art der Datei legt Formwerk fest")
        }
        (RecordKind::Component(_), ["references", ..]) => {
            Some("Eine Verknüpfung ändert kein Patch")
        }
        (RecordKind::CadAttributes(CadAttributeKind::Layer), [_, _, "locked", ..]) => {
            Some("Die Sperre eines Layers ändert nur der Nutzer")
        }
        _ => None,
    }
}

/// The check result of a patch that changes, by the fields `changed` of the file `path`, the
/// entries of locked Layers not among `allowed`: blocked, with the question to the user (#226).
/// The kernel leaves a Layer to the user although it is locked; the AI may not change it.
fn locked_layers(
    path: &Path,
    before: &Value,
    changed: &[String],
    allowed: &[String],
) -> Option<EntryCheck> {
    if path != Path::new(CadAttributeKind::Layer.record_path()) {
        return None;
    }
    let mut locked = Vec::new();
    let mut messages = Vec::new();
    for (index, layer) in before["entries"].as_array()?.iter().enumerate() {
        let id = layer["id"].as_str().unwrap_or_default();
        let below = format!("/entries/{index}/");
        if layer["locked"] == true
            && changed.iter().any(|field| field.starts_with(&below))
            && !allowed.iter().any(|other| other == id)
        {
            locked.push(LockedForAi::new(id, AiLock::Layer));
            let name = layer["name"].as_str().unwrap_or_default();
            messages.push(format!("Der Layer „{name}“ ({id}) ist gesperrt"));
        }
    }
    (!locked.is_empty()).then(|| EntryCheck::Locked {
        locked,
        message: messages.join("; "),
    })
}

/// The JSON Pointers of the single values (no object or list with something in it) that are in
/// only one of `before` and `after` or differ, in the order of their pointers.
fn changed_leaves(before: &Value, after: &Value) -> Vec<String> {
    let (mut old, mut new) = (BTreeMap::new(), BTreeMap::new());
    leaves(before, String::new(), &mut old);
    leaves(after, String::new(), &mut new);
    let gone = old.keys().filter(|pointer| !new.contains_key(*pointer));
    let mut changed: Vec<String> = new
        .iter()
        .filter(|(pointer, value)| !old.get(*pointer).is_some_and(|old| same(old, value)))
        .map(|(pointer, _)| pointer)
        .chain(gone)
        .cloned()
        .collect();
    changed.sort();
    changed
}

fn leaves<'v>(json: &'v Value, pointer: String, into: &mut BTreeMap<String, &'v Value>) {
    match json {
        Value::Object(fields) if !fields.is_empty() => {
            for (key, value) in fields {
                leaves(value, below(&pointer, key), into);
            }
        }
        Value::Array(items) if !items.is_empty() => {
            for (index, item) in items.iter().enumerate() {
                leaves(item, below(&pointer, &index.to_string()), into);
            }
        }
        _ => {
            into.insert(pointer, json);
        }
    }
}

/// Adds the fields that differ between `before` and `after`, both at `pointer`, to `fields`:
/// objects field by field, lists of the same length item by item, anything else as one value.
fn compare(
    before: Option<&Value>,
    after: Option<&Value>,
    pointer: &str,
    fields: &mut Vec<PatchedField>,
) {
    match (before, after) {
        (Some(Value::Object(old)), Some(Value::Object(new))) => {
            let added = new.keys().filter(|key| !old.contains_key(*key));
            for key in old.keys().chain(added) {
                compare(old.get(key), new.get(key), &below(pointer, key), fields);
            }
        }
        (Some(Value::Array(old)), Some(Value::Array(new))) if old.len() == new.len() => {
            for (index, (old, new)) in old.iter().zip(new).enumerate() {
                let pointer = below(pointer, &index.to_string());
                compare(Some(old), Some(new), &pointer, fields);
            }
        }
        (Some(old), Some(new)) if same(old, new) => {}
        _ => fields.push(PatchedField {
            pointer: pointer.to_string(),
            before: before.cloned(),
            after: after.cloned(),
        }),
    }
}

/// Whether two values are the same; `3` is `3.0`.
fn same(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Number(left), Value::Number(right)) => left.as_f64() == right.as_f64(),
        _ => left == right,
    }
}

/// The JSON Pointer of the field `key` below `pointer`.
fn below(pointer: &str, key: &str) -> String {
    format!("{pointer}/{}", key.replace('~', "~0").replace('/', "~1"))
}

/// `value` as JSON for a title, cut after [`VALUE_LENGTH`] characters; „(leer)“ for none.
fn short(value: Option<&Value>) -> String {
    let Some(value) = value else {
        return "(leer)".to_string();
    };
    let text = value.to_string();
    match text.char_indices().nth(VALUE_LENGTH) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text,
    }
}

/// `items` as a list, the first [`NAMED_FIELDS`] of them and how many more there are.
fn listed(items: Vec<String>) -> String {
    match items.len().checked_sub(NAMED_FIELDS) {
        None | Some(0) => items.join(", "),
        Some(more) => format!("{} und {more} weitere", items[..NAMED_FIELDS].join(", ")),
    }
}
