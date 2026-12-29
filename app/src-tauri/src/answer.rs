//! How a command that needs the orchestrator answers (#501): it returns an [`Answer`], which
//! the invoke handler of Tauri starts. No such command does its work on the main thread, so
//! the window stays usable.
//!
//! **The order.** Tauri calls the invoke handler on the main thread, once per call of the UI,
//! in the order they arrive. An `async` command would not keep it: its whole call, the
//! arguments too, becomes a task of the async runtime, whose threads take up two tasks in any
//! order. A command here is a plain `fn` that returns an [`Answer`]; Tauri runs it at once on
//! the main thread and then hands its result to `blocking_kind().block(result, resolver)`.
//! [`Answer`] has its own [`Answer::blocking_kind`], whose [`AnswerKind::block`] sends the job
//! to the [`BackendThread`]. So the calls stand in the queue in the order Tauri takes them
//! before the main thread looks at the next one. The backend thread also serializes and
//! resolves each answer before the next job, so the answers leave in the same order. What
//! happens before Tauri takes a call and after an answer has left (the IPC of the webview, the
//! parsing in the UI) is outside of this.

use std::marker::PhantomData;
use std::sync::Mutex;

use application_orchestrator::{BackendThread, ErrorMessage, JobAborted, Orchestrator};
use serde::Serialize;
use specta::TypeCollection;
use specta::datatype::FunctionResultVariant;
use specta::function::FunctionResult;
use tauri::Runtime;
use tauri::ipc::{InvokeError, InvokeResolver, InvokeResponseBody};

use crate::profile_log;

/// What the UI gets for a call: the JSON of the value, or the error its promise is rejected
/// with.
pub(crate) type Reply = Result<String, InvokeError>;

/// Sends the reply to the UI.
type Respond = Box<dyn FnOnce(Reply) + Send>;

/// The answer of a command that comes later, `T` as the UI gets it. Nothing happens before
/// Tauri starts it, see the module.
#[must_use = "only an answer returned to Tauri is started"]
pub struct Answer<T> {
    start: Box<dyn FnOnce(Respond)>,
    answer: PhantomData<fn() -> T>,
}

impl<T: 'static> Answer<T> {
    /// The answer of `operation`, a job of the backend thread, with its line in the profile log
    /// as `action`; `reply` is [`reply_of_value`] or [`reply_of_result`].
    pub(crate) fn queued(
        backend: &BackendThread,
        action: &'static str,
        operation: impl FnOnce(&mut Orchestrator) -> T + Send + 'static,
        reply: fn(T) -> Reply,
    ) -> Self {
        let backend = backend.clone();
        Self::started_by(move |respond| {
            backend.run(
                move |orchestrator| profile_log::profiled(orchestrator, action, operation),
                move |answer| {
                    respond(match answer {
                        Ok((answer, profile)) => {
                            profile_log::written(profile, move || reply(answer))
                        }
                        Err(JobAborted) => Err(aborted().into()),
                    });
                },
            );
        })
    }

    /// The answer of `operation`, which runs on a thread of its own beside the queue, as
    /// [`BackendThread::run_beside`] does: for what waits for the network. If it panics or the
    /// app closes, the answer is `stopped`.
    pub(crate) fn beside(
        backend: &BackendThread,
        operation: impl FnOnce(&Mutex<Orchestrator>) -> T + Send + 'static,
        stopped: impl FnOnce() -> T + Send + 'static,
        reply: fn(T) -> Reply,
    ) -> Self {
        let backend = backend.clone();
        Self::started_by(move |respond| {
            backend.run_beside(operation, move |answer| {
                respond(reply(answer.unwrap_or_else(|JobAborted| stopped())));
            });
        })
    }

    /// The answer `start` gives to the function it gets, from any thread.
    fn started_by(start: impl FnOnce(Respond) + 'static) -> Self {
        Self {
            start: Box::new(start),
            answer: PhantomData,
        }
    }

    /// Called by the code `#[tauri::command]` generates, in place of the method of that name
    /// Tauri has for values it can send at once.
    #[doc(hidden)]
    pub fn blocking_kind(&self) -> AnswerKind {
        AnswerKind
    }
}

/// Starts an [`Answer`] for Tauri, see [`Answer::blocking_kind`].
#[doc(hidden)]
pub struct AnswerKind;

impl AnswerKind {
    #[doc(hidden)]
    pub fn block<T, R: Runtime>(self, answer: Answer<T>, resolver: InvokeResolver<R>) {
        (answer.start)(Box::new(move |reply| {
            resolver.respond(reply.map(InvokeResponseBody::Json));
        }));
    }
}

/// In the bindings, a command that returns an [`Answer`] answers what the answer holds.
impl<T: FunctionResult<Marker>, Marker> FunctionResult<AnswerMarker<Marker>> for Answer<T> {
    fn to_datatype(types: &mut TypeCollection) -> FunctionResultVariant {
        T::to_datatype(types)
    }
}

/// Tells the implementation for [`Answer`] from those of specta.
#[doc(hidden)]
pub struct AnswerMarker<Marker>(PhantomData<Marker>);

/// The reply of a command that cannot fail.
pub(crate) fn reply_of_value<T: Serialize>(value: T) -> Reply {
    serde_json::to_string(&value).map_err(InvokeError::from_error)
}

/// The reply of a command that can fail: of the value or of the error alone.
pub(crate) fn reply_of_result<T: Serialize, E: Serialize>(answer: Result<T, E>) -> Reply {
    answer.map_err(InvokeError::from).and_then(reply_of_value)
}

/// What the user reads when a job panicked, or came after the app began to close.
fn aborted() -> ErrorMessage {
    ErrorMessage {
        message: "Die Aktion wurde durch einen internen Fehler abgebrochen.".to_string(),
    }
}
