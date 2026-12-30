//! The merge of a Model Branch into the current one (#363, ADR 0016): version control gives
//! the common state of both branches and writes the state of each commit to
//! `.cache/commits/<id>/`; the merge model of the Project Kernel ([`MergeSession`]) lists the
//! entries of both steps, keeps the answers and builds the result. The merge lives in memory
//! while the project is open, at most one at a time; closing the project aborts it. Finishing
//! it writes the result through the kernel, makes the merge commit with both branches as
//! parents and loads the project again (see [`Orchestrator::reload_after_checkout`]).

use std::sync::Arc;
use std::time::SystemTime;

use project_kernel::{
    ComponentKind, MergeInfo, MergeItem, MergeItemKind, MergeItemStatus, MergePart, MergeSession,
    format_project_record_path, load_other_files, revert_merge_outcome, write_merge_outcome,
};
use serde::{Deserialize, Serialize};

use crate::ai::Lapse;
use crate::branches::{MAIN, branch_tip};
use crate::calendar::rfc3339_utc;
use crate::model_commit::version_control_error;
use crate::parameter_names::{ParameterOwner, parameter_name};
use crate::projects::kernel_error;
use crate::working_changes::{
    cad_attribute_label, record_without_host_label, saved_view_name, view_override_name,
};
use crate::{
    MovedId, Orchestrator, OrchestratorError, ParameterChange, ParameterKind, ParameterState,
    ProgressAction, ProjectDiagnostic, ProjectState,
};

/// What the orchestrator takes as „now“ for the time of a merge or a take-over; tests set
/// their own.
pub(crate) type Clock = Arc<dyn Fn() -> SystemTime + Send + Sync>;

/// What the tab *Merge* shows: both steps and, once they are done, the result.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct MergeState {
    /// The branch merged, e.g. `variante`.
    pub source: String,
    /// The branch merged into, the current one, e.g. `main`.
    pub target: String,
    /// Step 1: the changes of the target since the common state, hosts before subblocks.
    pub step1: Vec<MergeEntry>,
    /// Step 2: the changes of the source since the common state, measured against the target
    /// after step 1.
    pub step2: Vec<MergeEntry>,
    pub step1_done: bool,
    pub step2_done: bool,
    /// The result, once both steps are done.
    pub result: Option<MergeResult>,
    /// What the last answer or repair dropped, e.g. a repair whose error is gone (#369).
    pub notes: Vec<String>,
    /// Whether „Merge abschließen“ pushes `main` at once: a merge of „In main mergen“ with a
    /// Remote (#464, `merge_into_main.rs`); left out otherwise.
    #[serde(skip_serializing_if = "std::ops::Not::not", default)]
    pub pushes: bool,
}

/// An entry of step 1 or step 2: one component a branch created, changed or deleted.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct MergeEntry {
    /// Key of the entry for `mergeAnswer`, e.g. `chg:wall-001`.
    pub key: String,
    pub kind: MergeEntryKind,
    /// ID of the component, for a deletion the topmost one deleted.
    pub entity_id: String,
    /// What the UI calls it, e.g. „Wand“, „Fenster“.
    pub name: String,
    /// ID of the host of a subblock.
    pub host_id: Option<String>,
    /// The components the entry shows: the component, for a deletion with its subblocks, for
    /// `restore` everything restoring brings back.
    pub shown: Vec<String>,
    /// The parameters the branch changed since the common state.
    pub parameters: Vec<ParameterChange>,
    /// The parameters both branches changed to different values (step 2).
    pub conflicts: Vec<ParameterConflict>,
    /// A deletion against a change (step 2): the components in it the other branch changed or
    /// added; answered `take` („löschen“, „wiederherstellen“) or `skip` („behalten“,
    /// „gelöscht lassen“).
    pub against: Vec<String>,
    pub status: MergeEntryStatus,
}

/// What a branch did to the component of a [`MergeEntry`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum MergeEntryKind {
    Created,
    Updated,
    Deleted,
    /// Deleted by the target, changed or added to inside by the source: „wiederherstellen“
    /// (`take`) or „gelöscht lassen“ (`skip`).
    Restore,
}

