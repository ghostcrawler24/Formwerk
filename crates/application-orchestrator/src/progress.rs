//! The progress of a long action (#502): how many components of the project are done, told to
//! one listener ([`Orchestrator::set_progress_listener`]). The app hands it to the UI as the
//! event `backendProgress`.
//!
//! What is counted are the components going to the geometry engine, where opening spends most of
//! its time (`Stage::Occt` of the profile, `profile.rs`); one from the mesh cache counts at once.
//! Loading, validating and deriving come before the first report, putting the scenes together
//! after the last one. Bodies that come after the answer (#667, `pending_scenes.rs`) are not
//! counted: nobody waits for them.
//!
//! An action reports once from 0 to its total (#503), also when it loads the project more than
//! once, as the finish of „In main mergen“ does after a refused Push: only its first load
//! counts, which brings the new components; the later ones find nearly all of them in the mesh
//! cache. An action that waits for the network first (a Pull, „Branch aktualisieren“, the start
//! of „In main mergen“) reports 0 of 0 once it has the lock again and computes: from then on
//! the UI locks the project, not during the Fetch (ADR 0008).

use serde::{Deserialize, Serialize};

use crate::Orchestrator;

/// An action that reports its progress, as the UI knows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum ProgressAction {
    /// A project is opened, also one that was just cloned.
    OpenProject,
    /// Another Model Branch becomes the current one.
    SwitchBranch,
    /// A new Model Branch is made and becomes the current one, also at a commit of the history.
    CreateBranch,
    /// The current branch from before the ID system is migrated (#465).
    MigrateBranch,
    /// The commits of the Upstream come into the current branch, or their merge starts.
    Pull,
    /// „Branch aktualisieren“: the merge of `main` into the current branch starts.
    UpdateBranch,
    /// A merge starts, also „In main mergen“ with its Fetch.
    StartMerge,
    /// „Merge abschließen“, also with the Push of „In main mergen“.
    FinishMerge,
    /// Components of another branch come into the current one.
    TakeOver,
}

/// How far the action that runs has come: `done` of `total` components. `total` stays the same
/// during an action, `done` never falls and ends at `total`; a project without components
/// reports nothing. Before them, 0 of 0 says that an action that waited for the network computes
/// now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackendProgress {
    pub action: ProgressAction,
    /// The components done.
    pub done: u32,
    /// All components the action has to do.
    pub total: u32,
}

/// Told every report. It runs while the orchestrator is locked, so it must neither take long
/// nor wait for another thread (see `backend_thread.rs`).
pub(crate) type ProgressListener = Box<dyn Fn(BackendProgress) + Send>;

/// Where an action reports its progress to, if it does.
#[derive(Clone, Copy)]
pub(crate) struct Progress<'a> {
    to: Option<(&'a ProgressListener, ProgressAction)>,
}

impl<'a> Progress<'a> {
    /// Reports nothing, for work that is no action with progress.
    pub(crate) fn none() -> Self {
        Self { to: None }
    }

    /// Reports as `action` to `listener`; without either, nothing.
    pub(crate) fn of(
        listener: Option<&'a ProgressListener>,
        action: Option<ProgressAction>,
    ) -> Self {
        Self {
            to: listener.zip(action),
        }
    }

    /// Tells that `done` of `total` components are done; called for 0 and then for each. The
    /// listener hears only what changes the whole percentage, so at most 101 reports, however
    /// large the project is.
    pub(crate) fn report(&self, done: usize, total: usize) {
        let Some((listener, action)) = self.to else {
            return;
        };
        if total == 0 {
            return;
        }
        let percent = |done: usize| done * 100 / total;
        if done > 0 && percent(done) == percent(done - 1) {
            return;
        }
        listener(BackendProgress {
            action,
            done: done as u32,
            total: total as u32,
        });
    }
}

impl Orchestrator {
    /// Tells `listener` the progress of every long action from now on, instead of the listener
    /// before. It is called on the thread of the action, while the orchestrator is locked: it
    /// must hand the report on without waiting.
    pub fn set_progress_listener(&mut self, listener: impl Fn(BackendProgress) + Send + 'static) {
        self.progress_listener = Some(Box::new(listener));
    }

    /// Tells that `action`, which waited for the network, has the lock again and computes now:
    /// 0 of 0 components.
    pub(crate) fn report_computing(&self, action: ProgressAction) {
        if let Some(listener) = &self.progress_listener {
            listener(BackendProgress {
                action,
                done: 0,
                total: 0,
            });
        }
    }
}
