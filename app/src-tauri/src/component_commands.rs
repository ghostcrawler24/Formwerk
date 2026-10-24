//! The commands of the Bauteil-Liste (#224) and its Schloss (AI Access, #225), apart from
//! `commands.rs` like the commands of the KI of M10: each one operation of the
//! [`Orchestrator`], without logic of its own.

use std::sync::{Mutex, MutexGuard, PoisonError};

use application_orchestrator::{
    AiAccess, ChangeResult, ComponentEntry, ErrorMessage, Orchestrator,
};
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

/// „AI Access ändern“ (#225): the components `entity_ids` of the open project get the AI
/// Access `access` (`locked`: the AI may change them in no way; `free`), as one Undo Step
/// „Für KI sperren“ or „Für KI freigeben“; the result holds the state of the project
/// afterwards. For the user nothing else changes. An error means there is no open project,
/// no ID or one that names no component, or the project folder could not be read or
/// written.
#[tauri::command]
#[specta::specta]
pub fn change_ai_access(
    orchestrator: State<'_, Mutex<Orchestrator>>,
    entity_ids: Vec<String>,
    access: AiAccess,
) -> Result<ChangeResult, ErrorMessage> {
    lock(&orchestrator)
        .change_ai_access(&entity_ids, access)
        .map_err(ErrorMessage::from)
}

/// The orchestrator for one command, as in `commands.rs`.
fn lock(orchestrator: &Mutex<Orchestrator>) -> MutexGuard<'_, Orchestrator> {
    orchestrator.lock().unwrap_or_else(PoisonError::into_inner)
}