/// Where a [`MergeEntry`] stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum MergeEntryStatus {
    /// Waiting for an answer.
    Open,
    Decided {
        answer: MergeAnswer,
    },
    /// Comes up only after the entry of its host `blocker` is decided.
    Locked {
        blocker: String,
    },
    /// Drops out with its host `host`.
    Dropped {
        host: String,
    },
}

/// An answer to an entry: keep or revert in step 1, take or skip in step 2; to a
/// contradiction of step 2 per parameter „wie Ziel“ (`target`) or „wie hereinkommend“
/// (`incoming`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum MergeAnswer {
    Keep,
    Revert,
    Take,
    Skip,
    Target,
    Incoming,
}

/// A parameter both branches changed to different values: a contradiction, answered under
/// the key `<entry key>|<path>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ParameterConflict {
    /// Path of the parameter, empty for the whole record.
    pub path: String,
    /// The label of its field in the kernel's parameter list, e.g. „Höhe“ (#354); left out for
    /// a path that is no field.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub label: Option<String>,
    /// The kind of that field, e.g. `length`; left out with the label.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub kind: Option<ParameterKind>,
    pub base: ParameterState,
    pub target: ParameterState,
    pub incoming: ParameterState,
    /// `target` or `incoming`, once answered.
    pub answer: Option<MergeAnswer>,
}

/// The result of a merge against the common state, with the kernel's check.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct MergeResult {
    /// Every component a branch changed, by ID.
    pub entries: Vec<MergeResultEntry>,
    /// The Validation Errors and Warnings of the result.
    pub report: Vec<ProjectDiagnostic>,
    /// Whether „Merge abschließen“ may run: the result has no Validation Error.
    pub can_finish: bool,
    /// The repairs applied to the result, in the order given (#369).
    pub fixes: Vec<MergeAppliedFix>,
    /// The subblocks with a Validation Error in the result, which `mergeFix` repairs.
    pub fixable: Vec<String>,
}

/// A repair of a component with a Validation Error in the result of a merge (#369).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum MergeFix {
    /// „Einpassen“: the window or door is fitted into its wall.
    Fit,
    /// „Verschieben…“: the centre of the window or door moves to `centerDistance` along its
    /// wall („Abstand entlang der Wand“, in metres).
    Move {
        #[serde(rename = "centerDistance")]
        center_distance: f64,
    },
    /// „Weglassen“: the component drops out of the result with its subblocks.
    Omit,
}

/// A repair the result of a merge applies.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct MergeAppliedFix {
    pub entity_id: String,
    pub fix: MergeFix,
}

/// A component in the result of a merge against the common state.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct MergeResultEntry {
    pub entity_id: String,
    /// What the UI calls it, e.g. „Wand“.
    pub name: String,
    pub operation: MergeResultOperation,
    /// The parameters of an updated component against the common state.
    pub parameters: Vec<ParameterChange>,
}

/// What the result makes of a component against the common state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum MergeResultOperation {
    Created,
    Updated,
    Deleted,
    /// Changed by a branch, but in the end as in the common state.
    Unchanged,
}

impl Orchestrator {
    /// „In <aktuell> mergen“: starts the merge of the branch `source` into the current one.
    /// Refused with Working Changes (new Provenance Logs under `provenance/` are none: they
    /// stay and come into the merge commit), while another merge runs, if `source` has no commit
    /// the current branch lacks („nichts zu mergen“) or the two have no common state. Into `main` a
    /// `source` from before the ID system is migrated first, and refused with the reason if that
    /// fails (#682, [`Orchestrator::migrate_branch_to_merge`]); so is the current branch if `source`
    /// is `main` ([`Orchestrator::migrate_target_branch`]). Between two other branches none is.
    pub fn merge_start(&mut self, source: &str) -> Result<MergeState, OrchestratorError> {
        if self.merge.is_some() {
            return Err(merge_error(MERGE_RUNS));
        }
        let folder = self.current_project()?.snapshot.root().to_path_buf();
        let vc = Arc::clone(&self.version_control);
        let target = vc
            .current_branch(&folder)
            .map_err(version_control_error)?
            .ok_or_else(|| merge_error("Ein Merge braucht einen aktuellen Branch."))?;
        if self.has_blocking_working_changes(&folder)? {
            return Err(merge_error(MERGE_BLOCKED));
        }
        let main_commit = branch_tip(vc.as_ref(), &folder, MAIN)?;
        if source == MAIN {
            self.migrate_target_branch(&folder, &target, main_commit.as_deref())?;
        }
        let target_commit = branch_tip(vc.as_ref(), &folder, &target)?;
        if target == MAIN {
            self.migrate_branch_to_merge(
                &folder,
                source,
                target_commit.as_deref(),
                main_commit.as_deref(),
            )?;
        }
        let branches = vc.branches(&folder).map_err(version_control_error)?;
        let commit_of = |name: &str| {
            branches
                .iter()
                .find(|branch| branch.name == name)
                .map(|branch| branch.commit_id.clone())
        };
        let source_commit = commit_of(source).ok_or_else(|| {
            version_control_error(version_control::VersionControlError::BranchMissing {
                name: source.to_string(),
            })
        })?;
        self.start_merge(&folder, source, source_commit, target, target_commit)
    }

