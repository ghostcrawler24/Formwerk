//! „Detail fördern“ and „Detail zurücknehmen“ (Promotion, #643, ADR 0022): a detail of a window
//! or door, e.g. its frame, becomes a Subblock of the kind `part` with an ID and a file of its
//! own, and goes back into its host. Where its values stand meanwhile says
//! `component/opening/details.rs`; the window looks the same before and after.

use std::collections::BTreeSet;

use serde_json::json;

use crate::component::opening::details::{
    detail_named, parts_of, promoted_from, split_off, taken_back,
};
use crate::component::types::resolved;
use crate::component_kind::{ComponentKind, ComponentRole};
use crate::host_chain::HostChain;
use crate::id_counters::IdAssignment;
use crate::representation::{block_folder_path, object_json};
use crate::validation::RECORD_SCHEMA_VERSION;
use crate::writing::format_project_record;
use crate::{ChangedRecord, ProjectKernelError, ProjectSnapshot};

/// „Detail fördern“: the detail `part` of a window or door gets an ID and a file of its own.
#[derive(Debug, Clone, PartialEq)]
pub struct PartPromotion {
    /// ID of the window or door.
    pub entity_id: String,
    /// The name of the detail (see [`crate::opening_details`]), e.g. `frame`.
    pub part: String,
}

/// The ID of the new `part` and the records of the promotion `promotion`: that of the `part` in
/// the folder of the topmost Block, that of the opening without the values of the detail, if it
/// had any of its own, and `id-counters.json`.
///
/// An ID that is no window or door, a name of no detail of it, a detail it does not have (the
/// frame of an empty window, a sill that is off) and one promoted already are a
/// [`ProjectKernelError::InvalidChange`].
pub(crate) fn promote_part(
    snapshot: &ProjectSnapshot,
    promotion: &PartPromotion,
) -> Result<(Vec<String>, Vec<ChangedRecord>), ProjectKernelError> {
    let PartPromotion { entity_id, part } = promotion;
    let invalid = |reason: String| Err(ProjectKernelError::invalid_change(reason));
    let Some((object, json)) = snapshot
        .first_object(entity_id)
        .filter(|object| object.kind().is_opening())
        .zip(object_json(snapshot, entity_id))
    else {
        return invalid(format!("{entity_id} is no window or door of the project"));
    };
    let kind = object.object_type();
    let Some(detail) = detail_named(part).filter(|detail| detail.host() == object.kind()) else {
        return invalid(format!("{part} is no detail of a {kind}"));
    };
    if let Some((_, promoted)) = parts_of(snapshot, entity_id)
        .into_iter()
        .find(|(known, _)| *known == detail)
    {
        return invalid(format!(
            "the {part} of {entity_id} is promoted already: {}",
            promoted.id()
        ));
    }
    if !detail.is_in(&resolved(snapshot, json)) {
        return invalid(format!("{entity_id} has no {part}"));
    }
    let Some((host, parameters)) = split_off(snapshot, json, detail) else {
        return invalid(format!("{entity_id} has an unreadable {part}"));
    };
    let Some(block) = HostChain::of(snapshot, object).top() else {
        return invalid(format!("{entity_id} has no topmost Block"));
    };

    let mut ids = IdAssignment::new(snapshot);
    let id = ids.next_id(ComponentKind::Part.record_text());
    let record = json!({
        "id": id,
        "recordSchemaVersion": RECORD_SCHEMA_VERSION,
        "type": ComponentKind::Part.record_text(),
        "role": ComponentRole::Subblock.record_text(),
        "name": detail.label(),
        "references": { "hostRef": entity_id },
        "parameters": parameters,
    });
    let mut records = vec![ChangedRecord::new(
        snapshot,
        block_folder_path(block.id(), &format!("{id}.json")),
        Some(format_project_record(&record)),
    )];
    if host != *json {
        records.push(ChangedRecord::new(
            snapshot,
            object.record_path(),
            Some(format_project_record(&host)),
        ));
    }
    records.extend(ids.changed_record());
    Ok((vec![id], records))
}

/// The records of „Detail zurücknehmen“ of the `part` `entity_id`: its file deleted, the opening
/// with its values where they stood before, if it has any, and `id-counters.json`, so that its
/// ID never comes back. Of two `part` of one detail, a Validation Error, the values of the one
/// that stays are kept.
///
/// An ID that is no `part` and one other components sit in are a
/// [`ProjectKernelError::InvalidChange`].
pub(crate) fn demote_part(
    snapshot: &ProjectSnapshot,
    entity_id: &str,
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    let invalid = |reason: String| Err(ProjectKernelError::invalid_change(reason));
    let Some((object, json)) = snapshot
        .first_object(entity_id)
        .filter(|object| object.kind() == &ComponentKind::Part)
        .zip(object_json(snapshot, entity_id))
    else {
        return invalid(format!("{entity_id} is no promoted detail of the project"));
    };
    let hosted: Vec<&str> = snapshot
        .objects_hosted_by([entity_id])
        .map(|object| object.id())
        .collect();
    if !hosted.is_empty() {
        return invalid(format!(
            "{} sits in {entity_id}, so it cannot be taken back",
            hosted.join(", ")
        ));
    }
    let Some((host, before)) = promoted_from(snapshot, json)
        .and_then(|(_, host)| Some((host, object_json(snapshot, host.id())?)))
    else {
        return invalid(format!("{entity_id} has no window or door to go back into"));
    };

    let mut records = vec![ChangedRecord::new(snapshot, object.record_path(), None)];
    let after = taken_back(snapshot, before, &BTreeSet::from([entity_id]));
    if after != *before {
        records.push(ChangedRecord::new(
            snapshot,
            host.record_path(),
            Some(format_project_record(&after)),
        ));
    }
    let mut ids = IdAssignment::new(snapshot);
    ids.retire(entity_id);
    records.extend(ids.changed_record());
    Ok(records)
}
