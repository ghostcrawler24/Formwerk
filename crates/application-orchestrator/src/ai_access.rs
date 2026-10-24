//! AI Access (#225): the lock of a component for the AI only, which the Schloss of the
//! Bauteil-Liste switches. „AI Access ändern“ goes the path of every change (`changes.rs`)
//! as a change of the user, one Undo Step for the whole list; the AI cannot propose it. The
//! Bauteil-Liste and the scene carry the AI Access of each component; the Project Kernel
//! checks it for every change of the AI.

use serde::{Deserialize, Serialize};

use crate::{ChangeResult, Orchestrator, OrchestratorError};

/// Whether the AI may change a component: `locked` in the Bauteil-Datei, `free` without it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum AiAccess {
    /// The AI may change it.
    #[default]
    Free,
    /// The AI may change it in no way, unless the user allows it once; the user changes it
    /// like any other.
    Locked,
}

impl From<AiAccess> for project_kernel::AiAccess {
    fn from(access: AiAccess) -> Self {
        match access {
            AiAccess::Free => Self::Free,
            AiAccess::Locked => Self::Locked,
        }
    }
}

impl AiAccess {
    /// The AI Access of a component, locked if `locked`.
    pub(crate) fn locked_if(locked: bool) -> Self {
        if locked { Self::Locked } else { Self::Free }
    }
}

impl Orchestrator {
    /// „AI Access ändern“: the components `entity_ids` get the AI Access `access`, as one
    /// Undo Step „Für KI sperren“ or „Für KI freigeben“, through „Änderung anwenden“ of the
    /// Project Kernel. Components that have it already stay as they are. An error means
    /// there is no open project, no ID or one that names no component, or the kernel could
    /// not read or write the project folder.
    pub fn change_ai_access(
        &mut self,
        entity_ids: &[String],
        access: AiAccess,
    ) -> Result<ChangeResult, OrchestratorError> {
        let change = project_kernel::ProjectChange::ChangeAiAccess {
            entity_ids: entity_ids.to_vec(),
            access: access.into(),
        };
        let (step_name, not_done) = match access {
            AiAccess::Locked => (
                "Für KI sperren",
                "Die Bauteile wurden nicht für die KI gesperrt",
            ),
            AiAccess::Free => (
                "Für KI freigeben",
                "Die Bauteile wurden nicht für die KI freigegeben",
            ),
        };
        self.apply(&change, step_name, not_done)
    }
}
