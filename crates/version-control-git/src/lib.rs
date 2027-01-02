//! Local Git for the Git Integration: [`GitVersionControl`] implements
//! [`VersionControl`] with libgit2 through `git2`, bundled and linked statically, so the
//! user's machine needs no Git installation (ADR 0003). No type of `git2` leaves this
//! crate; errors pass on as text in [`VersionControlError`].

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

use git2::build::{CheckoutBuilder, RepoBuilder};
use git2::{
    Branch, BranchType, Commit, Cred, Direction, ErrorClass, ErrorCode, FetchOptions, Index,
    IndexAddOption, IndexEntry, IndexTime, ObjectType, Oid, PushOptions, Remote, RemoteCallbacks,
    RemoteConnection, Repository, RepositoryInitOptions, RepositoryOpenFlags, Signature, Sort,
    Status, StatusOptions, Tree, TreeWalkMode, TreeWalkResult,
};
use version_control::{
    BranchInfo, ChangedFile, CommitDifference, CommitInfo, RemoteAccess, RepositorySetup, Upstream,
    VersionControl, VersionControlError, parse_commit_message,
};

/// Default branch of a new repository, as on GitHub (M9).
const DEFAULT_BRANCH: &str = "main";

/// Line of `.gitignore` that keeps derived outputs out of every Model Commit; the Project
/// Kernel skips `.cache/` at any depth, and so does this pattern.
const CACHE_PATTERN: &str = ".cache/";

/// Settings of the Git configuration that name the author of a commit.
const USER_NAME: &str = "user.name";
const USER_EMAIL: &str = "user.email";

/// Prefix of the reference of a local branch.
const BRANCH_REFERENCE: &str = "refs/heads/";

/// Name of the Remote of a project (#405), as Git names the one a clone comes from.
const REMOTE: &str = "origin";

/// Version control of a project folder as a local Git repository.
#[derive(Debug, Default, Clone, Copy)]
pub struct GitVersionControl;

impl VersionControl for GitVersionControl {
    fn ensure_repository(
        &self,
        project_folder: &Path,
    ) -> Result<RepositorySetup, VersionControlError> {
        let error = |message: String| VersionControlError::Repository {
            folder: project_folder.to_path_buf(),
            message,
        };

        match open_own_repository(project_folder) {
            Ok(_) => return Ok(RepositorySetup::Existing),
            Err(open_error) if open_error.code() == ErrorCode::NotFound => {}
            Err(open_error) => return Err(error(open_error.message().to_string())),
        }

        let mut options = RepositoryInitOptions::new();
        options
            .initial_head(DEFAULT_BRANCH)
            .no_reinit(true)
            .mkpath(false)
            // No hooks or other templates from the machine's Git installation.
            .external_template(false);
        Repository::init_opts(project_folder, &options)
            .map_err(|init_error| error(init_error.message().to_string()))?;
        ignore_cache(project_folder).map_err(|io_error| error(io_error.to_string()))?;
        Ok(RepositorySetup::Created)
    }

    fn has_working_changes(&self, project_folder: &Path) -> Result<bool, VersionControlError> {
        Ok(!self.changed_files(project_folder)?.is_empty())
    }

    fn changed_files(
        &self,
        project_folder: &Path,
    ) -> Result<Vec<ChangedFile>, VersionControlError> {
        let repository = open_repository(project_folder)?;
        let mut options = StatusOptions::new();
        options
            .include_untracked(true)
            // Every file on its own, so a folder of only ignored files is no change.
            .recurse_untracked_dirs(true)
            .include_ignored(false);
        let statuses = repository.statuses(Some(&mut options)).map_err(|error| {
            VersionControlError::WorkingChanges {
                folder: project_folder.to_path_buf(),
                message: error.message().to_string(),
            }
        })?;
        let mut files: Vec<ChangedFile> = statuses
            .iter()
            .map(|entry| ChangedFile {
                path: String::from_utf8_lossy(entry.path_bytes()).into_owned(),
                new: entry
                    .status()
                    .intersects(Status::WT_NEW | Status::INDEX_NEW),
            })
            .collect();
        files.sort_by(|left, right| left.path.cmp(&right.path));
        Ok(files)
    }

    fn commit(&self, project_folder: &Path, message: &str) -> Result<String, VersionControlError> {
        commit_folder(project_folder, message, None, None)
    }

    fn commit_file(
        &self,
        project_folder: &Path,
        message: &str,
        path: &str,
    ) -> Result<String, VersionControlError> {
        commit_folder(project_folder, message, None, Some(path))
    }

    fn file_at_commit(
        &self,
        project_folder: &Path,
        commit_id: &str,
        path: &str,
    ) -> Result<Option<String>, VersionControlError> {
        let failed = |message: String| VersionControlError::CommitState {
            commit_id: commit_id.to_string(),
            message,
        };
        let git_failed = |error: git2::Error| failed(error.message().to_string());
        let repository = open_repository(project_folder)?;
        let tree = repository
            .find_commit(Oid::from_str(commit_id).map_err(git_failed)?)
            .and_then(|commit| commit.tree())
            .map_err(git_failed)?;
        let entry = match tree.get_path(Path::new(path)) {
            Ok(entry) => entry,
            Err(error) if error.code() == ErrorCode::NotFound => return Ok(None),
            Err(error) => return Err(git_failed(error)),
        };
        let blob = entry
            .to_object(&repository)
            .and_then(|object| object.peel_to_blob())
            .map_err(git_failed)?;
        Ok(Some(String::from_utf8_lossy(blob.content()).into_owned()))
    }

    fn files_in_folders(
        &self,
        project_folder: &Path,
        commit_ids: &[String],
        parent: &str,
        name_prefix: &str,
    ) -> Result<Vec<Vec<u8>>, VersionControlError> {
        let repository = open_repository(project_folder)?;
        // Branches share most of their folders and files: Git gives the same ones the same ID.
        let mut seen = BTreeSet::new();
        let mut contents = Vec::new();
        for commit_id in commit_ids {
            let failed = |error: git2::Error| VersionControlError::CommitState {
                commit_id: commit_id.clone(),
                message: error.message().to_string(),
            };
            let tree = repository
                .find_commit(Oid::from_str(commit_id).map_err(failed)?)
                .and_then(|commit| commit.tree())
                .map_err(failed)?;
            let Some(parent) = tree
                .get_path(Path::new(parent))
                .ok()
                .filter(|entry| entry.kind() == Some(ObjectType::Tree))
            else {
                continue;
            };
            if !seen.insert(parent.id()) {
                continue;
            }
            for folder in &repository.find_tree(parent.id()).map_err(failed)? {
                if folder.kind() != Some(ObjectType::Tree)
                    || !folder.name_bytes().starts_with(name_prefix.as_bytes())
                    || !seen.insert(folder.id())
                {
                    continue;
                }
                for file in &repository.find_tree(folder.id()).map_err(failed)? {
                    if file.kind() == Some(ObjectType::Blob) && seen.insert(file.id()) {
                        let blob = repository.find_blob(file.id()).map_err(failed)?;
                        contents.push(blob.content().to_vec());
                    }
                }
            }
        }
        Ok(contents)
    }

