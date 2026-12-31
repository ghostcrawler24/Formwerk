//! „Löschen“: 3D Objects go together with everything that sits in them through
//! `references.hostRef`, at any depth (Verschachtelung), and with their View Overrides in every
//! View (#591). A promoted detail (`part`, ADR 0022) is taken back: its window or door stays and
//! gets its values (#644). Annotation Objects that refer to a deleted 3D Object stay; validation
//! warns them as orphaned.
//! A wall connected to a deleted wall loses that connection (Verknüpfung).

use std::collections::BTreeSet;

use crate::component::opening::details::{promoted_from, taken_back};
use crate::connection::RecordEdits;
use crate::id_counters::IdAssignment;
use crate::representation::object_json;
use crate::view_override::deleted_view_overrides_of;
use crate::{ChangedRecord, ProjectKernelError, ProjectSnapshot};

/// The records „Löschen“ of the 3D Objects `ids` deletes, by path: theirs and those of
/// every 3D Object whose `references.hostRef` names a deleted one, level by level until
/// none is added. Then the records of the walls that lose their connection to a deleted
/// wall and of the windows and doors that stay without a deleted `part` and get its values,
/// the View Overrides of the deleted 3D Objects, and `id-counters.json`, if a counter is below
/// the number of a deleted ID, so that this ID never comes back. No ID, an unknown one or one of
/// another kind of Project Entity (in M2 also an Annotation Object) is a
/// [`ProjectKernelError::InvalidChange`] naming it.
pub(crate) fn delete_objects(
    snapshot: &ProjectSnapshot,
    ids: &[String],
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    if ids.is_empty() {
        return Err(ProjectKernelError::invalid_change(
            "nothing to delete: no ID given",
        ));
    }
    let is_object = |id: &str| snapshot.first_object(id).is_some();
    if let Some(id) = ids.iter().find(|id| !is_object(id)) {
        let reason = match snapshot.index().entity(id) {
            Some(entity) => format!(
                "cannot delete {id} ({}): only 3D Objects can be deleted",
                entity.kind().label()
            ),
            None => format!("cannot delete {id}: no Project Entity has this ID"),
        };
        return Err(ProjectKernelError::invalid_change(reason));
    }

    let mut deleted = ids.iter().map(String::as_str).collect::<BTreeSet<_>>();
    loop {
        let hosted = snapshot
            .objects()
            .iter()
            .filter(|object| !deleted.contains(object.id()))
            .filter(|object| {
                object
                    .host_reference()
                    .is_some_and(|host| deleted.contains(host))
            })
            .map(|object| object.id())
            .collect::<Vec<_>>();
        if hosted.is_empty() {
            break;
        }
        deleted.extend(hosted);
    }

    let mut counters = IdAssignment::new(snapshot);
    for id in &deleted {
        counters.retire(id);
    }
    let mut records = snapshot
        .objects()
        .iter()
        .filter(|object| deleted.contains(object.id()))
        .map(|object| ChangedRecord::new(snapshot, object.record_path(), None))
        .collect::<Vec<_>>();

    let mut staying = RecordEdits::new(snapshot);
    staying.remove_connections_to(&deleted);
    let openings = deleted
        .iter()
        .filter_map(|id| promoted_from(snapshot, object_json(snapshot, id)?))
        .map(|(_, host)| host.id())
        .filter(|host| !deleted.contains(host))
        .collect::<BTreeSet<_>>();
    for id in openings {
        let Some(before) = object_json(snapshot, id) else {
            continue;
        };
        let after = taken_back(snapshot, before, &deleted);
        if after != *before
            && let Some(json) = staying.object_mut(id)
        {
            *json = after;
        }
    }
    records.extend(staying.into_changed_records());
    records.extend(deleted_view_overrides_of(snapshot, &mut counters, &deleted));
    records.extend(counters.changed_record());
    Ok(records)
}
