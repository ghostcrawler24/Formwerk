//! The progress of a long action (#502) as the event [`BackendProgress`].
//!
//! The orchestrator tells its progress while it is locked, and whoever has that lock never waits
//! for the main thread (#501, `backend_thread.rs` of the orchestrator). So the listener only puts
//! the report into a channel; a thread of its own sends the events, and only that thread would
//! wait if the window did not take one.

use std::sync::mpsc::channel;
use std::thread;

use application_orchestrator::{Orchestrator, ProgressAction};
use serde::{Deserialize, Serialize};
use tauri::AppHandle;
use tauri_specta::Event;

/// How far a long action has come (#502): `done` of `total` components, e.g. „120 / 501
/// Bauteile“. `total` stays the same during an action, `done` never falls and ends at `total`. An
/// action begins and ends with its command, not with its events: the first one comes once the
/// project is loaded, and without components there is none. An action that waits for the network
/// first tells with 0 of 0 that it computes now (#503); its number comes later, or not at all.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct BackendProgress {
    pub action: ProgressAction,
    pub done: u32,
    pub total: u32,
}

impl Event for BackendProgress {
    const NAME: &'static str = "backend-progress";
}

/// Sends the progress of `orchestrator` to the UI from now on.
pub(crate) fn send_events(orchestrator: &mut Orchestrator, app: &AppHandle) {
    let (reports, told) = channel::<application_orchestrator::BackendProgress>();
    let app = app.clone();
    // Ends with the orchestrator, which holds the other end.
    thread::spawn(move || {
        for progress in told {
            let event = BackendProgress {
                action: progress.action,
                done: progress.done,
                total: progress.total,
            };
            // Without a window to hear it, the progress has nowhere to go.
            let _ = event.emit(&app);
        }
    });
    orchestrator.set_progress_listener(move |progress| {
        let _ = reports.send(progress);
    });
}
