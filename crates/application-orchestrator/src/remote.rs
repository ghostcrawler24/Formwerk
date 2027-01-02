//! The Remote of the open project (#405): connecting it with an empty repository, Push,
//! Fetch and Pull (#406). Version control talks to the Remote; it may take seconds over a slow
//! network, so these operations run as free functions over the orchestrator's mutex, like an
//! AI order (ADR 0008): they lock it only to take the project folder and the version control,
//! and talk to the Remote and read the branches after it outside the lock, so the user goes on
//! drawing meanwhile. None of them changes the project folder or its Working Changes, except
//! Pull, which takes the lock again to fast-forward or to start the merge.
//! Cloning a project from a Remote (#407) goes the same way, into a folder that is no
//! project yet. To an address on GitHub they go with the token of the account (#409,
//! `github.rs`); if GitHub refuses it, the account read last is forgotten (Story 7).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use ai_provider::SecretStore;
use remote_host::RemoteHost;
use serde::Serialize;
use version_control::{RemoteAccess, VersionControl, VersionControlError};

use crate::ai::Lapse;
use crate::branches::{MAIN, branch_tip, model_branches};
use crate::github::{forgetting_an_expired_account, lock, remote_access};
use crate::merge::{MERGE_RUNS, merge_error};
use crate::model_commit::version_control_error;
use crate::{
    MergeState, ModelBranch, Orchestrator, OrchestratorError, ProgressAction, ProjectState,
    SwitchChoice,
};

/// The messages of the Remote, word for word as the UI shows them; those of the version
/// control are in `VersionControlError`.
const NO_BRANCH: &str = "Das Projekt ist auf keinem Branch.";
const PULL_INTERRUPTED: &str =
    "Der Pull wurde nicht abgeschlossen: Projekt oder Branch haben sich währenddessen geändert.";
const PULL_BLOCKED: &str =
    "Ein Pull braucht einen Stand ohne Working Changes: Erst committen oder verwerfen.";
const UPDATE_ON_MAIN: &str =
    "Branch aktualisieren holt main in einen anderen Branch; main selbst ist schon aktuell.";
const UPDATE_INTERRUPTED: &str =
    "Der Branch wurde nicht aktualisiert: Projekt oder Branch haben sich währenddessen geändert.";
const UPDATE_BLOCKED: &str =
    "Branch aktualisieren braucht einen Stand ohne Working Changes: Erst committen oder verwerfen.";

/// The Remote of the open project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRemote {
    /// Its address, e.g. of a repository on GitHub or the path of a bare repository.
    pub address: String,
    /// Its page on GitHub (#410), which the panel „Git“ links; none for an address elsewhere.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub page: Option<RemotePage>,
}

/// The page of a repository on GitHub (#410).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RemotePage {
    /// The name of the repository with its owner, e.g. `octocat/musterhaus`.
    pub name: String,
    /// The address of the page, e.g. `https://github.com/octocat/musterhaus`.
    pub url: String,
}

