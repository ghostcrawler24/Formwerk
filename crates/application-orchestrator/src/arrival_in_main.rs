//! The arrival of Branch IDs in a `main` without a commit when a project is opened (#544, ADR
//! 0019). A folder without a repository, e.g. a copy of the folder of a branch or a ZIP from
//! GitHub, gets one on `main` on opening, so its objects arrive in `main` there: exactly those
//! with a Branch ID get a Main ID, as in a merge ([`project_kernel::arrive_in_main`]). So do
//! those of a repository an earlier version set up that way and whose `main` still has no
//! commit; otherwise a Branch ID there would block every Model Commit, the first one too.
//!
//! The commit „Branch-IDs in main übernommen“ names each of them. Unlike the commits of the
//! migration (`id_migration.rs`), which change only their own files on top of the last commit,
//! it is the first one and holds the whole project folder, like a first Model Commit: with the
//! renamed records alone it would be no project that can be loaded, compared or branched from.
//!
//! It is all or nothing. With another Validation Error no state may be committed, so nothing is
//! written; if writing or the commit fails, e.g. without an author in the Git configuration,
//! the records get their text from before back. The project opens as it is then, with a warning
//! that says why, and the next opening tries again.

use project_kernel::{ValidationSeverity, arrive_in_main, is_branch_id, renamed_id_line};

use crate::calendar::rfc3339_utc;
use crate::model_commit::commit_message;
use crate::take_over::short_id;
use crate::{CheckedSnapshot, MovedId, Orchestrator};

/// Title of the commit of the arrival.
const ARRIVED: &str = "Branch-IDs in main übernommen";

/// What became of the Branch IDs in a `main` without a commit when the project was opened.
#[derive(Debug, Clone, Default)]
pub(crate) struct Arrival {
    /// The Branch IDs with the Main IDs they got; the state names them for the notice.
    pub(crate) main_ids: Vec<MovedId>,
    /// Why they could not get one yet; the state shows it as a Warning.
    pub(crate) failure: Option<String>,
}

impl Arrival {
    fn waits(reason: &str) -> Self {
        Self {
            main_ids: Vec::new(),
            failure: Some(format!(
                "Die Branch-IDs haben noch keine Main-IDs: {reason} Beim nächsten Öffnen des Projekts versucht Formwerk es wieder."
            )),
        }
    }
}

impl Orchestrator {
    /// Gives the objects of the project `checked`, which is being opened, their Main IDs if it
    /// is on a `main` without a commit and has Branch IDs (see the module); the project as it
    /// is on disk then. Any other project stays as it is, without being validated again.
    pub(crate) fn arrive_in_main(&self, checked: CheckedSnapshot) -> (CheckedSnapshot, Arrival) {
        let snapshot = &checked.snapshot;
        let has_branch_ids = || {
            let mut entities = snapshot.index().entities();
            entities.any(|entry| is_branch_id(entry.id()))
        };
        let folder = snapshot.root();
        if !snapshot.is_explicitly_main()
            || !has_branch_ids()
            || !matches!(self.version_control.head_commit(folder), Ok(None))
        {
            return (checked, Arrival::default());
        }
        let time = rfc3339_utc(self.merge_now());
        let Some(arrival) = arrive_in_main(snapshot, &time, &short_id(&time)) else {
            return (checked, Arrival::default());
        };
        let report = self.validated(arrival.after());
        let errors = report.diagnostics_of(ValidationSeverity::Error).count();
        if errors > 0 {
            let reason = format!(
                "Das Projekt hat noch andere Fehler ({errors}), die zuerst zu beheben sind."
            );
            return (checked, Arrival::waits(&reason));
        }
        if let Err(error) = arrival.write() {
            // The kernel took back what it had written.
            return (checked, Arrival::waits(&format!("{error}.")));
        }
        let renamed: String = arrival
            .main_ids()
            .iter()
            .map(|id| renamed_id_line(id.earlier_id(), id.main_id()))
            .collect();
        let message = commit_message(ARRIVED, renamed.trim_end(), &report);
        if let Err(error) = self.version_control.commit(folder, &message) {
            let waits = Arrival::waits(&error.to_string());
            return match arrival.take_back() {
                Ok(()) => (checked, waits),
                // Nobody knows for sure what is on disk then.
                Err(_) => match self.load_snapshot(folder) {
                    Ok(on_disk) => (self.checked(on_disk), waits),
                    Err(_) => (checked, waits),
                },
            };
        }
        let main_ids = arrival
            .main_ids()
            .iter()
            .map(|id| MovedId {
                from: id.earlier_id().to_string(),
                to: id.main_id().to_string(),
            })
            .collect();
        let snapshot = arrival.after().clone();
        (
            CheckedSnapshot { snapshot, report },
            Arrival {
                main_ids,
                failure: None,
            },
        )
    }
}
