//! Commands of the AI chat (M10): an order runs on a thread of its own with
//! [`run_ai_order`], which locks the orchestrator only for its own steps, so the other
//! commands go on meanwhile; its end comes to the UI as the event [`AiOrderEnded`]. Like
//! [`crate::commands`], they hold no logic worth testing: that lies at the orchestrator's
//! seam (ADR 0001, Seam B).
//!
//! The accounts of the providers (#218): their API keys go into the keychain and never
//! back; *Prüfen* asks the provider like an order, outside the orchestrator's lock.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;

use application_orchestrator::ai::{
    AiAccount, AiCancel, AiChatRecord, AiKeyCheck, AiOrder, AiOrderAttachments, AiOrderEnd,
    AiProviderInfo, check_ai_key as check_key, run_ai_order_with,
};
use application_orchestrator::{ErrorMessage, Orchestrator};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};
use tauri_specta::Event;

/// The orders that are running, by their ID, each with what cancels it. Kept beside the
/// orchestrator, not behind its lock, so cancelling never waits for an operation.
#[derive(Default)]
pub struct AiOrders {
    last_id: AtomicU32,
    running: Mutex<HashMap<u32, AiCancel>>,
}

impl AiOrders {
    fn running(&self) -> MutexGuard<'_, HashMap<u32, AiCancel>> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// An order to the AI ended (#217): the ID `sendAiOrder` gave it and how it ended. A
/// cancelled order ends too, once the provider's answer it was waiting for is in.
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AiOrderEnded {
    pub order_id: u32,
    pub end: AiOrderEnd,
}

impl Event for AiOrderEnded {
    const NAME: &'static str = "ai-order-ended";
}

/// Sends the order `order` to the AI and returns its ID at once; the order runs in the
/// background and reports its end as the event `aiOrderEnded`. The project stays usable
/// meanwhile. In the mode Ask the AI reads the project and changes nothing. `attachments` are
/// the files and links attached to the order (#230): context only, kept nowhere.
#[tauri::command]
#[specta::specta]
pub fn send_ai_order(
    app: AppHandle,
    orders: State<'_, AiOrders>,
    order: AiOrder,
    attachments: AiOrderAttachments,
) -> u32 {
    let order_id = orders.last_id.fetch_add(1, Ordering::SeqCst) + 1;
    let cancel = AiCancel::new();
    orders.running().insert(order_id, cancel.clone());
    thread::spawn(move || {
        let end = run_ai_order_with(
            &app.state::<Mutex<Orchestrator>>(),
            &order,
            &attachments,
            &cancel,
        );
        app.state::<AiOrders>().running().remove(&order_id);
        // Without a window to hear it, the end has nowhere to go.
        let _ = AiOrderEnded { order_id, end }.emit(&app);
    });
    order_id
}

/// Cancels the order `order_id`: it ends without a further change, as `cancelled`. An order
/// that already ended stays as it is.
#[tauri::command]
#[specta::specta]
pub fn cancel_ai_order(orders: State<'_, AiOrders>, order_id: u32) {
    if let Some(cancel) = orders.running().get(&order_id) {
        cancel.cancel();
    }
}

/// The accounts with the AI providers that take an API key: per provider whether a key is
/// set and its last four characters, never the key itself. An error if the keychain of the
/// operating system cannot be read.
#[tauri::command]
#[specta::specta]
pub fn ai_accounts(
    orchestrator: State<'_, Mutex<Orchestrator>>,
) -> Result<Vec<AiAccount>, ErrorMessage> {
    lock(&orchestrator)
        .ai_accounts()
        .map_err(ErrorMessage::from)
}

/// Sets `key` as the API key of the provider `provider` in the keychain of the operating
/// system, in place of the one before, and answers with its account (without the key).
#[tauri::command]
#[specta::specta]
pub fn set_ai_key(
    orchestrator: State<'_, Mutex<Orchestrator>>,
    provider: String,
    key: String,
) -> Result<AiAccount, ErrorMessage> {
    lock(&orchestrator)
        .set_ai_key(&provider, &key)
        .map_err(ErrorMessage::from)
}

/// Removes the API key of the provider `provider` from the keychain and answers with its
/// account.
#[tauri::command]
#[specta::specta]
pub fn remove_ai_key(
    orchestrator: State<'_, Mutex<Orchestrator>>,
    provider: String,
) -> Result<AiAccount, ErrorMessage> {
    lock(&orchestrator)
        .remove_ai_key(&provider)
        .map_err(ErrorMessage::from)
}

/// Sets the address and the model name of the local server `provider` (#219), kept in the
/// user-local folder and never in the project, and answers with its account. An error for
/// a provider with a fixed address or an address that is no `http://` or `https://` one.
#[tauri::command]
#[specta::specta]
pub fn set_ai_server(
    orchestrator: State<'_, Mutex<Orchestrator>>,
    provider: String,
    address: String,
    model: String,
) -> Result<AiAccount, ErrorMessage> {
    lock(&orchestrator)
        .set_ai_server(&provider, &address, &model)
        .map_err(ErrorMessage::from)
}

/// *Prüfen*: sends the provider `provider` a short request with its key and answers whether
/// it worked, with a message. The project stays usable meanwhile.
#[tauri::command]
#[specta::specta]
pub async fn check_ai_key(app: AppHandle, provider: String) -> AiKeyCheck {
    // Async, so the main thread does not wait for the network; the blocking HTTP client
    // runs on a thread of its own, outside the async runtime.
    let checking = tauri::async_runtime::spawn_blocking(move || {
        thread::spawn(move || check_key(&app.state::<Mutex<Orchestrator>>(), &provider)).join()
    });
    match checking.await {
        Ok(Ok(check)) => check,
        _ => AiKeyCheck {
            ok: false,
            message: "Die Prüfung ist fehlgeschlagen.".to_string(),
        },
    }
}

/// The AI providers with the models their adapters ship and their standard model (#220),
/// for the head of the chat and *Konten*.
#[tauri::command]
#[specta::specta]
pub fn ai_providers(orchestrator: State<'_, Mutex<Orchestrator>>) -> Vec<AiProviderInfo> {
    lock(&orchestrator).ai_providers()
}

/// Sets the standard model of the provider `provider` (#220), any model name; without a
/// name (`null`) the standard model of the adapter counts again. It lies in the user-local
/// folder, never in the project. Answers with the provider.
#[tauri::command]
#[specta::specta]
pub fn set_default_model(
    orchestrator: State<'_, Mutex<Orchestrator>>,
    provider: String,
    model: Option<String>,
) -> Result<AiProviderInfo, ErrorMessage> {
    lock(&orchestrator)
        .set_default_model(&provider, model.as_deref())
        .map_err(ErrorMessage::from)
}

/// The saved chat of the open project (#220), empty if there is none. It lies in the
/// user-local folder, never in the project.
#[tauri::command]
#[specta::specta]
pub fn ai_chat(orchestrator: State<'_, Mutex<Orchestrator>>) -> Result<AiChatRecord, ErrorMessage> {
    lock(&orchestrator).ai_chat().map_err(ErrorMessage::from)
}

/// Saves `chat` as the chat of the open project, in place of the one before (#220); an
/// empty one is *Neuer Chat*.
#[tauri::command]
#[specta::specta]
pub fn save_ai_chat(
    orchestrator: State<'_, Mutex<Orchestrator>>,
    chat: AiChatRecord,
) -> Result<(), ErrorMessage> {
    lock(&orchestrator)
        .save_ai_chat(&chat)
        .map_err(ErrorMessage::from)
}

/// The orchestrator for one command, as in `commands.rs`.
fn lock(orchestrator: &Mutex<Orchestrator>) -> MutexGuard<'_, Orchestrator> {
    orchestrator.lock().unwrap_or_else(PoisonError::into_inner)
}