impl Orchestrator {
    /// The Remote of the open project, with its page if it lies at the host (#410); `None`
    /// while it is connected with none.
    pub fn remote(&self) -> Result<Option<ProjectRemote>, OrchestratorError> {
        let folder = self.current_project()?.snapshot.root();
        let (host, _) = self.remote_host_and_store();
        Ok(self
            .version_control
            .remote_address(folder)
            .map_err(version_control_error)?
            .map(|address| ProjectRemote {
                page: host
                    .and_then(|host| host.repository_page(&address))
                    .map(|page| RemotePage {
                        name: page.name,
                        url: page.url,
                    }),
                address,
            }))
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
    let start = remote_start(orchestrator)?;
    let (folder, version_control) = (&start.folder, &start.version_control);
    let address = address.trim();
    let access = start.access(address)?;
    forgetting_an_expired_account(orchestrator, || {
        if !version_control
            .remote_branches(address, access.as_ref())
            .map_err(version_control_error)?
            .is_empty()
        {
            return Err(version_control_error(VersionControlError::RemoteNotEmpty));
        }
        version_control
            .set_remote_address(folder, address)
            .map_err(version_control_error)?;
        if version_control
            .head_commit(folder)
            .map_err(version_control_error)?
            .is_some()
        {
            push_current_branch(version_control.as_ref(), folder, access.as_ref())?;
        }
        Ok(())
    })?;
    model_branches(version_control.as_ref(), folder)
}

/// Fetch: fetches the commits of the Remote; the project, its branches and Working Changes
/// stay. Answers with the Model Branches after it, each with how far it is behind its
/// Upstream now.
pub fn fetch_remote(
    orchestrator: &Mutex<Orchestrator>,
) -> Result<Vec<ModelBranch>, OrchestratorError> {
    let start = remote_start(orchestrator)?;
    let access = start.origin_access()?;
    forgetting_an_expired_account(orchestrator, || {
        start
            .version_control
            .fetch(&start.folder, access.as_ref())
            .map_err(version_control_error)
    })?;
    model_branches(start.version_control.as_ref(), &start.folder)
}

/// Push: sends the Model Commits of the current branch to the Remote, never forced, and not
/// the Working Changes; the first Push of a branch creates it there. If the Remote has
/// commits the branch does not, nothing is sent („Erst Pull, dann Push.“). Answers with the
/// Model Branches after it.
pub fn push_remote(
    orchestrator: &Mutex<Orchestrator>,
) -> Result<Vec<ModelBranch>, OrchestratorError> {
    let start = remote_start(orchestrator)?;
    let access = start.origin_access()?;
    forgetting_an_expired_account(orchestrator, || {
        push_current_branch(
            start.version_control.as_ref(),
            &start.folder,
            access.as_ref(),
        )
    })?;
    model_branches(start.version_control.as_ref(), &start.folder)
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
    let (version_control, host, store) = {
        let orchestrator = lock(orchestrator);
        let (host, store) = orchestrator.remote_host_and_store();
        (Arc::clone(&orchestrator.version_control), host, store)
    };
    let existed = folder.exists();
    if existed && !is_empty_folder(&folder) {
        return Err(OrchestratorError::FolderNotEmpty { folder });
    }
    let address = address.trim();
    let access = remote_access(host.as_ref(), store.as_ref(), address)?;
    let opened = forgetting_an_expired_account(orchestrator, || {
        version_control
            .clone_repository(address, &folder, access.as_ref())
            .map_err(version_control_error)
    })
    .and_then(|()| lock(orchestrator).open_project(&folder));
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

/// What a Pull did (#406).
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PullOutcome {
    /// The branch has every commit of its Upstream already; nothing changed. The Model
    /// Branches after the Fetch.
    UpToDate { branches: Vec<ModelBranch> },
    /// The branch had no commit of its own: it moved forward to its Upstream, and the project
    /// was loaded again from there as after a switch of branch.
    FastForwarded { project: Box<ProjectState> },
    /// Both the branch and its Upstream have commits of their own: the merge of the Upstream
    /// into the branch runs, as one started from the branches. On `main`, `moved` lists the
    /// own new objects that moved up to the next free number because the Upstream gave their
    /// Main ID out meanwhile (#463, ADR 0019), for the notice of the App; empty when none
    /// did.
    Merging {
        merge: Box<MergeState>,
        moved: Vec<MovedId>,
    },
}

/// An object that has another ID now: an own new one of the local `main` that moved up from its
/// Main ID to the next free number on a Pull, e.g. from `wall-016` to `wall-017` (#463), or one
/// that got its Main ID for its Branch ID when the project was opened (#544).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct MovedId {
    pub from: String,
    pub to: String,
}

/// Pull: fetches the commits of the Remote and brings those of the Upstream into the current
/// branch. Without new ones there is nothing to do; without commits of its own the branch
/// fast-forwards, and the project loads again as after a switch of branch (the Undo Steps are
/// empty, an open AI Change Set lapses with „Branch gewechselt“); otherwise the merge per
/// component of the Upstream (e.g. `origin/main`) into the branch starts (ADR 0016), whose
/// merge commit is „Pull von origin/main“.
///
/// Working Changes block it as they block a merge, unless `choice` says what to do with them
/// first, as on a switch of branch: Model Commit or „Verwerfen“; the files Formwerk writes
/// itself block nothing (#402). Without an Upstream the branch has nothing to pull from. The
/// Fetch runs outside the lock, to GitHub with the token of the account (#410); if the
/// project or its branch changed meanwhile, or Working Changes came up, nothing is pulled.
pub fn pull_remote(
    orchestrator: &Mutex<Orchestrator>,
    choice: Option<SwitchChoice>,
) -> Result<PullOutcome, OrchestratorError> {
    let (start, branch) = {
        let orchestrator = lock(orchestrator);
        let start = start_of(&orchestrator)?;
        let branch = current_branch(start.version_control.as_ref(), &start.folder)?;
        orchestrator.pullable(&start.folder, &branch)?;
        if orchestrator.settle_working_changes(&start.folder, choice)? {
            return Err(pull_blocked());
        }
        (start, branch)
    };
    let access = start.origin_access()?;
    forgetting_an_expired_account(orchestrator, || {
        start
            .version_control
            .fetch(&start.folder, access.as_ref())
            .map_err(version_control_error)
    })?;
    lock(orchestrator).finish_pull(&start.folder, &branch)
}

impl Orchestrator {
    /// Refuses a Pull of `branch` while a merge runs, without a Remote or an Upstream.
    fn pullable(&self, folder: &Path, branch: &str) -> Result<(), OrchestratorError> {
        if self.merge.is_some() {
            return Err(merge_error(MERGE_RUNS));
        }
        let vc = &self.version_control;
        if vc
            .remote_address(folder)
            .map_err(version_control_error)?
            .is_none()
        {
            return Err(version_control_error(VersionControlError::NoRemote));
        }
        match vc.upstream(folder, branch).map_err(version_control_error)? {
            Some(_) => Ok(()),
            None => Err(no_upstream(branch)),
        }
    }

