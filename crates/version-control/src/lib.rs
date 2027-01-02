//! Interface of the Git Integration: what the Application Orchestrator asks of version
//! control, in neutral types.
//!
//! [`VersionControl`] is the replaceable part; this crate holds no implementation and no
//! native code (ADR 0003). `GitVersionControl` in the crate `version-control-git` implements
//! it for a local Git repository with libgit2; web and iPad later get an implementation
//! over a provider like GitHub, without a local repository. Messages are written for the
//! UI.

use std::error::Error;
use std::fmt;
use std::path::{Path, PathBuf};

/// Replaceable version control of a project folder.
pub trait VersionControl {
    /// Makes sure the project folder itself is a repository. If it is none, a new one is
    /// set up with the default branch `main` and a `.gitignore` that excludes `.cache/`,
    /// without a commit. Folders above the project folder are never searched, so a project
    /// inside another repository gets its own and leaves the other one unchanged.
    fn ensure_repository(
        &self,
        project_folder: &Path,
    ) -> Result<RepositorySetup, VersionControlError>;

    /// Whether the project folder has Working Changes: since the last commit, something that
    /// `.gitignore` does not exclude was added, changed or deleted. Before the first commit,
    /// every such file is a change.
    fn has_working_changes(&self, project_folder: &Path) -> Result<bool, VersionControlError>;

    /// The files of the Working Changes (see [`VersionControl::has_working_changes`]),
    /// sorted by path; empty without Working Changes.
    fn changed_files(&self, project_folder: &Path)
    -> Result<Vec<ChangedFile>, VersionControlError>;

    /// Records everything in the project folder that `.gitignore` does not exclude, also
    /// deleted files, as a new commit after the last one of the current branch, with
    /// `message` word for word. The author comes from the configuration of version control
    /// (for Git `user.name` and `user.email`); if it is missing, nothing is recorded and the
    /// error names the missing settings. Returns the ID of the new commit.
    fn commit(&self, project_folder: &Path, message: &str) -> Result<String, VersionControlError>;

    /// Like [`VersionControl::commit`], but the new commit takes only the file `path`
    /// (relative to the project folder, joined with `/`) on top of the last commit of the
    /// current branch; every other change stays a Working Change. Returns the ID of the new
    /// commit. A file that does not exist in the folder is left out of the commit (deleted).
    fn commit_file(
        &self,
        project_folder: &Path,
        message: &str,
        path: &str,
    ) -> Result<String, VersionControlError>;

    /// The text of the file `path` in the commit `commit_id`, without a checkout; `None` if
    /// the commit has no such file.
    fn file_at_commit(
        &self,
        project_folder: &Path,
        commit_id: &str,
        path: &str,
    ) -> Result<Option<String>, VersionControlError>;

    /// The content of every file that lies directly in a folder of `parent` whose name begins
    /// with `name_prefix`, in the last state of any of the commits `commit_ids`, each content
    /// once, without a checkout (#553): with `objects` and `generic`, the records of the Objects.
    /// `parent` is relative to the project folder, joined with `/`.
    /// Of the other folders only the names in `parent` are read, so asking for something no
    /// commit has costs little, also in a large project with many branches.
    fn files_in_folders(
        &self,
        project_folder: &Path,
        commit_ids: &[String],
        parent: &str,
        name_prefix: &str,
    ) -> Result<Vec<Vec<u8>>, VersionControlError>;

    /// The name of the author from the configuration of version control (for Git
    /// `user.name`), as [`VersionControl::commit`] would record it, e.g. for an entry of a
    /// Comment Thread (#383); `None` if it is missing or empty.
    fn author_name(&self, project_folder: &Path) -> Result<Option<String>, VersionControlError>;

    /// ID of the last commit of the current branch, as [`VersionControl::commit`] returns
    /// it; `None` before the first commit.
    fn head_commit(&self, project_folder: &Path) -> Result<Option<String>, VersionControlError>;

    /// Writes every file of the commit `commit_id` into `target_folder`, created if it is
    /// missing, without a checkout: the project folder, its index and the current branch stay
    /// as they are. A commit never changes, so callers write it once, e.g. to
    /// `.cache/commits/<id>/`, and load it from there with the Project Kernel.
    fn write_commit_to(
        &self,
        project_folder: &Path,
        commit_id: &str,
        target_folder: &Path,
    ) -> Result<(), VersionControlError>;

