//! The Remote `origin` (#405), with temporary repositories and real libgit2; the Remote is a
//! local bare repository, which libgit2 reaches without network as it would one on GitHub:
//! its address, the branches it has, Push (only fast-forward, the first one sets the
//! Upstream), Fetch (sets the remote-tracking branches, the folder stays), ahead and behind
//! of a branch against its Upstream, and the remote-tracking branches in the history.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use git2::{ConfigLevel, Repository, RepositoryInitOptions};
use version_control::{Upstream, VersionControl, VersionControlError};
use version_control_git::GitVersionControl;

#[test]
fn the_address_of_origin_is_none_until_it_is_set_and_can_be_set_anew() {
    let (folder, _) = committed_repository();
    let git = GitVersionControl;

    assert_eq!(git.remote_address(folder.path()).unwrap(), None);

    git.set_remote_address(folder.path(), "https://github.com/erika/haus.git")
        .unwrap();
    assert_eq!(
        git.remote_address(folder.path()).unwrap().as_deref(),
        Some("https://github.com/erika/haus.git")
    );

    git.set_remote_address(folder.path(), "https://github.com/erika/anbau.git")
        .unwrap();
    assert_eq!(
        git.remote_address(folder.path()).unwrap().as_deref(),
        Some("https://github.com/erika/anbau.git")
    );
}

#[test]
fn an_empty_remote_has_no_branches_and_one_pushed_to_names_them() {
    let (folder, _) = committed_repository();
    let remote = bare_repository();
    let git = GitVersionControl;

    assert_eq!(
        git.remote_branches(&address(&remote), None).unwrap(),
        Vec::<String>::new()
    );

    git.set_remote_address(folder.path(), &address(&remote))
        .unwrap();
    git.push(folder.path(), "main", None).unwrap();

    assert_eq!(
        git.remote_branches(&address(&remote), None).unwrap(),
        ["main"]
    );
}

#[test]
fn the_first_push_creates_the_branch_in_the_remote_and_sets_its_upstream() {
    let (folder, first) = committed_repository();
    let remote = bare_repository();
    let git = GitVersionControl;
    git.set_remote_address(folder.path(), &address(&remote))
        .unwrap();
    assert_eq!(git.upstream(folder.path(), "main").unwrap(), None);

    git.push(folder.path(), "main", None).unwrap();

    assert_eq!(remote_commit(&remote, "main"), Some(first));
    assert_eq!(
        git.upstream(folder.path(), "main").unwrap(),
        Some(upstream("origin/main", 0, 0))
    );
}

#[test]
fn a_new_commit_is_ahead_until_it_is_pushed_and_working_changes_stay_behind() {
    let (folder, _) = committed_repository();
    let remote = bare_repository();
    let git = GitVersionControl;
    git.set_remote_address(folder.path(), &address(&remote))
        .unwrap();
    git.push(folder.path(), "main", None).unwrap();
    let second = commit_file(folder.path(), "Zweiter Stand\n");
    fs::write(folder.path().join("notiz.json"), "{}\n").unwrap();

    assert_eq!(
        git.upstream(folder.path(), "main").unwrap(),
        Some(upstream("origin/main", 1, 0))
    );

    git.push(folder.path(), "main", None).unwrap();

    assert_eq!(remote_commit(&remote, "main"), Some(second.clone()));
    assert_eq!(
        git.upstream(folder.path(), "main").unwrap(),
        Some(upstream("origin/main", 0, 0))
    );
    let pushed = Repository::open_bare(remote.path()).unwrap();
    let tree = pushed
        .find_commit(git2::Oid::from_str(&second).unwrap())
        .unwrap()
        .tree()
        .unwrap();
    assert!(tree.get_path(Path::new("notiz.json")).is_err());
}

#[test]
fn fetch_brings_the_commits_of_another_clone_as_behind_and_leaves_the_folder_as_it_is() {
    let (folder, first) = committed_repository();
    let remote = bare_repository();
    let git = GitVersionControl;
    git.set_remote_address(folder.path(), &address(&remote))
        .unwrap();
    git.push(folder.path(), "main", None).unwrap();
    let other = clone(&remote);
    let theirs = commit_file(other.path(), "Stand von Max\n");
    git.push(other.path(), "main", None).unwrap();
    fs::write(folder.path().join("project.json"), "{\"name\":\"Mein\"}\n").unwrap();

    git.fetch(folder.path(), None).unwrap();

    assert_eq!(
        git.upstream(folder.path(), "main").unwrap(),
        Some(upstream("origin/main", 0, 1))
    );
    assert_eq!(git.head_commit(folder.path()).unwrap(), Some(first.clone()));
    assert_eq!(
        fs::read_to_string(folder.path().join("project.json")).unwrap(),
        "{\"name\":\"Mein\"}\n"
    );
    let history = git.history(folder.path(), 0, 10).unwrap();
    assert_eq!(history[0].id, theirs);
    assert!(history[0].branches.is_empty());
    assert_eq!(history[0].remote_branches, ["origin/main"]);
    assert_eq!(history[1].id, first);
    assert_eq!(history[1].branches, ["main"]);
    assert!(history[1].remote_branches.is_empty());
}