    /// After the Fetch of a Pull of `branch` in `folder`, under the lock again: nothing to do,
    /// fast-forward or start the merge of the Upstream.
    fn finish_pull(
        &mut self,
        folder: &Path,
        branch: &str,
    ) -> Result<PullOutcome, OrchestratorError> {
        let vc = Arc::clone(&self.version_control);
        if self.current_project()?.snapshot.root() != folder
            || vc
                .current_branch(folder)
                .map_err(version_control_error)?
                .as_deref()
                != Some(branch)
        {
            return Err(OrchestratorError::VersionControl {
                message: PULL_INTERRUPTED.to_string(),
            });
        }
        // A merge may have started meanwhile.
        self.pullable(folder, branch)?;
        let upstream = vc
            .upstream(folder, branch)
            .map_err(version_control_error)?
            .ok_or_else(|| no_upstream(branch))?;
        if upstream.behind == 0 {
            return Ok(PullOutcome::UpToDate {
                branches: model_branches(vc.as_ref(), folder)?,
            });
        }
        if self.has_blocking_working_changes(folder)? {
            return Err(pull_blocked());
        }
        let upstream_commit = vc
            .upstream_commit(folder, branch)
            .map_err(version_control_error)?
            .ok_or_else(|| no_upstream(branch))?;
        self.report_computing(ProgressAction::Pull);
        if upstream.ahead == 0 {
            vc.fast_forward(folder, &upstream_commit)
                .map_err(version_control_error)?;
            self.leave_ai_state(Lapse::BranchSwitched);
            return Ok(PullOutcome::FastForwarded {
                project: Box::new(
                    self.reload_after_checkout(Some(branch), Some(ProgressAction::Pull))?,
                ),
            });
        }
        let head = vc.head_commit(folder).map_err(version_control_error)?;
        let merge = Box::new(self.start_merge(
            folder,
            &upstream.name,
            Some(upstream_commit),
            branch.to_string(),
            head,
        )?);
        let moved = self
            .merge
            .as_ref()
            .map(|session| {
                session
                    .moved()
                    .iter()
                    .map(|moved| MovedId {
                        from: moved.from().to_string(),
                        to: moved.to().to_string(),
                    })
                    .collect()
            })
            .unwrap_or_default();
        Ok(PullOutcome::Merging { merge, moved })
    }
}

/// „Branch aktualisieren“ (#459, ADR 0019): starts the merge per component of `main` into
/// the current branch, as one started from the branches; with a Remote of the Upstream of
/// `main` (`origin/main`) after a Fetch, else of `main`. An object that arrived in `main`
/// since is recognised by its `branchId` and gets its Main ID in the branch too
/// ([`project_kernel::MergeSession::start`]). Its merge commit is „main in <Branch>
/// aktualisiert“; Formwerk offers no Rebase. Refused on `main`, while a merge runs and with
/// Working Changes, as a merge is. The Fetch runs outside the lock, to GitHub with the token of
/// the account (#410); if the project or its branch changed meanwhile, nothing is merged.
pub fn update_branch(orchestrator: &Mutex<Orchestrator>) -> Result<MergeState, OrchestratorError> {
    let (start, branch, has_remote) = {
        let orchestrator = lock(orchestrator);
        let start = start_of(&orchestrator)?;
        let branch = current_branch(start.version_control.as_ref(), &start.folder)?;
        orchestrator.updatable(&start.folder, &branch)?;
        let has_remote = start
            .version_control
            .remote_address(&start.folder)
            .map_err(version_control_error)?
            .is_some();
        (start, branch, has_remote)
    };
    if has_remote {
        let access = start.origin_access()?;
        forgetting_an_expired_account(orchestrator, || {
            start
                .version_control
                .fetch(&start.folder, access.as_ref())
                .map_err(version_control_error)
        })?;
    }
    lock(orchestrator).finish_update(&start.folder, &branch)
}

impl Orchestrator {
    /// Refuses updating `branch` on `main`, while a merge runs and with Working Changes; the
    /// files Formwerk writes itself block nothing (#402).
    fn updatable(&self, folder: &Path, branch: &str) -> Result<(), OrchestratorError> {
        if branch == MAIN {
            return Err(merge_error(UPDATE_ON_MAIN));
        }
        if self.merge.is_some() {
            return Err(merge_error(MERGE_RUNS));
        }
        if self.has_blocking_working_changes(folder)? {
            return Err(merge_error(UPDATE_BLOCKED));
        }
        Ok(())
    }

