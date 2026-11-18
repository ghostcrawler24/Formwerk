//! Local Git for the Git Integration: [`GitVersionControl`] implements
//! [`VersionControl`] with libgit2 through `git2`, bundled and linked statically, so the
//! user's machine needs no Git installation (ADR 0003). No type of `git2` leaves this
//! crate; errors pass on as text in [`VersionControlError`].

use std::ffi::OsStr;
use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::path::Path;

use git2::{
    ErrorCode, IndexAddOption, ObjectType, Oid, Repository, RepositoryInitOptions,
    RepositoryOpenFlags, Signature, StatusOptions, TreeWalkMode, TreeWalkResult,
};
use version_control::{RepositorySetup, VersionControl, VersionControlError};

/// Default branch of a new repository, as on GitHub (M9).
const DEFAULT_BRANCH: &str = "main";

/// Line of `.gitignore` that keeps derived outputs out of every Model Commit; the Project
/// Kernel skips `.cache/` at any depth, and so does this pattern.
const CACHE_PATTERN: &str = ".cache/";

/// Settings of the Git configuration that name the author of a commit.
const USER_NAME: &str = "user.name";
const USER_EMAIL: &str = "user.email";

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
        Ok(!statuses.is_empty())
    }

    fn commit(&self, project_folder: &Path, message: &str) -> Result<String, VersionControlError> {
        let failed = commit_failed(project_folder);
        let repository = open_repository(project_folder)?;
        // The author first: without one, even the index stays as it is.
        let author = author(&repository, project_folder)?;
        let mut index = repository.index().map_err(failed)?;
        // No pathspec: every path. Like `git add --all`, this also drops deleted files and
        // skips what `.gitignore` excludes.
        index
            .add_all(std::iter::empty::<&str>(), IndexAddOption::DEFAULT, None)
            .map_err(failed)?;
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
        let parents = parent.iter().collect::<Vec<_>>();
        let id = repository
            .commit(Some("HEAD"), &author, &author, message, &tree, &parents)
            .map_err(failed)?;
        Ok(id.to_string())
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
}

/// The author from the Git configuration the repository sees (its own, then the user's and
/// the system's), signing now. As with `git commit`, an empty value counts as missing.
fn author(
    repository: &Repository,
    project_folder: &Path,
) -> Result<Signature<'static>, VersionControlError> {
    let failed = commit_failed(project_folder);
    let config = repository.config().map_err(failed)?;
    let setting = |name: &str| match config.get_string(name) {
        Ok(value) if value.trim().is_empty() => Ok(None),
        Ok(value) => Ok(Some(value)),
        Err(error) if error.code() == ErrorCode::NotFound => Ok(None),
        Err(error) => Err(failed(error)),
    };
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