    fn author_name(&self, project_folder: &Path) -> Result<Option<String>, VersionControlError> {
        let repository = open_repository(project_folder)?;
        let failed = commit_failed(project_folder);
        let config = repository.config().map_err(failed)?;
        setting(&config, USER_NAME).map_err(failed)
    }

    fn head_commit(&self, project_folder: &Path) -> Result<Option<String>, VersionControlError> {
        let repository = open_repository(project_folder)?;
        let error = |error: git2::Error| VersionControlError::Repository {
            folder: project_folder.to_path_buf(),
            message: error.message().to_string(),
        };
        match repository.head() {
            Ok(head) => Ok(Some(head.peel_to_commit().map_err(error)?.id().to_string())),
            // Before the first commit, HEAD names a branch without commits.
            Err(head_error) if head_error.code() == ErrorCode::UnbornBranch => Ok(None),
            Err(head_error) => Err(error(head_error)),
        }
    }

    fn write_commit_to(
        &self,
        project_folder: &Path,
        commit_id: &str,
        target_folder: &Path,
    ) -> Result<(), VersionControlError> {
        let failed = |message: String| VersionControlError::CommitState {
            commit_id: commit_id.to_string(),
            message,
        };
        let git_failed = |error: git2::Error| failed(error.message().to_string());
        let repository = open_repository(project_folder)?;
        let tree = repository
            .find_commit(Oid::from_str(commit_id).map_err(git_failed)?)
            .and_then(|commit| commit.tree())
            .map_err(git_failed)?;
        fs::create_dir_all(target_folder).map_err(|error| failed(error.to_string()))?;
        // Every blob of the tree, below the folders it lies in; the walk gives each entry with
        // the path of its parent folder, joined with `/` and ending in one.
        let mut written = Ok(());
        tree.walk(TreeWalkMode::PreOrder, |parent, entry| {
            if entry.kind() != Some(ObjectType::Blob) {
                return TreeWalkResult::Ok;
            }
            let path = target_folder
                .join(parent)
                .join(String::from_utf8_lossy(entry.name_bytes()).as_ref());
            written = entry
                .to_object(&repository)
                .and_then(|object| object.peel_to_blob())
                .map_err(git_failed)
                .and_then(|blob| {
                    path.parent()
                        .map_or(Ok(()), fs::create_dir_all)
                        .and_then(|()| fs::write(&path, blob.content()))
                        .map_err(|error| failed(error.to_string()))
                });
            if written.is_ok() {
                TreeWalkResult::Ok
            } else {
                TreeWalkResult::Abort
            }
        })
        .or_else(|error| match &written {
            // The walk stopped at a file that could not be written; that error says why.
            Err(_) => Ok(()),
            Ok(()) => Err(git_failed(error)),
        })?;
        written
    }

    fn differences_of_commit(
        &self,
        project_folder: &Path,
        commit_id: &str,
        files: &[(String, &[u8])],
        wanted: &dyn Fn(&str) -> bool,
    ) -> Result<Vec<CommitDifference>, VersionControlError> {
        let failed = |error: git2::Error| VersionControlError::CommitState {
            commit_id: commit_id.to_string(),
            message: error.message().to_string(),
        };
        let repository = open_repository(project_folder)?;
        let mut differences = Vec::new();
        repository
            .find_commit(Oid::from_str(commit_id).map_err(failed)?)
            .and_then(|commit| commit.tree())
            .and_then(|tree| {
                GivenFolder::of(files)?.differences_of(
                    &repository,
                    &tree,
                    "",
                    wanted,
                    &mut differences,
                )
            })
            .map_err(failed)?;
        differences.sort_by(|left, right| left.path.cmp(&right.path));
        Ok(differences)
    }

    fn current_branch(&self, project_folder: &Path) -> Result<Option<String>, VersionControlError> {
        let repository = open_repository(project_folder)?;
        current_branch(&repository).map_err(branch_failed(project_folder))
    }

    fn branches(&self, project_folder: &Path) -> Result<Vec<BranchInfo>, VersionControlError> {
        let failed = branch_failed(project_folder);
        let repository = open_repository(project_folder)?;
        let mut branches = Vec::new();
        for entry in repository
            .branches(Some(BranchType::Local))
            .map_err(failed)?
        {
            let (branch, _) = entry.map_err(failed)?;
            branches.push(BranchInfo {
                name: branch_name(&branch).map_err(failed)?,
                commit_id: Some(
                    branch
                        .get()
                        .peel_to_commit()
                        .map_err(failed)?
                        .id()
                        .to_string(),
                ),
                is_current: branch.is_head(),
            });
        }
        // Before its first commit, the current branch has no reference yet.
        if let Some(current) = current_branch(&repository).map_err(failed)?
            && !branches.iter().any(|branch| branch.name == current)
        {
            branches.push(BranchInfo {
                name: current,
                commit_id: None,
                is_current: true,
            });
        }
        branches.sort_by(|left, right| left.name.cmp(&right.name));
        Ok(branches)
    }

    fn remote_only_branches(
        &self,
        project_folder: &Path,
    ) -> Result<Vec<BranchInfo>, VersionControlError> {
        let failed = branch_failed(project_folder);
        let repository = open_repository(project_folder)?;
        let prefix = format!("{REMOTE}/");
        let mut branches = Vec::new();
        for entry in repository
            .branches(Some(BranchType::Remote))
            .map_err(failed)?
        {
            let (branch, _) = entry.map_err(failed)?;
            let full_name = branch_name(&branch).map_err(failed)?;
            // `origin/HEAD` is the standard branch of the Remote, not a branch of its own.
            let Some(name) = full_name
                .strip_prefix(&prefix)
                .filter(|name| *name != "HEAD")
            else {
                continue;
            };
            if find_branch(&repository, name).map_err(failed)?.is_some() {
                continue;
            }
            branches.push(BranchInfo {
                name: name.to_string(),
                commit_id: Some(
                    branch
                        .get()
                        .peel_to_commit()
                        .map_err(failed)?
                        .id()
                        .to_string(),
                ),
                is_current: false,
            });
        }
        branches.sort_by(|left, right| left.name.cmp(&right.name));
        Ok(branches)
    }

    fn create_branch(
        &self,
        project_folder: &Path,
        name: &str,
        start_commit: Option<&str>,
    ) -> Result<(), VersionControlError> {
        let failed = branch_failed(project_folder);
        check_branch_name(name).map_err(|reason| VersionControlError::BranchName {
            name: name.to_string(),
            reason: reason.to_string(),
        })?;
        let repository = open_repository(project_folder)?;
        if find_branch(&repository, name).map_err(failed)?.is_some() {
            return Err(VersionControlError::BranchExists {
                name: name.to_string(),
            });
        }
        let start = match start_commit {
            Some(commit_id) => repository
                .find_commit(Oid::from_str(commit_id).map_err(failed)?)
                .map_err(failed)?,
            None => head_commit(&repository)
                .map_err(failed)?
                .ok_or(VersionControlError::NoCommitYet)?,
        };
        repository.branch(name, &start, false).map_err(failed)?;
        Ok(())
    }