    /// How the files of the commit `commit_id` differ from `files`, given as path (joined with
    /// `/`) and bytes, without a checkout and without writing anything; sorted by path. Empty
    /// means that the commit has exactly these files with exactly these bytes, whatever
    /// `.gitignore`, a filter or the conversion of line ends made of them in the project folder.
    /// Of the other files of the commit only those `wanted` accepts by their path count. Only
    /// files that differ are read.
    fn differences_of_commit(
        &self,
        project_folder: &Path,
        commit_id: &str,
        files: &[(String, &[u8])],
        wanted: &dyn Fn(&str) -> bool,
    ) -> Result<Vec<CommitDifference>, VersionControlError>;

    /// Name of the current branch, also before its first commit; `None` if the project
    /// folder is on no branch (for Git a detached `HEAD`, made by hand).
    fn current_branch(&self, project_folder: &Path) -> Result<Option<String>, VersionControlError>;

    /// Every branch of the project folder, sorted by name. The current branch before its
    /// first commit is listed too, without a commit.
    fn branches(&self, project_folder: &Path) -> Result<Vec<BranchInfo>, VersionControlError>;

    /// The branches that exist only in the Remote (#407), sorted by name: the remote-tracking
    /// branches of the last Fetch (for Git `origin/<name>`) of which no local branch of that
    /// name exists. Each is listed with the commit it points at and as no current branch.
    /// Switching to one with [`VersionControl::switch_branch`] makes it a local branch.
    fn remote_only_branches(
        &self,
        project_folder: &Path,
    ) -> Result<Vec<BranchInfo>, VersionControlError>;

    /// Creates the branch `name` at the commit `start_commit`, or at the last commit of the
    /// current branch. The current branch and the project folder stay as they are. The name
    /// is checked by the rules of version control; an invalid or existing one is an error
    /// with a message for the UI. Before the first commit there is nothing to start from.
    fn create_branch(
        &self,
        project_folder: &Path,
        name: &str,
        start_commit: Option<&str>,
    ) -> Result<(), VersionControlError>;

    /// Makes `name` the current branch and writes the state of its last commit into the
    /// project folder; a branch that exists only in the Remote ([`VersionControl::remote_only_branches`])
    /// becomes a local branch first, at the commit of the Remote and with it as its
    /// [`Upstream`] (#407); files that `.gitignore` excludes stay as they are. Working Changes
    /// block it, unless the branch is on the same commit as the current one: then the folder
    /// stays as it is and the Working Changes come along (as with a new branch). New files
    /// ([`ChangedFile::new`]) do not block it: they stay in the folder and come along, as
    /// with `git switch`, unless the other branch has a file of the same path. Whether they
    /// may come along is for the caller to decide.
    fn switch_branch(&self, project_folder: &Path, name: &str) -> Result<(), VersionControlError>;

    /// The commits of every branch, in topological order (a commit comes before its
    /// parents, newer ones first), one page: `limit` commits after the first `offset` ones.
    /// Empty before the first commit and after the last page. Title, description and
    /// warnings come from the message (see [`parse_commit_message`]).
    fn history(
        &self,
        project_folder: &Path,
        offset: usize,
        limit: usize,
    ) -> Result<Vec<CommitInfo>, VersionControlError>;

    /// Puts the project folder back to the last commit of the current branch: changed and
    /// deleted files are written as the commit has them, files that are new since then are
    /// removed. Files that `.gitignore` excludes, like `.cache/`, are never touched. The
    /// branch and its commits stay as they are. Before the first commit there is nothing to
    /// go back to, so the folder stays as it is.
    fn discard_working_changes(&self, project_folder: &Path) -> Result<(), VersionControlError>;

    /// Deletes the branch `name`; its commits stay in the repository, but no branch holds
    /// them any more unless another one does. The current branch is not deleted
    /// ([`VersionControlError::BranchIsCurrent`]).
    fn delete_branch(&self, project_folder: &Path, name: &str) -> Result<(), VersionControlError>;

    /// How many commits of the branch `name` stand in no other branch: the ones that are lost
    /// with it if it is deleted.
    fn unmerged_commits(
        &self,
        project_folder: &Path,
        name: &str,
    ) -> Result<usize, VersionControlError>;