    /// Starts the merge of `source` at the commit `source_commit` into the current branch
    /// `target` at `target_commit`, after the checks of [`Orchestrator::merge_start`]: also
    /// for a Pull (#406), whose `source` is the Upstream, e.g. `origin/main`.
    pub(crate) fn start_merge(
        &mut self,
        folder: &std::path::Path,
        source: &str,
        source_commit: Option<String>,
        target: String,
        target_commit: Option<String>,
    ) -> Result<MergeState, OrchestratorError> {
        let vc = &self.version_control;
        let nothing_to_merge = || {
            merge_error(&format!(
                "Es gibt nichts zu mergen: „{source}“ hat keinen Commit, der nicht schon in „{target}“ ist."
            ))
        };
        let (Some(source_commit), Some(target_commit)) = (source_commit, target_commit) else {
            return Err(nothing_to_merge());
        };
        let base_commit = vc
            .merge_base(folder, &target_commit, &source_commit)
            .map_err(version_control_error)?
            .ok_or_else(|| {
                merge_error(&format!(
                    "„{source}“ und „{target}“ haben keinen gemeinsamen Stand."
                ))
            })?;
        if base_commit == source_commit {
            return Err(nothing_to_merge());
        }
        let base = self.commit_state(folder, &base_commit)?;
        let incoming = self.commit_state(folder, &source_commit)?;
        let target_state = self
            .load_snapshot(folder)
            .map_err(|error| kernel_error(folder, error))?;
        // A take-over into `main` makes no merge commit: what it brought gets its state at the
        // take-over as common state, from the source commit of its Provenance file (#453).
        let base =
            project_kernel::base_with_take_overs(base, [&target_state, &incoming], |commit| {
                self.commit_state(folder, commit)
            })?;
        // The files that are no Project Records go per file (#370).
        let other_files = |root: &std::path::Path| {
            load_other_files(root).map_err(|error| kernel_error(root, error))
        };
        let files = [
            other_files(base.root())?,
            other_files(folder)?,
            other_files(incoming.root())?,
        ];
        let info = MergeInfo {
            target,
            source: source.to_string(),
            base_commit,
            target_commit,
            source_commit,
        };
        // Into `main` the own new Main IDs the source gave out meanwhile move up (#463).
        let session = if info.target == MAIN {
            MergeSession::start_into_main(base, target_state, incoming, info)
        } else {
            MergeSession::start(base, target_state, incoming, info)
        };
        self.merge = Some(
            session
                .map_err(|error| merge_error(&error.to_string()))?
                .with_other_files(files),
        );
        self.merge_view()
    }

    /// The merge that runs, `None` without one.
    pub fn merge_state(&self) -> Result<Option<MergeState>, OrchestratorError> {
        self.current_project()?;
        Ok(self
            .merge
            .as_ref()
            .map(|session| self.pushing(merge_state(session))))
    }

    /// Answers the entry `key` of the merge, a contradiction per parameter under
    /// `<key>|<path>`; see [`MergeSession::answer`].
    pub fn merge_answer(
        &mut self,
        key: &str,
        answer: MergeAnswer,
    ) -> Result<MergeState, OrchestratorError> {
        self.running_merge()?
            .answer(key, answer.into())
            .map_err(|error| merge_error(&error.to_string()))?;
        self.merge_view()
    }

