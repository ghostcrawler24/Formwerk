//! References in the text of an order (#228): `#storey-ground`, `#wall-001` and
//! `#wall-001.height` name a Storey, a component and one of its parameters, `#view-001` and
//! `#saved-view-001` a View and a Saved View (#595). What an order references goes into the
//! context with details (the parameters of the component), the rest of the model stays in the
//! overview.
//!
//! The text of the order is the only source: the UI offers the references with `@` and
//! shows them as chips, but sends the text as the user wrote it, so what the AI reads is
//! what the user sees.

use project_kernel::{HostChain, saved_view_of};
use serde_json::{Map, Value, json};

use super::ids::record_id;
use super::saved_views::{saved_view_entry, view_entry};
use crate::Orchestrator;

/// A reference in the text of an order: the ID of a Storey, a View, a Saved View or a component,
/// and perhaps one of its parameters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Reference {
    /// The ID after the `#`.
    pub(crate) id: String,
    /// The key of the parameter after the `.`, if there is one.
    pub(crate) key: Option<String>,
}

impl Reference {
    /// The reference as the user wrote it, e.g. `#wall-001.height`.
    fn text(&self) -> String {
        match &self.key {
            Some(key) => format!("#{}.{key}", self.id),
            None => format!("#{}", self.id),
        }
    }
}

/// The references in `text`, each once, in the order of their first mention. A `#` starts
/// one when no letter or digit stands before it; the ID is letters, digits, `-`, `_` and the
/// `~` of a Branch ID like `wall~DV-7f3k9q` (#456; not ending in `-` or `~`), a `.` followed
/// by a letter adds the key of a parameter (with parts
/// like `sideSurfaces.left`). A full stop
/// that ends a sentence is no part of it.
pub(crate) fn parse(text: &str) -> Vec<Reference> {
    let characters: Vec<char> = text.chars().collect();
    let is_id = |c: char| c.is_alphanumeric() || c == '-' || c == '_' || c == '~';
    let mut references = Vec::new();
    let mut at = 0;
    while at < characters.len() {
        let after_word = at > 0 && characters[at - 1].is_alphanumeric();
        if characters[at] != '#' || after_word {
            at += 1;
            continue;
        }
        let start = at + 1;
        let mut end = start;
        while end < characters.len() && is_id(characters[end]) {
            end += 1;
        }
        while end > start && matches!(characters[end - 1], '-' | '~') {
            end -= 1;
        }
        if end == start || !characters[start].is_alphanumeric() {
            at += 1;
            continue;
        }
        let id: String = characters[start..end].iter().collect();
        // The key may have parts („sideSurfaces.left“): each `.` and a letter go on.
        let mut key_end = end;
        while characters.get(key_end) == Some(&'.')
            && characters
                .get(key_end + 1)
                .is_some_and(|c| c.is_alphabetic())
        {
            key_end = (key_end + 1..characters.len())
                .find(|&index| !(characters[index].is_alphanumeric() || characters[index] == '_'))
                .unwrap_or(characters.len());
        }
        let key = (key_end > end).then(|| characters[end + 1..key_end].iter().collect::<String>());
        end = key_end;
        let reference = Reference { id, key };
        if !references.contains(&reference) {
            references.push(reference);
        }
        at = end;
    }
    references
}

/// The part of the context for the references in `text`: the Storeys with their components,
/// the components with their parameters, the Views and the Saved Views, then the references the
/// project does not know. Empty without a reference. The parameters are all of the component,
/// also for `#wall-001.height`, but only of referenced components.
pub(crate) fn details(orchestrator: &Orchestrator, text: &str) -> String {
    let references = parse(text);
    if references.is_empty() {
        return String::new();
    }
    let Ok(project) = orchestrator.current_project() else {
        return String::new();
    };
    let snapshot = &project.snapshot;
    let mut storeys = Vec::<Value>::new();
    let mut components = Vec::<Value>::new();
    let mut views = Vec::<Value>::new();
    let mut saved_views = Vec::<Value>::new();
    let mut unknown = Vec::<String>::new();
    for reference in &references {
        // Either form of an ID names the Storey or component the records have (#462, #453).
        let id = record_id(&project.id_aliases, &reference.id);
        if let Some(storey) = snapshot.first_storey(&id) {
            if reference.key.is_some() {
                unknown.push(reference.text());
            } else {
                // A Subblock names no Storey: it stands on that of its topmost Block.
                let on_storey: Vec<&str> = snapshot
                    .objects()
                    .iter()
                    .filter(|object| {
                        object
                            .storey_references()
                            .iter()
                            .any(|id| id == storey.id())
                            || HostChain::of(snapshot, object).base_storey() == Some(storey.id())
                    })
                    .map(|object| object.id())
                    .collect();
                storeys.push(json!({
                    "id": storey.id(),
                    "name": storey.name(),
                    "elevation": storey.elevation(),
                    "height": storey.height(),
                    "components": on_storey,
                }));
            }
        } else if let Some(object) = snapshot.first_object(&id) {
            let has_key = |key: &str| {
                orchestrator
                    .object_parameter_list(object.id())
                    .is_ok_and(|list| list.iter().any(|parameter| parameter.key == key))
            };
            if reference.key.as_deref().is_some_and(|key| !has_key(key)) {
                unknown.push(reference.text());
            } else if !components
                .iter()
                .any(|component| component["id"] == json!(object.id()))
            {
                components.push(component(orchestrator, object));
            }
        } else if let Some(view) = snapshot.views().iter().find(|view| view.id() == id)
            && reference.key.is_none()
        {
            views.push(view_entry(snapshot, view));
        } else if let Ok(saved_view) = saved_view_of(snapshot, &id)
            && reference.key.is_none()
        {
            saved_views.push(saved_view_entry(saved_view));
        } else {
            unknown.push(reference.text());
        }
    }
    let mut section = String::new();
    let lists = [&storeys, &components, &views, &saved_views];
    let some_known = lists.iter().any(|list| !list.is_empty());
    let mut details = json!({ "storeys": storeys, "components": components });
    for (key, entries) in [("views", views), ("savedViews", saved_views)] {
        if !entries.is_empty() {
            details[key] = Value::Array(entries);
        }
    }
    if some_known {
        section.push_str(&format!(
            "\nReferenziert im Auftrag (Details; die Parameter nur dieser Bauteile, alles \
             andere steht oben in der Übersicht):\n{details}"
        ));
    }
    if !unknown.is_empty() {
        section.push_str(&format!(
            "\nUnbekannte Referenzen im Auftrag (das Projekt hat sie nicht): {}",
            unknown.join(", ")
        ));
    }
    section
}

/// `object` with its type, name and parameters; a component without a parameter list of
/// its own (e.g. a window) has only the description, which every kind has (#283).
fn component(orchestrator: &Orchestrator, object: &project_kernel::Object3d) -> Value {
    let mut entry = Map::new();
    entry.insert("id".to_string(), json!(object.id()));
    entry.insert("type".to_string(), json!(object.object_type()));
    if let Some(name) = object.name() {
        entry.insert("name".to_string(), json!(name));
    }
    if let Ok(parameters) = orchestrator.object_parameters(&[object.id().to_string()]) {
        let values: Map<String, Value> = parameters
            .into_iter()
            .map(|parameter| (parameter.key, json!(parameter.value)))
            .collect();
        entry.insert("parameters".to_string(), Value::Object(values));
    }
    Value::Object(entry)
}
