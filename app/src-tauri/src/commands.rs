//! Commands of `BackendClient`: each one forwards to one operation of the
//! [`Orchestrator`] and returns its result, without logic of its own, so everything worth
//! testing lies at the orchestrator's seam (ADR 0001, Seam B). The documentation of a
//! command ends up in the TypeScript bindings.

use std::sync::{Mutex, MutexGuard, PoisonError};

use application_orchestrator::{Orchestrator, RecentProject};
use tauri::State;

/// The recently used projects, the last opened first.
#[tauri::command]
#[specta::specta]
pub fn recent_projects(orchestrator: State<'_, Mutex<Orchestrator>>) -> Vec<RecentProject> {
    lock(&orchestrator).recent_projects()
}

/// The orchestrator for one command. A command that panicked while holding it leaves its
/// state as it was at the panic; the next command still gets it.
fn lock(orchestrator: &Mutex<Orchestrator>) -> MutexGuard<'_, Orchestrator> {
    orchestrator.lock().unwrap_or_else(PoisonError::into_inner)
}
