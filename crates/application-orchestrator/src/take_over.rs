//! „Aus Branch übernehmen“ (#389): components chosen in a read-only view of another Model
//! Branch come into the current branch, as a change of the Project Kernel on the common path
//! of every change ([`Orchestrator::apply_with_progress`]): the Undo Step „Aus Branch übernehmen“. The
//! orchestrator gives the kernel the state of the last commit of that branch and the common
//! state of both branches, in memory like the view itself; it checks nothing out.

use std::collections::BTreeMap;
use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
use std::time::{SystemTime, UNIX_EPOCH};

use project_kernel::{MergeInfo, ProjectChange, TakeOver, format_project_record_path};
use version_control::VersionControlError;

use crate::branches::{MAIN, local_branch};
use crate::calendar::rfc3339_utc;
use crate::model_commit::version_control_error;
use crate::{ChangeResult, Orchestrator, OrchestratorError, ProgressAction};

impl Orchestrator {
    /// „Auswahl in <aktueller Branch> übernehmen“: the components `entity_ids` of the last
    /// commit of the Model Branch `branch` come into the open project, by the rules of the
    /// kernel (see [`project_kernel::ProjectChange::TakeOverFromBranch`]). A change the kernel
    /// blocks is a result with [`crate::ChangeStatus::Blocked`] („Die Bauteile wurden nicht
    /// übernommen: …“). An error for the current branch, a branch that does not exist, is only in
    /// the Remote or has no commit, a current branch without a commit or without a common state
    /// with `branch`, and a change the kernel cannot take or refuses („Wand wall-003 fehlt in main; übernimm
    /// sie mit“). Into `main` a `branch` from before the ID system is migrated first (#682), so
    /// that a new component of it arrives with a Branch ID; if that fails, nothing is taken over,
    /// and the error says why. `entity_ids` may have the IDs from before then. The branch stays
    /// migrated if the kernel refuses, so a view on it loads anew after every answer.
    pub fn take_over_from_branch(
        &mut self,
        branch: &str,
        entity_ids: &[String],
    ) -> Result<ChangeResult, OrchestratorError> {
        let folder = self.open_folder()?;
        let vc = &self.version_control;
        let target = vc
            .current_branch(&folder)
            .map_err(version_control_error)?
            .ok_or_else(|| take_over_error("Übernehmen braucht einen aktuellen Branch."))?;
        if target == branch {
            return Err(take_over_error(&format!(
                "„{branch}“ ist der aktuelle Branch: Es gibt nichts zu übernehmen."
            )));
        }
        // One only the Remote has is refused as by a merge: it could not be migrated.
        if local_branch(vc.as_ref(), &folder, branch)?.is_none() {
            return Err(version_control_error(VersionControlError::BranchMissing {
                name: branch.to_string(),
            }));
        }
        let target_commit = vc
            .head_commit(&folder)
            .map_err(version_control_error)?
            .ok_or_else(|| {
                take_over_error(&format!("Der Branch „{target}“ hat noch keinen Commit."))
            })?;
        let renamed = if target == MAIN {
            self.migrate_branch_to_merge(
                &folder,
                branch,
                Some(&target_commit),
                Some(&target_commit),
            )?
        } else {
            BTreeMap::new()
        };
        let source_commit = self.branch_commit(branch)?;
        let base_commit = self
            .version_control
            .merge_base(&folder, &target_commit, &source_commit)
            .map_err(version_control_error)?
            .ok_or_else(|| {
                take_over_error(&format!(
                    "„{branch}“ und „{target}“ haben keinen gemeinsamen Stand."
                ))
            })?;
        let other = self.commit_snapshot(&source_commit)?.as_ref().clone();
        let common = self.commit_snapshot(&base_commit)?.as_ref().clone();
        let time = rfc3339_utc(self.merge_now());
        let mut take_over = TakeOver {
            other,
            common,
            entity_ids: entity_ids
                .iter()
                .map(|id| renamed.get(id).unwrap_or(id).clone())
                .collect(),
            info: MergeInfo {
                target,
                source: branch.to_string(),
                base_commit,
                target_commit,
                source_commit,
            },
            short_id: short_id(&time),
            creation_times: None,
            time,
        };
        // Into `main` every component with a Branch ID arrives for the first time and gets
        // its Main ID, in the order of its creation on `branch` (ADR 0019, like a merge).
        if take_over.info.target == MAIN {
            let records: Vec<(String, String)> = take_over
                .branch_id_records()
                .into_iter()
                .map(|(id, path)| (format_project_record_path(&path), id))
                .collect();
            let times = self
                .version_control
                .creation_times(
                    &folder,
                    &take_over.info.base_commit,
                    &take_over.info.source_commit,
                    &records,
                )
                .map_err(version_control_error)?;
            take_over.creation_times = Some(
                records
                    .into_iter()
                    .zip(times)
                    .filter_map(|((_, id), time)| Some((id, time?)))
                    .collect(),
            );
        }
        self.apply_with_progress(
            &ProjectChange::TakeOverFromBranch(Box::new(take_over)),
            ProgressAction::TakeOver,
        )
    }
}

/// Four hex digits drawn anew for each take-over, so that two in the same second have
/// Provenance files of their own.
pub(crate) fn short_id(time: &str) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    format!(
        "{:04x}",
        RandomState::new().hash_one((time, nanos)) & 0xffff
    )
}

fn take_over_error(message: &str) -> OrchestratorError {
    OrchestratorError::VersionControl {
        message: message.to_string(),
    }
}
