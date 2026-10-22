//! „Auf Geschoss verschieben“ and „Auf Geschoss kopieren“ on the open project, on the common
//! path of every change ([`Orchestrator::apply`] in `changes.rs`).

use project_kernel::ProjectChange;

use crate::{ChangeResult, Orchestrator, OrchestratorError};

impl Orchestrator {
    /// „Auf Geschoss verschieben“ (`copy` false) of the 3D Objects `entity_ids` of the open
    /// project to the one Storey in `storeys`, or „Auf Geschoss kopieren“ (`copy` true) to
    /// each Storey in `storeys`, through „Änderung anwenden“ of the Project Kernel. The plan
    /// and the offset from the Base Storey stay, z follows the new elevation, a Top Storey
    /// goes along by as many Storeys, and windows and doors go with their wall. Moving
    /// dissolves the connections to walls that stay behind; copies get new IDs and are
    /// connected among themselves as their originals are. An accepted change is the Undo
    /// Step „Auf Geschoss verschieben“ or „Auf Geschoss kopieren“; moving to the own Storey
    /// changes no file and is none.
    ///
    /// A change the kernel blocks is a result with [`crate::ChangeStatus::Blocked`] („Die
    /// Auswahl wurde nicht auf das Geschoss verschoben: …“ or „… nicht auf die Geschosse
    /// kopiert: …“). An error means there is no open project, the kernel cannot take what
    /// `entity_ids` and `storeys` name (none, an unknown ID or Storey, a Subblock without its
    /// host, not exactly one Storey to move to, a Top Storey without a Storey to go to), or
    /// it could not read or write the project folder.
    pub fn move_to_storeys(
        &mut self,
        entity_ids: &[String],
        storeys: &[String],
        copy: bool,
    ) -> Result<ChangeResult, OrchestratorError> {
        let change = ProjectChange::MoveToStoreys {
            entity_ids: entity_ids.to_vec(),
            storeys: storeys.to_vec(),
            copy,
        };
        if copy {
            self.apply(
                &change,
                "Auf Geschoss kopieren",
                "Die Auswahl wurde nicht auf die Geschosse kopiert",
            )
        } else {
            self.apply(
                &change,
                "Auf Geschoss verschieben",
                "Die Auswahl wurde nicht auf das Geschoss verschoben",
            )
        }
    }
}
