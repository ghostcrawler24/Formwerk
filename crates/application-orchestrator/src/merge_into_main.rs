//! „In main mergen“ with a Remote (#464, ADR 0019): fetch, merge and push in one step, so
//! that a Main ID the user sees is final. The start fetches `main` and brings it up to
//! `origin/main` first (a fast-forward, or the Pull with moving up, #463, when `main` has
//! commits of its own that are not pushed), then the merge of the branch runs as one started
//! from the branches. Its finish makes the merge commit with the switch to Main IDs and pushes
//! `main` at once. Refuses the Remote the Push because someone pushed `main` meanwhile,
//! the merge commit goes again (`main` back on the commit before it), `main` is fetched and
//! brought up again, and a new merge starts with the old answers for the same entries; without
//! new open entries it finishes by itself and pushes, otherwise the tab *Merge* shows the open
//! ones. At most three Pushes are refused in a row; then, and when the Fetch or the Push fails
//! for another reason (no network, an expired account), `main` stays as before the merge and
//! the message says why. Without a Remote, or into another branch than `main`, it is the merge
//! of `merge.rs` and final at once.
//!
//! The Fetches and the Pushes run outside the lock like a Pull (ADR 0008), so the user goes on
//! meanwhile; the merge commit, putting `main` back and the new merge run under it. Putting
//! `main` back would take a change made during the Push with it: if the project changed
//! meanwhile (another branch, a commit, a merge, Working Changes), the finish stops instead,
//! with the merge commit in `main` and not pushed, and says so; after the Fetch it stops if
//! the project left the state before the merge.

use std::path::Path;
use std::sync::{Arc, Mutex};

use serde::Serialize;
use version_control::VersionControlError;

use crate::ai::Lapse;
use crate::branches::{MAIN, local_branch};
use crate::github::{forgetting_an_expired_account, lock};
use crate::merge::{MERGE_BLOCKED, MERGE_RUNS, merge_error};
use crate::model_commit::version_control_error;
use crate::remote::{MovedId, current_branch, start_of};
use crate::{
    MergeAnswer, MergeEntryStatus, MergeFix, MergeState, Orchestrator, OrchestratorError,
    ProgressAction, ProjectState,
};

/// How many Pushes of the finish may be refused in a row before it gives up.
const MAX_REFUSED_PUSHES: u32 = 3;

/// The messages of „In main mergen“, word for word as the UI shows them.
const NOT_FINISHED: &str = "Der Merge wurde nicht abgeschlossen, main steht wie vor dem Merge:";
const REFUSED_THRICE: &str = "Der Merge wurde nicht abgeschlossen: GitHub hat den Push dreimal abgelehnt, weil inzwischen jemand anderes main gepusht hat. main steht wie vor dem Merge.";
const START_INTERRUPTED: &str =
    "Der Merge wurde nicht gestartet: Projekt oder Branch haben sich währenddessen geändert.";
const PUSH_INTERRUPTED: &str = "Der Merge-Commit steht in main, ist aber nicht gepusht, weil sich das Projekt während des Push geändert hat:";
const FINISH_INTERRUPTED: &str = "Der Merge wurde nicht abgeschlossen: Projekt oder Branch haben sich währenddessen geändert. main steht wie vor dem Merge.";
const ABORTED: &str = "Der Merge wurde abgebrochen. main steht wie vor dem Merge.";

/// Where „In main mergen“ stands (#464).
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum MergeIntoMain {
    /// The merge of the branch into `main` runs and waits for answers in the tab *Merge*;
    /// with a Remote its finish pushes (`merge.pushes`). `rejected` counts the Pushes refused
    /// so far because someone pushed `main` meanwhile: after one, the merge runs again on the
    /// new state with the old answers, and these are its open entries.
    Merging { merge: MergeState, rejected: u32 },
    /// `main` had commits of its own that are not pushed, and `origin/main` was ahead: its
    /// Pull runs first (#463), with the own new objects that moved up in `moved`; after it,
    /// „In main mergen“ starts again and keeps the answers given so far.
    Pulling {
        merge: MergeState,
        moved: Vec<MovedId>,
    },
    /// The merge commit is in `main` (and pushed, with a Remote); the project was loaded again
    /// and shows the Main IDs.
    Finished { project: Box<ProjectState> },
}

