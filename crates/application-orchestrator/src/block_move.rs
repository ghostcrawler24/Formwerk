//! „In Block aufnehmen“ and „Aus Block lösen“ (#642) on the open project, on the common path of
//! every change ([`Orchestrator::apply`] in `changes.rs`).

use project_kernel::ProjectChange;
use serde::Deserialize;

use crate::{ChangeResult, Orchestrator, OrchestratorError};

/// The Freiformen and Objekte to take into a component or out of theirs, as the UI sends them.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct MoveIntoBlock {
    /// IDs of the Freiformen and Objekte. One that sits in another of them goes with it.
    pub entity_ids: Vec<String>,
    /// ID of the component of any kind they sit in from now on; `null` takes each out of its
    /// host, so that it stands alone.
    pub host_ref: Option<String>,
}

impl Orchestrator {
    /// „In Block aufnehmen“ (`change.hostRef` names the host) and „Aus Block lösen“ (without
    /// one) of the Freiformen and Objekte `change.entityIds`, through „Änderung anwenden“ of the
    /// Project Kernel: role, host and Storey change, and the files go into the folder of the new
    /// topmost Block or into a folder of their own, with those of all that sits in them; the IDs
    /// stay. One that comes out stands on the Storey its topmost Block has. One change and one
    /// Undo Step with the title of the action.
    ///
    /// A component or a host on a locked Layer is a result with
    /// [`crate::ChangeStatus::Blocked`]. An error means there is no open project, an ID names no
    /// Freiform or Objekt or no host, the host is the component itself or sits in it (a German
    /// message for the user), one to take out sits in none, or the kernel could not read or
    /// write the project folder.
    pub fn move_into_block(
        &mut self,
        change: &MoveIntoBlock,
    ) -> Result<ChangeResult, OrchestratorError> {
        self.apply(&ProjectChange::MoveIntoBlock(change.into()))
    }
}
