//! „Detail fördern“ and „Detail zurücknehmen“ (Promotion, #643, ADR 0022): a detail of a window
//! or door, e.g. its frame, becomes a Subblock of the kind `part` with an ID and a file of its
//! own, and goes back into its host. Where its values stand meanwhile says
//! `component/opening/details.rs`; the window looks the same before and after.

use std::collections::BTreeSet;

use serde_json::Value;

use crate::component::opening::details::{
    OpeningDetail, detail_named, opening_details, part_with, parts_of, promoted_from, split_off,
    taken_back,
};
use crate::component::types::resolved;
use crate::component_kind::ComponentKind;
use crate::host_chain::HostChain;
use crate::id_counters::IdAssignment;
use crate::representation::{block_folder_path, object_json};
use crate::view_override::deleted_view_overrides_of;
use crate::writing::format_project_record;
use crate::{ChangedRecord, Object3d, ProjectKernelError, ProjectSnapshot};

/// „Detail fördern“: the detail `part` of a window or door gets an ID and a file of its own.
#[derive(Debug, Clone, PartialEq)]
pub struct PartPromotion {
    /// ID of the window or door.
    pub entity_id: String,
    /// The name of the detail (see [`crate::opening_details`]), e.g. `frame`.
    pub part: String,
}

/// The details the window or door `entity_id` of `snapshot` has, e.g. no sill that is off, in the
/// order of [`opening_details`], each with the ID of its `part` if it is promoted: those without
/// one „Detail fördern“ can promote.
///
/// An ID that is no window or door is a [`ProjectKernelError::InvalidChange`].
pub fn details_of_opening<'s>(
    snapshot: &'s ProjectSnapshot,
    entity_id: &str,
) -> Result<Vec<(&'static OpeningDetail, Option<&'s str>)>, ProjectKernelError> {
    let (object, json) = opening(snapshot, entity_id)?;
    let json = resolved(snapshot, json);
    let parts = parts_of(snapshot, entity_id);
    Ok(opening_details()
        .iter()
        .filter(|detail| detail.host() == object.kind() && detail.is_in(&json))
        .map(|detail| {
            let part = parts.iter().find(|(known, _)| *known == detail);
            (detail, part.map(|(_, part)| part.id()))
        })
        .collect())
}

/// The window or door `entity_id` of `snapshot` with its record; an ID that is none is a
/// [`ProjectKernelError::InvalidChange`].
fn opening<'s>(
    snapshot: &'s ProjectSnapshot,
    entity_id: &str,
) -> Result<(&'s Object3d, &'s Value), ProjectKernelError> {
    snapshot
        .first_object(entity_id)
        .filter(|object| object.kind().is_opening())
        .zip(object_json(snapshot, entity_id))
        .ok_or_else(|| {
            ProjectKernelError::invalid_change(format!(
                "{entity_id} is no window or door of the project"
            ))
        })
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
    let (object, json) = opening(snapshot, entity_id)?;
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
    let record = part_with(&id, entity_id, detail, parameters);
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
/// with its values where they stood before, if it has any, its View Overrides deleted (#591), and
/// `id-counters.json`, so that its ID never comes back. Of two `part` of one detail, a Validation Error, the values of the one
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
    let gone = BTreeSet::from([entity_id]);
    let after = taken_back(snapshot, before, &gone);
    if after != *before {
        records.push(ChangedRecord::new(
            snapshot,
            host.record_path(),
            Some(format_project_record(&after)),
        ));
    }
    let mut ids = IdAssignment::new(snapshot);
    ids.retire(entity_id);
    records.extend(deleted_view_overrides_of(snapshot, &mut ids, &gone));
    records.extend(ids.changed_record());
    Ok(records)
}
