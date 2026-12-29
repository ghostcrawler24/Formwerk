//! What may write outside the orchestrator's lock: the commands that run
//! [off the lock](crate::remote_commands) (Fetch, Push, Pull, cloning, „In main mergen“,
//! GitHub) and the orders to the AI, which lock only for their single steps. Installing an
//! update ends the process (#530), so it waits for them here, and none begins while it runs.
//!
//! Who holds both takes this first and the orchestrator's lock second, never the other way
//! round: otherwise the installing and an operation could wait for each other.

use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// How long the installing waits for what runs. A server that stops answering can keep a Git
/// operation open for good: WinHTTP, which libgit2 uses under Windows, waits without limit.
const LIMIT: Duration = Duration::from_secs(60);

/// The operations outside the orchestrator's lock, managed by the app.
pub struct OffTheLock {
    state: Mutex<State>,
    changed: Condvar,
    limit: Duration,
}

#[derive(Default)]
struct State {
    running: usize,
    closed: bool,
}

impl Default for OffTheLock {
    fn default() -> Self {
        Self::with_limit(LIMIT)
    }
}

impl OffTheLock {
    /// With `limit` as the time [`close`](Self::close) waits.
    pub fn with_limit(limit: Duration) -> Self {
        Self {
            state: Mutex::default(),
            changed: Condvar::new(),
            limit,
        }
    }

    /// Marks an operation as running until the answer is dropped; waits while an update is
    /// installed. It blocks, so never call it on the main thread or in the async runtime.
    pub fn enter(&self) -> Running<'_> {
        let mut state = self
            .changed
            .wait_while(self.state(), |state| state.closed)
            .unwrap_or_else(PoisonError::into_inner);
        state.running += 1;
        Running(self)
    }

    /// Waits until nothing runs and lets nothing begin until the answer is dropped. `None`,
    /// with everything as before, if something still runs after the limit. It blocks like
    /// [`enter`](Self::enter).
    pub fn close(&self) -> Option<Closed<'_>> {
        let mut state = self
            .changed
            .wait_while(self.state(), |state| state.closed)
            .unwrap_or_else(PoisonError::into_inner);
        // Already now, so that operations after this one cannot put the installing off.
        state.closed = true;
        let (state, waited) = self
            .changed
            .wait_timeout_while(state, self.limit, |state| state.running > 0)
            .unwrap_or_else(PoisonError::into_inner);
        drop(state);
        let closed = Closed(self);
        (!waited.timed_out()).then_some(closed)
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// An operation that runs, see [`OffTheLock::enter`].
pub struct Running<'a>(&'a OffTheLock);

impl Drop for Running<'_> {
    fn drop(&mut self) {
        self.0.state().running -= 1;
        self.0.changed.notify_all();
    }
}

/// Nothing runs and nothing begins, see [`OffTheLock::close`].
pub struct Closed<'a>(&'a OffTheLock);

impl Drop for Closed<'_> {
    fn drop(&mut self) {
        self.0.state().closed = false;
        self.0.changed.notify_all();
    }
}
