//! „Links/rechts spiegeln“ und „Aufschlag wechseln“ (#342) on the open project, on the common
//! path of every change ([`Orchestrator::apply`] in `changes.rs`).

use project_kernel::ProjectChange;
use serde::Deserialize;

use crate::{ChangeResult, Orchestrator, OrchestratorError};

/// What the UI flips on a window or door.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum OpeningFlipKind {
    /// „Links/rechts spiegeln“: the hinge side of a door, the hinges of the fields of a window.
    Hinge,
    /// „Aufschlag wechseln“: the wall side a door swings to.
    Swing,
}

/// The windows and doors to flip, as the UI sends them.
#[derive(Debug, Clone, PartialEq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct OpeningFlip {
    /// IDs of the windows and doors.
    pub entity_ids: Vec<String>,
    /// What is flipped.
    pub flip: OpeningFlipKind,
}

impl Orchestrator {
    /// „Links/rechts spiegeln“ (`flip` = `hinge`) and „Aufschlag wechseln“ (`swing`): flips the
    /// windows and doors `flip.entityIds` of the open project, through „Änderung anwenden“ of
    /// the Project Kernel. A door swaps its hinge side or its swing side, a window mirrors its
    /// division with the hinge of every field; the direction after DIN follows. One change and
    /// one Undo Step with the title of the flip.
    ///
    /// An error means there is no open project, an ID names no window or door, the swing of a
    /// window is asked for, or the kernel could not read or write the project folder.
    pub fn flip_openings(&mut self, flip: &OpeningFlip) -> Result<ChangeResult, OrchestratorError> {
        let change = ProjectChange::FlipOpenings(project_kernel::OpeningFlip {
            entity_ids: flip.entity_ids.clone(),
            flip: match flip.flip {
                OpeningFlipKind::Hinge => project_kernel::OpeningFlipKind::Hinge,
                OpeningFlipKind::Swing => project_kernel::OpeningFlipKind::Swing,
            },
        });
        self.apply(&change)
    }
}
