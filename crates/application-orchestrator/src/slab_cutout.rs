//! „Aussparung anlegen“ (#307) on the open project, on the common path of every change
//! ([`Orchestrator::apply`] in `changes.rs`): the ring the slab tool drew over a selected slab,
//! one change and one Undo Step.

use project_kernel::ProjectChange;
use serde::Deserialize;

use crate::slab_creation::OutlinePoint;
use crate::{ChangeResult, Orchestrator, OrchestratorError};

/// Input of „Aussparung anlegen“, as the UI sends it; lengths in metres.
#[derive(Debug, Clone, PartialEq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct NewSlabCutout {
    /// ID of the slab, e.g. `slab-001`.
    pub slab_id: String,
    /// The ring of the cut-out in plan, in the format of the outline (ADR 0013).
    pub ring: Vec<OutlinePoint>,
}

impl Orchestrator {
    /// Cuts the ring of `cutout` out of its slab through „Änderung anwenden“ of the Project
    /// Kernel, then reloads the project through the kernel: one Undo Step „Aussparung
    /// anlegen“ that writes only the slab's record. The kernel merges the ring with cut-outs it
    /// overlaps or touches and makes it an indentation of the outline where it touches it.
    ///
    /// An error means there is no open project, the ID is no slab, the ring lies outside the
    /// slab, reaches beyond its outline or is no ring the slab may have (the kernel's reason
    /// in the message), or the kernel could not read or write the project folder.
    pub fn create_slab_cutout(
        &mut self,
        cutout: &NewSlabCutout,
    ) -> Result<ChangeResult, OrchestratorError> {
        self.apply(&ProjectChange::CreateSlabCutout(
            project_kernel::NewSlabCutout {
                slab_id: cutout.slab_id.clone(),
                ring: cutout.ring.iter().map(Into::into).collect(),
            },
        ))
    }
}
