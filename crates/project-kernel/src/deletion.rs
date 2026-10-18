//! „Löschen“: 3D Objects go together with everything that sits in them through
//! `references.hostRef`, at any depth (Verschachtelung). Annotation Objects and View
//! Overrides that refer to a deleted 3D Object stay; validation warns them as orphaned.

use std::collections::BTreeSet;
use std::path::PathBuf;

use crate::change_application::RecordTexts;
use crate::id_counters::{ID_COUNTERS_RECORD, IdAssignment};
use crate::{ProjectKernelError, ProjectSnapshot};

/// The records „Löschen“ of the 3D Objects `ids` deletes, by path: theirs and those of
/// every 3D Object whose `references.hostRef` names a deleted one, level by level until
/// none is added. Then `id-counters.json`, if a counter is below the number of a deleted
/// ID, so that this ID never comes back. No ID, an unknown one or one of another kind of
/// Project Entity (in M2 also an Annotation Object) is a
/// [`ProjectKernelError::InvalidChange`] naming it.
pub(crate) fn delete_objects(
    snapshot: &ProjectSnapshot,
    ids: &[String],
) -> Result<RecordTexts, ProjectKernelError> {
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
    let mut texts = snapshot
        .objects()
        .iter()
        .filter(|object| deleted.contains(object.id()))
        .map(|object| (object.record_path().to_path_buf(), None))
        .collect::<RecordTexts>();
    texts.extend(
        counters
            .record_text()
            .map(|text| (PathBuf::from(ID_COUNTERS_RECORD), Some(text))),
    );
    Ok(texts)
}