    fn switch_branch(&self, project_folder: &Path, name: &str) -> Result<(), VersionControlError> {
        let failed = branch_failed(project_folder);
        let repository = open_repository(project_folder)?;
        let branch = match find_branch(&repository, name).map_err(failed)? {
            Some(branch) => branch,
            None => track_remote_branch(&repository, name)
                .map_err(failed)?
                .ok_or_else(|| VersionControlError::BranchMissing {
                    name: name.to_string(),
                })?,
        };
        if branch.is_head() {
            return Ok(());
        }
        let target = branch.get().peel_to_commit().map_err(failed)?;
        let current = head_commit(&repository).map_err(failed)?;
        if current.as_ref().map(Commit::id) != Some(target.id()) {
            // A changed or deleted file of the last commit blocks, and so does a new file
            // the other branch has as well; other new files come along.
            let target_tree = target.tree().map_err(failed)?;
            if self
                .changed_files(project_folder)?
                .iter()
                .any(|file| !file.new || target_tree.get_path(Path::new(&file.path)).is_ok())
            {
                return Err(VersionControlError::WorkingChangesBlockSwitch {
                    branch: name.to_string(),
                });
            }
            // Safe: it only replaces and removes files of the last commit; new files and
            // ignored files like `.cache/` stay. Without filters, every file is
            // written word for word as the commit has it (as `write_commit_to` does), also
            // where the machine's Git configuration converts line ends.
            repository
                .checkout_tree(
                    target.as_object(),
                    Some(CheckoutBuilder::new().safe().disable_filters(true)),
                )
                .map_err(failed)?;
        }
        repository
            .set_head(&format!("{BRANCH_REFERENCE}{name}"))
            .map_err(failed)
    }

    fn history(
        &self,
        project_folder: &Path,
        offset: usize,
        limit: usize,
    ) -> Result<Vec<CommitInfo>, VersionControlError> {
        let failed = branch_failed(project_folder);
        let repository = open_repository(project_folder)?;
        // The names of the branches at their commits. Ordered maps (#453): the walk starts at
        // their commits in this order, and among commits of the same second (Git keeps whole
        // seconds) on branches of their own, that order decides; a `HashMap` would give
        // another one at every call.
        let mut branch_names: BTreeMap<Oid, Vec<String>> = BTreeMap::new();
        for entry in repository
            .branches(Some(BranchType::Local))
            .map_err(failed)?
        {
            let (branch, _) = entry.map_err(failed)?;
            branch_names
                .entry(branch.get().peel_to_commit().map_err(failed)?.id())
                .or_default()
                .push(branch_name(&branch).map_err(failed)?);
        }
        // And those of the remote-tracking branches (#405), whose commits a Fetch brought.
        let mut remote_names: BTreeMap<Oid, Vec<String>> = BTreeMap::new();
        for entry in repository
            .branches(Some(BranchType::Remote))
            .map_err(failed)?
        {
            let (branch, _) = entry.map_err(failed)?;
            // `origin/HEAD` names no branch of its own, only the default one.
            let Ok(commit) = branch.get().peel_to_commit() else {
                continue;
            };
            if branch.get().symbolic_target().is_none() {
                remote_names
                    .entry(commit.id())
                    .or_default()
                    .push(branch_name(&branch).map_err(failed)?);
            }
        }
        let mut walk = repository.revwalk().map_err(failed)?;
        walk.set_sorting(Sort::TOPOLOGICAL | Sort::TIME)
            .map_err(failed)?;
        for oid in branch_names.keys().chain(remote_names.keys()) {
            walk.push(*oid).map_err(failed)?;
        }
        let mut commits = Vec::new();
        for oid in walk.skip(offset).take(limit) {
            let commit = repository
                .find_commit(oid.map_err(failed)?)
                .map_err(failed)?;
            let message = parse_commit_message(&String::from_utf8_lossy(commit.message_bytes()));
            let mut branches = branch_names.remove(&commit.id()).unwrap_or_default();
            branches.sort();
            let mut remote_branches = remote_names.remove(&commit.id()).unwrap_or_default();
            remote_branches.sort();
            commits.push(CommitInfo {
                id: commit.id().to_string(),
                parents: commit.parent_ids().map(|id| id.to_string()).collect(),
                title: message.title,
                description: message.description,
                warnings: message.warnings,
                author: String::from_utf8_lossy(commit.author().name_bytes()).into_owned(),
                time: commit.time().seconds(),
                branches,
                remote_branches,
            });
        }
        Ok(commits)
    }

    fn discard_working_changes(&self, project_folder: &Path) -> Result<(), VersionControlError> {
        let failed = branch_failed(project_folder);
        let repository = open_repository(project_folder)?;
        let Some(head) = head_commit(&repository).map_err(failed)? else {
            return Ok(());
        };
        // Like `git reset --hard` plus `git clean -d`: tracked files are written as the commit
        // has them (without filters, as a switch does), untracked ones are removed. Ignored
        // files, `.cache/` among them, are neither: `remove_ignored` stays off.
        repository
            .checkout_tree(
                head.as_object(),
                Some(
                    CheckoutBuilder::new()
                        .force()
                        .remove_untracked(true)
                        .disable_filters(true),
                ),
            )
            .map_err(failed)
    }

    fn delete_branch(&self, project_folder: &Path, name: &str) -> Result<(), VersionControlError> {
        let failed = branch_failed(project_folder);
        let repository = open_repository(project_folder)?;
        let Some(mut branch) = find_branch(&repository, name).map_err(failed)? else {
            return Err(VersionControlError::BranchMissing {
                name: name.to_string(),
            });
        };
        if branch.is_head() {
            return Err(VersionControlError::BranchIsCurrent {
                name: name.to_string(),
            });
        }
        branch.delete().map_err(failed)
    }

    fn unmerged_commits(
        &self,
        project_folder: &Path,
        name: &str,
    ) -> Result<usize, VersionControlError> {
        let failed = branch_failed(project_folder);
        let repository = open_repository(project_folder)?;
        let Some(branch) = find_branch(&repository, name).map_err(failed)? else {
            return Err(VersionControlError::BranchMissing {
                name: name.to_string(),
            });
        };
        let mut walk = repository.revwalk().map_err(failed)?;
        walk.push(branch.get().peel_to_commit().map_err(failed)?.id())
            .map_err(failed)?;
        // What the other branches reach does not count; `hide` takes their ancestors out too.
        for entry in repository
            .branches(Some(BranchType::Local))
            .map_err(failed)?
        {
            let (other, _) = entry.map_err(failed)?;
            if branch_name(&other).map_err(failed)? != name {
                walk.hide(other.get().peel_to_commit().map_err(failed)?.id())
                    .map_err(failed)?;
            }
        }
        Ok(walk.count())
    }

    fn merge_base(
        &self,
        project_folder: &Path,
        left: &str,
        right: &str,
    ) -> Result<Option<String>, VersionControlError> {
        let failed = branch_failed(project_folder);
        let repository = open_repository(project_folder)?;
        let left = Oid::from_str(left).map_err(failed)?;
        let right = Oid::from_str(right).map_err(failed)?;
        match repository.merge_base(left, right) {
            Ok(base) => Ok(Some(base.to_string())),
            Err(error) if error.code() == ErrorCode::NotFound => Ok(None),
            Err(error) => Err(failed(error)),
        }
    }