    /// The common state of the commits `left` and `right` (for Git the merge base): the
    /// newest commit both come from, a commit itself if the other one comes from it; `None`
    /// if their histories have no commit in common.
    fn merge_base(
        &self,
        project_folder: &Path,
        left: &str,
        right: &str,
    ) -> Result<Option<String>, VersionControlError>;

    /// Records the project folder as [`VersionControl::commit`] does, but as a merge commit
    /// with two parents: the last commit of the current branch and `other_parent`, the last
    /// commit of the branch merged into it, which stays as it is. Returns the ID of the new
    /// commit.
    fn merge_commit(
        &self,
        project_folder: &Path,
        message: &str,
        other_parent: &str,
    ) -> Result<String, VersionControlError>;

    /// The address of the Remote `origin` of the project folder (#405), e.g. of a repository
    /// on GitHub or the path of a bare repository; `None` if it has none.
    fn remote_address(&self, project_folder: &Path) -> Result<Option<String>, VersionControlError>;

    /// Makes `address` the address of the Remote `origin`, also if it had another one. Nothing
    /// is sent or fetched.
    fn set_remote_address(
        &self,
        project_folder: &Path,
        address: &str,
    ) -> Result<(), VersionControlError>;

    /// The names of the branches of the repository at `address`, sorted, without changing any
    /// project folder (for Git `git ls-remote --heads`); empty for an empty repository.
    /// `access` is handed to the Remote if it asks for it.
    fn remote_branches(
        &self,
        address: &str,
        access: Option<&RemoteAccess>,
    ) -> Result<Vec<String>, VersionControlError>;

    /// Fetch: fetches every branch of `origin` and sets the remote-tracking branches (for Git
    /// `origin/<name>`); the branches, the project folder and its Working Changes stay as they
    /// are.
    fn fetch(
        &self,
        project_folder: &Path,
        access: Option<&RemoteAccess>,
    ) -> Result<(), VersionControlError>;

    /// Push: sends the commits of the local branch `name` to `origin`, never forced. If
    /// `origin` has commits the branch does not, nothing is sent
    /// ([`VersionControlError::PushNotFastForward`]). The first push creates the branch in
    /// `origin` and makes `origin/<name>` its [`Upstream`]. Working Changes are not sent.
    fn push(
        &self,
        project_folder: &Path,
        name: &str,
        access: Option<&RemoteAccess>,
    ) -> Result<(), VersionControlError>;

    /// Clone: makes `folder` a repository with the commits of the Remote at `address`, with
    /// `origin` as its Remote and the standard branch of the Remote checked out, each other
    /// branch as a remote-tracking branch (#407). `folder` does not exist yet or is empty;
    /// it is no project folder of an open project, so no [`VersionControl`] state is
    /// touched. A failure may leave a part of the repository in `folder`, which the caller
    /// removes. `access` is handed to the Remote if it asks for it.
    fn clone_repository(
        &self,
        address: &str,
        folder: &Path,
        access: Option<&RemoteAccess>,
    ) -> Result<(), VersionControlError>;

    /// The Upstream of the local branch `name` with how far the branch is ahead and behind
    /// it, as of the last Fetch or Push; `None` if it has none or no commit yet.
    fn upstream(
        &self,
        project_folder: &Path,
        name: &str,
    ) -> Result<Option<Upstream>, VersionControlError>;

    /// ID of the last commit of the Upstream of the local branch `name` (#406), e.g. of
    /// `origin/main`, as of the last Fetch or Push; `None` if the branch has no Upstream.
    fn upstream_commit(
        &self,
        project_folder: &Path,
        name: &str,
    ) -> Result<Option<String>, VersionControlError>;

    /// Moves the current branch forward to the commit `commit_id`, which comes after its last
    /// one (for Git a fast-forward, e.g. to its Upstream on Pull, #406), and writes the state
    /// of that commit into the project folder as [`VersionControl::switch_branch`] does: files
    /// that `.gitignore` excludes and new files stay. A changed file the commit changes too
    /// blocks it; nothing is changed then. A commit that does not come after the last one is
    /// refused.
    fn fast_forward(
        &self,
        project_folder: &Path,
        commit_id: &str,
    ) -> Result<(), VersionControlError>;

