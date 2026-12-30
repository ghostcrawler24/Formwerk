//! Which local branches an opening found in the new format (#579), so that the next one does not
//! read them again: a JSON file in the user-local folder, not in the project.
//!
//! The migrations of the opening (`id_migration.rs`, `freeform_migration.rs`,
//! `view_migration.rs`) look at the last commit of every local branch, which costs more with each
//! branch, Object and View. But a commit never changes: one that lacked nothing lacks nothing. So the
//! file holds per project folder the last commit of each branch that lacked nothing, and an
//! opening reads only the branches with another one:
//!
//! ```json
//! {
//!   "migrations": 2,
//!   "migratedBranches": {
//!     "C:\\Projekte\\Musterhaus": { "main": "3f2a…", "variante": "9c41…" }
//!   }
//! }
//! ```
//!
//! What an opening migrates it does not write, only what lacked nothing before: so the next
//! opening still finishes what broke off. A branch that waits for the question is not in it, and
//! keeps no other branch out of it. Like the branches of the views, the file is a
//! convenience: one that cannot be read or written costs only the look at every branch.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::branch_codes::branch_code_at;
use crate::branches::MAIN;
use crate::model_commit::version_control_error;
use crate::{Orchestrator, OrchestratorError};

/// Name of the file in the user-local folder.
const MIGRATED_BRANCHES_FILE: &str = "migrated-branches.json";

/// Which migrations the file speaks of. Goes up with every migration that is added or looks for
/// more than before: what an earlier Formwerk found in the new format is read again then.
const MIGRATIONS: u32 = 2;

/// The last commit of each branch, by its name.
pub(crate) type BranchTips = BTreeMap<String, String>;

#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MigratedBranchesFile {
    migrations: u32,
    migrated_branches: BTreeMap<PathBuf, BranchTips>,
}

impl Orchestrator {
    /// The last commit of each local branch in the repository of `folder`.
    pub(crate) fn branch_tips(&self, folder: &Path) -> Result<BranchTips, OrchestratorError> {
        Ok(self
            .version_control
            .branches(folder)
            .map_err(version_control_error)?
            .into_iter()
            .filter_map(|branch| Some((branch.name, branch.commit_id?)))
            .collect())
    }

    /// Those of `tips` no opening of `folder` found in the new format yet.
    pub(crate) fn unknown_tips(&self, folder: &Path, tips: &BranchTips) -> Vec<(String, String)> {
        let mut file = self.migrated_branches_file();
        let known = file.migrated_branches.remove(folder).unwrap_or_default();
        tips.iter()
            .filter(|(name, tip)| known.get(*name) != Some(*tip))
            .map(|(name, tip)| (name.clone(), tip.clone()))
            .collect()
    }

    /// Those of the last commits `tips` that lack nothing the migrations give. A branch without a
    /// Branch Code does, also while there is no `main` to migrate it with.
    pub(crate) fn migrated_tips(
        &self,
        folder: &Path,
        tips: &[(String, String)],
    ) -> Result<BranchTips, OrchestratorError> {
        let version_control = self.version_control.as_ref();
        let mut migrated = Vec::new();
        for (name, tip) in tips {
            let has_code =
                name == MAIN || branch_code_at(version_control, folder, Some(tip), name)?.is_some();
            if has_code && !self.lacks_views(folder, tip)? {
                migrated.push((name.clone(), tip.clone()));
            }
        }
        // All at once first: the branches share most of their Objects.
        if !self.have_old_freeforms(folder, &migrated)? {
            return Ok(migrated.into_iter().collect());
        }
        let mut without_freeforms = BranchTips::new();
        for (name, tip) in migrated {
            let tip = [(name, tip)];
            if !self.have_old_freeforms(folder, &tip)? {
                without_freeforms.extend(tip);
            }
        }
        Ok(without_freeforms)
    }

    /// Keeps that the branches of `folder` with the last commits `tips` lack nothing, in place of
    /// what it had for `folder`.
    pub(crate) fn remember_migrated_branches(&self, folder: &Path, tips: BranchTips) {
        let mut file = self.migrated_branches_file();
        file.migrated_branches.insert(folder.to_path_buf(), tips);
        let write = || -> io::Result<()> {
            let mut text = serde_json::to_string_pretty(&file).map_err(io::Error::other)?;
            text.push('\n');
            fs::create_dir_all(&self.user_data_folder)?;
            fs::write(self.user_data_folder.join(MIGRATED_BRANCHES_FILE), text)
        };
        // A convenience (see the module documentation).
        let _ = write();
    }

    /// The file; empty if it cannot be read or speaks of other migrations.
    fn migrated_branches_file(&self) -> MigratedBranchesFile {
        fs::read_to_string(self.user_data_folder.join(MIGRATED_BRANCHES_FILE))
            .ok()
            .and_then(|text| serde_json::from_str::<MigratedBranchesFile>(&text).ok())
            .filter(|file| file.migrations == MIGRATIONS)
            .unwrap_or_else(|| MigratedBranchesFile {
                migrations: MIGRATIONS,
                ..MigratedBranchesFile::default()
            })
    }
}
