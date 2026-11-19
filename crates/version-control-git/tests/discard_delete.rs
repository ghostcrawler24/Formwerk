//! Discarding Working Changes and deleting branches (#361), with temporary repositories and
//! real libgit2: the folder goes back to the last commit, new files go and `.cache/` stays;
//! a branch is deleted unless it is the current one, and the commits that stand in no other
//! branch are counted.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use git2::{ConfigLevel, Repository};
use version_control::{VersionControl, VersionControlError};
use version_control_git::GitVersionControl;

#[test]
fn discarding_puts_changed_new_and_deleted_files_back_to_the_last_commit() {
    let (folder, first) = committed_repository();
    let git = GitVersionControl;
    fs::create_dir_all(folder.path().join("objects")).unwrap();
    fs::write(
        folder.path().join("objects/wall-001.json"),
        "{\"a\":1}
",
    )
    .unwrap();
    let second = git
        .commit(
            folder.path(),
            "Zweiter Stand
",
        )
        .unwrap();
    fs::write(
        folder.path().join("project.json"),
        "{\"name\":\"Neu\"}
",
    )
    .unwrap();
    fs::remove_file(folder.path().join("objects/wall-001.json")).unwrap();
    fs::create_dir_all(folder.path().join("provenance/ai")).unwrap();
    fs::write(
        folder.path().join("provenance/ai/log.jsonl"),
        "{}
",
    )
    .unwrap();
    fs::write(
        folder.path().join("neu.json"),
        "{}
",
    )
    .unwrap();

    git.discard_working_changes(folder.path()).unwrap();

    assert!(!git.has_working_changes(folder.path()).unwrap());
    assert_eq!(
        fs::read_to_string(folder.path().join("project.json")).unwrap(),
        "{}
"
    );
    assert_eq!(
        fs::read_to_string(folder.path().join("objects/wall-001.json")).unwrap(),
        "{\"a\":1}
"
    );
    assert!(!folder.path().join("neu.json").exists());
    assert!(!folder.path().join("provenance").exists());
    // The commits and the branch stay as they are.
    assert_eq!(git.head_commit(folder.path()).unwrap(), Some(second));
    assert_ne!(first, git.head_commit(folder.path()).unwrap().unwrap());
}

#[test]
fn discarding_leaves_the_cache_folder_alone() {
    let (folder, _) = committed_repository();
    let git = GitVersionControl;
    fs::create_dir_all(folder.path().join(".cache/commits")).unwrap();
    fs::write(
        folder.path().join(".cache/commits/state.json"),
        "{}
",
    )
    .unwrap();
    fs::write(
        folder.path().join("neu.json"),
        "{}
",
    )
    .unwrap();

    git.discard_working_changes(folder.path()).unwrap();

    assert_eq!(
        fs::read_to_string(folder.path().join(".cache/commits/state.json")).unwrap(),
        "{}
"
    );
    assert!(!folder.path().join("neu.json").exists());
}

#[test]
fn a_branch_is_deleted_and_the_current_one_stays() {
    let (folder, first) = committed_repository();
    let git = GitVersionControl;
    git.create_branch(folder.path(), "variante", None).unwrap();

    git.delete_branch(folder.path(), "variante").unwrap();

    let names = git
        .branches(folder.path())
        .unwrap()
        .into_iter()
        .map(|branch| (branch.name, branch.commit_id))
        .collect::<Vec<_>>();
    assert_eq!(names, [("main".to_string(), Some(first))]);
}

#[test]
fn the_current_branch_is_not_deleted() {
    let (folder, _) = committed_repository();
    let git = GitVersionControl;

    let error = git.delete_branch(folder.path(), "main").unwrap_err();

    assert_eq!(
        error,
        VersionControlError::BranchIsCurrent {
            name: "main".to_string()
        }
    );
    assert_eq!(git.branches(folder.path()).unwrap().len(), 1);
}

#[test]
fn deleting_an_unknown_branch_names_it() {
    let (folder, _) = committed_repository();

    let error = GitVersionControl
        .delete_branch(folder.path(), "gibtsnicht")
        .unwrap_err();

    assert_eq!(
        error,
        VersionControlError::BranchMissing {
            name: "gibtsnicht".to_string()
        }
    );
}

#[test]
fn commits_in_no_other_branch_are_counted() {
    let (folder, _) = committed_repository();
    let git = GitVersionControl;
    git.create_branch(folder.path(), "variante", None).unwrap();
    // On a branch that has not moved, nothing stands alone.
    assert_eq!(git.unmerged_commits(folder.path(), "variante").unwrap(), 0);

    git.switch_branch(folder.path(), "variante").unwrap();
    for number in 1..=3 {
        fs::write(
            folder.path().join("project.json"),
            format!(
                "{{\"stand\":{number}}}
"
            ),
        )
        .unwrap();
        git.commit(
            folder.path(),
            &format!(
                "Stand {number}
"
            ),
        )
        .unwrap();
    }

    assert_eq!(git.unmerged_commits(folder.path(), "variante").unwrap(), 3);
    assert_eq!(git.unmerged_commits(folder.path(), "main").unwrap(), 0);
}

#[test]
fn commits_that_another_branch_holds_too_are_not_counted() {
    let (folder, _) = committed_repository();
    let git = GitVersionControl;
    git.create_branch(folder.path(), "variante", None).unwrap();
    git.switch_branch(folder.path(), "variante").unwrap();
    fs::write(
        folder.path().join("project.json"),
        "{\"stand\":1}
",
    )
    .unwrap();
    let shared = git
        .commit(
            folder.path(),
            "Stand 1
",
        )
        .unwrap();
    // A second branch on that commit: the commit stands in two branches.
    git.create_branch(folder.path(), "kopie", Some(&shared))
        .unwrap();
    fs::write(
        folder.path().join("project.json"),
        "{\"stand\":2}
",
    )
    .unwrap();
    git.commit(
        folder.path(),
        "Stand 2
",
    )
    .unwrap();

    assert_eq!(git.unmerged_commits(folder.path(), "variante").unwrap(), 1);
    assert_eq!(git.unmerged_commits(folder.path(), "kopie").unwrap(), 0);
}

#[test]
fn counting_the_commits_of_an_unknown_branch_names_it() {
    let (folder, _) = committed_repository();

    let error = GitVersionControl
        .unmerged_commits(folder.path(), "gibtsnicht")
        .unwrap_err();

    assert_eq!(
        error,
        VersionControlError::BranchMissing {
            name: "gibtsnicht".to_string()
        }
    );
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
            "formwerk-version-control-git-discard-delete-{}-{}",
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
