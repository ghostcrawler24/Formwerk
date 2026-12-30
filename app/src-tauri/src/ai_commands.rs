//! Commands of the AI chat (M10) with logic of their own, written by hand: an order runs on
//! a thread of its own beside the queue with [`run_ai_order_with`], which locks the
//! orchestrator only for its own steps, so the other commands go on meanwhile; its end comes to the UI as the event
//! [`AiOrderEnded`]. *Prüfen* (#218) asks the provider like an order, outside the
//! orchestrator's lock. Like [`crate::commands`], they hold no logic worth testing: that
//! lies at the orchestrator's seam (ADR 0001, Seam B). The other commands of the AI only
//! forward to the orchestrator and come from the macro in [`crate::commands`].

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use application_orchestrator::ai::{
    AiCancel, AiChatLine, AiKeyCheck, AiOrder, AiOrderAttachments, AiOrderEnd, AiOrderStatus,
    check_ai_key as check_key, run_ai_order_with,
};
use application_orchestrator::{BackendThread, JobAborted};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};
use tauri_specta::Event;

use crate::OffTheLock;
use crate::answer::{Answer, reply_of_value};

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

/// Sends the order `order` to the AI (#217) and returns its ID at once; the order runs in the
/// background and reports its end as the event `aiOrderEnded`, whatever happens (no open
/// project, no provider, a failing provider are ends with a ✗ line). The project stays usable
/// meanwhile; an order belongs to the project it began on, and closing it or opening another
/// ends the order as cancelled, without a change. In the mode Ask the AI only reads (the tools
/// `overview` and `read_component`) and nothing is written. `attachments` are the files and
/// links attached with 📎 (#230): context only, kept nowhere; left out or `null`, none.
#[tauri::command]
#[specta::specta]
pub fn send_ai_order(
    app: AppHandle,
    orders: State<'_, AiOrders>,
    order: AiOrder,
    attachments: Option<AiOrderAttachments>,
) -> u32 {
    let order_id = orders.last_id.fetch_add(1, Ordering::SeqCst) + 1;
    let cancel = AiCancel::new();
    orders.running().insert(order_id, cancel.clone());
    let backend = app.state::<BackendThread>().inner().clone();
    // Installing an update waits for the order, which also records its cost at its end.
    let registered = app.state::<OffTheLock>().register();
    // In its turn after the commands sent before it, so it sees the project as they leave it.
    backend.run_beside(
        move |orchestrator| {
            let _running = registered.begin();
            let attachments = attachments.unwrap_or_default();
            run_ai_order_with(orchestrator, &order, &attachments, &cancel)
        },
        move |end| {
            let end = end.unwrap_or_else(|JobAborted| aborted());
            app.state::<AiOrders>().running().remove(&order_id);
            // Without a window to hear it, the end has nowhere to go.
            let _ = AiOrderEnded { order_id, end }.emit(&app);
        },
    );
    order_id
}

/// The end of an order that panicked, so the chat does not wait for it forever.
fn aborted() -> AiOrderEnd {
    AiOrderEnd {
        status: AiOrderStatus::Failed,
        lines: vec![AiChatLine::System {
            ok: false,
            text: "Der Auftrag wurde durch einen internen Fehler abgebrochen.".to_string(),
        }],
        changed: false,
        select: Vec::new(),
        usage: None,
    }
}

/// Cancels the order `order_id`: it ends without a further change, as `cancelled`, once the
/// answer of the provider it waits for is in. An order that already ended stays as it is.
#[tauri::command]
#[specta::specta]
pub fn cancel_ai_order(orders: State<'_, AiOrders>, order_id: u32) {
    if let Some(cancel) = orders.running().get(&order_id) {
        cancel.cancel();
    }
}

/// *Prüfen*: sends the provider `provider` a short request with its key and answers whether it
/// worked (`ok`), with a message for the user, e.g. the kind of failure. The project stays
/// usable meanwhile.
#[tauri::command]
#[specta::specta]
pub fn check_ai_key(app: AppHandle, provider: String) -> Answer<AiKeyCheck> {
    Answer::beside(
        &app.state::<BackendThread>(),
        move |orchestrator| check_key(orchestrator, &provider),
        || AiKeyCheck {
            ok: false,
            message: "Die Prüfung ist fehlgeschlagen.".to_string(),
        },
        reply_of_value,
    )
}
