//! Real Git whose reading of the current branch fails when a test says so (#678), as a short
//! lock of a file in `.git` makes it fail.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use version_control::{
    BranchInfo, ChangedFile, CommitDifference, CommitInfo, RemoteAccess, RepositorySetup, Upstream,
    VersionControl, VersionControlError,
};
use version_control_git::GitVersionControl;

/// What [`UnreadableBranch`] reports as the reason of the version control.
pub const UNREADABLE: &str = "failed to open file HEAD";

/// Says for each reading of the current branch whether it fails.
type Fails = Box<dyn FnMut() -> bool + Send>;

/// [`GitVersionControl`] whose `current_branch` fails as [`Self::fails_when`] says; everything
/// else is passed on. Clones share it, so a test keeps a clone of the one it gives to the
/// orchestrator.
#[derive(Clone)]
pub struct UnreadableBranch {
    fails: Arc<Mutex<Fails>>,
    changes_fail: Arc<AtomicBool>,
}

impl UnreadableBranch {
    /// Reads the branch until told otherwise.
    pub fn new() -> Self {
        Self {
            fails: Arc::new(Mutex::new(Box::new(|| false))),
            changes_fail: Arc::default(),
        }
    }

    /// From now on the branch cannot be read each time `fails` says so.
    pub fn fails_when(&self, fails: impl FnMut() -> bool + Send + 'static) {
        *self.fails.lock().unwrap() = Box::new(fails);
    }

    /// The next reading of the branch fails, those after it do not.
    pub fn fails_once(&self) {
        let mut next = true;
        self.fails_when(move || std::mem::take(&mut next));
    }

    /// Only the reading `number` from now on fails, counted from 0. Says afterwards whether there
    /// was one.
    pub fn fails_at(&self, number: usize) -> Arc<AtomicBool> {
        let failed = Arc::new(AtomicBool::new(false));
        let says = failed.clone();
        let mut readings = 0;
        self.fails_when(move || {
            let fails = readings == number;
            readings += 1;
            if fails {
                says.store(true, Ordering::Relaxed);
            }
            fails
        });
        failed
    }

    /// Whether the Working Changes cannot be read from now on, while the branch can.
    pub fn changes_fail(&self, fail: bool) {
        self.changes_fail.store(fail, Ordering::Relaxed);
    }

    /// The branch can be read again.
    pub fn is_readable_again(&self) {
        self.fails_when(|| false);
    }
}

/// Passes the methods on to [`GitVersionControl`].
macro_rules! passed_on {
    ($(fn $name:ident($($argument:ident: $kind:ty),*) -> $result:ty;)*) => {
        $(fn $name(&self, $($argument: $kind),*) -> $result {
            GitVersionControl.$name($($argument),*)
        })*
    };
}

impl VersionControl for UnreadableBranch {
    fn current_branch(&self, project_folder: &Path) -> Result<Option<String>, VersionControlError> {
        if (self.fails.lock().unwrap())() {
            return Err(VersionControlError::Branch {
                folder: project_folder.to_path_buf(),
                message: UNREADABLE.to_string(),
            });
        }
        GitVersionControl.current_branch(project_folder)
    }

    fn changed_files(
        &self,
        project_folder: &Path,
    ) -> Result<Vec<ChangedFile>, VersionControlError> {
        if self.changes_fail.load(Ordering::Relaxed) {
            return Err(VersionControlError::WorkingChanges {
                folder: project_folder.to_path_buf(),
                message: UNREADABLE.to_string(),
            });
        }
        GitVersionControl.changed_files(project_folder)
    }

    passed_on! {
        fn ensure_repository(project_folder: &Path) -> Result<RepositorySetup, VersionControlError>;
        fn has_working_changes(project_folder: &Path) -> Result<bool, VersionControlError>;
        fn commit(project_folder: &Path, message: &str) -> Result<String, VersionControlError>;
        fn commit_file(project_folder: &Path, message: &str, path: &str) -> Result<String, VersionControlError>;
        fn file_at_commit(project_folder: &Path, commit_id: &str, path: &str) -> Result<Option<String>, VersionControlError>;
        fn files_in_folders(project_folder: &Path, commit_ids: &[String], parent: &str, name_prefix: &str) -> Result<Vec<Vec<u8>>, VersionControlError>;
        fn author_name(project_folder: &Path) -> Result<Option<String>, VersionControlError>;
        fn head_commit(project_folder: &Path) -> Result<Option<String>, VersionControlError>;
        fn write_commit_to(project_folder: &Path, commit_id: &str, target_folder: &Path) -> Result<(), VersionControlError>;
        fn differences_of_commit(project_folder: &Path, commit_id: &str, files: &[(String, &[u8])], wanted: &dyn Fn(&str) -> bool) -> Result<Vec<CommitDifference>, VersionControlError>;
        fn branches(project_folder: &Path) -> Result<Vec<BranchInfo>, VersionControlError>;
        fn remote_only_branches(project_folder: &Path) -> Result<Vec<BranchInfo>, VersionControlError>;
        fn create_branch(project_folder: &Path, name: &str, start_commit: Option<&str>) -> Result<(), VersionControlError>;
        fn switch_branch(project_folder: &Path, name: &str) -> Result<(), VersionControlError>;
        fn history(project_folder: &Path, offset: usize, limit: usize) -> Result<Vec<CommitInfo>, VersionControlError>;
        fn discard_working_changes(project_folder: &Path) -> Result<(), VersionControlError>;
        fn delete_branch(project_folder: &Path, name: &str) -> Result<(), VersionControlError>;
        fn unmerged_commits(project_folder: &Path, name: &str) -> Result<usize, VersionControlError>;
        fn merge_base(project_folder: &Path, left: &str, right: &str) -> Result<Option<String>, VersionControlError>;
        fn merge_commit(project_folder: &Path, message: &str, other_parent: &str) -> Result<String, VersionControlError>;
        fn remote_address(project_folder: &Path) -> Result<Option<String>, VersionControlError>;
        fn set_remote_address(project_folder: &Path, address: &str) -> Result<(), VersionControlError>;
        fn remote_branches(address: &str, access: Option<&RemoteAccess>) -> Result<Vec<String>, VersionControlError>;
        fn fetch(project_folder: &Path, access: Option<&RemoteAccess>) -> Result<(), VersionControlError>;
        fn push(project_folder: &Path, name: &str, access: Option<&RemoteAccess>) -> Result<(), VersionControlError>;
        fn clone_repository(address: &str, folder: &Path, access: Option<&RemoteAccess>) -> Result<(), VersionControlError>;
        fn upstream(project_folder: &Path, name: &str) -> Result<Option<Upstream>, VersionControlError>;
        fn upstream_commit(project_folder: &Path, name: &str) -> Result<Option<String>, VersionControlError>;
        fn fast_forward(project_folder: &Path, commit_id: &str) -> Result<(), VersionControlError>;
        fn creation_times(project_folder: &Path, base_commit: &str, tip_commit: &str, records: &[(String, String)]) -> Result<Vec<Option<i64>>, VersionControlError>;
        fn commit_files_to_branch(project_folder: &Path, branch: &str, message: &str, files: &[(String, Option<String>)]) -> Result<String, VersionControlError>;
        fn reset_branch(project_folder: &Path, commit_id: &str) -> Result<(), VersionControlError>;
    }
}
