//! Die KI versteht beide ID-Formen (#462, ADR 0019): the AI and the user may name a
//! component by its Main ID (`wall-015`) or by the Branch ID it had before it came to `main`
//! (`wall~DV-7f3k9q`). Formwerk reads an earlier Branch ID as today's ID, by the mapping of
//! the Provenance files of the merges (`mainIds`), before it looks anything up, so the
//! commands of `propose_change`, `read_component`, `select_by_criteria` and the `#`
//! references of an order reach the component and answer with today's ID. A Branch ID that
//! is still current (in its branch) stays as it is.

use project_kernel::{IdForm, MergeLog, ProjectSnapshot, current_id, read_merge_logs};
use serde_json::Value;

/// Today's ID of `id` in `snapshot`: for an earlier Branch ID the Main ID a merge into
/// `main` gave it, otherwise `id` itself.
pub(crate) fn current(snapshot: &ProjectSnapshot, id: &str) -> String {
    current_in(&read_merge_logs(snapshot), id)
}

/// The arguments `arguments` of a tool call with every text in them that is an earlier
/// Branch ID replaced by today's ID ([`current`]), at any depth: IDs of components, hosts,
/// Storeys and the values of criteria alike.
pub(crate) fn with_current_ids(snapshot: &ProjectSnapshot, arguments: &Value) -> Value {
    let logs = read_merge_logs(snapshot);
    if logs.is_empty() {
        return arguments.clone();
    }
    replaced(&logs, arguments)
}

fn replaced(logs: &[MergeLog], value: &Value) -> Value {
    match value {
        Value::String(text) => Value::String(current_in(logs, text)),
        Value::Array(items) => {
            Value::Array(items.iter().map(|item| replaced(logs, item)).collect())
        }
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .map(|(key, field)| (key.clone(), replaced(logs, field)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// Today's ID of `id` by the mapping of `logs`; only a Branch ID can have another one.
fn current_in(logs: &[MergeLog], id: &str) -> String {
    match IdForm::of(id) {
        Some(IdForm::Branch { .. }) => current_id(logs, id),
        _ => id.to_string(),
    }
}