    fn merge_commit(
        &self,
        project_folder: &Path,
        message: &str,
        other_parent: &str,
    ) -> Result<String, VersionControlError> {
        commit_folder(project_folder, message, Some(other_parent), None)
    }

    fn remote_address(&self, project_folder: &Path) -> Result<Option<String>, VersionControlError> {
        let repository = open_repository(project_folder)?;
        Ok(find_remote(&repository)
            .map_err(remote_failed)?
            .and_then(|remote| remote.url().map(str::to_string)))
    }

    fn set_remote_address(
        &self,
        project_folder: &Path,
        address: &str,
    ) -> Result<(), VersionControlError> {
        let repository = open_repository(project_folder)?;
        if find_remote(&repository).map_err(remote_failed)?.is_some() {
            repository.remote_set_url(REMOTE, address)
        } else {
            repository.remote(REMOTE, address).map(drop)
        }
        .map_err(remote_failed)
    }

    fn remote_branches(
        &self,
        address: &str,
        access: Option<&RemoteAccess>,
    ) -> Result<Vec<String>, VersionControlError> {
        // libgit2 lists the branches of an empty repository at a local path as no list at all,
        // which `Remote::list` of git2 0.20 cannot take (it panics); such a repository is
        // read directly, as the local transport would.
        if let Ok(local) = Repository::open(address) {
            let mut names = Vec::new();
            for entry in local
                .branches(Some(BranchType::Local))
                .map_err(remote_failed)?
            {
                names.push(branch_name(&entry.map_err(remote_failed)?.0).map_err(remote_failed)?);
            }
            names.sort();
            return Ok(names);
        }
        let mut remote = Remote::create_detached(address).map_err(remote_failed)?;
        let connection = remote
            .connect_auth(Direction::Fetch, Some(callbacks(access)), None)
            .map_err(connection_failed)?;
        let mut names = connection
            .list()
            .map_err(remote_failed)?
            .iter()
            .filter_map(|head| head.name().strip_prefix(BRANCH_REFERENCE))
            .map(str::to_string)
            .collect::<Vec<_>>();
        names.sort();
        Ok(names)
    }

    fn fetch(
        &self,
        project_folder: &Path,
        access: Option<&RemoteAccess>,
    ) -> Result<(), VersionControlError> {
        let repository = open_repository(project_folder)?;
        let mut remote = origin(&repository)?;
        let mut connection = connect(&mut remote, Direction::Fetch, access)?;
        // The refspecs of `origin`: every branch to `refs/remotes/origin/`.
        connection
            .remote()
            .fetch(
                &[] as &[&str],
                Some(FetchOptions::new().remote_callbacks(callbacks(access))),
                None,
            )
            .map_err(exchange_failed)
    }

    fn push(
        &self,
        project_folder: &Path,
        name: &str,
        access: Option<&RemoteAccess>,
    ) -> Result<(), VersionControlError> {
        let repository = open_repository(project_folder)?;
        let mut remote = origin(&repository)?;
        let Some(mut branch) =
            find_branch(&repository, name).map_err(branch_failed(project_folder))?
        else {
            return Err(VersionControlError::BranchMissing {
                name: name.to_string(),
            });
        };
        let mut connection = connect(&mut remote, Direction::Push, access)?;
        // Without a leading `+`: never forced.
        let refspec = format!("{BRANCH_REFERENCE}{name}:{BRANCH_REFERENCE}{name}");
        let rejected = std::cell::RefCell::new(None);
        let mut push_callbacks = callbacks(access);
        push_callbacks.push_update_reference(|_, status| {
            if let Some(reason) = status {
                *rejected.borrow_mut() = Some(reason.to_string());
            }
            Ok(())
        });
        connection
            .remote()
            .push(
                &[refspec.as_str()],
                Some(PushOptions::new().remote_callbacks(push_callbacks)),
            )
            .map_err(|error| match error.code() {
                ErrorCode::NotFastForward => VersionControlError::PushNotFastForward,
                _ => exchange_failed(error),
            })?;
        drop(connection);
        if let Some(reason) = rejected.into_inner() {
            return Err(VersionControlError::PushRejected { reason });
        }
        // The Push has set the remote-tracking branch, which becomes the Upstream.
        branch
            .set_upstream(Some(&format!("{REMOTE}/{name}")))
            .map_err(remote_failed)
    }

    fn clone_repository(
        &self,
        address: &str,
        folder: &Path,
        access: Option<&RemoteAccess>,
    ) -> Result<(), VersionControlError> {
        let mut fetch = FetchOptions::new();
        fetch.remote_callbacks(callbacks(access));
        RepoBuilder::new()
            .fetch_options(fetch)
            .clone(address, folder)
            .map(drop)
            // A refused access or permission (#410) first: libgit2 names it as an HTTP error.
            .map_err(|error| {
                refused(&error).unwrap_or_else(|| match (error.code(), error.class()) {
                    (ErrorCode::NotFound, _) | (_, ErrorClass::Net | ErrorClass::Http) => {
                        VersionControlError::RemoteUnreachable
                    }
                    _ => remote_failed(error),
                })
            })
    }

    fn upstream(
        &self,
        project_folder: &Path,
        name: &str,
    ) -> Result<Option<Upstream>, VersionControlError> {
        let failed = branch_failed(project_folder);
        let repository = open_repository(project_folder)?;
        let Some(branch) = find_branch(&repository, name).map_err(failed)? else {
            return Ok(None);
        };
        let upstream = match branch.upstream() {
            Ok(upstream) => upstream,
            Err(error) if error.code() == ErrorCode::NotFound => return Ok(None),
            Err(error) => return Err(failed(error)),
        };
        let local = branch.get().peel_to_commit().map_err(failed)?.id();
        let remote = upstream.get().peel_to_commit().map_err(failed)?.id();
        let (ahead, behind) = repository
            .graph_ahead_behind(local, remote)
            .map_err(failed)?;
        Ok(Some(Upstream {
            name: branch_name(&upstream).map_err(failed)?,
            ahead,
            behind,
        }))
    }

    fn upstream_commit(
        &self,
        project_folder: &Path,
        name: &str,
    ) -> Result<Option<String>, VersionControlError> {
        let failed = branch_failed(project_folder);
        let repository = open_repository(project_folder)?;
        let Some(branch) = find_branch(&repository, name).map_err(failed)? else {
            return Ok(None);
        };
        match branch.upstream() {
            Ok(upstream) => Ok(Some(
                upstream
                    .get()
                    .peel_to_commit()
                    .map_err(failed)?
                    .id()
                    .to_string(),
            )),
            Err(error) if error.code() == ErrorCode::NotFound => Ok(None),
            Err(error) => Err(failed(error)),
        }
    }

