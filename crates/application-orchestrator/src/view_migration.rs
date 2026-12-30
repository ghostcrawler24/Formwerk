//! The migration of the projects from before the Views when they are opened (#579): each Storey
//! gets its floor plan View, the `display` of an old View goes into a Saved View, and the supplied
//! Umbau-Filters and Modellansichtsoptionen into their files
//! ([`project_kernel::migrate_views`]).
//!
//! It works like the migration of the ID system (`id_migration.rs`, #465) and of the old
//! Freeforms (`freeform_migration.rs`, #553) and after them: each local branch whose last commit
//! lacks something gets a commit „Grundriss-Views anlegen“ without a checkout, any other none, and
//! the current branch with Working Changes waits for the same question
//! ([`crate::ProjectState::id_migration_pending`]). A branch that still waits for the ID system
//! waits here too, because a View of its own needs its Branch Code.
//!
//! `main` gives out the IDs ([`project_kernel::ViewIds`]), so if `main` waits, all branches do. If
//! it exists only in the Remote, its state there counts. Every commit is complete in itself and
//! says what follows from it, so a migration broken off between two branches goes on at the next
//! opening; one broken off between the commit and the files of the project folder is finished
//! first ([`Orchestrator::finish_interrupted_migration`]).
//!
//! A folder without a commit has no branch to commit to: it is migrated in place.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use project_kernel::{
    CadAttributeKind, ProjectRecord, ProjectSnapshot, ViewIds, branch_code_of,
    format_project_record_path, migrate_views, migrate_views_in_folder, needs_view_migration,
    renamed_id_line,
};
use serde_json::Value;

use crate::branch_codes::branch_code_at;
use crate::branches::{MAIN, branch_tip, comes_along};
use crate::model_commit::version_control_error;
use crate::{CheckedSnapshot, Orchestrator, OrchestratorError};

/// Title of the commits of the migration.
const MIGRATED: &str = "Grundriss-Views anlegen";

/// The records beside the Views that say whether a state is from before.
const RECORDS: [&str; 4] = [
    "storeys.json",
    "id-counters.json",
    "cad/renovation-filters.json",
    "cad/model-view-options.json",
];

/// How far back in the history of all branches the last commit of the current one is looked for:
/// a migration broken off left it among the newest.
const NEWEST_COMMITS: usize = 200;

/// A branch, its Branch Code and the state of its last commit.
struct BranchState {
    name: String,
    code: Option<String>,
    snapshot: ProjectSnapshot,
}