    /// When each record of `records` was created on the way from `base_commit` to
    /// `tip_commit` (#458): for each pair of a path (relative to the project folder, joined
    /// with `/`) and an ID, the time of the oldest commit `tip_commit` reaches and
    /// `base_commit` does not whose file at that path contains the ID in quotes (a file of its
    /// own, or an entry of a file of many such as `storeys.json`), in seconds since 1 January
    /// 1970 (UTC); `None` where no such commit has it. In the order of `records`.
    fn creation_times(
        &self,
        project_folder: &Path,
        base_commit: &str,
        tip_commit: &str,
        records: &[(String, String)],
    ) -> Result<Vec<Option<i64>>, VersionControlError>;

    /// Makes a commit with `message` word for word on the local branch `branch`, after its last
    /// one, that changes only `files` (#465): each a path (relative to the project folder,
    /// joined with `/`) with its new text, or `None` to delete it. No checkout: for another
    /// branch than the current one, the project folder, its index and the current branch stay
    /// as they are. For the current branch the files are written into the project folder as
    /// well (a folder left empty goes), and every other change stays a Working Change; if they
    /// cannot be written, the branch and the files go back to what they were (#682). The author as with [`VersionControl::commit`]. Returns the ID of the new commit.
    fn commit_files_to_branch(
        &self,
        project_folder: &Path,
        branch: &str,
        message: &str,
        files: &[(String, Option<String>)],
    ) -> Result<String, VersionControlError>;

    /// Puts the current branch back on the commit `commit_id`, which comes before its last
    /// one, and writes the state of that commit into the project folder (for Git `git reset
    /// --hard`): the commits after it leave the branch, e.g. a merge commit whose Push was
    /// refused (#464). Files that `.gitignore` excludes stay; the Working Changes are lost.
    /// A commit that does not come before the last one is refused, and nothing is changed.
    fn reset_branch(
        &self,
        project_folder: &Path,
        commit_id: &str,
    ) -> Result<(), VersionControlError>;
}

/// What a Remote is accessed with (#405), handed to each call and kept by none: for GitHub
/// the name of the account and a token as the password. Without it, the Remote is accessed
/// as it is, e.g. a bare repository by its path.
#[derive(Clone, PartialEq, Eq)]
pub struct RemoteAccess {
    /// The user name.
    pub user: String,
    /// The password or token.
    pub password: String,
}

/// Leaves the password out, so it gets into no log.
impl fmt::Debug for RemoteAccess {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("RemoteAccess")
            .field("user", &self.user)
            .finish_non_exhaustive()
    }
}

/// The Upstream of a branch in [`VersionControl::upstream`]: its counterpart in the Remote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Upstream {
    /// Name of the remote-tracking branch, e.g. `origin/main`.
    pub name: String,
    /// How many commits of the branch the Upstream does not have: the ones a Push sends.
    pub ahead: usize,
    /// How many commits of the Upstream the branch does not have: the ones a Pull brings.
    pub behind: usize,
}

/// One commit in [`VersionControl::history`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitInfo {
    /// ID of the commit, as [`VersionControl::commit`] returns it.
    pub id: String,
    /// IDs of its parents: none for the first commit, two for a merge commit.
    pub parents: Vec<String>,
    /// First line of the message.
    pub title: String,
    /// The text between the title and the section `Warnungen:`, without the empty lines
    /// around it; empty if there is none.
    pub description: String,
    /// One entry per line of the section `Warnungen:`, without its leading `- `.
    pub warnings: Vec<String>,
    /// Name of the author.
    pub author: String,
    /// When the commit was made, in seconds since 1 January 1970 (UTC).
    pub time: i64,
    /// Names of the branches that point at this commit, sorted.
    pub branches: Vec<String>,
    /// Names of the remote-tracking branches that point at this commit, sorted, e.g.
    /// `origin/main` (#405).
    pub remote_branches: Vec<String>,
}

/// The parts of a commit message in the form of a Model Commit: the title, an empty line, the
/// description (if there is one), an empty line, `Warnungen:` and one line `- <warning>` per
/// warning (if there are any).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitMessage {
    /// First line.
    pub title: String,
    /// Between the title and `Warnungen:`, trimmed; empty if there is none.
    pub description: String,
    /// The lines after `Warnungen:`, each without its leading `- `.
    pub warnings: Vec<String>,
}