    fn fast_forward(
        &self,
        project_folder: &Path,
        commit_id: &str,
    ) -> Result<(), VersionControlError> {
        let failed = branch_failed(project_folder);
        let repository = open_repository(project_folder)?;
        let target = Oid::from_str(commit_id)
            .and_then(|id| repository.find_commit(id))
            .map_err(failed)?;
        let current = head_commit(&repository).map_err(failed)?;
        let refused = |message: &str| VersionControlError::Branch {
            folder: project_folder.to_path_buf(),
            message: message.to_string(),
        };
        let Some(current) = current else {
            return Err(refused("Der Branch hat noch keinen Commit."));
        };
        if current.id() == target.id() {
            return Ok(());
        }
        if !repository
            .graph_descendant_of(target.id(), current.id())
            .map_err(failed)?
        {
            return Err(refused(&format!(
                "Der Commit {commit_id} folgt nicht auf den letzten Commit des Branch."
            )));
        }
        // Safe, as on a switch: a changed file the commit changes too stops it before
        // anything is written; new files and `.cache/` stay.
        repository
            .checkout_tree(
                target.as_object(),
                Some(CheckoutBuilder::new().safe().disable_filters(true)),
            )
            .map_err(failed)?;
        // `head()` resolves to the current branch, which moves forward.
        repository
            .head()
            .and_then(|mut head| head.set_target(target.id(), "fast-forward"))
            .map(drop)
            .map_err(failed)
    }

    fn creation_times(
        &self,
        project_folder: &Path,
        base_commit: &str,
        tip_commit: &str,
        records: &[(String, String)],
    ) -> Result<Vec<Option<i64>>, VersionControlError> {
        let failed = branch_failed(project_folder);
        let repository = open_repository(project_folder)?;
        let mut walk = repository.revwalk().map_err(failed)?;
        // The oldest first: the first commit that has a record is the one that created it.
        walk.set_sorting(Sort::TOPOLOGICAL | Sort::TIME | Sort::REVERSE)
            .map_err(failed)?;
        walk.push(Oid::from_str(tip_commit).map_err(failed)?)
            .map_err(failed)?;
        walk.hide(Oid::from_str(base_commit).map_err(failed)?)
            .map_err(failed)?;
        let mut times = vec![None; records.len()];
        for oid in walk {
            if times.iter().all(Option::is_some) {
                break;
            }
            let commit = repository
                .find_commit(oid.map_err(failed)?)
                .map_err(failed)?;
            let tree = commit.tree().map_err(failed)?;
            for ((path, id), time) in records.iter().zip(&mut times) {
                if time.is_some() {
                    continue;
                }
                let entry = match tree.get_path(Path::new(path)) {
                    Ok(entry) => entry,
                    Err(error) if error.code() == ErrorCode::NotFound => continue,
                    Err(error) => return Err(failed(error)),
                };
                let blob = entry
                    .to_object(&repository)
                    .and_then(|object| object.peel_to_blob())
                    .map_err(failed)?;
                let quoted = format!("\"{id}\"");
                if String::from_utf8_lossy(blob.content()).contains(&quoted) {
                    *time = Some(commit.time().seconds());
                }
            }
        }
        Ok(times)
    }

    fn commit_files_to_branch(
        &self,
        project_folder: &Path,
        branch: &str,
        message: &str,
        files: &[(String, Option<String>)],
    ) -> Result<String, VersionControlError> {
        let failed = commit_failed(project_folder);
        let repository = open_repository(project_folder)?;
        let author = author(&repository, project_folder)?;
        let Some(found) = find_branch(&repository, branch).map_err(failed)? else {
            return Err(VersionControlError::BranchMissing {
                name: branch.to_string(),
            });
        };
        let parent = found.get().peel_to_commit().map_err(failed)?;
        // An index of its own in memory, so the index of the project folder stays as it is.
        let mut index = Index::new().map_err(failed)?;
        index
            .read_tree(&parent.tree().map_err(failed)?)
            .map_err(failed)?;
        for (path, text) in files {
            match text {
                Some(text) => {
                    let blob = repository.blob(text.as_bytes()).map_err(failed)?;
                    index.add(&file_entry(path, blob)).map_err(failed)?;
                }
                None => index.remove_path(Path::new(path)).map_err(failed)?,
            }
        }
        let tree = repository
            .find_tree(index.write_tree_to(&repository).map_err(failed)?)
            .map_err(failed)?;
        // For the current branch what is in the folder now, to put it back.
        let is_current = current_branch(&repository).map_err(failed)?.as_deref() == Some(branch);
        let before = is_current
            .then(|| files_in_folder(project_folder, files))
            .transpose()?;
        let reference = format!("{BRANCH_REFERENCE}{branch}");
        let id = repository
            .commit(
                Some(&reference),
                &author,
                &author,
                message,
                &tree,
                &[&parent],
            )
            .map_err(failed)?;
        if let Some(before) = before
            && let Err(error) = write_files_into_folder(&repository, project_folder, files)
        {
            // The files first: if the branch stays at the commit then, its files are exactly the
            // Working Changes, which a migration that broke off is known by.
            restore_files(project_folder, &before);
            let _ = repository.reference_matching(
                &reference,
                parent.id(),
                true,
                id,
                "commit withdrawn: files not written",
            );
            return Err(error);
        }
        Ok(id.to_string())
    }

    fn reset_branch(
        &self,
        project_folder: &Path,
        commit_id: &str,
    ) -> Result<(), VersionControlError> {
        let failed = branch_failed(project_folder);
        let repository = open_repository(project_folder)?;
        let target = Oid::from_str(commit_id)
            .and_then(|id| repository.find_commit(id))
            .map_err(failed)?;
        let Some(current) = head_commit(&repository).map_err(failed)? else {
            return Err(VersionControlError::Branch {
                folder: project_folder.to_path_buf(),
                message: "Der Branch hat noch keinen Commit.".to_string(),
            });
        };
        if current.id() == target.id() {
            return Ok(());
        }
        if !repository
            .graph_descendant_of(current.id(), target.id())
            .map_err(failed)?
        {
            return Err(VersionControlError::Branch {
                folder: project_folder.to_path_buf(),
                message: format!(
                    "Der Commit {commit_id} kommt nicht vor dem letzten Commit des Branch."
                ),
            });
        }
        // Like `git reset --hard`: tracked files are written as the commit has them, those it
        // lacks are removed; ignored files, `.cache/` among them, stay.
        repository
            .checkout_tree(
                target.as_object(),
                Some(CheckoutBuilder::new().force().disable_filters(true)),
            )
            .map_err(failed)?;
        repository
            .head()
            .and_then(|mut head| head.set_target(target.id(), "reset"))
            .map(drop)
            .map_err(failed)
    }
}

/// An entry of an index for a file at `path` (joined with `/`) with the content `blob`.
fn file_entry(path: &str, blob: Oid) -> IndexEntry {
    let time = IndexTime::new(0, 0);
    IndexEntry {
        ctime: time,
        mtime: time,
        dev: 0,
        ino: 0,
        mode: 0o100_644,
        uid: 0,
        gid: 0,
        file_size: 0,
        id: blob,
        flags: 0,
        flags_extended: 0,
        path: path.as_bytes().to_vec(),
    }
}

/// A file with its content before a change; `None` for one that was not there.
type FileBefore = (PathBuf, Option<Vec<u8>>);