#[test]
fn a_push_behind_the_remote_is_refused_and_overwrites_nothing() {
    let (folder, _) = committed_repository();
    let remote = bare_repository();
    let git = GitVersionControl;
    git.set_remote_address(folder.path(), &address(&remote))
        .unwrap();
    git.push(folder.path(), "main", None).unwrap();
    let other = clone(&remote);
    let theirs = commit_file(other.path(), "Stand von Max\n");
    git.push(other.path(), "main", None).unwrap();
    commit_file(folder.path(), "Mein Stand\n");

    let refused = git.push(folder.path(), "main", None);

    assert_eq!(refused, Err(VersionControlError::PushNotFastForward));
    assert_eq!(
        refused.unwrap_err().to_string(),
        "Auf GitHub gibt es neuere Commits. Erst Pull, dann Push."
    );
    assert_eq!(remote_commit(&remote, "main"), Some(theirs.clone()));

    // Also after a Fetch, when the commit of the other clone is known.
    git.fetch(folder.path(), None).unwrap();
    assert_eq!(
        git.push(folder.path(), "main", None),
        Err(VersionControlError::PushNotFastForward)
    );
    assert_eq!(remote_commit(&remote, "main"), Some(theirs));
}

#[test]
fn a_remote_that_cannot_be_reached_is_no_connection() {
    let (folder, first) = committed_repository();
    let gone = TemporaryFolder::new();
    let address = address(&gone);
    drop(gone);
    let git = GitVersionControl;
    git.set_remote_address(folder.path(), &address).unwrap();

    let fetched = git.fetch(folder.path(), None);
    let pushed = git.push(folder.path(), "main", None);
    let listed = git.remote_branches(&address, None);

    assert_eq!(fetched, Err(VersionControlError::RemoteUnreachable));
    assert_eq!(pushed, Err(VersionControlError::RemoteUnreachable));
    assert_eq!(listed, Err(VersionControlError::RemoteUnreachable));
    assert_eq!(
        VersionControlError::RemoteUnreachable.to_string(),
        "Keine Verbindung zu GitHub"
    );
    assert_eq!(git.head_commit(folder.path()).unwrap(), Some(first));
}

#[test]
fn without_origin_there_is_nothing_to_push_to_or_fetch_from() {
    let (folder, _) = committed_repository();
    let git = GitVersionControl;

    assert_eq!(
        git.push(folder.path(), "main", None),
        Err(VersionControlError::NoRemote)
    );
    assert_eq!(
        git.fetch(folder.path(), None),
        Err(VersionControlError::NoRemote)
    );
}

fn upstream(name: &str, ahead: usize, behind: usize) -> Upstream {
    Upstream {
        name: name.to_string(),
        ahead,
        behind,
    }
}

/// The address of the repository in `folder` as a Remote: its path.
fn address(folder: &TemporaryFolder) -> String {
    folder.path().to_string_lossy().into_owned()
}

/// The last commit of the branch `name` in the bare repository `remote`.
fn remote_commit(remote: &TemporaryFolder, name: &str) -> Option<String> {
    let repository = Repository::open_bare(remote.path()).unwrap();
    repository
        .find_reference(&format!("refs/heads/{name}"))
        .ok()
        .and_then(|reference| reference.target())
        .map(|oid| oid.to_string())
}

/// A new empty bare repository, as GitHub makes one: its `HEAD` names `main`, so a clone
/// checks out `main` once it has commits.
fn bare_repository() -> TemporaryFolder {
    let folder = TemporaryFolder::new();
    Repository::init_opts(
        folder.path(),
        RepositoryInitOptions::new().bare(true).initial_head("main"),
    )
    .unwrap();
    folder
}

/// A clone of `remote` with an author, as a second computer has it.
fn clone(remote: &TemporaryFolder) -> TemporaryFolder {
    let folder = TemporaryFolder::new();
    Repository::clone(&address(remote), folder.path()).unwrap();
    set_author(folder.path());
    folder
}

/// A new repository with an author and the first commit holding `project.json` with `{}`,
/// and the ID of that commit.
fn committed_repository() -> (TemporaryFolder, String) {
    let folder = TemporaryFolder::new();
    let git = GitVersionControl;
    git.ensure_repository(folder.path()).unwrap();
    set_author(folder.path());
    fs::write(folder.path().join("project.json"), "{}\n").unwrap();
    let first = git.commit(folder.path(), "Erster Stand\n").unwrap();
    (folder, first)
}

/// Makes a commit on the current branch with a changed `project.json`.
fn commit_file(folder: &Path, message: &str) -> String {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    fs::write(
        folder.join("project.json"),
        format!("{{\"n\":{}}}\n", NEXT.fetch_add(1, Ordering::Relaxed)),
    )
    .unwrap();
    GitVersionControl.commit(folder, message).unwrap()
}

/// Names an author in the configuration of the repository in `folder`.
fn set_author(folder: &Path) {
    let mut config = Repository::open(folder)
        .unwrap()
        .config()
        .unwrap()
        .open_level(ConfigLevel::Local)
        .unwrap();
    config.set_str("user.name", "Erika Mustermann").unwrap();
    config
        .set_str("user.email", "erika@example.invalid")
        .unwrap();
}

/// A new empty folder in the system's temporary folder, removed on drop.
struct TemporaryFolder(PathBuf);

impl TemporaryFolder {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "formwerk-version-control-git-remote-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TemporaryFolder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
