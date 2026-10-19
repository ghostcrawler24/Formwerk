//! „Geschosse ändern“ on the open project, on the common path of every change
//! ([`Orchestrator::apply`] in `changes.rs`).

use project_kernel::ProjectChange;
use serde::Deserialize;

use crate::{ChangeResult, Orchestrator, OrchestratorError};

/// One Storey in the new list of „Geschosse ändern“, as the UI sends it.
#[derive(Debug, Clone, PartialEq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct StoreyEntry {
    /// ID of an existing Storey; `null` for a new one, which gets its ID from the kernel,
    /// e.g. `storey-001`.
    pub id: Option<String>,
    /// Name of the Storey.
    pub name: String,
    /// Elevation of the Storey (metres).
    pub elevation: f64,
    /// Storey height (metres): the distance to the next Storey above, free for the top one.
    /// The kernel writes it for every Storey, also one that had none.
    pub height: f64,
}

impl Orchestrator {
    /// Gives the open project the Storeys `storeys`, its complete new list, through
    /// „Änderung anwenden“ of the Project Kernel, then reloads the project through the
    /// kernel. An entry without ID is a new Storey, a Storey missing from the list is
    /// deleted, and the walls of a Storey with a new elevation move with it. An accepted
    /// change is the Undo Step „Geschosse ändern“; one that changes no file is none.
    ///
    /// A change the kernel blocks, e.g. deleting a Storey that a wall stands on, is a result
    /// with [`crate::ChangeStatus::Blocked`] and the message „Die Geschosse wurden nicht
    /// geändert: …“. An error means there is no open project, an ID names no Storey, or the
    /// kernel could not read or write the project folder.
    pub fn change_storeys(
        &mut self,
        storeys: &[StoreyEntry],
    ) -> Result<ChangeResult, OrchestratorError> {
        let change = ProjectChange::ChangeStoreys(
            storeys
                .iter()
                .map(|storey| project_kernel::StoreyEntry {
                    id: storey.id.clone(),
                    name: storey.name.clone(),
                    elevation: storey.elevation,
                    height: storey.height,
                })
                .collect(),
        );
        self.apply(
            &change,
            "Geschosse ändern",
            "Die Geschosse wurden nicht geändert",
        )
    }
}