/// Reads the parts of a commit message, also of one that Git wrote without this form: it then
/// has a title, and everything after it is the description.
pub fn parse_commit_message(message: &str) -> CommitMessage {
    let lines = message.lines().collect::<Vec<_>>();
    let title = lines.first().map_or("", |line| line.trim()).to_string();
    // The section starts at a line `Warnungen:` after an empty line.
    let warnings_at =
        (2..lines.len()).find(|&at| lines[at] == "Warnungen:" && lines[at - 1].is_empty());
    let description_end = warnings_at.unwrap_or(lines.len());
    let description = lines
        .get(1..description_end)
        .unwrap_or_default()
        .join(
            "
",
        )
        .trim()
        .to_string();
    let warnings = warnings_at
        .map(|at| {
            lines[at + 1..]
                .iter()
                .map(|line| line.trim())
                .filter(|line| !line.is_empty())
                .map(|line| line.strip_prefix("- ").unwrap_or(line).to_string())
                .collect()
        })
        .unwrap_or_default();
    CommitMessage {
        title,
        description,
        warnings,
    }
}

/// One branch in [`VersionControl::branches`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchInfo {
    /// Name of the branch, e.g. `main` or `variante`.
    pub name: String,
    /// ID of its last commit; `None` for the current branch before its first commit.
    pub commit_id: Option<String>,
    /// Whether it is the current branch.
    pub is_current: bool,
}

/// One file in [`VersionControl::changed_files`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedFile {
    /// Path relative to the project folder, with `/` between folders, e.g.
    /// `provenance/ai/2026-11-18T101200Z.json`.
    pub path: String,
    /// Whether the last commit does not have it: added since then, not changed or deleted.
    /// Before the first commit, every file is new.
    pub new: bool,
}

/// One file in [`VersionControl::differences_of_commit`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitDifference {
    /// Path relative to the project folder, with `/` between folders.
    pub path: String,
    /// The bytes the commit has, as [`VersionControl::write_commit_to`] writes them; `None` if
    /// it has no such file.
    pub content: Option<Vec<u8>>,
}

/// What [`VersionControl::ensure_repository`] found or did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepositorySetup {
    /// The project folder was already a repository and stays as it is.
    Existing,
    /// A new repository was set up in the project folder.
    Created,
}

/// Error of version control, for every implementation alike; it carries no types of a Git
/// library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VersionControlError {
    /// The repository of the project folder could not be opened or set up.
    Repository {
        /// The project folder.
        folder: PathBuf,
        /// What went wrong, as the implementation reports it.
        message: String,
    },
    /// Whether the project folder has Working Changes could not be determined.
    WorkingChanges {
        /// The project folder.
        folder: PathBuf,
        /// What went wrong, as the implementation reports it.
        message: String,
    },
    /// The configuration of version control names no author, so nothing was committed.
    AuthorMissing {
        /// The missing settings, e.g. `user.name` and `user.email`.
        missing_settings: Vec<String>,
    },
    /// The commit could not be made.
    Commit {
        /// The project folder.
        folder: PathBuf,
        /// What went wrong, as the implementation reports it.
        message: String,
    },
    /// The state of a commit could not be read or written to a folder.
    CommitState {
        /// ID of the commit.
        commit_id: String,
        /// What went wrong, as the implementation reports it.
        message: String,
    },
    /// The name is no valid name of a branch; nothing was created.
    BranchName {
        /// The name as given.
        name: String,
        /// Which rule it breaks, a sentence for the UI.
        reason: String,
    },
    /// A branch of that name exists already; nothing was created.
    BranchExists {
        /// The name as given.
        name: String,
    },
    /// No branch of that name exists.
    BranchMissing {
        /// The name as given.
        name: String,
    },
    /// Before the first commit there is no state a new branch could start from.
    NoCommitYet,
    /// Working Changes block the switch to `branch`; nothing was changed.
    WorkingChangesBlockSwitch {
        /// The branch that was to become the current one.
        branch: String,
    },
    /// The current branch is not deleted; nothing was changed.
    BranchIsCurrent {
        /// The name as given.
        name: String,
    },
    /// A branch could not be read, created or switched to.
    Branch {
        /// The project folder.
        folder: PathBuf,
        /// What went wrong, as the implementation reports it.
        message: String,
    },
    /// The project folder has no Remote `origin` to push to or fetch from (#405).
    NoRemote,
    /// The Remote could not be reached, e.g. without network; nothing was sent or fetched.
    RemoteUnreachable,
    /// The Remote has commits the branch does not have, so the Push was refused and nothing
    /// was overwritten.
    PushNotFastForward,
    /// The Remote refused the Push for a reason of its own, e.g. a protected branch.
    PushRejected {
        /// The reason, as the Remote gives it.
        reason: String,
    },
    /// A project is connected only with an empty repository; nothing was set.
    RemoteNotEmpty,
    /// The branch has no Upstream to pull from (#406): it was never pushed.
    NoUpstream {
        /// The branch, e.g. `main`.
        branch: String,
    },
    /// The Remote refused the access it was given, or wants one and was given none (HTTP
    /// 401, #409): for GitHub the token expired or was withdrawn. Nothing was sent or
    /// fetched.
    AccessExpired,
    /// The access is valid but may not do this at the Remote (HTTP 403, #409), e.g. push to
    /// a repository the account may only read. Nothing was sent or fetched.
    NoPermission,
    /// Sending to or fetching from the Remote failed for another reason.
    Remote {
        /// What went wrong, as the implementation reports it.
        message: String,
    },
}