    /// Lets the orchestrator ask `clock` for „now“ when it dates a merge or a take-over, so
    /// that two merges of one commit have Provenance files of their own in tests (#540);
    /// without, it is the system time.
    pub fn set_merge_clock(&mut self, clock: impl Fn() -> SystemTime + Send + Sync + 'static) {
        self.merge_clock = Some(Arc::new(clock));
    }

    /// „Now“ for a merge: by the clock set with [`Self::set_merge_clock`], else the system
    /// time.
    pub(crate) fn merge_now(&self) -> SystemTime {
        self.merge_clock
            .as_ref()
            .map_or_else(SystemTime::now, |clock| clock())
    }

    /// „Alle behalten“: every open entry of step 1 is kept.
    pub fn merge_keep_all(&mut self) -> Result<MergeState, OrchestratorError> {
        self.running_merge()?.keep_all();
        self.merge_view()
    }

    /// „Alle ohne Widerspruch übernehmen“: every open entry of step 2 without a
    /// contradiction is taken, once step 1 is done.
    pub fn merge_take_all_without_conflict(&mut self) -> Result<MergeState, OrchestratorError> {
        self.running_merge()?.take_all_without_conflict();
        self.merge_view()
    }

    /// „Einpassen“, „Verschieben…“ or „Weglassen“ in the result: repairs the component
    /// `entity_id` with its Validation Error; see [`MergeSession::fix`].
    pub fn merge_fix(
        &mut self,
        entity_id: &str,
        fix: MergeFix,
    ) -> Result<MergeState, OrchestratorError> {
        self.running_merge()?
            .fix(entity_id, fix.into())
            .map_err(|error| merge_error(&error.to_string()))?;
        self.merge_view()
    }

    /// „Merge abschließen“: writes the result into the project folder, makes the merge commit
    /// „Merge <Quelle> in <Ziel>“ (for the Upstream of a Pull „Pull von <Upstream>“, #406; for
    /// `main` or its Upstream into another branch „main in <Ziel> aktualisiert“, #459)
    /// with both branches as parents and loads the project again. Into `main` (also on a Pull)
    /// every object of the result with a Branch ID gets its Main ID in the order of its
    /// creation on the source, which version control tells (#458, ADR 0019); see
    /// [`MergeSession::finish_into_main`]. Then the Undo Steps are empty, an open AI Change Set
    /// lapses with „Merge abgeschlossen“ (its Provenance Log comes into the merge commit).
    /// Nothing is written while a step is open,
    /// the result has a Validation Error, the project folder has Working Changes or the
    /// current branch moved since the start.
    pub fn merge_finish(&mut self) -> Result<ProjectState, OrchestratorError> {
        self.finish_merge(Some(ProgressAction::FinishMerge))
    }