impl Orchestrator {
    /// Migrates the Views of every local branch in the repository of `folder` (see the module), but
    /// the current one if it has Working Changes; returns its name then.
    pub(crate) fn migrate_views(&self, folder: &Path) -> Result<Option<String>, OrchestratorError> {
        let version_control = self.version_control.as_ref();
        let waiting_for_ids = self.branches_from_before(folder)?;
        let mut tips: Vec<(String, String)> = version_control
            .branches(folder)
            .map_err(version_control_error)?
            .into_iter()
            .filter_map(|branch| Some((branch.name, branch.commit_id?)))
            .filter(|(name, _)| !waiting_for_ids.contains(name))
            .collect();
        let mut old = Vec::new();
        for (name, tip) in self.unknown_tips(folder, &tips.iter().cloned().collect()) {
            if self.lacks_views(folder, &tip)? {
                old.push(name);
            }
        }
        if old.is_empty() {
            return Ok(None);
        }
        let has_main = tips.iter().any(|(name, _)| name == MAIN);
        let remote_main = if has_main {
            None
        } else {
            self.main_in_remote(folder)?
        };
        if remote_main.is_some() {
            // Without the local `main` a branch from before has no Branch Code yet and waits for it.
            let mut with_code = Vec::new();
            for (name, tip) in tips {
                if branch_code_at(version_control, folder, Some(&tip), &name)?.is_some() {
                    with_code.push((name, tip));
                }
            }
            tips = with_code;
            old.retain(|name| tips.iter().any(|(tip_of, _)| tip_of == name));
        }
        let mut pending = None;
        if let Some(current) = version_control
            .current_branch(folder)
            .map_err(version_control_error)?
            .filter(|current| old.contains(current))
            && self.has_blocking_working_changes(folder)?
        {
            if current == MAIN {
                return Ok(Some(current));
            }
            old.retain(|name| *name != current);
            pending = Some(current);
        }
        // While only the current branch waits, no state is loaded.
        if old.is_empty() {
            return Ok(pending);
        }

        // `main` first, then by name: the order in which the IDs are given out and committed.
        tips.sort_by(|(left, _), (right, _)| (left != MAIN, left).cmp(&(right != MAIN, right)));
        let mut branches = Vec::new();
        let mut upstreams = Vec::new();
        for (name, tip) in &tips {
            let snapshot = self.commit_records(folder, tip)?;
            let code = branch_code_of(&snapshot, name).filter(|_| name != MAIN);
            let upstream = version_control
                .upstream_commit(folder, name)
                .map_err(version_control_error)?
                .filter(|upstream| upstream != tip);
            if let Some(upstream) = upstream {
                upstreams.push((code.clone(), self.commit_records(folder, &upstream)?));
            }
            branches.push(BranchState {
                name: name.clone(),
                code,
                snapshot,
            });
        }
        if let Some(main) = remote_main {
            upstreams.insert(0, (None, self.commit_records(folder, &main)?));
        }
        // Without a Branch Code it is `main` or its Upstream, or a repository without `main`.
        let states = || {
            let local = branches
                .iter()
                .map(|branch| (branch.code.as_deref(), &branch.snapshot));
            local.chain(
                upstreams
                    .iter()
                    .map(|(code, snapshot)| (code.as_deref(), snapshot)),
            )
        };
        let main: Vec<&ProjectSnapshot> = states()
            .filter(|(code, _)| code.is_none())
            .map(|(_, snapshot)| snapshot)
            .collect();
        let others: Vec<(&str, &ProjectSnapshot)> = states()
            .filter_map(|(code, snapshot)| Some((code?, snapshot)))
            .collect();
        let ids = ViewIds::of(&main, &others);

        for branch in branches.iter().filter(|branch| old.contains(&branch.name)) {
            let (renamed, records) = migrate_views(&branch.snapshot, &ids, branch.code.as_deref());
            // What cannot be read stays as it is.
            if records.is_empty() {
                continue;
            }
            let files: Vec<(String, Option<String>)> = records
                .iter()
                .map(|record| {
                    (
                        format_project_record_path(record.path()),
                        record.after().map(str::to_string),
                    )
                })
                .collect();
            let mut message = format!("{MIGRATED}\n");
            if !renamed.is_empty() {
                message.push('\n');
                for (old, new) in &renamed {
                    message.push_str(&renamed_id_line(old, new));
                }
            }
            version_control
                .commit_files_to_branch(folder, &branch.name, &message, &files)
                .map_err(version_control_error)?;
        }
        Ok(pending)
    }

    /// The last commit of `main` in the Remote, if there is no local one.
    fn main_in_remote(&self, folder: &Path) -> Result<Option<String>, OrchestratorError> {
        Ok(self
            .version_control
            .remote_only_branches(folder)
            .map_err(version_control_error)?
            .into_iter()
            .find(|branch| branch.name == MAIN)
            .and_then(|branch| branch.commit_id))
    }

    /// Whether the commit `commit_id` is from before the Views. Most are not, so it reads only the
    /// records that say so, those of the Views and their View Overrides among them, and loads no
    /// state.
    pub(crate) fn lacks_views(
        &self,
        folder: &Path,
        commit_id: &str,
    ) -> Result<bool, OrchestratorError> {
        let version_control = self.version_control.as_ref();
        let mut texts: Vec<(PathBuf, Option<String>)> = Vec::new();
        for path in RECORDS {
            let text = version_control
                .file_at_commit(folder, commit_id, path)
                .map_err(version_control_error)?;
            texts.push((PathBuf::from(path), text));
        }
        let views = version_control
            .files_in_folders(folder, &[commit_id.to_string()], "views", "")
            .map_err(version_control_error)?;
        for text in views
            .into_iter()
            .filter_map(|view| String::from_utf8(view).ok())
        {
            let id = serde_json::from_str::<Value>(&text)
                .ok()
                .and_then(|view| Some(view.get("id")?.as_str()?.to_string()));
            let Some(id) = id else { continue };
            let folder_of_view = format!("views/{id}");
            let overrides = version_control
                .files_in_folders(
                    folder,
                    &[commit_id.to_string()],
                    &folder_of_view,
                    "overrides",
                )
                .map_err(version_control_error)?;
            texts.push((
                PathBuf::from(format!("{folder_of_view}/view.json")),
                Some(text),
            ));
            // Only their content counts, so any name does.
            for (index, view_override) in overrides.into_iter().enumerate() {
                if let Ok(view_override) = String::from_utf8(view_override) {
                    let path = format!("{folder_of_view}/overrides/{index}.json");
                    texts.push((PathBuf::from(path), Some(view_override)));
                }
            }
        }
        Ok(needs_view_migration(
            &ProjectSnapshot::empty(folder).as_loaded_from(folder, &texts),
        ))
    }

