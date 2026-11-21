//! The Remote of the open project (#405): connecting it with an empty repository, Push and
//! Fetch. Version control talks to the Remote; it may take seconds over a slow network, so
//! these operations run as free functions over the orchestrator's mutex, like an AI order
//! (ADR 0008): they lock it only to take the project folder and the version control, and
//! talk to the Remote and read the branches after it outside the lock, so the user goes on
//! drawing meanwhile. None of them changes the project folder or its Working Changes.
//! Cloning a project from a Remote (#407) goes the same way, into a folder that is no
//! project yet.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use serde::Serialize;
use version_control::{VersionControl, VersionControlError};

use crate::branches::model_branches;
use crate::model_commit::version_control_error;
use crate::{ModelBranch, Orchestrator, OrchestratorError, ProjectState};

/// The Remote of the open project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRemote {
    /// Its address, e.g. of a repository on GitHub or the path of a bare repository.
    pub address: String,
}

impl Orchestrator {
    /// The Remote of the open project; `None` while it is connected with none.
    pub fn remote(&self) -> Result<Option<ProjectRemote>, OrchestratorError> {
        let folder = self.current_project()?.snapshot.root();
        Ok(self
            .version_control
            .remote_address(folder)
            .map_err(version_control_error)?
            .map(|address| ProjectRemote { address }))
    }
}

/// „Mit Remote verbinden“: makes the repository at `address` the Remote of the open project
/// and pushes the current branch there, which makes it the Upstream of the branch; before
/// the first Model Commit there is nothing to push yet. Only an empty repository is taken:
/// one with branches is refused and nothing is set, as when it cannot be reached. Answers
/// with the Model Branches after it.
pub fn connect_remote(
    orchestrator: &Mutex<Orchestrator>,
    address: &str,
) -> Result<Vec<ModelBranch>, OrchestratorError> {
    let (folder, version_control) = remote_start(orchestrator)?;
    let address = address.trim();
    if !version_control
        .remote_branches(address, None)
        .map_err(version_control_error)?
        .is_empty()
    {
        return Err(version_control_error(VersionControlError::RemoteNotEmpty));
    }
    version_control
        .set_remote_address(&folder, address)
        .map_err(version_control_error)?;
    if version_control
        .head_commit(&folder)
        .map_err(version_control_error)?
        .is_some()
    {
        push_current_branch(version_control.as_ref(), &folder)?;
    }
    model_branches(version_control.as_ref(), &folder)
}

/// Fetch: fetches the commits of the Remote; the project, its branches and Working Changes
/// stay. Answers with the Model Branches after it, each with how far it is behind its
/// Upstream now.
pub fn fetch_remote(
    orchestrator: &Mutex<Orchestrator>,
) -> Result<Vec<ModelBranch>, OrchestratorError> {
    let (folder, version_control) = remote_start(orchestrator)?;
    version_control
        .fetch(&folder, None)
        .map_err(version_control_error)?;
    model_branches(version_control.as_ref(), &folder)
}

/// Push: sends the Model Commits of the current branch to the Remote, never forced, and not
/// the Working Changes; the first Push of a branch creates it there. If the Remote has
/// commits the branch does not, nothing is sent („Erst Pull, dann Push.“). Answers with the
/// Model Branches after it.
pub fn push_remote(
    orchestrator: &Mutex<Orchestrator>,
) -> Result<Vec<ModelBranch>, OrchestratorError> {
    let (folder, version_control) = remote_start(orchestrator)?;
    push_current_branch(version_control.as_ref(), &folder)?;
    model_branches(version_control.as_ref(), &folder)
}

/// „Von GitHub öffnen“ (#407): clones the repository at `address` into `folder`, which does
/// not exist yet or is empty, and opens the project in it like [`Orchestrator::open_project`],
/// on the standard branch of the Remote, with `origin` as its Remote; it becomes the most
/// recently used project. The clone talks to the Remote outside the lock; the lock is taken
/// to look at the folder before and to open the project after it. A repository without a
/// Formwerk project ([`OrchestratorError::NotAFormwerkProject`]), one that cannot be reached
/// and a folder that is not empty ([`OrchestratorError::FolderNotEmpty`], nothing is
/// cloned then) leave the open project, the recently used projects and the folder as they
/// were: what the clone wrote into `folder` is removed again.
pub fn clone_project(
    orchestrator: &Mutex<Orchestrator>,
    address: &str,
    folder: &Path,
) -> Result<ProjectState, OrchestratorError> {
    let folder = std::path::absolute(folder).unwrap_or_else(|_| folder.to_path_buf());
    let version_control = {
        let orchestrator = orchestrator.lock().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(&orchestrator.version_control)
    };
    let existed = folder.exists();
    if existed && !is_empty_folder(&folder) {
        return Err(OrchestratorError::FolderNotEmpty { folder });
    }
    let opened = version_control
        .clone_repository(address.trim(), &folder, None)
        .map_err(version_control_error)
        .and_then(|()| {
            orchestrator
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .open_project(&folder)
        });
    if opened.is_err() {
        remove_clone(&folder, existed);
    }
    opened
}

/// Whether `folder` is a folder without entries; a file is none.
fn is_empty_folder(folder: &Path) -> bool {
    std::fs::read_dir(folder).is_ok_and(|mut entries| entries.next().is_none())
}

/// Takes back what a clone wrote into `folder`: the folder itself if it was made for it,
/// else only its entries, so that an empty folder the user chose stays.
fn remove_clone(folder: &Path, folder_existed: bool) {
    if !folder_existed {
        let _ = std::fs::remove_dir_all(folder);
        return;
    }
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        // Files of a repository can be read-only; clear that first.
        if let Ok(metadata) = entry.metadata() {
            let mut permissions = metadata.permissions();
            #[allow(clippy::permissions_set_readonly_false)]
            permissions.set_readonly(false);
            let _ = std::fs::set_permissions(&path, permissions);
        }
        let _ = if path.is_dir() {
            std::fs::remove_dir_all(&path)
        } else {
            std::fs::remove_file(&path)
        };
    }
}

/// The folder of the open project and the version control, taken under the lock.
fn remote_start(
    orchestrator: &Mutex<Orchestrator>,
) -> Result<(PathBuf, Arc<dyn VersionControl + Send + Sync>), OrchestratorError> {
    let orchestrator = orchestrator.lock().unwrap_or_else(PoisonError::into_inner);
    let folder = orchestrator
        .current_project()?
        .snapshot
        .root()
        .to_path_buf();
    Ok((folder, Arc::clone(&orchestrator.version_control)))
}

/// Pushes the current branch of the project folder `folder`.
fn push_current_branch(
    version_control: &dyn VersionControl,
    folder: &Path,
) -> Result<(), OrchestratorError> {
    let branch = version_control
        .current_branch(folder)
        .map_err(version_control_error)?
        .ok_or_else(|| OrchestratorError::VersionControl {
            message: "Das Projekt ist auf keinem Branch.".to_string(),
        })?;
    version_control
        .push(folder, &branch, None)
        .map_err(version_control_error)
}
