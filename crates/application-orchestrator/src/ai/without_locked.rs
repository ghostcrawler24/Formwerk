//! Ersatz ohne gesperrte Bauteile (#512): the one replacement the AI may give for an entry
//! of an AI Change Set blocked by a lock for the AI (AI Access or a locked Layer) is the same
//! change for the same components without the locked ones.
//!
//! What a change names is read from its input as the AI sent it, not from the variants of
//! [`ProposedChange`], so the rule holds for every command alike: a list of components is a
//! field whose name ends in `Ids` with IDs (`entityIds`, `wallIds`), or one with an object
//! per component that names it in `entityId` (`moves`). A change without such a list, or with
//! the locked component elsewhere, has no replacement; the user is asked (#226).

use project_kernel::LockedForAi;
use serde::Deserialize;
use serde_json::Value;

use super::proposal::ProposedChange;

/// A change without the components locked for the AI.
pub(crate) struct WithoutLocked {
    /// The input of the change (`change` of `propose_change`) without them.
    change: Value,
    /// The locked components left out, by ID, in the order of the change.
    pub(crate) omitted: Vec<String>,
}

impl WithoutLocked {
    /// The change `change` without the components `locked`; `None` when its lists name none
    /// of them, or nothing else.
    pub(crate) fn of(change: &Value, locked: &[LockedForAi]) -> Option<Self> {
        let mut change = change.clone();
        let mut omitted: Vec<String> = Vec::new();
        for (field, value) in change.as_object_mut()? {
            let Value::Array(items) = value else {
                continue;
            };
            let named = items.len();
            items.retain(|item| {
                let Some(id) = component_of(field, item) else {
                    return true;
                };
                let is_locked = locked.iter().any(|component| component.entity_id() == id);
                if is_locked && !omitted.iter().any(|other| other == id) {
                    omitted.push(id.to_string());
                }
                !is_locked
            });
            if items.is_empty() && named > 0 {
                return None;
            }
        }
        (!omitted.is_empty()).then_some(Self { change, omitted })
    }

    /// The change to propose; `None` when its input cannot be read.
    pub(crate) fn proposal(&self) -> Option<ProposedChange> {
        ProposedChange::deserialize(&self.change).ok()
    }

    /// Whether the input `replacement` is this change; the order of the components does not
    /// matter.
    pub(crate) fn is(&self, replacement: &Value) -> bool {
        let allowed = in_order(&self.change);
        allowed.is_some() && allowed == in_order(replacement)
    }
}

/// The ID of the component that `item` of the list `field` of a change names.
fn component_of<'a>(field: &str, item: &'a Value) -> Option<&'a str> {
    match item {
        Value::String(id) if field.ends_with("Ids") => Some(id),
        Value::Object(fields) => fields.get("entityId").and_then(Value::as_str),
        _ => None,
    }
}

/// The change of the input `change` with each list of components in the order of their IDs,
/// each named once.
fn in_order(change: &Value) -> Option<ProposedChange> {
    let mut change = change.clone();
    for (field, value) in change.as_object_mut()? {
        let Value::Array(items) = value else {
            continue;
        };
        if items.iter().all(|item| component_of(field, item).is_some()) {
            items.sort_by(|a, b| component_of(field, a).cmp(&component_of(field, b)));
            items.dedup();
        }
    }
    ProposedChange::deserialize(&change).ok()
}