    /// [`Self::merge_finish`], its components as the progress of `action`; `None` for a later
    /// try of „In main mergen“, which reported them already.
    pub(crate) fn finish_merge(
        &mut self,
        action: Option<ProgressAction>,
    ) -> Result<ProjectState, OrchestratorError> {
        let folder = self.current_project()?.snapshot.root().to_path_buf();
        let session = self
            .merge
            .as_ref()
            .ok_or_else(|| merge_error("Es läuft kein Merge."))?;
        let info = session.info().clone();
        let time = rfc3339_utc(self.merge_now());
        let short_id = &info.source_commit[..info.source_commit.len().min(7)];
        let vc = &self.version_control;
        // Into `main` every object with a Branch ID arrives for the first time and gets its
        // Main ID, in the order of its creation on the source (ADR 0019); also on a Pull.
        let outcome = if info.target == MAIN {
            let records: Vec<(String, String)> = session
                .records_with_branch_ids()
                .map_err(|error| merge_error(&error.to_string()))?
                .into_iter()
                .map(|(id, path)| (format_project_record_path(&path), id))
                .collect();
            let times = vc
                .creation_times(&folder, &info.base_commit, &info.source_commit, &records)
                .map_err(version_control_error)?;
            let creation_times = records
                .into_iter()
                .zip(times)
                .filter_map(|((_, id), time)| Some((id, time?)))
                .collect();
            session.finish_into_main(&time, short_id, &creation_times)
        } else {
            session.finish(&time, short_id)
        }
        .map_err(|error| merge_error(&error.to_string()))?;
        if self.has_blocking_working_changes(&folder)? {
            return Err(merge_error(
                "Der Merge wurde nicht abgeschlossen: Es gibt Working Changes, die nicht committet sind.",
            ));
        }
        if vc.head_commit(&folder).map_err(version_control_error)?
            != Some(info.target_commit.clone())
        {
            return Err(merge_error(&format!(
                "Der Merge wurde nicht abgeschlossen: „{}“ steht nicht mehr auf dem Commit vom Start.",
                info.target
            )));
        }
        // The merge of the Upstream is a Pull (#406): „Pull von origin/main“.
        let pulled = vc
            .upstream(&folder, &info.target)
            .map_err(version_control_error)?
            .is_some_and(|upstream| upstream.name == info.source);
        // The merge of `main` (or of its Upstream) into another branch updates it (#459):
        // „main in dachvariante aktualisiert“.
        let updated = info.target != MAIN
            && (info.source == MAIN
                || vc
                    .upstream(&folder, MAIN)
                    .map_err(version_control_error)?
                    .is_some_and(|upstream| upstream.name == info.source));
        let message = match outcome.commit_message().split_once('\n') {
            Some((_, rest)) if pulled => format!("Pull von {}\n{rest}", info.source),
            Some((_, rest)) if updated => format!("main in {} aktualisiert\n{rest}", info.target),
            _ => outcome.commit_message().to_string(),
        };
        self.leave_ai_state(Lapse::MergeFinished);
        write_merge_outcome(&folder, &outcome).map_err(|error| kernel_error(&folder, error))?;
        if let Err(error) =
            self.version_control
                .merge_commit(&folder, &message, &info.source_commit)
        {
            let _ = revert_merge_outcome(&folder, &outcome);
            return Err(version_control_error(error));
        }
        let moved = self.moved_ids();
        self.merge = None;
        self.move_views(&moved);
        let mut state = self.reload_after_checkout(Some(&info.target), action)?;
        if let Some(project) = &mut self.open_project {
            project.moved_ids.clone_from(&moved);
        }
        state.moved_ids = moved;
        Ok(state)
    }

    /// Gives the views of the session and the branches views stand on the IDs of `moved`, whose
    /// old ones may belong to other views in the state after the merge (#579).
    fn move_views(&mut self, moved: &[MovedId]) {
        if moved.is_empty() {
            return;
        }
        let id_now = |id: &str| {
            let moved = moved.iter().find(|moved| moved.from == id);
            moved.map_or(id, |moved| moved.to.as_str()).to_string()
        };
        self.view_sessions.rename(id_now);
        self.rename_view_branches(id_now);
    }

    /// „Abbrechen“: forgets the merge, and what „In main mergen“ kept for its tries (#464);
    /// nothing was written.
    pub fn merge_abort(&mut self) {
        self.merge = None;
        self.forget_into_main();
    }

    /// Aborts the merge that runs after a change of the current branch (spec: „Ändert der
    /// Nutzer trotzdem etwas im aktuellen Branch, bricht das den Merge ab, mit Hinweis“) and
    /// gives that notice; `None` without a merge.
    pub(crate) fn abort_merge_after_change(&mut self) -> Option<String> {
        let info = self.merge.take()?.info().clone();
        Some(format!(
            "Der Merge von „{}“ wurde abgebrochen, weil sich „{}“ geändert hat.",
            info.source, info.target
        ))
    }

    fn running_merge(&mut self) -> Result<&mut MergeSession, OrchestratorError> {
        self.merge
            .as_mut()
            .ok_or_else(|| merge_error("Es läuft kein Merge."))
    }

    pub(crate) fn merge_view(&self) -> Result<MergeState, OrchestratorError> {
        self.merge
            .as_ref()
            .map(|session| self.pushing(merge_state(session)))
            .ok_or_else(|| merge_error("Es läuft kein Merge."))
    }

    /// `state` of the merge that runs, with whether its finish pushes (#464).
    fn pushing(&self, state: MergeState) -> MergeState {
        MergeState {
            pushes: self.merge_pushes(),
            ..state
        }
    }

    /// Refuses switching the branch while a merge runs.
    pub(crate) fn refuse_switch_while_merging(&self) -> Result<(), OrchestratorError> {
        match self.merge {
            Some(_) => Err(merge_error(
                "Während eines Merge lässt sich der Branch nicht wechseln.",
            )),
            None => Ok(()),
        }
    }
}

