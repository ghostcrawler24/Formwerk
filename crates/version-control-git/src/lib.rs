//! Local Git for the Git Integration: [`GitVersionControl`] implements
//! [`VersionControl`] with libgit2 through `git2`, bundled and linked statically, so the
//! user's machine needs no Git installation (ADR 0003). No type of `git2` leaves this
//! crate; errors pass on as text in [`VersionControlError`].

use std::ffi::OsStr;
use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::path::Path;

use git2::{ErrorCode, Repository, RepositoryInitOptions, RepositoryOpenFlags};
use version_control::{RepositorySetup, VersionControl, VersionControlError};

/// Default branch of a new repository, as on GitHub (M9).
const DEFAULT_BRANCH: &str = "main";

/// Line of `.gitignore` that keeps derived outputs out of every Model Commit; the Project
/// Kernel skips `.cache/` at any depth, and so does this pattern.
const CACHE_PATTERN: &str = ".cache/";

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

        // NO_SEARCH: only the project folder itself counts, never a repository above it.
        match Repository::open_ext(
            project_folder,
            RepositoryOpenFlags::NO_SEARCH,
            std::iter::empty::<&OsStr>(),
        ) {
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