/// What „In main mergen“ keeps between its tries: the branch merged, the answers of the last
/// merge and how many Pushes were refused in a row.
#[derive(Debug, Clone, Default)]
pub(crate) struct IntoMain {
    source: String,
    answers: Answers,
    rejected: u32,
}

/// The answers of a merge, to give a new merge of the same branch: per entry and per
/// contradicting parameter (`<key>|<path>`) of each step, and the repairs of the result.
#[derive(Debug, Clone, Default)]
struct Answers {
    step1: Vec<(String, MergeAnswer)>,
    step2: Vec<(String, MergeAnswer)>,
    fixes: Vec<(String, MergeFix)>,
}

impl Answers {
    /// The answers given in `merge`.
    fn of(merge: &MergeState) -> Self {
        let decided = |entries: &[crate::MergeEntry]| -> Vec<(String, MergeAnswer)> {
            entries
                .iter()
                .flat_map(|entry| {
                    let whole = match &entry.status {
                        MergeEntryStatus::Decided { answer } if entry.conflicts.is_empty() => {
                            Some((entry.key.clone(), *answer))
                        }
                        _ => None,
                    };
                    whole
                        .into_iter()
                        .chain(entry.conflicts.iter().filter_map(|conflict| {
                            conflict
                                .answer
                                .map(|answer| (format!("{}|{}", entry.key, conflict.path), answer))
                        }))
                })
                .collect()
        };
        Self {
            step1: decided(&merge.step1),
            step2: decided(&merge.step2),
            fixes: merge.result.as_ref().map_or_else(Vec::new, |result| {
                result
                    .fixes
                    .iter()
                    .map(|fix| (fix.entity_id.clone(), fix.fix))
                    .collect()
            }),
        }
    }

    fn is_empty(&self) -> bool {
        self.step1.is_empty() && self.step2.is_empty() && self.fixes.is_empty()
    }
}

impl Orchestrator {
    /// Calls `hook` between the merge commit of „In main mergen“ and each of its Pushes from
    /// now on: in tests (Seam B, the end-to-end test) another computer pushes `main` there, as
    /// if it had pushed while this one merged.
    pub fn set_before_merge_push(&mut self, hook: Arc<dyn Fn() + Send + Sync>) {
        self.before_merge_push = Some(hook);
    }

    /// Whether the finish of the merge that runs pushes `main`: one „In main mergen“ started
    /// with a Remote.
    pub(crate) fn merge_pushes(&self) -> bool {
        match (&self.merge, &self.into_main) {
            (Some(session), Some(into_main)) => {
                session.info().target == MAIN && session.info().source == into_main.source
            }
            _ => false,
        }
    }

    /// Forgets what „In main mergen“ kept between its tries.
    pub(crate) fn forget_into_main(&mut self) {
        self.into_main = None;
    }