/// The content of each of `files` in the project folder; `None` for one that is not there.
fn files_in_folder(
    project_folder: &Path,
    files: &[(String, Option<String>)],
) -> Result<Vec<FileBefore>, VersionControlError> {
    files
        .iter()
        .map(|(path, _)| {
            let target = project_folder.join(path);
            let content = target.is_file().then(|| fs::read(&target)).transpose();
            content
                .map(|content| (target, content))
                .map_err(|error| VersionControlError::Commit {
                    folder: project_folder.to_path_buf(),
                    message: error.to_string(),
                })
        })
        .collect()
}

/// Puts the files back to `before` (see [`files_in_folder`]) after a failure, as far as it goes:
/// the ones that were not there go first. One that has its content still is not written.
fn restore_files(project_folder: &Path, before: &[FileBefore]) {
    for (target, _) in before.iter().filter(|(_, content)| content.is_none()) {
        if target.is_file() {
            let _ = fs::remove_file(target);
        }
        let _ = remove_empty_folders(project_folder, target);
    }
    for (target, content) in before {
        let Some(content) = content else {
            continue;
        };
        if fs::read(target).is_ok_and(|now| now == *content) {
            continue;
        }
        if let Some(folder) = target.parent() {
            let _ = fs::create_dir_all(folder);
        }
        let _ = fs::write(target, content);
    }
}

/// Removes the folders in `project_folder` that are empty without the file `target`.
fn remove_empty_folders(project_folder: &Path, target: &Path) -> io::Result<()> {
    let mut folder = target.parent();
    while let Some(current) = folder.filter(|current| *current != project_folder) {
        if fs::read_dir(current).map_or(true, |mut entries| entries.next().is_some()) {
            break;
        }
        fs::remove_dir(current)?;
        folder = current.parent();
    }
    Ok(())
}

/// Writes `files` (see [`VersionControl::commit_files_to_branch`]) into the project folder and
/// its index, the deleted ones first, each with the folders it leaves empty.
fn write_files_into_folder(
    repository: &Repository,
    project_folder: &Path,
    files: &[(String, Option<String>)],
) -> Result<(), VersionControlError> {
    let failed = commit_failed(project_folder);
    let io_failed = |error: io::Error| VersionControlError::Commit {
        folder: project_folder.to_path_buf(),
        message: error.to_string(),
    };
    let mut index = repository.index().map_err(failed)?;
    for (path, _) in files.iter().filter(|(_, text)| text.is_none()) {
        let target = project_folder.join(path);
        if target.is_file() {
            fs::remove_file(&target).map_err(io_failed)?;
        }
        remove_empty_folders(project_folder, &target).map_err(io_failed)?;
        index.remove_path(Path::new(path)).map_err(failed)?;
    }
    for (path, text) in files {
        let Some(text) = text else {
            continue;
        };
        let target = project_folder.join(path);
        if let Some(folder) = target.parent() {
            fs::create_dir_all(folder).map_err(io_failed)?;
        }
        fs::write(&target, text).map_err(io_failed)?;
        index.add_path(Path::new(path)).map_err(failed)?;
    }
    index.write().map_err(failed)
}

/// Makes the local branch `name` from the remote-tracking branch `origin/<name>` with that as
/// its Upstream (#407); `None` if there is none of that name.
fn track_remote_branch<'repository>(
    repository: &'repository Repository,
    name: &str,
) -> Result<Option<Branch<'repository>>, git2::Error> {
    let upstream = format!("{REMOTE}/{name}");
    let tracking = match repository.find_branch(&upstream, BranchType::Remote) {
        Ok(tracking) => tracking,
        Err(error) if error.code() == ErrorCode::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let mut branch = repository.branch(name, &tracking.get().peel_to_commit()?, false)?;
    branch.set_upstream(Some(&upstream))?;
    Ok(Some(branch))
}

/// The Remote `origin` of the repository, if it has one.
fn find_remote(repository: &Repository) -> Result<Option<Remote<'_>>, git2::Error> {
    match repository.find_remote(REMOTE) {
        Ok(remote) => Ok(Some(remote)),
        Err(error) if error.code() == ErrorCode::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// The Remote `origin` of the repository, or [`VersionControlError::NoRemote`].
fn origin(repository: &Repository) -> Result<Remote<'_>, VersionControlError> {
    find_remote(repository)
        .map_err(remote_failed)?
        .ok_or(VersionControlError::NoRemote)
}

/// Connects to `remote` first, so that a Remote out of reach is told apart from one that
/// refuses what is asked of it.
fn connect<'remote, 'repository, 'access>(
    remote: &'remote mut Remote<'repository>,
    direction: Direction,
    access: Option<&'access RemoteAccess>,
) -> Result<RemoteConnection<'repository, 'remote, 'access>, VersionControlError> {
    remote
        .connect_auth(direction, Some(callbacks(access)), None)
        .map_err(connection_failed)
}

/// The callbacks of a call to a Remote: with `access`, the credentials it asks for, once;
/// asked again, they were refused, which is an error of authentication
/// ([`VersionControlError::AccessExpired`]).
fn callbacks(access: Option<&RemoteAccess>) -> RemoteCallbacks<'_> {
    let mut callbacks = RemoteCallbacks::new();
    if let Some(access) = access {
        let mut asked = false;
        callbacks.credentials(move |_, _, _| {
            if std::mem::replace(&mut asked, true) {
                return Err(git2::Error::new(
                    ErrorCode::Auth,
                    ErrorClass::Http,
                    "Der Zugang wurde abgelehnt.",
                ));
            }
            Cred::userpass_plaintext(&access.user, &access.password)
        });
    }
    callbacks
}

/// Turns an error of libgit2 while connecting to a Remote into its neutral form: a refused
/// access or permission (#409) as such, anything else as no connection.
fn connection_failed(error: git2::Error) -> VersionControlError {
    refused(&error).unwrap_or(VersionControlError::RemoteUnreachable)
}

/// Turns an error of libgit2 while sending to or fetching from a Remote it is connected to
/// into its neutral form.
fn exchange_failed(error: git2::Error) -> VersionControlError {
    refused(&error).unwrap_or_else(|| remote_failed(error))
}

/// The refusal in `error`: HTTP 401 or credentials refused ([`ErrorCode::Auth`]) as an
/// expired access, HTTP 403 as no permission. libgit2 names the status only in its message
/// („request failed with status code: 403“ from WinHTTP, „unexpected http status code: 403“
/// from its own HTTP client).
fn refused(error: &git2::Error) -> Option<VersionControlError> {
    let status = (error.class() == ErrorClass::Http)
        .then(|| http_status(error.message()))
        .flatten();
    match (error.code(), status) {
        (ErrorCode::Auth, _) | (_, Some(401)) => Some(VersionControlError::AccessExpired),
        (_, Some(403)) => Some(VersionControlError::NoPermission),
        _ => None,
    }
}

/// The HTTP status at the end of a message of libgit2 like „… status code: 403“.
fn http_status(message: &str) -> Option<u16> {
    let (_, status) = message.rsplit_once("status code: ")?;
    status.trim().parse().ok()
}

/// Turns an error of libgit2 while talking to a Remote into its neutral form.
fn remote_failed(error: git2::Error) -> VersionControlError {
    VersionControlError::Remote {
        message: error.message().to_string(),
    }
}