    /// After the Fetch of „Branch aktualisieren“ of `branch` in `folder`, under the lock
    /// again: starts the merge of the Upstream of `main`, or of `main` without one. A `branch` from
    /// before the ID system is migrated first; if that fails, nothing is merged, and the error says
    /// why (#682, [`Orchestrator::migrate_target_branch`]).
    fn finish_update(
        &mut self,
        folder: &Path,
        branch: &str,
    ) -> Result<MergeState, OrchestratorError> {
        let vc = Arc::clone(&self.version_control);
        if self.current_project()?.snapshot.root() != folder
            || vc
                .current_branch(folder)
                .map_err(version_control_error)?
                .as_deref()
                != Some(branch)
        {
            return Err(merge_error(UPDATE_INTERRUPTED));
        }
        self.updatable(folder, branch)?;
        self.report_computing(ProgressAction::UpdateBranch);
        let (source, source_commit) =
            match vc.upstream(folder, MAIN).map_err(version_control_error)? {
                Some(upstream) => (
                    upstream.name,
                    vc.upstream_commit(folder, MAIN)
                        .map_err(version_control_error)?,
                ),
                None => (MAIN.to_string(), branch_tip(vc.as_ref(), folder, MAIN)?),
            };
        self.migrate_target_branch(folder, branch, source_commit.as_deref())?;
        let head = vc.head_commit(folder).map_err(version_control_error)?;
        self.start_merge(folder, &source, source_commit, branch.to_string(), head)
    }
}

/// What a call to the Remote takes from the orchestrator under the lock.
pub(crate) struct RemoteStart {
    /// The folder of the open project.
    pub(crate) folder: PathBuf,
    pub(crate) version_control: Arc<dyn VersionControl + Send + Sync>,
    /// The host of the account and the keychain with its token (#409).
    host: Option<Arc<dyn RemoteHost>>,
    store: Arc<dyn SecretStore>,
}

impl RemoteStart {
    /// The access to the Remote at `address`: the token of the account if it lies at the
    /// host.
    fn access(&self, address: &str) -> Result<Option<RemoteAccess>, OrchestratorError> {
        remote_access(self.host.as_ref(), self.store.as_ref(), address)
    }

    /// The access to the Remote `origin` of the project; none without one.
    pub(crate) fn origin_access(&self) -> Result<Option<RemoteAccess>, OrchestratorError> {
        match self
            .version_control
            .remote_address(&self.folder)
            .map_err(version_control_error)?
        {
            Some(address) => self.access(&address),
            None => Ok(None),
        }
    }
}

/// The folder of the open project, the version control, the host and the keychain, taken
/// under the lock.
fn remote_start(orchestrator: &Mutex<Orchestrator>) -> Result<RemoteStart, OrchestratorError> {
    start_of(&lock(orchestrator))
}

/// What a call to the Remote takes from `orchestrator`, which the caller has locked.
pub(crate) fn start_of(orchestrator: &Orchestrator) -> Result<RemoteStart, OrchestratorError> {
    let folder = orchestrator
        .current_project()?
        .snapshot
        .root()
        .to_path_buf();
    let (host, store) = orchestrator.remote_host_and_store();
    Ok(RemoteStart {
        folder,
        version_control: Arc::clone(&orchestrator.version_control),
        host,
        store,
    })
}

/// Pushes the current branch of the project folder `folder` with `access`.
fn push_current_branch(
    version_control: &dyn VersionControl,
    folder: &Path,
    access: Option<&RemoteAccess>,
) -> Result<(), OrchestratorError> {
    let branch = current_branch(version_control, folder)?;
    version_control
        .push(folder, &branch, access)
        .map_err(version_control_error)
}

/// The current branch of the project folder `folder`.
pub(crate) fn current_branch(
    version_control: &dyn VersionControl,
    folder: &Path,
) -> Result<String, OrchestratorError> {
    version_control
        .current_branch(folder)
        .map_err(version_control_error)?
        .ok_or_else(|| OrchestratorError::VersionControl {
            message: NO_BRANCH.to_string(),
        })
}

fn no_upstream(branch: &str) -> OrchestratorError {
    version_control_error(VersionControlError::NoUpstream {
        branch: branch.to_string(),
    })
}

/// Working Changes block a Pull as they block a merge.
fn pull_blocked() -> OrchestratorError {
    merge_error(PULL_BLOCKED)
}
