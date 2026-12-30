//! The backend thread (#501): the one thread the operations of the orchestrator run on, one
//! after another in the order they were sent, so no caller waits for them and none overtakes
//! another.
//!
//! The queue is first in, first out: [`BackendThread::run`] puts a job at its end before it
//! returns, so whoever sends two jobs one after another gets them done, and answered, in this
//! order. What waits for the network runs beside it ([`BackendThread::run_beside`]), and the
//! Mesh-Store is read without it ([`BackendThread::mesh_store`]).
//!
//! **The rule of the lock.** A job holds the lock of the orchestrator all the time it works, so
//! whoever has the lock knows that no change is written meanwhile. And neither a job, its
//! answer nor a step beside the queue ever waits for the main thread of the app (for something
//! run there, or for a native dialog): the main thread itself waits for them when the app
//! closes ([`BackendThread::finish`]) or is replaced by a new version, and both would wait for
//! good.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};

use crate::{MeshStore, Orchestrator};

/// A job in the queue, with its answer.
type Job = Box<dyn FnOnce(&Arc<Mutex<Orchestrator>>) + Send>;

/// The job did not come to its end: it panicked, or it was sent after
/// [`BackendThread::finish`] and never began.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JobAborted;

/// Holds the orchestrator and runs the jobs on it; a clone sends to the same queue. The
/// orchestrator is not handed out but to work that runs on another thread than the caller's,
/// and to the one who ends the queue.
#[derive(Clone)]
pub struct BackendThread {
    orchestrator: Arc<Mutex<Orchestrator>>,
    /// The Mesh-Store of the orchestrator, read beside the queue.
    mesh_store: MeshStore,
    /// The end of the queue; `None` once it takes no more jobs.
    jobs: Arc<Mutex<Option<Sender<Job>>>>,
    /// The thread, until [`Self::finish`] has waited for it.
    thread: Arc<Mutex<Option<JoinHandle<()>>>>,
}

impl BackendThread {
    /// Starts the thread. It ends with [`Self::finish`] or once every clone is dropped and the
    /// queue is empty.
    pub fn start(orchestrator: Orchestrator) -> Self {
        let backend = Self {
            mesh_store: orchestrator.mesh_store(),
            orchestrator: Arc::new(Mutex::new(orchestrator)),
            jobs: Arc::default(),
            thread: Arc::default(),
        };
        backend.resume();
        backend
    }

    /// Takes jobs again after [`Self::finish`], on a new thread, for an app that goes on after
    /// all, e.g. because its new version could not be installed. Nothing changes while the
    /// queue still takes jobs.
    pub fn resume(&self) {
        let mut jobs = locked(&self.jobs);
        if jobs.is_some() {
            return;
        }
        let (sender, queue) = channel::<Job>();
        let orchestrator = self.orchestrator.clone();
        let thread = thread::Builder::new()
            .name("backend".to_string())
            .spawn(move || {
                for job in queue {
                    // Also the panic of an answer must not end the queue.
                    let _ = caught(|| job(&orchestrator));
                }
            })
            .expect("the backend thread should start");
        *locked(&self.thread) = Some(thread);
        *jobs = Some(sender);
    }

    /// Puts `work` at the end of the queue and returns at once. `answer` gets its result on the
    /// backend thread, once the orchestrator is free again and before the next job; if `work`
    /// panics it gets [`JobAborted`], and the next jobs run as if nothing had happened.
    pub fn run<T>(
        &self,
        work: impl FnOnce(&mut Orchestrator) -> T + Send + 'static,
        answer: impl FnOnce(Result<T, JobAborted>) + Send + 'static,
    ) {
        self.send(answer, move |orchestrator, answer| {
            let result = caught(|| work(&mut locked(orchestrator)));
            answer(result);
        });
    }

    /// Runs `work` on a thread of its own, for what waits for the network or the AI: it locks
    /// the orchestrator only for its own steps, and between them the jobs of the queue go on.
    /// It starts in its turn in the queue, so it finds everything done that was sent before
    /// it; the jobs sent after it do not wait for it. `answer` gets the result on that thread.
    pub fn run_beside<T>(
        &self,
        work: impl FnOnce(&Mutex<Orchestrator>) -> T + Send + 'static,
        answer: impl FnOnce(Result<T, JobAborted>) + Send + 'static,
    ) {
        self.send(answer, move |orchestrator, answer| {
            let orchestrator = orchestrator.clone();
            thread::spawn(move || answer(caught(|| work(&orchestrator))));
        });
    }

    /// The Mesh-Store of the orchestrator (#618), to be read at once: it has a lock of its own,
    /// held only for the step that reads or fills it, and so waits for no job. A state that was
    /// answered has its meshes there.
    pub fn mesh_store(&self) -> &MeshStore {
        &self.mesh_store
    }

    /// Ends the queue: takes no more jobs, waits until each sent before is done and answered,
    /// and gives the orchestrator, for which it waits until a step beside the queue is over.
    /// While the caller keeps it, no other step begins. A second call finds the queue ended and
    /// only waits for the orchestrator, so whoever calls it again must have given that back.
    /// Not for a job itself, which would wait for its own end.
    pub fn finish(&self) -> MutexGuard<'_, Orchestrator> {
        drop(locked(&self.jobs).take());
        if let Some(thread) = locked(&self.thread).take() {
            let _ = thread.join();
        }
        locked(&self.orchestrator)
    }

    /// Puts `job`, which gives `answer` its result, at the end of the queue; if that takes no
    /// more jobs, `answer` gets [`JobAborted`] at once.
    fn send<A, T>(&self, answer: A, job: impl FnOnce(&Arc<Mutex<Orchestrator>>, A) + Send + 'static)
    where
        A: FnOnce(Result<T, JobAborted>) + Send + 'static,
    {
        let jobs = locked(&self.jobs);
        if let Some(jobs) = jobs.as_ref() {
            // The thread takes jobs as long as this sender is there.
            let _ = jobs.send(Box::new(move |orchestrator| job(orchestrator, answer)));
        } else {
            drop(jobs);
            answer(Err(JobAborted));
        }
    }
}

/// The result of `work`, or [`JobAborted`] if it panics; the message is on stderr by then.
fn caught<T>(work: impl FnOnce() -> T) -> Result<T, JobAborted> {
    // What a panic leaves behind is the orchestrator, which `locked` takes over on purpose.
    catch_unwind(AssertUnwindSafe(work)).map_err(|_| JobAborted)
}

/// Locks `value`, also after a panic while it was locked: the orchestrator reads the project
/// from its folder again where it must, and one failed job must not end the session.
fn locked<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}
