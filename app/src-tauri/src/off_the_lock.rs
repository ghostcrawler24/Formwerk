//! What may write outside the orchestrator's lock: the commands that run
//! [off the lock](crate::remote_commands) (Fetch, Push, Pull, cloning, „In main mergen“,
//! GitHub) and the orders to the AI, which lock only for their single steps. Installing an
//! update ends the process (#530), so it waits for them here, and none begins while it runs.
//!
//! Who holds both takes this first and the orchestrator's lock second, never the other way
//! round: otherwise the installing and an operation could wait for each other. For the same
//! reason a job of the backend thread never waits here, only the threads beside its queue.
//!
//! Such an operation registers when its command is called, not when its thread runs: otherwise
//! the installing could close between its turn in the queue and its first step.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// How long the installing waits for what runs. A server that stops answering can keep a Git
/// operation open for good: WinHTTP, which libgit2 uses under Windows, waits without limit.
const LIMIT: Duration = Duration::from_secs(60);

/// The operations outside the orchestrator's lock, managed by the app.
pub struct OffTheLock(Arc<Gate>);

struct Gate {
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
        Self(Arc::new(Gate {
            state: Mutex::default(),
            changed: Condvar::new(),
            limit,
        }))
    }

    /// Registers an operation that begins later on another thread; never waits. From now on
    /// the installing waits for it, unless one runs already: then the operation waits for
    /// that ([`Registered::begin`]).
    pub fn register(&self) -> Registered {
        let mut state = self.0.state();
        let running = (!state.closed).then(|| {
            state.running += 1;
            Running(self.0.clone())
        });
        drop(state);
        Registered {
            gate: self.0.clone(),
            running,
        }
    }

    /// Marks an operation as running until the answer is dropped; waits while an update is
    /// installed. It blocks, so never call it on the main thread or in the async runtime.
    pub fn enter(&self) -> Running {
        Gate::enter(&self.0)
    }

    /// Waits until nothing runs and lets nothing begin until the answer is dropped. `None`,
    /// with everything as before, if something still runs after the limit. It blocks like
    /// [`enter`](Self::enter).
    pub fn close(&self) -> Option<Closed<'_>> {
        let gate = &*self.0;
        let mut state = gate
            .changed
            .wait_while(gate.state(), |state| state.closed)
            .unwrap_or_else(PoisonError::into_inner);
        // Already now, so that operations after this one cannot put the installing off.
        state.closed = true;
        let (state, waited) = gate
            .changed
            .wait_timeout_while(state, gate.limit, |state| state.running > 0)
            .unwrap_or_else(PoisonError::into_inner);
        drop(state);
        let closed = Closed(gate);
        (!waited.timed_out()).then_some(closed)
    }
}

impl Gate {
    fn enter(gate: &Arc<Self>) -> Running {
        let mut state = gate
            .changed
            .wait_while(gate.state(), |state| state.closed)
            .unwrap_or_else(PoisonError::into_inner);
        state.running += 1;
        Running(gate.clone())
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// An operation that has not begun yet, see [`OffTheLock::register`]. Dropping it takes the
/// operation back.
pub struct Registered {
    gate: Arc<Gate>,
    /// `None` if an update was being installed when it registered.
    running: Option<Running>,
}

impl Registered {
    /// The operation begins. It blocks like [`OffTheLock::enter`], but only if an update was
    /// being installed when it registered.
    pub fn begin(self) -> Running {
        let Self { gate, running } = self;
        running.unwrap_or_else(|| Gate::enter(&gate))
    }
}

/// An operation that runs, see [`OffTheLock::enter`].
pub struct Running(Arc<Gate>);

impl Drop for Running {
    fn drop(&mut self) {
        self.0.state().running -= 1;
        self.0.changed.notify_all();
    }
}

/// Nothing runs and nothing begins, see [`OffTheLock::close`].
pub struct Closed<'a>(&'a Gate);

impl Drop for Closed<'_> {
    fn drop(&mut self) {
        self.0.state().closed = false;
        self.0.changed.notify_all();
    }
}
