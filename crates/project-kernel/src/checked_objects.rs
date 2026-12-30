//! The checks of the 3D Objects of a state, each kept with what it looked up in it, so that the
//! next validation runs only those a change concerns (#632).
//!
//! The checks of one 3D Object ([`crate::validation::check_object`]) see much more than its own
//! record: its CAD Attributes and Storeys, its host and the other openings in it, connected
//! walls and the corner windows that reach over from them, the slab below it, the Project
//! Settings. They name none of this: `snapshot_reads.rs` notes what they look up. A rule a
//! Component Kind adds in [`crate::component::ComponentModule::validate`] is so covered without
//! anything to fill in, as long as it depends on nothing but the snapshot and the record.

use std::fmt;
use std::sync::Arc;

use crate::snapshot_reads::{ChangedReads, Reads};
use crate::validation::{ValidationDiagnostic, check_object};
use crate::{ProjectRecord, ProjectSnapshot};

/// The checks of all 3D Objects of a state.
pub(crate) struct CheckedObjects {
    /// The state they were checked in. It shares its lists and records with the state whose
    /// report holds this, so it costs nothing beside it.
    state: ProjectSnapshot,
    /// In the order of the records, which is that of their paths.
    objects: Vec<Arc<CheckedObject>>,
    /// The positions in `objects` of those not taken over from the state before.
    again: Vec<usize>,
}

struct CheckedObject {
    record: ProjectRecord,
    diagnostics: Vec<ValidationDiagnostic>,
    reads: Reads,
}

impl CheckedObject {
    fn of(snapshot: &ProjectSnapshot, record: &ProjectRecord) -> Self {
        let (diagnostics, reads) = Reads::of(|| {
            // Its own record, which the checks are given.
            snapshot.record(record.relative_path());
            check_object(snapshot, record)
        });
        Self {
            record: record.clone(),
            diagnostics,
            reads,
        }
    }
}

impl CheckedObjects {
    /// Checks every 3D Object of `snapshot`.
    pub(crate) fn of(snapshot: &ProjectSnapshot) -> Self {
        let objects: Vec<_> = snapshot
            .object_records()
            .map(|record| Arc::new(CheckedObject::of(snapshot, record)))
            .collect();
        Self {
            state: snapshot.clone(),
            again: (0..objects.len()).collect(),
            objects,
        }
    }

    /// Exactly what [`Self::of`] gives for `after`, but only the 3D Objects whose checks would
    /// look up something that is another now are checked.
    pub(crate) fn after(&self, after: &ProjectSnapshot) -> Self {
        let changed = ChangedReads::between(&self.state, after);
        let mut before = self.objects.iter().peekable();
        let mut objects = Vec::with_capacity(self.objects.len());
        let mut again = Vec::new();
        for record in after.object_records() {
            let path = record.relative_path();
            while before
                .next_if(|object| object.record.relative_path() < path)
                .is_some()
            {}
            let kept = before
                .next_if(|object| object.record.relative_path() == path)
                .filter(|object| !changed.concern(&object.reads));
            objects.push(match kept {
                Some(object) => Arc::clone(object),
                None => {
                    again.push(objects.len());
                    Arc::new(CheckedObject::of(after, record))
                }
            });
        }
        Self {
            state: after.clone(),
            objects,
            again,
        }
    }

    /// The diagnostics of all, object by object.
    pub(crate) fn diagnostics(&self) -> impl Iterator<Item = &ValidationDiagnostic> {
        self.objects.iter().flat_map(|object| &object.diagnostics)
    }

    /// The records of the 3D Objects that were checked for this state, not taken over.
    pub(crate) fn checked_again(&self) -> impl Iterator<Item = &ProjectRecord> {
        self.again
            .iter()
            .map(|&position| &self.objects[position].record)
    }
}

impl fmt::Debug for CheckedObjects {
    /// Without the state, so that a report stays readable.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} 3D Objects, {} of them checked again",
            self.objects.len(),
            self.again.len()
        )
    }
}
