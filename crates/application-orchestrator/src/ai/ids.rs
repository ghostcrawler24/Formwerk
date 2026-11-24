//! Die KI versteht beide ID-Formen (#462, ADR 0019): the AI and the user may name a
//! component by its Main ID (`wall-015`) or by the Branch ID it had before it came to `main`
//! (`wall~DV-7f3k9q`). Before it looks anything up, Formwerk reads either form as the ID the
//! records of the open state have, by the aliases of the open project
//! (`ProjectState::id_aliases`, as [`crate::Orchestrator::resolve_id`] does): on `main` and in
//! an updated branch an earlier Branch ID is the Main ID; in a branch not updated since the
//! component arrived in `main`, its Main ID is the Branch ID the records still have (#453). So
//! the commands of `propose_change`, `read_component`, `select_by_criteria`, the files of
//! `read_project_file` and `propose_patch` and the `#` references of an order reach the
//! component. An ID without an alias stays as it is.

use project_kernel::IdAlias;
use serde_json::Value;

/// The ID the records of the open state have for `id`, by `aliases`; `id` itself without one.
pub(crate) fn record_id(aliases: &[IdAlias], id: &str) -> String {
    IdAlias::find(aliases, id).map_or_else(|| id.to_string(), |alias| alias.record_id().to_string())
}

/// The arguments `arguments` of a tool call with every text in them that is an ID of `aliases`
/// replaced by its [`record_id`], at any depth: IDs of components, hosts, Storeys and the
/// values of criteria alike.
pub(crate) fn with_record_ids(aliases: &[IdAlias], arguments: &Value) -> Value {
    match arguments {
        Value::String(text) => Value::String(record_id(aliases, text)),
        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(|item| with_record_ids(aliases, item))
                .collect(),
        ),
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .map(|(key, field)| (key.clone(), with_record_ids(aliases, field)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// The path `path` of a file of the project with each ID in it, a folder or the name of a file
/// before `.json`, replaced by its [`record_id`]: `objects/wall~DV-7f3k9q/object.json` is
/// `objects/wall-015/object.json` once the wall arrived in `main`.
pub(crate) fn path_with_record_ids(aliases: &[IdAlias], path: &str) -> String {
    path.split('/')
        .map(|part| match part.strip_suffix(".json") {
            Some(stem) => format!("{}.json", record_id(aliases, stem)),
            None => record_id(aliases, part),
        })
        .collect::<Vec<_>>()
        .join("/")
}