/// Records everything in the project folder that `.gitignore` does not exclude as a new
/// commit after the last one of the current branch, with `other_parent` as its second
/// parent for a merge commit. With `only_path`, the commit takes only that file on top of the
/// last commit; the other changes stay Working Changes.
fn commit_folder(
    project_folder: &Path,
    message: &str,
    other_parent: Option<&str>,
    only_path: Option<&str>,
) -> Result<String, VersionControlError> {
    let failed = commit_failed(project_folder);
    let repository = open_repository(project_folder)?;
    // The author first: without one, even the index stays as it is.
    let author = author(&repository, project_folder)?;
    let other_parent = other_parent
        .map(|id| {
            Oid::from_str(id)
                .and_then(|id| repository.find_commit(id))
                .map_err(failed)
        })
        .transpose()?;
    let mut index = repository.index().map_err(failed)?;
    match only_path {
        Some(path) => {
            // The index starts from the last commit, so that nothing staged before comes along.
            if let Some(head) = head_commit(&repository).map_err(failed)? {
                index
                    .read_tree(&head.tree().map_err(failed)?)
                    .map_err(failed)?;
            }
            if folder_has_file(project_folder, path) {
                index.add_path(Path::new(path)).map_err(failed)?;
            } else {
                index.remove_path(Path::new(path)).map_err(failed)?;
            }
        }
        // No pathspec: every path. Like `git add --all`, this also drops deleted files and
        // skips what `.gitignore` excludes.
        None => index
            .add_all(std::iter::empty::<&str>(), IndexAddOption::DEFAULT, None)
            .map_err(failed)?,
    }
    index.write().map_err(failed)?;
    let tree = repository
        .find_tree(index.write_tree().map_err(failed)?)
        .map_err(failed)?;
    let parent = match repository.head() {
        Ok(head) => Some(head.peel_to_commit().map_err(failed)?),
        // The first commit: HEAD names a branch without commits.
        Err(error) if error.code() == ErrorCode::UnbornBranch => None,
        Err(error) => return Err(failed(error)),
    };
    let parents = parent.iter().chain(&other_parent).collect::<Vec<_>>();
    let id = repository
        .commit(Some("HEAD"), &author, &author, message, &tree, &parents)
        .map_err(failed)?;
    Ok(id.to_string())
}

/// A folder of the files [`VersionControl::differences_of_commit`] compares a commit with. Git
/// names every file and every folder by a hash of what is in it, so a folder with the ID of the
/// one in the commit has the same files, and nothing below it needs to be read.
#[derive(Default)]
struct GivenFolder<'files> {
    /// The ID of each file by its name.
    files: BTreeMap<&'files str, Oid>,
    folders: BTreeMap<&'files str, GivenFolder<'files>>,
}

impl<'files> GivenFolder<'files> {
    /// The project folder with `files`, by path and bytes.
    fn of(files: &'files [(String, &[u8])]) -> Result<Self, git2::Error> {
        let mut root = Self::default();
        for (path, content) in files {
            let (parents, name) = path.rsplit_once('/').unwrap_or(("", path));
            let folder = parents
                .split('/')
                .filter(|parent| !parent.is_empty())
                .fold(&mut root, |folder, parent| {
                    folder.folders.entry(parent).or_default()
                });
            folder
                .files
                .insert(name, Oid::hash_object(ObjectType::Blob, content)?);
        }
        Ok(root)
    }

    /// The ID Git gives a folder with exactly these files, none of them executable.
    fn id(&self) -> Result<Oid, git2::Error> {
        // Git sorts the entries by name, a folder as if its name ended in `/`.
        let mut entries: BTreeMap<String, (&str, &str, Oid)> = BTreeMap::new();
        for (name, id) in &self.files {
            entries.insert(name.to_string(), ("100644", name, *id));
        }
        for (name, folder) in &self.folders {
            entries.insert(format!("{name}/"), ("40000", name, folder.id()?));
        }
        let mut tree = Vec::new();
        for (mode, name, id) in entries.into_values() {
            tree.extend_from_slice(format!("{mode} {name}\0").as_bytes());
            tree.extend_from_slice(id.as_bytes());
        }
        Oid::hash_object(ObjectType::Tree, &tree)
    }

    /// Adds to `differences` how the folder `tree` of a commit differs from this one; `parent`
    /// is its path, empty or ending in `/`.
    fn differences_of(
        &self,
        repository: &Repository,
        tree: &Tree<'_>,
        parent: &str,
        wanted: &dyn Fn(&str) -> bool,
        differences: &mut Vec<CommitDifference>,
    ) -> Result<(), git2::Error> {
        if self.id()? == tree.id() {
            return Ok(());
        }
        let nothing = GivenFolder::default();
        for entry in tree.iter() {
            let name = String::from_utf8_lossy(entry.name_bytes());
            let path = format!("{parent}{name}");
            match entry.kind() {
                Some(ObjectType::Tree) => self
                    .folders
                    .get(name.as_ref())
                    .unwrap_or(&nothing)
                    .differences_of(
                        repository,
                        &repository.find_tree(entry.id())?,
                        &format!("{path}/"),
                        wanted,
                        differences,
                    )?,
                Some(ObjectType::Blob) => {
                    let given = self.files.get(name.as_ref());
                    if given != Some(&entry.id()) && (given.is_some() || wanted(&path)) {
                        let content = repository.find_blob(entry.id())?.content().to_vec();
                        differences.push(CommitDifference {
                            path,
                            content: Some(content),
                        });
                    }
                }
                _ => {}
            }
        }
        let has = |name: &str, kind| {
            tree.get_name(name)
                .is_some_and(|entry| entry.kind() == Some(kind))
        };
        for name in self.files.keys() {
            if !has(name, ObjectType::Blob) {
                differences.push(missing(format!("{parent}{name}")));
            }
        }
        for (name, folder) in &self.folders {
            if !has(name, ObjectType::Tree) {
                folder.all_missing(&format!("{parent}{name}/"), differences);
            }
        }
        Ok(())
    }

    /// Adds every file of this folder, whose path is `parent`, as one the commit does not have.
    fn all_missing(&self, parent: &str, differences: &mut Vec<CommitDifference>) {
        for name in self.files.keys() {
            differences.push(missing(format!("{parent}{name}")));
        }
        for (name, folder) in &self.folders {
            folder.all_missing(&format!("{parent}{name}/"), differences);
        }
    }
}

/// The file `path`, which a commit does not have.
fn missing(path: String) -> CommitDifference {
    CommitDifference {
        path,
        content: None,
    }
}

/// Whether `path` is a file in `folder`.
fn folder_has_file(folder: &Path, path: &str) -> bool {
    folder.join(path).is_file()
}

/// The last commit of the current branch; `None` before its first commit.
fn head_commit(repository: &Repository) -> Result<Option<Commit<'_>>, git2::Error> {
    match repository.head() {
        Ok(head) => head.peel_to_commit().map(Some),
        Err(error) if error.code() == ErrorCode::UnbornBranch => Ok(None),
        Err(error) => Err(error),
    }
}

/// Name of the branch `HEAD` names, also before its first commit; `None` on a detached
/// `HEAD`.
fn current_branch(repository: &Repository) -> Result<Option<String>, git2::Error> {
    let head = repository.find_reference("HEAD")?;
    Ok(head
        .symbolic_target()
        .and_then(|target| target.strip_prefix(BRANCH_REFERENCE))
        .map(str::to_string))
}