fn merge_state(session: &MergeSession) -> MergeState {
    let state = session.state();
    let info = session.info();
    // An entry that is no 3D Object is named after what it is (#370), its parameters after
    // the fields of its list (#354).
    let part_of = |entity_id: &str| session.part(entity_id);
    let entry = |item: &MergeItem| {
        let part = part_of(item.entity_id());
        let mut entry = MergeEntry::of(item, owner(item.component_kind(), part.as_ref()));
        if let Some(part) = part {
            entry.name = part_name(&part);
        }
        entry
    };
    MergeState {
        source: info.source.clone(),
        target: info.target.clone(),
        step1: state.step1().iter().map(entry).collect(),
        step2: state.step2().iter().map(entry).collect(),
        step1_done: state.step1_done(),
        step2_done: state.step2_done(),
        result: state.result().map(|result| MergeResult {
            entries: result
                .entries()
                .iter()
                .map(|entry| MergeResultEntry {
                    entity_id: entry.entity_id().to_string(),
                    name: session.part(entry.entity_id()).map_or_else(
                        || entry.component_kind().display_name().to_string(),
                        |part| part_name(&part),
                    ),
                    operation: match entry.operation() {
                        project_kernel::MergeResultOperation::Created => {
                            MergeResultOperation::Created
                        }
                        project_kernel::MergeResultOperation::Updated => {
                            MergeResultOperation::Updated
                        }
                        project_kernel::MergeResultOperation::Deleted => {
                            MergeResultOperation::Deleted
                        }
                        project_kernel::MergeResultOperation::Unchanged => {
                            MergeResultOperation::Unchanged
                        }
                    },
                    parameters: entry
                        .parameter_changes()
                        .iter()
                        .map(|change| {
                            let part = part_of(entry.entity_id());
                            ParameterChange::named(
                                change,
                                owner(entry.component_kind(), part.as_ref()),
                            )
                        })
                        .collect(),
                })
                .collect(),
            report: result
                .report()
                .diagnostics()
                .iter()
                .map(ProjectDiagnostic::from)
                .collect(),
            can_finish: result.report().is_success(),
            fixes: result
                .fixes()
                .iter()
                .map(|(entity_id, fix)| MergeAppliedFix {
                    entity_id: entity_id.clone(),
                    fix: (*fix).into(),
                })
                .collect(),
            fixable: result.fixable().to_vec(),
        }),
        notes: state.notes().to_vec(),
        pushes: false,
    }
}

/// Whose parameters an entry of a merge changes: a part's (#370) or a component's.
fn owner<'a>(kind: &'a ComponentKind, part: Option<&MergePart>) -> ParameterOwner<'a> {
    match part {
        None => ParameterOwner::Component(kind),
        Some(MergePart::CadAttribute { kind, pen, .. }) => ParameterOwner::CadAttribute {
            kind: *kind,
            pen: pen.is_some(),
        },
        Some(MergePart::ProjectSettings) => ParameterOwner::ProjectSettings,
        Some(MergePart::ViewOverride { .. }) => ParameterOwner::ViewOverride,
        Some(
            MergePart::Storey
            | MergePart::RecordWithoutHost { .. }
            | MergePart::SavedView { .. }
            | MergePart::File,
        ) => ParameterOwner::None,
    }
}

impl MergeEntry {
    /// The entry of `item`, its parameters named like the fields of `owner`.
    fn of(item: &MergeItem, owner: ParameterOwner<'_>) -> Self {
        Self {
            key: item.key().to_string(),
            kind: match item.kind() {
                MergeItemKind::Created => MergeEntryKind::Created,
                MergeItemKind::Updated => MergeEntryKind::Updated,
                MergeItemKind::Deleted => MergeEntryKind::Deleted,
                MergeItemKind::Restore => MergeEntryKind::Restore,
            },
            entity_id: item.entity_id().to_string(),
            name: item.component_kind().display_name().to_string(),
            host_id: item.host_id().map(str::to_string),
            shown: item.shown().to_vec(),
            parameters: item
                .parameter_changes()
                .iter()
                .map(|change| ParameterChange::named(change, owner))
                .collect(),
            conflicts: item
                .conflicts()
                .iter()
                .map(|conflict| {
                    let (label, kind) = parameter_name(owner, conflict.path()).unzip();
                    ParameterConflict {
                        path: conflict.path().to_string(),
                        label,
                        kind,
                        base: conflict.base().into(),
                        target: conflict.target().into(),
                        incoming: conflict.incoming().into(),
                        answer: conflict.answer().map(MergeAnswer::from),
                    }
                })
                .collect(),
            against: item.against().to_vec(),
            status: match item.status() {
                MergeItemStatus::Open => MergeEntryStatus::Open,
                MergeItemStatus::Decided(answer) => MergeEntryStatus::Decided {
                    answer: (*answer).into(),
                },
                MergeItemStatus::Locked { blocker } => MergeEntryStatus::Locked {
                    blocker: blocker.clone(),
                },
                MergeItemStatus::Dropped { host } => {
                    MergeEntryStatus::Dropped { host: host.clone() }
                }
            },
        }
    }
}

