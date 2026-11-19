//! „Aus Branch übernehmen“ (#389): components chosen in a read-only view of another Model
//! Branch come into the current branch, as a change of the Project Kernel on the common path
//! of every change ([`Orchestrator::apply`]): the Undo Step „Aus Branch übernehmen“. The
//! orchestrator gives the kernel the state of the last commit of that branch and the common
//! state of both branches, from `.cache/commits/` like the view itself; it checks nothing out.

use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
use std::time::{SystemTime, UNIX_EPOCH};

use project_kernel::{MergeInfo, ProjectChange, TakeOver};

use crate::calendar::rfc3339_utc;
use crate::model_commit::version_control_error;
use crate::{ChangeResult, Orchestrator, OrchestratorError};

impl Orchestrator {
    /// „Auswahl in <aktueller Branch> übernehmen“: the components `entity_ids` of the last
    /// commit of the Model Branch `branch` come into the open project, by the rules of the
    /// kernel (see [`project_kernel::ProjectChange::TakeOverFromBranch`]). A change the kernel
    /// blocks is a result with [`crate::ChangeStatus::Blocked`] („Die Bauteile wurden nicht
    /// übernommen: …“). An error for the current branch, a branch that does not exist or has
    /// no commit, a current branch without a commit or without a common state with `branch`,
    /// and a change the kernel cannot take („invalid change: Wand wall-003 fehlt in main;
    /// übernimm sie mit“).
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
        let target_commit = vc
            .head_commit(&folder)
            .map_err(version_control_error)?
            .ok_or_else(|| {
                take_over_error(&format!("Der Branch „{target}“ hat noch keinen Commit."))
            })?;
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
        let time = rfc3339_utc(SystemTime::now());
        let change = ProjectChange::TakeOverFromBranch(Box::new(TakeOver {
            other,
            common,
            entity_ids: entity_ids.to_vec(),
            info: MergeInfo {
                target,
                source: branch.to_string(),
                base_commit,
                target_commit,
                source_commit,
            },
            short_id: short_id(&time),
            time,
        }));
        self.apply(&change)
    }
}

/// Four hex digits drawn anew for each take-over, so that two in the same second have
/// Provenance files of their own.
fn short_id(time: &str) -> String {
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
