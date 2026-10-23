//! The command of the Bauteil-Liste (#224), apart from `commands.rs` like the commands of
//! the KI of M10: one operation of the [`Orchestrator`], without logic of its own.

use std::sync::{Mutex, MutexGuard, PoisonError};

use application_orchestrator::{ComponentEntry, ErrorMessage, Orchestrator};
use tauri::State;

/// The Bauteil-Liste: every 3D Object of the open project with its ID, type, name, Base
/// Storey and, for a Subblock like a window, its host, in the order of the project. It
/// changes nothing and is no Undo Step. An error without an open project.
#[tauri::command]
#[specta::specta]
pub fn component_list(
    orchestrator: State<'_, Mutex<Orchestrator>>,
) -> Result<Vec<ComponentEntry>, ErrorMessage> {
    lock(&orchestrator)
        .component_list()
        .map_err(ErrorMessage::from)
}

/// The orchestrator for one command, as in `commands.rs`.
fn lock(orchestrator: &Mutex<Orchestrator>) -> MutexGuard<'_, Orchestrator> {
    orchestrator.lock().unwrap_or_else(PoisonError::into_inner)
}