impl From<MergeAnswer> for project_kernel::MergeAnswer {
    fn from(answer: MergeAnswer) -> Self {
        match answer {
            MergeAnswer::Keep => Self::Keep,
            MergeAnswer::Revert => Self::Revert,
            MergeAnswer::Take => Self::Take,
            MergeAnswer::Skip => Self::Skip,
            MergeAnswer::Target => Self::Target,
            MergeAnswer::Incoming => Self::Incoming,
        }
    }
}

impl From<project_kernel::MergeAnswer> for MergeAnswer {
    fn from(answer: project_kernel::MergeAnswer) -> Self {
        match answer {
            project_kernel::MergeAnswer::Keep => Self::Keep,
            project_kernel::MergeAnswer::Revert => Self::Revert,
            project_kernel::MergeAnswer::Take => Self::Take,
            project_kernel::MergeAnswer::Skip => Self::Skip,
            project_kernel::MergeAnswer::Target => Self::Target,
            project_kernel::MergeAnswer::Incoming => Self::Incoming,
        }
    }
}

impl From<MergeFix> for project_kernel::MergeFix {
    fn from(fix: MergeFix) -> Self {
        match fix {
            MergeFix::Fit => Self::Fit,
            MergeFix::Move { center_distance } => Self::Move { center_distance },
            MergeFix::Omit => Self::Omit,
        }
    }
}

impl From<project_kernel::MergeFix> for MergeFix {
    fn from(fix: project_kernel::MergeFix) -> Self {
        match fix {
            project_kernel::MergeFix::Fit => Self::Fit,
            project_kernel::MergeFix::Move { center_distance } => Self::Move { center_distance },
            project_kernel::MergeFix::Omit => Self::Omit,
        }
    }
}

/// What the UI calls an entry of a merge that is no 3D Object: „Geschoss“, a CAD Attribute
/// like the Working Changes („Layer Wand“, „Stift 3 von Stiftset Standard“),
/// „Projekteinstellungen“, a Project Record without host like the Working Changes
/// („Kommentar“, „Notiz“, „Saved View Umbau 1:50“, „View Override wall-001“), „Datei“.
fn part_name(part: &MergePart) -> String {
    match part {
        MergePart::Storey => "Geschoss".to_string(),
        MergePart::CadAttribute { kind, name, pen } => {
            let label = cad_attribute_label(*kind);
            match pen {
                Some(pen) => format!("Stift {pen} von {label} {name}"),
                None => format!("{label} {name}"),
            }
        }
        MergePart::ProjectSettings => "Projekteinstellungen".to_string(),
        MergePart::RecordWithoutHost { kind } => record_without_host_label(*kind).to_string(),
        MergePart::SavedView { name } => saved_view_name(name),
        MergePart::ViewOverride { entity_id } => view_override_name(entity_id),
        MergePart::File => "Datei".to_string(),
    }
}

/// Why a merge or a Pull (#406) does not start while one runs.
pub(crate) const MERGE_RUNS: &str = "Es läuft schon ein Merge.";

/// Why a merge, also of „In main mergen“ (#464), does not start with Working Changes.
pub(crate) const MERGE_BLOCKED: &str =
    "Ein Merge braucht einen Stand ohne Working Changes: Erst committen oder verwerfen.";

pub(crate) fn merge_error(message: &str) -> OrchestratorError {
    OrchestratorError::Merge {
        message: message.to_string(),
    }
}
