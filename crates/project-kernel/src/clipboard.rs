//! Kopieren und Einfügen (#325), as in Archicad: „Kopieren“ takes components into the
//! Zwischenablage of the app ([`Clipboard`]) as they are at that moment, with the Subblocks in
//! them, and „Einfügen“ ([`crate::ProjectChange::Paste`]) puts copies of them on a Storey by
//! the rules of „Auf Geschoss kopieren“ (`storey_move.rs`): the same place in plan, the same
//! offset from the Storey, new IDs, and connections only among the copies. Since the
//! Zwischenablage keeps the records, the originals may change or go („Ausschneiden“ deletes
//! them) before it is pasted.

use std::collections::BTreeSet;
use std::path::PathBuf;

use crate::component_copies::with_hosted;
use crate::storey_move::{StoreyOrder, components, copy_to_storeys};
use crate::{ChangedRecord, ProjectKernelError, ProjectSnapshot};

/// The Zwischenablage of the app: components of a project as they were when copied, each
/// with the Subblocks in it, at any depth. Made by [`Clipboard::copy`], pasted by
/// [`crate::ProjectChange::Paste`].
#[derive(Debug, Clone)]
pub struct Clipboard {
    /// The IDs of the components copied, without the Subblocks listed with their host.
    entity_ids: Vec<String>,
    /// Their records and those of their Subblocks, as a project state of its own; boxed, so
    /// that [`crate::ProjectChange::Paste`] stays small beside the other changes.
    records: Box<ProjectSnapshot>,
}

impl Clipboard {
    /// „Kopieren“ of the 3D Objects `entity_ids` of `snapshot` with the Subblocks in them. As
    /// with „Auf Geschoss kopieren“, a Subblock listed together with its host drops out, and an
    /// empty list, an ID that is no 3D Object, a Subblock without its host and a component
    /// without a Base Storey are a [`ProjectKernelError::InvalidChange`].
    pub fn copy(
        snapshot: &ProjectSnapshot,
        entity_ids: &[String],
    ) -> Result<Self, ProjectKernelError> {
        if entity_ids.is_empty() {
            return Err(ProjectKernelError::invalid_change(
                "copying needs at least one 3D Object",
            ));
        }
        let components = components(snapshot, entity_ids, &StoreyOrder::new(snapshot))?;
        let paths = components
            .iter()
            .flat_map(|component| with_hosted(snapshot, component.object))
            .map(|object| object.record_path().to_path_buf())
            .collect::<BTreeSet<PathBuf>>();
        Ok(Self {
            entity_ids: components
                .iter()
                .map(|component| component.object.id().to_string())
                .collect(),
            records: Box::new(snapshot.only(|path| paths.contains(path))),
        })
    }

    /// The IDs of the components copied, in their order, without the Subblocks.
    pub fn entity_ids(&self) -> &[String] {
        &self.entity_ids
    }
}

/// Two Zwischenablagen are the same with the same components and the same records.
impl PartialEq for Clipboard {
    fn eq(&self, other: &Self) -> bool {
        let records = |clipboard: &Self| {
            clipboard
                .records
                .records()
                .iter()
                .map(|record| {
                    (
                        record.relative_path().to_path_buf(),
                        record.text().to_string(),
                    )
                })
                .collect::<Vec<_>>()
        };
        self.entity_ids == other.entity_ids && records(self) == records(other)
    }
}

/// „Einfügen“ of `clipboard` on the Storey `storey` of `snapshot`: the IDs of the copies, in
/// the order of the components, each Block before its Subblocks, and the changed records, as
/// „Auf Geschoss kopieren“ to that one Storey. A Storey the project does not have, and a Base
/// Storey or Top Storey of a copied component the project no longer has, are a
/// [`ProjectKernelError::InvalidChange`].
pub(crate) fn paste(
    snapshot: &ProjectSnapshot,
    clipboard: &Clipboard,
    storey: &str,
) -> Result<(Vec<String>, Vec<ChangedRecord>), ProjectKernelError> {
    let order = StoreyOrder::new(snapshot);
    let target = order.index(storey).ok_or_else(|| {
        ProjectKernelError::invalid_change(format!("there is no Storey {storey}"))
    })?;
    let source = &clipboard.records;
    let components = components(source, &clipboard.entity_ids, &order)?;
    copy_to_storeys(snapshot, source, &components, &[target], &order)
}
