//! „Löschen“: 3D Objects go together with everything that sits in them through
//! `references.hostRef`, at any depth (Verschachtelung). Annotation Objects and View
//! Overrides that refer to a deleted 3D Object stay; validation warns them as orphaned.
//! A wall connected to a deleted wall loses that connection (Verknüpfung).

use std::collections::BTreeSet;

use crate::connection::{RecordEdits, WallEndRef};
use crate::id_counters::IdAssignment;
use crate::{ChangedRecord, ProjectKernelError, ProjectSnapshot};

/// The records „Löschen“ of the 3D Objects `ids` deletes, by path: theirs and those of
/// every 3D Object whose `references.hostRef` names a deleted one, level by level until
/// none is added. Then the records of the walls that lose their connection to a deleted
/// wall, and `id-counters.json`, if a counter is below the number of a deleted
/// ID, so that this ID never comes back. No ID, an unknown one or one of another kind of
/// Project Entity (in M2 also an Annotation Object) is a
/// [`ProjectKernelError::InvalidChange`] naming it.
pub(crate) fn delete_objects(
    snapshot: &ProjectSnapshot,
    ids: &[String],
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    if ids.is_empty() {
        return Err(ProjectKernelError::InvalidChange {
            reason: "nothing to delete: no ID given".to_string(),
        });
    }
    let is_object = |id: &str| snapshot.objects().iter().any(|object| object.id() == id);
    if let Some(id) = ids.iter().find(|id| !is_object(id)) {
        let reason = match snapshot.index().entity(id) {
            Some(entity) => format!(
                "cannot delete {id} ({}): only 3D Objects can be deleted",
                entity.kind().label()
            ),
            None => format!("cannot delete {id}: no Project Entity has this ID"),
        };
        return Err(ProjectKernelError::InvalidChange { reason });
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

    let mut partners = RecordEdits::new(snapshot);
    for &wall_id in &deleted {
        for (end, partner) in partners.connections(wall_id).iter() {
            if !deleted.contains(partner.wall_id.as_str()) {
                let own = WallEndRef {
                    wall_id: wall_id.to_string(),
                    end,
                };
                partners.remove_connection(partner, &own);
            }
        }
    }
    records.extend(partners.into_changed_records());
    records.extend(counters.changed_record());
    Ok(records)
}