    /// Under the lock after the Fetch: brings `main` in `folder` up to `origin/main` and starts
    /// the merge of `source` into it with the answers kept from an earlier try. A fast-forward
    /// is the progress of `action`, if it is one. A `source` from before the ID system is
    /// migrated before the fast-forward (#682), so that `main` stays where it is if that fails.
    fn start_into_main(
        &mut self,
        folder: &Path,
        source: &str,
        action: Option<ProgressAction>,
    ) -> Result<MergeIntoMain, OrchestratorError> {
        let vc = Arc::clone(&self.version_control);
        let head = vc.head_commit(folder).map_err(version_control_error)?;
        if let Some(upstream) = vc.upstream(folder, MAIN).map_err(version_control_error)?
            && upstream.behind > 0
        {
            let upstream_commit = vc
                .upstream_commit(folder, MAIN)
                .map_err(version_control_error)?
                .ok_or_else(|| merge_error(START_INTERRUPTED))?;
            if upstream.ahead > 0 {
                let merge = self.start_merge(
                    folder,
                    &upstream.name,
                    Some(upstream_commit),
                    MAIN.to_string(),
                    head,
                )?;
                return Ok(MergeIntoMain::Pulling {
                    merge,
                    moved: self.moved_ids(),
                });
            }
            self.migrate_branch_to_merge(
                folder,
                source,
                Some(&upstream_commit),
                Some(&upstream_commit),
            )?;
            vc.fast_forward(folder, &upstream_commit)
                .map_err(version_control_error)?;
            self.leave_ai_state(Lapse::BranchSwitched);
            self.reload_after_checkout(Some(MAIN), action)?;
        } else {
            self.migrate_branch_to_merge(folder, source, head.as_deref(), head.as_deref())?;
        }
        let source_commit = local_branch(vc.as_ref(), folder, source)?
            .ok_or_else(|| {
                version_control_error(VersionControlError::BranchMissing {
                    name: source.to_string(),
                })
            })?
            .commit_id;
        let head = vc.head_commit(folder).map_err(version_control_error)?;
        self.start_merge(folder, source, source_commit, MAIN.to_string(), head)?;
        let into_main = self.into_main.get_or_insert_with(IntoMain::default);
        if into_main.source != source {
            *into_main = IntoMain {
                source: source.to_string(),
                ..IntoMain::default()
            };
        }
        let (answers, rejected) = (into_main.answers.clone(), into_main.rejected);
        let merge = self.give_answers(&answers)?;
        Ok(MergeIntoMain::Merging { merge, rejected })
    }

    /// Gives the merge that runs the `answers` of an earlier one, each where its entry or
    /// contradiction is the same: those that no longer fit drop. The new entries of step 1, the
    /// changes someone pushed to `main` meanwhile, are kept; step 2 goes on in rounds, since
    /// the entry of a subblock comes up only once its host is decided. Without earlier answers
    /// the merge stays as started.
    fn give_answers(&mut self, answers: &Answers) -> Result<MergeState, OrchestratorError> {
        if answers.is_empty() {
            return self.merge_view();
        }
        for (key, answer) in &answers.step1 {
            let _ = self.merge_answer(key, *answer);
        }
        self.merge_keep_all()?;
        let mut waiting: Vec<&(String, MergeAnswer)> = answers.step2.iter().collect();
        loop {
            let before = waiting.len();
            waiting.retain(|(key, answer)| self.merge_answer(key, *answer).is_err());
            if waiting.len() == before {
                break;
            }
        }
        for (entity_id, fix) in &answers.fixes {
            let _ = self.merge_fix(entity_id, *fix);
        }
        self.merge_view()
    }