impl fmt::Display for VersionControlError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Repository { folder, message } => write!(
                formatter,
                "Das Git-Repository in „{}“ ließ sich nicht öffnen oder anlegen: {message}",
                folder.display()
            ),
            Self::WorkingChanges { folder, message } => write!(
                formatter,
                "Die Working Changes in „{}“ ließen sich nicht ermitteln: {message}",
                folder.display()
            ),
            Self::AuthorMissing { missing_settings } => write!(
                formatter,
                "Der Autor des Commits fehlt in der Git-Konfiguration: {}.",
                missing_settings.join(", ")
            ),
            Self::Commit { folder, message } => write!(
                formatter,
                "Der Commit in „{}“ ist fehlgeschlagen: {message}",
                folder.display()
            ),
            Self::CommitState { commit_id, message } => write!(
                formatter,
                "Der Stand des Commits {commit_id} ließ sich nicht lesen: {message}"
            ),
            Self::BranchName { name, reason } => write!(
                formatter,
                "„{name}“ ist kein gültiger Name für einen Branch: {reason}"
            ),
            Self::BranchExists { name } => {
                write!(formatter, "Einen Branch „{name}“ gibt es schon.")
            }
            Self::BranchMissing { name } => {
                write!(formatter, "Einen Branch „{name}“ gibt es nicht.")
            }
            Self::NoCommitYet => {
                formatter.write_str("Ein neuer Branch braucht einen ersten Model Commit.")
            }
            Self::WorkingChangesBlockSwitch { branch } => write!(
                formatter,
                "Der Branch „{branch}“ lässt sich nicht wechseln: Es gibt Working Changes, die nicht committet sind."
            ),
            Self::BranchIsCurrent { name } => write!(
                formatter,
                "Der Branch „{name}“ ist der aktuelle und lässt sich nicht löschen."
            ),
            Self::Branch { folder, message } => write!(
                formatter,
                "Der Branch in „{}“ ließ sich nicht lesen oder ändern: {message}",
                folder.display()
            ),
            Self::NoRemote => formatter.write_str("Das Projekt ist mit keinem Remote verbunden."),
            Self::RemoteUnreachable => formatter.write_str("Keine Verbindung zu GitHub"),
            Self::PushNotFastForward => {
                formatter.write_str("Auf GitHub gibt es neuere Commits. Erst Pull, dann Push.")
            }
            Self::PushRejected { reason } => {
                write!(formatter, "GitHub hat den Push abgelehnt: {reason}")
            }
            Self::RemoteNotEmpty => formatter.write_str(
                "Das Repository ist nicht leer. Wähle ein leeres oder lege ein neues an.",
            ),
            Self::NoUpstream { branch } => write!(
                formatter,
                "Den Branch „{branch}“ gibt es auf GitHub noch nicht: Erst Push, dann Pull."
            ),
            Self::AccessExpired => {
                formatter.write_str("Dein Zugang zu GitHub ist abgelaufen. Melde dich neu an.")
            }
            Self::NoPermission => formatter.write_str(
                "Dein GitHub-Konto hat keine Rechte für dieses Repository. Bitte den Besitzer um Schreibrechte.",
            ),
            Self::Remote { message } => {
                write!(
                    formatter,
                    "Der Austausch mit dem Remote ist fehlgeschlagen: {message}"
                )
            }
        }
    }
}

impl Error for VersionControlError {}