/// The local branch `name`, if there is one.
fn find_branch<'repository>(
    repository: &'repository Repository,
    name: &str,
) -> Result<Option<Branch<'repository>>, git2::Error> {
    match repository.find_branch(name, BranchType::Local) {
        Ok(branch) => Ok(Some(branch)),
        Err(error) if error.code() == ErrorCode::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// The name of a local branch as text.
fn branch_name(branch: &Branch<'_>) -> Result<String, git2::Error> {
    Ok(String::from_utf8_lossy(branch.name_bytes()?).into_owned())
}

/// Checks `name` by the rules of Git for the name of a branch (`git check-ref-format
/// --branch`) and says which one it breaks, as a sentence for the UI.
fn check_branch_name(name: &str) -> Result<(), &'static str> {
    if name.is_empty() {
        return Err("Der Name ist leer.");
    }
    if name.ends_with(char::is_whitespace) {
        return Err("Der Name darf nicht mit einem Leerzeichen enden.");
    }
    if name.starts_with(char::is_whitespace) {
        return Err("Der Name darf nicht mit einem Leerzeichen beginnen.");
    }
    if name.contains(char::is_whitespace) {
        return Err("Der Name darf keine Leerzeichen enthalten.");
    }
    if name.contains("..") {
        return Err("Der Name darf nicht „..“ enthalten.");
    }
    // The characters Git never allows in the name of a reference.
    if let Some(character) = name
        .chars()
        .find(|character| "~^:?*[\\".contains(*character))
    {
        return Err(match character {
            '~' => "Der Name darf das Zeichen „~“ nicht enthalten.",
            '^' => "Der Name darf das Zeichen „^“ nicht enthalten.",
            ':' => "Der Name darf das Zeichen „:“ nicht enthalten.",
            '?' => "Der Name darf das Zeichen „?“ nicht enthalten.",
            '*' => "Der Name darf das Zeichen „*“ nicht enthalten.",
            '[' => "Der Name darf das Zeichen „[“ nicht enthalten.",
            _ => "Der Name darf das Zeichen „\\“ nicht enthalten.",
        });
    }
    if name.contains(char::is_control) {
        return Err("Der Name darf keine Steuerzeichen enthalten.");
    }
    if name.starts_with('-') {
        return Err("Der Name darf nicht mit „-“ beginnen.");
    }
    if name.ends_with('.') {
        return Err("Der Name darf nicht mit „.“ enden.");
    }
    if name.ends_with('/') {
        return Err("Der Name darf nicht mit „/“ enden.");
    }
    if name.starts_with('/') {
        return Err("Der Name darf nicht mit „/“ beginnen.");
    }
    if name.contains("//") {
        return Err("Der Name darf nicht „//“ enthalten.");
    }
    if name.split('/').any(|part| part.starts_with('.')) {
        return Err("Kein Teil des Namens darf mit „.“ beginnen.");
    }
    if name.split('/').any(|part| part.ends_with(".lock")) {
        return Err("Kein Teil des Namens darf mit „.lock“ enden.");
    }
    if name.contains("@{") {
        return Err("Der Name darf nicht „@{“ enthalten.");
    }
    if name == "@" {
        return Err("Der Name darf nicht nur „@“ sein.");
    }
    if name == "HEAD" {
        return Err("„HEAD“ ist als Name eines Branch nicht erlaubt.");
    }
    // Every rule of libgit2 that the ones above do not name.
    if !Branch::name_is_valid(name).unwrap_or(false) {
        return Err("Git lässt diesen Namen nicht zu.");
    }
    Ok(())
}

/// Turns an error of libgit2 while reading or changing a branch in `project_folder` into its
/// neutral form.
fn branch_failed(project_folder: &Path) -> impl Fn(git2::Error) -> VersionControlError + Copy {
    move |error| VersionControlError::Branch {
        folder: project_folder.to_path_buf(),
        message: error.message().to_string(),
    }
}

/// The author from the Git configuration the repository sees (its own, then the user's and
/// the system's), signing now. As with `git commit`, an empty value counts as missing.
fn author(
    repository: &Repository,
    project_folder: &Path,
) -> Result<Signature<'static>, VersionControlError> {
    let failed = commit_failed(project_folder);
    let config = repository.config().map_err(failed)?;
    let setting = |name: &str| setting(&config, name).map_err(failed);
    match (setting(USER_NAME)?, setting(USER_EMAIL)?) {
        (Some(name), Some(email)) => Signature::now(&name, &email).map_err(failed),
        (name, email) => Err(VersionControlError::AuthorMissing {
            missing_settings: [(USER_NAME, name), (USER_EMAIL, email)]
                .into_iter()
                .filter(|(_, value)| value.is_none())
                .map(|(setting, _)| setting.to_string())
                .collect(),
        }),
    }
}

/// The value of the setting `name` of `config`; `None` if it is missing or empty, as with
/// `git commit`.
fn setting(config: &git2::Config, name: &str) -> Result<Option<String>, git2::Error> {
    match config.get_string(name) {
        Ok(value) if value.trim().is_empty() => Ok(None),
        Ok(value) => Ok(Some(value)),
        Err(error) if error.code() == ErrorCode::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// Turns an error of libgit2 while committing in `project_folder` into its neutral form.
fn commit_failed(project_folder: &Path) -> impl Fn(git2::Error) -> VersionControlError + Copy {
    move |error| VersionControlError::Commit {
        folder: project_folder.to_path_buf(),
        message: error.message().to_string(),
    }
}

/// Opens the repository of the project folder itself, never one above it.
fn open_repository(project_folder: &Path) -> Result<Repository, VersionControlError> {
    open_own_repository(project_folder).map_err(|error| VersionControlError::Repository {
        folder: project_folder.to_path_buf(),
        message: error.message().to_string(),
    })
}

/// The repository of the project folder itself, with the error of libgit2. NO_SEARCH: only
/// the project folder counts, never a repository above it.
fn open_own_repository(project_folder: &Path) -> Result<Repository, git2::Error> {
    Repository::open_ext(
        project_folder,
        RepositoryOpenFlags::NO_SEARCH,
        std::iter::empty::<&OsStr>(),
    )
}

/// Makes `.gitignore` in `folder` exclude `.cache/`: writes it if it is missing, or adds
/// the line to the lines a hand-copied project already has.
fn ignore_cache(folder: &Path) -> io::Result<()> {
    let path = folder.join(".gitignore");
    match fs::read_to_string(&path) {
        Ok(text) if text.lines().any(|line| line.trim() == CACHE_PATTERN) => Ok(()),
        Ok(text) => {
            let separator = if text.is_empty() || text.ends_with('\n') {
                ""
            } else {
                "\n"
            };
            OpenOptions::new()
                .append(true)
                .open(&path)?
                .write_all(format!("{separator}{CACHE_PATTERN}\n").as_bytes())
        }
        Err(error) if error.kind() == ErrorKind::NotFound => {
            fs::write(&path, format!("{CACHE_PATTERN}\n"))
        }
        Err(error) => Err(error),
    }
}