    /// The own new objects of `main` that moved up when the merge that runs started (#463).
    pub(crate) fn moved_ids(&self) -> Vec<MovedId> {
        self.merge
            .as_ref()
            .map(|session| {
                session
                    .moved()
                    .iter()
                    .map(|moved| MovedId {
                        from: moved.from().to_string(),
                        to: moved.to().to_string(),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }
}

/// „In main mergen“ (#464): starts the merge of the branch `source` into the current branch.
/// On `main` with a Remote, `main` is fetched first, outside the lock, and brought up to
/// `origin/main`: a fast-forward, after which the project loads again as after a switch of
/// branch, or, with commits of its own that are not pushed, the Pull with moving up, which
/// runs first ([`MergeIntoMain::Pulling`]). Then the merge starts as
/// [`Orchestrator::merge_start`] does, its finish pushing ([`merge_into_main_finish`]). Without
/// a Remote or on another branch it is [`Orchestrator::merge_start`]. Refused like it: while
/// a merge runs, with Working Changes, and if the project or its branch changed during the
/// Fetch; a Fetch that fails changes nothing, and its message says why.
pub fn merge_into_main_start(
    orchestrator: &Mutex<Orchestrator>,
    source: &str,
) -> Result<MergeIntoMain, OrchestratorError> {
    let (start, head) = {
        let mut orchestrator = lock(orchestrator);
        if orchestrator.merge.is_some() {
            return Err(merge_error(MERGE_RUNS));
        }
        let start = start_of(&orchestrator)?;
        let vc = &start.version_control;
        let branch = vc
            .current_branch(&start.folder)
            .map_err(version_control_error)?;
        let remote = vc
            .remote_address(&start.folder)
            .map_err(version_control_error)?;
        if branch.as_deref() != Some(MAIN) || remote.is_none() {
            orchestrator.forget_into_main();
            let merge = orchestrator.merge_start(source)?;
            return Ok(MergeIntoMain::Merging { merge, rejected: 0 });
        }
        if orchestrator.has_blocking_working_changes(&start.folder)? {
            return Err(merge_error(MERGE_BLOCKED));
        }
        let head = vc
            .head_commit(&start.folder)
            .map_err(version_control_error)?;
        (start, head)
    };
    let access = start.origin_access()?;
    forgetting_an_expired_account(orchestrator, || {
        start
            .version_control
            .fetch(&start.folder, access.as_ref())
            .map_err(version_control_error)
    })?;
    let mut orchestrator = lock(orchestrator);
    let vc = Arc::clone(&start.version_control);
    if orchestrator.current_project()?.snapshot.root() != start.folder
        || current_branch(vc.as_ref(), &start.folder)? != MAIN
        || vc
            .head_commit(&start.folder)
            .map_err(version_control_error)?
            != head
        || orchestrator.merge.is_some()
    {
        return Err(merge_error(START_INTERRUPTED));
    }
    if orchestrator.has_blocking_working_changes(&start.folder)? {
        return Err(merge_error(MERGE_BLOCKED));
    }
    orchestrator.report_computing(ProgressAction::StartMerge);
    orchestrator.start_into_main(&start.folder, source, Some(ProgressAction::StartMerge))
}

/// „Merge abschließen“ of „In main mergen“ (#464): makes the merge commit with the switch to
/// Main IDs as [`Orchestrator::merge_finish`] does and pushes `main` at once; only after the
/// Push the project shows the Main IDs ([`MergeIntoMain::Finished`]). A Push refused because
/// someone pushed `main` meanwhile puts `main` back on the commit before the merge, fetches,
/// brings `main` up again and starts the merge anew with the old answers: without new open
/// entries it finishes by itself and pushes, otherwise it waits in the tab *Merge*
/// ([`MergeIntoMain::Merging`] with `rejected`). After three refused Pushes in a row, and when
/// the Push or the Fetch fails for another reason, `main` stays as before the merge, the
/// merge is gone and the message says why. Push and Fetch run outside the lock (ADR 0008); a
/// change of the project during them stops the finish instead of putting `main` back (see the
/// module), and after „Abbrechen“ during them the merge does not start again. A merge whose
/// finish does not push (no Remote, another branch than `main`) finishes as
/// [`Orchestrator::merge_finish`] does.
pub fn merge_into_main_finish(
    orchestrator: &Mutex<Orchestrator>,
) -> Result<MergeIntoMain, OrchestratorError> {
    let (start, access) = {
        let mut guard = lock(orchestrator);
        let orchestrator = &mut *guard;
        if !orchestrator.merge_pushes() {
            let project = Box::new(orchestrator.merge_finish()?);
            orchestrator.forget_into_main();
            return Ok(MergeIntoMain::Finished { project });
        }
        let start = start_of(orchestrator)?;
        let access = start.origin_access()?;
        (start, access)
    };
    let (folder, vc) = (start.folder.clone(), Arc::clone(&start.version_control));
    // Only the first merge commit reports its components (`progress.rs`).
    let mut progress = Some(ProgressAction::FinishMerge);
    loop {
        // Under the lock: the merge commit.
        let (merge, before, merged, hook) = {
            let mut guard = lock(orchestrator);
            let orchestrator = &mut *guard;
            let merge = orchestrator.merge_view()?;
            let before = vc
                .head_commit(&folder)
                .map_err(version_control_error)?
                .ok_or_else(|| merge_error(START_INTERRUPTED))?;
            orchestrator.finish_merge(progress.take())?;
            let merged = vc.head_commit(&folder).map_err(version_control_error)?;
            (
                merge,
                before,
                merged,
                orchestrator.before_merge_push.clone(),
            )
        };
        if let Some(hook) = hook {
            hook();
        }
        // The Push outside the lock (ADR 0008).
        let pushed = vc.push(&folder, MAIN, access.as_ref());
        let mut guard = lock(orchestrator);
        let locked = &mut *guard;
        let refused = match pushed {
            Ok(()) => {
                locked.forget_into_main();
                return Ok(MergeIntoMain::Finished {
                    project: Box::new(locked.project_state()?),
                });
            }
            Err(error) => error,
        };
        // Putting `main` back would take a change made during the Push with it.
        if locked.changed_since(&folder, merged.as_deref())? {
            locked.forget_into_main();
            return Err(merge_error(&format!(
                "{PUSH_INTERRUPTED} {}",
                version_control_error(refused)
            )));
        }
        // The merge commit goes again: `main` as before the merge, loaded again.
        let back = vc
            .reset_branch(&folder, &before)
            .map_err(version_control_error)
            .and_then(|()| locked.reload_after_checkout(Some(MAIN), None));
        if let Err(error) = back {
            locked.forget_into_main();
            return Err(error);
        }
        if !matches!(refused, VersionControlError::PushNotFastForward) {
            locked.forget_into_main();
            return Err(not_finished(locked, refused));
        }
        let Some(into_main) = &mut locked.into_main else {
            return Err(merge_error(ABORTED));
        };
        into_main.rejected += 1;
        into_main.answers = Answers::of(&merge);
        if into_main.rejected >= MAX_REFUSED_PUSHES {
            locked.forget_into_main();
            return Err(merge_error(REFUSED_THRICE));
        }
        let source = into_main.source.clone();
        drop(guard);
        // The Fetch outside the lock too; the merge starts again only on the state it left.
        let fetched = vc.fetch(&folder, access.as_ref());
        let mut guard = lock(orchestrator);
        let locked = &mut *guard;
        if let Err(error) = fetched {
            locked.forget_into_main();
            return Err(not_finished(locked, error));
        }
        if locked.changed_since(&folder, Some(&before))? {
            locked.forget_into_main();
            return Err(merge_error(FINISH_INTERRUPTED));
        }
        if locked.into_main.is_none() {
            return Err(merge_error(ABORTED));
        }
        match locked.start_into_main(&folder, &source, None)? {
            MergeIntoMain::Merging { merge, .. }
                if merge
                    .result
                    .as_ref()
                    .is_some_and(|result| result.can_finish) => {}
            waiting => return Ok(waiting),
        }
    }
}

impl Orchestrator {
    /// Whether the project in `folder` changed while „In main mergen“ talked to the Remote
    /// outside the lock: another project or branch open, `main` not on `head` any more, a
    /// merge started, or Working Changes made.
    fn changed_since(&self, folder: &Path, head: Option<&str>) -> Result<bool, OrchestratorError> {
        let Ok(project) = self.current_project() else {
            return Ok(true);
        };
        let vc = Arc::clone(&self.version_control);
        Ok(project.snapshot.root() != folder
            || current_branch(vc.as_ref(), folder)? != MAIN
            || vc
                .head_commit(folder)
                .map_err(version_control_error)?
                .as_deref()
                != head
            || self.merge.is_some()
            || self.has_blocking_working_changes(folder)?)
    }
}

/// Why the finish of „In main mergen“ stopped with `main` as before the merge: the failure
/// `error` of the Fetch or the Push. A refused access stays as it is, so that the UI offers
/// to sign in again, and the account is forgotten (Story 7 of #409).
fn not_finished(orchestrator: &mut Orchestrator, error: VersionControlError) -> OrchestratorError {
    match version_control_error(error) {
        error @ OrchestratorError::GithubAccessExpired { .. } => {
            orchestrator.forget_expired_account();
            error
        }
        error => merge_error(&format!("{NOT_FINISHED} {error}")),
    }
}
