//! The commands of the Approval Mode (#223), apart from `commands.rs` like the commands of
//! the KI of M10: each one operation of the [`Orchestrator`], without logic of its own.

use std::sync::{Mutex, MutexGuard, PoisonError};

use application_orchestrator::ai::{AiDecision, AiLockAnswer, AiOpenSet};
use application_orchestrator::{ChangeResult, ErrorMessage, Orchestrator};
use tauri::State;

/// The open AI Change Set of the project (Approval Mode): the text of its order, its
/// entries not yet decided (open or blocked, each with whether it is acceptable now and the
/// entries it depends on) and the preview of the open ones, the scenes after them with only
/// the components they create, change or delete, each marked `proposed`. `null` without
/// one. It changes nothing.
#[tauri::command]
#[specta::specta]
pub fn ai_open_set(orchestrator: State<'_, Mutex<Orchestrator>>) -> Option<AiOpenSet> {
    lock(&orchestrator).ai_open_set()
}

/// Accepts (`accept`) or rejects (`reject`) the entries `numbers` of the open AI Change Set.
/// Accepting applies them as one Undo Step „KI: <Auftrag gekürzt>“; rejecting takes them
/// out of the set with the entries that depend on them and changes no file. The result
/// holds the state of the project afterwards; a decision that cannot be made (e.g. an entry
/// whose dependency is still open) is `blocked` with a message and changes nothing. An error
/// means there is no open project or the project folder could not be read or written.
#[tauri::command]
#[specta::specta]
pub fn decide_ai_entries(
    orchestrator: State<'_, Mutex<Orchestrator>>,
    numbers: Vec<u32>,
    decision: AiDecision,
) -> Result<ChangeResult, ErrorMessage> {
    lock(&orchestrator)
        .decide_ai_entries(&numbers, decision)
        .map_err(ErrorMessage::from)
}

/// Nachfrage bei Sperren (#226): answers the question about the lock of the entry `number`
/// of the open AI Change Set, *Einmalig erlauben* (`allowOnce`, for this order only) or
/// *Sperre aufheben* (`unlock`, the AI Access of the components becomes `free` as its own
/// Undo Step), then checks the entry again: in Full Access it is applied at once, in
/// Approval it becomes acceptable. An answer that cannot be given (e.g. `unlock` for a
/// locked Layer) or an entry still blocked is `blocked` with a message. An error means there
/// is no open project or the project folder could not be read or written.
#[tauri::command]
#[specta::specta]
pub fn answer_ai_lock(
    orchestrator: State<'_, Mutex<Orchestrator>>,
    number: u32,
    answer: AiLockAnswer,
) -> Result<ChangeResult, ErrorMessage> {
    lock(&orchestrator)
        .answer_ai_lock(number, answer)
        .map_err(ErrorMessage::from)
}

/// The orchestrator for one command, as in `commands.rs`.
fn lock(orchestrator: &Mutex<Orchestrator>) -> MutexGuard<'_, Orchestrator> {
    orchestrator.lock().unwrap_or_else(PoisonError::into_inner)
}
