//! The commands of usage and costs of the AI (#231), apart from `commands.rs` like the
//! commands of the KI of M10: each one operation of the [`Orchestrator`], without logic of
//! its own.

use std::sync::{Mutex, MutexGuard, PoisonError};

use application_orchestrator::ai::{AiPriceList, AiUsage};
use application_orchestrator::{ErrorMessage, Orchestrator};
use tauri::State;

/// The tokens and estimated costs of every order so far, by day and by month, for each
/// provider (#231). They lie in the user-local folder, never in the project.
#[tauri::command]
#[specta::specta]
pub fn ai_usage(orchestrator: State<'_, Mutex<Orchestrator>>) -> AiUsage {
    lock(&orchestrator).ai_usage()
}

/// The price list of the models (#231): USD for a million tokens in and out, the shipped
/// prices with the day they were checked and the ones the user changed.
#[tauri::command]
#[specta::specta]
pub fn ai_prices(orchestrator: State<'_, Mutex<Orchestrator>>) -> AiPriceList {
    lock(&orchestrator).ai_prices()
}

/// Sets the price of the model `model` (USD for a million tokens in and out) and answers
/// with the list. An error for a price below 0 or that is no number.
#[tauri::command]
#[specta::specta]
pub fn set_ai_price(
    orchestrator: State<'_, Mutex<Orchestrator>>,
    model: String,
    input: f64,
    output: f64,
) -> Result<AiPriceList, ErrorMessage> {
    lock(&orchestrator)
        .set_ai_price(&model, input, output)
        .map_err(ErrorMessage::from)
}

/// Takes every change of the user back, so the shipped prices count again; answers with the
/// list.
#[tauri::command]
#[specta::specta]
pub fn reset_ai_prices(
    orchestrator: State<'_, Mutex<Orchestrator>>,
) -> Result<AiPriceList, ErrorMessage> {
    lock(&orchestrator)
        .reset_ai_prices()
        .map_err(ErrorMessage::from)
}

/// The orchestrator for one command, as in `commands.rs`.
fn lock(orchestrator: &Mutex<Orchestrator>) -> MutexGuard<'_, Orchestrator> {
    orchestrator.lock().unwrap_or_else(PoisonError::into_inner)
}