    /// The current branch of `folder` if its last commit is from before the Views and it has
    /// Working Changes: it waits for the question. An error if version control cannot say whether
    /// it waits (#678).
    pub(crate) fn views_waiting(&self, folder: &Path) -> Result<Option<String>, OrchestratorError> {
        let version_control = self.version_control.as_ref();
        let current = version_control
            .current_branch(folder)
            .map_err(version_control_error)?;
        let Some(current) = current else {
            return Ok(None);
        };
        let Some(tip) = branch_tip(version_control, folder, &current)? else {
            return Ok(None);
        };
        let waits = self.lacks_views(folder, &tip)? && self.has_blocking_working_changes(folder)?;
        Ok(waits.then_some(current))
    }

    /// `checked`, the project folder being opened, with its Views in place if it has no commit
    /// yet; otherwise it stays as it is, without being validated again. If they cannot be written,
    /// the project opens without them, as it does while its CAD Attributes could not be completed:
    /// the supplied Umbau-Filters name Line Types.
    pub(crate) fn migrate_views_without_commit(&self, checked: CheckedSnapshot) -> CheckedSnapshot {
        let snapshot = &checked.snapshot;
        if !needs_view_migration(snapshot)
            || snapshot
                .record(CadAttributeKind::LineType.record_path())
                .is_none()
            || !matches!(self.version_control.head_commit(snapshot.root()), Ok(None))
        {
            return checked;
        }
        match migrate_views_in_folder(snapshot) {
            Ok(Some(migrated)) => {
                let scheme = self.kept_id_scheme(snapshot);
                self.checked(migrated.with_optional_id_scheme(scheme))
            }
            // The kernel took back what it had written.
            Ok(None) | Err(_) => checked,
        }
    }

    /// Finishes a migration of the current branch that broke off after its commit, before the
    /// files of the project folder followed: they would show as Working Changes that take the
    /// migration back. Only if the Working Changes are exactly the files of that commit, each as
    /// the commit before has it, so that no change of the user gets lost.
    pub(crate) fn finish_interrupted_migration(
        &self,
        folder: &Path,
    ) -> Result<(), OrchestratorError> {
        let version_control = self.version_control.as_ref();
        let changed = version_control
            .changed_files(folder)
            .map_err(version_control_error)?;
        if changed.iter().all(comes_along) {
            return Ok(());
        }
        let Some(tip) = version_control
            .head_commit(folder)
            .map_err(version_control_error)?
        else {
            return Ok(());
        };
        let parent = version_control
            .history(folder, 0, NEWEST_COMMITS)
            .map_err(version_control_error)?
            .into_iter()
            .find(|commit| commit.id == tip)
            .filter(|commit| commit.title == MIGRATED)
            .and_then(|commit| commit.parents.into_iter().next());
        let Some(parent) = parent else {
            return Ok(());
        };
        let before = self.commit_records(folder, &parent)?;
        let after = self.commit_records(folder, &tip)?;
        let committed: BTreeSet<String> = before
            .records()
            .iter()
            .chain(after.records())
            .map(ProjectRecord::relative_path)
            .filter(|path| {
                before.record(path).map(ProjectRecord::text)
                    != after.record(path).map(ProjectRecord::text)
            })
            .map(format_project_record_path)
            .collect();
        let in_folder: BTreeSet<String> = changed
            .iter()
            .filter(|file| !comes_along(file))
            .map(|file| file.path.clone())
            .collect();
        let is_as_before = |path: &String| {
            std::fs::read_to_string(folder.join(path)).ok().as_deref()
                == before.record(path).map(ProjectRecord::text)
        };
        if in_folder == committed && committed.iter().all(is_as_before) {
            self.discard_working_changes(folder, &changed)?;
        }
        Ok(())
    }
}
